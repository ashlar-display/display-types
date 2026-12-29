//! What a source sends beside the mode and the encoding: range, colorimetry and transfer
//! function, pixel repetition, audio and a variable refresh rate, and the kind of sink it sends
//! them to.
//!
//! These are the values themselves. How each is written into an InfoFrame is the InfoFrame
//! crate's (the code of an [`Eotf`] is here, since a sink's set of them is built on it), and
//! which one to use is the negotiation engine's or the caller's, who start from
//! [`format_default_range`] for the range.

use core::fmt;

use crate::cea861::{AudioFormat, NoVic, VicCaveat, VicMatch, mode_to_vic, vic_to_mode};
use crate::{ColorFormat, VideoMode};

/// The quantization range of the pixels on the link.
///
/// There is no `Default`: a wrong range shows as crushed or washed-out blacks, and no value is
/// right for every mode, so whoever sets up the pixels states it.
///
/// The values at 8 bits: torvalds/linux `4dce97c6c265`
/// `Documentation/userspace-api/media/v4l/colorspaces.rst:131`–`:137`;
/// `CoreELEC/common_drivers` `44c281f03228` `drivers/media/vin/tvin/vdin/vdin_drv.h:453`–`:458`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalRange {
    /// Full range: at 8 bits, 0 to 255.
    Full,
    /// Limited range: at 8 bits, 16 to 235 for RGB and luma, 16 to 240 for chroma.
    Limited,
}

/// [`mode_to_vic`] for the timing that would be sent: an interlace reading that the decoder
/// assumed is taken as it is. `mode_to_vic` gives such a mode no VIC, which is right for naming
/// the format and wrong here, since the values are the ones the link would carry.
pub(crate) fn vic_of_sent_timing(mode: &VideoMode) -> Result<VicMatch, NoVic> {
    let mut as_read = mode.clone();
    as_read.interlace_reading = None;
    mode_to_vic(&as_read)
}

/// The default quantization range of `mode` in `encoding` on a DVI or HDMI link: what to send
/// when nobody chose a range.
///
/// - YCbCr is limited.
/// - RGB to an HDMI sink is limited for a CE mode, one whose VIC is above 1, and full for any
///   other. The VIC is the one [`mode_to_vic`] finds, with an interlace reading that the decoder
///   assumed taken as it is; a mode it finds none for is not a CE mode here. It finds none
///   for a mode without its full timing, unless the mode says which VIC it is.
/// - RGB to a DVI sink is full.
///
/// An InfoFrame that leaves its RGB range at "default" means the range this gives for an HDMI
/// sink.
///
/// The CE rule: torvalds/linux `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:6062`–`:6069` (its
/// frame builder states a range equal to this one, and says "default" for a different one on a
/// sink whose range is not selectable, `:7655`–`:7659`); `OE4T/linux-tegra-4.9` `ea4853708c52`
/// `nvidia/drivers/video/tegra/dc/edid.c:924`–`:934`; `LineageOS/android_kernel_qcom_msm8998`
/// `d152ec623891` `drivers/video/fbdev/msm/mdss_hdmi_util.c:589`–`:599`.
///
/// Full for DVI: `drivers/gpu/drm/display/drm_hdmi_state_helper.c:394`–`:397` and
/// `drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_connector.c:749`–`:751`.
///
/// Limited for YCbCr: `drm_hdmi_state_helper.c:385`–`:386` and open-gpu-kernel-modules
/// `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-evo.c:2666`–`:2670`.
///
/// Drivers differ from this. Some examples, not a list of every driver that does:
///
/// - full for every RGB mode unless asked: NVIDIA's
///   (`src/nvidia-modeset/src/nvkms-dpy.c:2706`–`:2707`, `nvkms-modeset.c:332`–`:336`);
/// - limited for every RGB mode unless asked: HiSilicon's (`device_soc_hisilicon`
///   `1ee91262fff0`
///   `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/mkp/drv_hdmi_intf.c:1196`,
///   `:2011`–`:2012`);
/// - full for a CE mode where the sink's RGB range is selectable: Tegra's (`edid.c:925`);
/// - limited for a CE mode to a DVI sink: Tegra's (`edid.c:924`–`:934`,
///   `nvidia/drivers/video/tegra/dc/hdmi2.0.c:1794`–`:1798`);
/// - full for some CE modes: amdgpu takes the VIC from its AVI frame
///   (`amdgpu_dm_connector.c:941`), and Linux leaves it out of that frame for some, among them,
///   to a sink that takes HDMI's vendor frame, the 4K modes that frame names
///   (`drm_edid.c:7507`–`:7508`, `:7526`–`:7527`, `:7544`–`:7546`);
/// - full-range YCbCr: Qualcomm's for a mode that is not CE
///   (`drivers/video/fbdev/msm/mdss_hdmi_panel.c:216`–`:225`), Tegra's where the sink's YCbCr
///   range is selectable (`edid.c:936`–`:938`).
#[must_use]
pub fn format_default_range(
    mode: &VideoMode,
    encoding: ColorFormat,
    interface: SinkInterface,
) -> SignalRange {
    /// The highest VIC that is not a CE mode: VIC 1, 640x480.
    const LAST_IT_VIC: u8 = 1;

    let limited = match (encoding, interface) {
        (ColorFormat::YCbCr444 | ColorFormat::YCbCr422 | ColorFormat::YCbCr420, _) => true,
        (ColorFormat::Rgb444, SinkInterface::Dvi) => false,
        (ColorFormat::Rgb444, SinkInterface::Hdmi) => {
            vic_of_sent_timing(mode).is_ok_and(|found| found.vic > LAST_IT_VIC)
        }
    };
    if limited {
        SignalRange::Limited
    } else {
        SignalRange::Full
    }
}

/// The colorimetry of the pixels on the link.
///
/// `Bt2020` serves RGB and YCbCr, since an InfoFrame has one value for both (torvalds/linux
/// `4dce97c6c265` `drivers/gpu/drm/display/drm_hdmi_helper.c:110`–`:111`; v4l-utils
/// `d2e89246cefc` `utils/edid-decode/parse-if.cpp:488`). Several others belong to one kind of
/// encoding only: see [`fits`][Self::fits].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SignalColorimetry {
    /// Nothing asked for: what is usual for the encoding and the mode.
    ///
    /// Not the same as [`Bt601`][Self::Bt601] or [`Bt709`][Self::Bt709], which are explicit
    /// requests even where they name what is usual.
    #[default]
    Standard,
    /// ITU-R BT.601.
    Bt601,
    /// ITU-R BT.709.
    Bt709,
    /// xvYCC with the BT.601 matrix (YCbCr only).
    XvYcc601,
    /// xvYCC with the BT.709 matrix (YCbCr only).
    XvYcc709,
    /// sYCC with the BT.601 matrix (YCbCr only).
    SYcc601,
    /// opYCC with the BT.601 matrix (YCbCr only).
    OpYcc601,
    /// opRGB, also known as Adobe RGB (RGB only).
    OpRgb,
    /// ITU-R BT.2020, as RGB or as non-constant luminance YCbCr.
    Bt2020,
    /// ITU-R BT.2020 constant luminance (YCbCr only).
    Bt2020ConstantLuminance,
    /// DCI-P3 with the D65 white point (RGB only).
    DciP3D65,
    /// DCI-P3 with the theater white point (RGB only).
    DciP3Theater,
}

impl SignalColorimetry {
    /// Whether this colorimetry belongs to `encoding`.
    ///
    /// xvYCC, sYCC, opYCC and BT.2020 constant luminance are YCbCr's; opRGB and DCI-P3 are
    /// RGB's. Linux's names for the values and edid-decode's agree on it (torvalds/linux
    /// `4dce97c6c265` `drivers/gpu/drm/drm_connector.c:1501`–`:1511`, `:1517`–`:1518`; v4l-utils
    /// `d2e89246cefc` `utils/edid-decode/parse-if.cpp:482`–`:487`, `:564`–`:565`).
    ///
    /// The others serve both. In an RGB frame, drivers differ on BT.601 and BT.709:
    ///
    /// - Amlogic's states one of the two by the mode, whatever the encoding
    ///   (`CoreELEC/common_drivers` `44c281f03228`
    ///   `drivers/media/vout/hdmitx21/hdmi_tx_video.c:34`–`:40`).
    /// - Linux's helper states the one it is asked for, without looking at the encoding
    ///   (torvalds/linux `drivers/gpu/drm/display/drm_hdmi_helper.c:139`–`:157`). So does amdgpu
    ///   for BT.709 (`drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_connector.c:769`–`:774`,
    ///   `drivers/gpu/drm/amd/display/dc/core/dc_resource.c:5092`–`:5096`).
    /// - HiSilicon's states the one its caller set, and BT.709 where none was set
    ///   (`device_soc_hisilicon` `1ee91262fff0`, in
    ///   `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/mkp/`: `drv_hdmi_infoframe.c:470`–`:471`,
    ///   `drv_hdmi_intf.c:1146`–`:1147`, `:1241`–`:1247`).
    /// - NVIDIA's states neither, also when it is asked for one (open-gpu-kernel-modules
    ///   `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-hdmi.c:112`–`:126`).
    ///
    /// `false` says that the combination is unusual, not that it cannot be sent: Linux's helper,
    /// above, writes xvYCC into an RGB frame or opRGB into a YCbCr one when asked to.
    #[must_use]
    pub const fn fits(self, encoding: ColorFormat) -> bool {
        // Every format by name, so that a new one has to be placed here.
        let rgb = match encoding {
            ColorFormat::Rgb444 => true,
            ColorFormat::YCbCr444 | ColorFormat::YCbCr422 | ColorFormat::YCbCr420 => false,
        };
        match self {
            Self::Standard | Self::Bt601 | Self::Bt709 | Self::Bt2020 => true,
            Self::XvYcc601
            | Self::XvYcc709
            | Self::SYcc601
            | Self::OpYcc601
            | Self::Bt2020ConstantLuminance => !rgb,
            Self::OpRgb | Self::DciP3D65 | Self::DciP3Theater => rgb,
        }
    }
}

/// The electro-optical transfer function of the content: how the sink turns signal values into
/// light.
///
/// One value, where [`HdrEotf`][crate::cea861::HdrEotf] is the set a sink declares;
/// [`HdrEotf::declares`][crate::cea861::HdrEotf::declares] says whether the set has it.
///
/// Each value has a [`code`][Self::code], which the HDR static metadata InfoFrame carries and
/// which is also the value's bit position in the sink's set: torvalds/linux `4dce97c6c265`
/// `include/linux/hdmi.h:189`–`:194` and, for the set, `drivers/gpu/drm/drm_edid.c:5503`–`:5510`;
/// open-gpu-kernel-modules `a4b95f6a2db0` `kernel-open/common/inc/nvkms-api-types.h:677`–`:680`
/// and `src/common/modeset/timing/nvtiming.h:1179`–`:1182`.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Eotf {
    /// Traditional gamma, SDR luminance range.
    TraditionalGammaSdr = 0,
    /// Traditional gamma, HDR luminance range.
    TraditionalGammaHdr = 1,
    /// SMPTE ST 2084 (Perceptual Quantizer, PQ), which HDR10 uses.
    Pq = 2,
    /// Hybrid Log-Gamma (HLG), ITU-R BT.2100.
    Hlg = 3,
}

impl Eotf {
    /// The code of this transfer function in the HDR static metadata InfoFrame.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The transfer function with this code, or `None` for a code without one.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        const SDR: u8 = Eotf::TraditionalGammaSdr.code();
        const HDR: u8 = Eotf::TraditionalGammaHdr.code();
        const PQ: u8 = Eotf::Pq.code();
        const HLG: u8 = Eotf::Hlg.code();
        match code {
            SDR => Some(Self::TraditionalGammaSdr),
            HDR => Some(Self::TraditionalGammaHdr),
            PQ => Some(Self::Pq),
            HLG => Some(Self::Hlg),
            _ => None,
        }
    }
}

/// Whether the sink is a DVI or an HDMI one.
///
/// A DVI sink is sent RGB only (torvalds/linux `4dce97c6c265`
/// `drivers/gpu/drm/display/drm_hdmi_state_helper.c:425`–`:429`; open-gpu-kernel-modules
/// `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-attributes.c:577`–`:588`) and no InfoFrames
/// (`drm_hdmi_state_helper.c:863`–`:864`; `src/nvidia-modeset/src/nvkms-hdmi.c:840`–`:842`). How
/// an EDID tells the two apart is the parser's or the caller's.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SinkInterface {
    /// A DVI sink.
    Dvi,
    /// An HDMI sink.
    Hdmi,
}

/// How many extra copies of each pixel the link carries: 0 for none, 1 for every pixel sent
/// twice, at most [`MAX`][Self::MAX].
///
/// It counts the copies, not the sends, as the AVI InfoFrame does: in the sources of
/// [`MAX`][Self::MAX], 1 stands for a pixel sent twice.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "u8", into = "u8"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PixelRepetition(u8);

impl PixelRepetition {
    /// The most extra copies there can be: 9, for a pixel sent ten times.
    ///
    /// The InfoFrame's field is four bits wide, so it has room for more. edid-decode reports 10
    /// and above as an error (v4l-utils `d2e89246cefc` `utils/edid-decode/parse-if.cpp:524`,
    /// `:550`–`:551`), NVIDIA's driver names no value above 9 (open-gpu-kernel-modules
    /// `a4b95f6a2db0` `src/common/modeset/timing/nvtiming.h:3312`–`:3323`), and HiSilicon's calls
    /// them reserved (`device_soc_hisilicon` `1ee91262fff0`
    /// `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/include/hi_comm_hdmi.h:284`–`:301`).
    pub const MAX: u8 = 9;

    /// `extra_copies` of each pixel, or `None` above [`MAX`][Self::MAX].
    #[must_use]
    pub const fn new(extra_copies: u8) -> Option<Self> {
        if extra_copies <= Self::MAX {
            Some(Self(extra_copies))
        } else {
            None
        }
    }

    /// The number of extra copies: 0 for none.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// More extra copies of a pixel than [`PixelRepetition::MAX`].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelRepetitionOutOfRange {
    /// The number of extra copies that was given.
    pub extra_copies: u8,
}

impl fmt::Display for PixelRepetitionOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "pixel repetition {} is out of range (at most {} extra copies)",
            self.extra_copies,
            PixelRepetition::MAX
        )
    }
}

impl core::error::Error for PixelRepetitionOutOfRange {}

impl TryFrom<u8> for PixelRepetition {
    type Error = PixelRepetitionOutOfRange;

    /// Checked construction, as [`PixelRepetition::new`], with an error that carries the value.
    fn try_from(extra_copies: u8) -> Result<Self, Self::Error> {
        Self::new(extra_copies).ok_or(PixelRepetitionOutOfRange { extra_copies })
    }
}

impl From<PixelRepetition> for u8 {
    fn from(repetition: PixelRepetition) -> Self {
        repetition.0
    }
}

/// How often VICs 35 to 38, 2880x480p and 2880x576p, may send each pixel: where the two tables
/// behind [`vic_pixel_repetitions`] differ.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Vic35Repetitions {
    /// Once, twice or four times: a [`PixelRepetition`] of 0, 1 or 3.
    #[default]
    OneTwoOrFour,
    /// Once, twice or three times: 0, 1 or 2.
    OneTwoOrThree,
}

/// The pixel repetitions that video of `vic` may be sent with, lowest first.
///
/// | VIC | [`PixelRepetition`] |
/// |---|---|
/// | 6–9, 21–24, 44, 45, 50, 51, 54, 55, 58, 59 | 1 |
/// | 14, 15, 29, 30 | 0, 1 |
/// | 10–13, 25–28 | 0 to 9 |
/// | 35–38 | 0, 1, 3; with [`Vic35Repetitions::OneTwoOrThree`], 0, 1, 2 |
/// | any other number, 0 (no VIC) included | 0 |
///
/// The copies are counted in the VIC's width and pixel clock, not added to them: VIC 6 is 1440
/// wide at 27 000 kHz with a repetition of 1.
///
/// Sources: v4l-utils `d2e89246cefc` `utils/edid-decode/parse-if.cpp:527`–`:554`, which lists
/// the repetitions above 0 that a VIC allows, and open-gpu-kernel-modules `a4b95f6a2db0`
/// `src/common/modeset/timing/nvt_edidext_861.c:57`–`:115`, which has a mask for each VIC.
/// They agree on every VIC but 35 to 38, and neither allows any above 59. That the formats of
/// the first row are never sent once is NVIDIA's masks, under which its driver refuses these
/// modes, as it repeats no pixels (`src/nvidia-modeset/src/nvkms-dpy.c:2537`–`:2547`), and
/// Linux's mode list, which flags the same VICs as double-clocked (torvalds/linux
/// `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:842`–`:1134`).
///
/// VICs 35 to 38: edid-decode's four sends are the default, as in STMicroelectronics's table,
/// which has two and four (`canalplus/r7oss` `fb30ac72c9e5`
/// `G5/src/stgfb-modules-3.1.0032.1_p16/stmfb-3.1_stm23_0032/Generic/Output.cpp:236`–`:247`).
/// Dissent: NVIDIA's three.
///
/// This is what the link carries, not what an InfoFrame states.
#[must_use]
pub const fn vic_pixel_repetitions(vic: u8, vic35: Vic35Repetitions) -> &'static [PixelRepetition] {
    /// The values from 0 up, each at its own index.
    const UP_TO_MAX: [PixelRepetition; PixelRepetition::MAX as usize + 1] = {
        let mut values = [PixelRepetition(0); PixelRepetition::MAX as usize + 1];
        let mut copies = 0;
        while copies <= PixelRepetition::MAX {
            values[copies as usize] = PixelRepetition(copies);
            copies += 1;
        }
        values
    };
    const NONE: &[PixelRepetition] = &[PixelRepetition(0)];
    const ALWAYS_TWICE: &[PixelRepetition] = &[PixelRepetition(1)];
    const UP_TO_TWICE: &[PixelRepetition] = &[PixelRepetition(0), PixelRepetition(1)];
    const ONE_TWO_FOUR: &[PixelRepetition] =
        &[PixelRepetition(0), PixelRepetition(1), PixelRepetition(3)];
    const ONE_TWO_THREE: &[PixelRepetition] =
        &[PixelRepetition(0), PixelRepetition(1), PixelRepetition(2)];

    match vic {
        6..=9 | 21..=24 | 44 | 45 | 50 | 51 | 54 | 55 | 58 | 59 => ALWAYS_TWICE,
        14 | 15 | 29 | 30 => UP_TO_TWICE,
        10..=13 | 25..=28 => &UP_TO_MAX,
        35..=38 => match vic35 {
            Vic35Repetitions::OneTwoOrFour => ONE_TWO_FOUR,
            Vic35Repetitions::OneTwoOrThree => ONE_TWO_THREE,
        },
        _ => NONE,
    }
}

/// The pixel repetition of video of `vic` when nobody chose one: the lowest that
/// [`vic_pixel_repetitions`] gives, so 1 for the formats never sent once, and 0 for a number
/// that is no VIC's.
///
/// Where a VIC allows a choice, taking the lowest is chosen, not settled. NVIDIA's driver
/// takes it (open-gpu-kernel-modules `a4b95f6a2db0`
/// `src/common/modeset/timing/nvt_edidext_861.c:2526`–`:2531`); Amlogic's writes 3 for the
/// interlaced formats 2880 pixels wide (`CoreELEC/common_drivers` `44c281f03228`
/// `drivers/media/vout/hdmitx21/hdmi_tx_video.c:67`–`:73`).
#[must_use]
pub const fn vic_pixel_repetition(vic: u8) -> PixelRepetition {
    // The setting changes no list's first value.
    vic_pixel_repetitions(vic, Vic35Repetitions::OneTwoOrFour)[0]
}

/// `mode` as the link carries it: with its pixels repeated where `mode` is the unrepeated form
/// of a pixel-repeated VIC, and unchanged otherwise.
///
/// Linux lists 480i as 720 pixels wide at 13 500 kHz with a double-clock flag, and doubles the
/// clock itself (torvalds/linux `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:842`–`:847`,
/// `drivers/gpu/drm/display/drm_hdmi_helper.c:264`–`:265`). STMicroelectronics's table holds
/// the same format 1440 wide at 27 000 kHz (`canalplus/r7oss` `fb30ac72c9e5`
/// `G5/src/stgfb-modules-3.1.0032.1_p16/stmfb-3.1_stm23_0032/Generic/Output.cpp:208`–`:210`).
/// A rate computed from a mode, such as
/// [`tmds_character_rate_khz`][crate::link::tmds_character_rate_khz], needs the second form.
///
/// A mode is an unrepeated form when [`mode_to_vic`] matches it with
/// [`VicCaveat::PixelRepetitionImplied`] under its default options, an interlace reading that
/// the decoder assumed taken as it is. Its width, its other
/// horizontal values and its pixel clock are then multiplied by the VIC's width over its own.
/// The clock is the mode's own: 13 514 kHz becomes 27 028, not the VIC table's 27 000.
#[must_use]
pub fn repeated_form(mode: &VideoMode) -> VideoMode {
    let mut form = mode.clone();
    let table = vic_of_sent_timing(mode)
        .ok()
        .filter(|found| found.caveats().has(VicCaveat::PixelRepetitionImplied))
        .and_then(|found| vic_to_mode(found.vic));
    let Some(table) = table else {
        return form;
    };
    // The match says the mode is narrower than the VIC by a whole factor.
    let factor = table.width / mode.width;
    form.width = table.width;
    form.h_front_porch = mode.h_front_porch.saturating_mul(factor);
    form.h_sync_width = mode.h_sync_width.saturating_mul(factor);
    form.h_blank = mode.h_blank.map(|blank| blank.saturating_mul(factor));
    form.h_border = mode
        .h_border
        .saturating_mul(u8::try_from(factor).unwrap_or(u8::MAX));
    form.pixel_clock_khz = mode
        .pixel_clock_khz
        .map(|clock| clock.saturating_mul(u32::from(factor)));
    form
}

/// The extra copies a source sends of each pixel of `mode` when none are stated: the fewest its
/// VIC allows, and none for a mode with no VIC.
pub(crate) fn default_pixel_repetition(mode: &VideoMode) -> PixelRepetition {
    vic_of_sent_timing(mode).map_or(PixelRepetition(0), |found| vic_pixel_repetition(found.vic))
}

/// An audio stream, as the link carries it.
///
/// For PCM ([`AudioFormat::Lpcm`]) that is the stream itself, and for L-PCM 3D Audio too, which
/// is [`Extended(13)`][AudioFormat::Extended] (v4l-utils `d2e89246cefc`
/// `utils/edid-decode/parse-cta-block.cpp:420`; libdisplay-info `548330bca9bd`
/// `cta.c:590`–`:592`).
///
/// For a compressed format that travels inside a PCM stream, its carrier, `channels` and
/// `sample_rate_hz` are the carrier's, not the content's. For content at 48 kHz, however many
/// channels it decodes to:
///
/// | Format | `channels` | `sample_rate_hz` |
/// |---|---|---|
/// | AC-3 | 2 | 48 000 |
/// | E-AC-3 | 2 | 192 000 |
/// | DTS-HD High Resolution | 2 | 192 000 |
/// | DTS-HD Master Audio | 8 | 192 000 |
/// | Dolby TrueHD ([`MlpTrueHd`][AudioFormat::MlpTrueHd]) | 8 | 192 000 |
///
/// Sources: Kodi `c633fcce2394`
/// `xbmc/cores/AudioEngine/Utils/AEBitstreamPacker.cpp:215`–`:269`; torvalds/linux `4dce97c6c265`
/// `sound/core/pcm_drm_eld.c:53`–`:88`, which knows one DTS-HD and gives it the most either form
/// needs; and for DTS-HD's two forms `CoreELEC/common_drivers` `44c281f03228`
/// `drivers/media/vout/hdmitx20/hw/hdmi_tx_hw.c:2708`–`:2727`.
///
/// [`DtsHd`][AudioFormat::DtsHd] is both forms, so `channels` alone tells them apart. A
/// [`ShortAudioDescriptor`][crate::cea861::ShortAudioDescriptor] of a compressed format states
/// the content's values, so the two are not compared directly.
///
/// [`OneBitAudio`][AudioFormat::OneBitAudio] and [`Dst`][AudioFormat::Dst] have packets of their
/// own (torvalds/linux `include/linux/hdmi.h:50`–`:51`; open-gpu-kernel-modules `a4b95f6a2db0`
/// `src/common/inc/nvHdmiFrlCommon.h:74`–`:75`), not a PCM carrier. What `channels` and
/// `sample_rate_hz` hold for those two is not defined.
///
/// The values are the caller's and are not checked here.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioStream {
    /// The format of the content.
    pub format: AudioFormat,
    /// The number of channels on the link.
    pub channels: u8,
    /// The sample rate on the link, in Hz.
    pub sample_rate_hz: u32,
}

impl AudioStream {
    /// A stream of `format`, with the channels and sample rate the link carries.
    #[must_use]
    pub const fn new(format: AudioFormat, channels: u8, sample_rate_hz: u32) -> Self {
        Self {
            format,
            channels,
            sample_rate_hz,
        }
    }
}

/// The refresh rates a variable refresh rate runs between, in whole hertz
/// ([`RefreshRate::rounded_hz`][crate::RefreshRate::rounded_hz] gives a mode's).
///
/// The values are the caller's and are not checked here.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VrrRange {
    /// The lowest refresh rate, in Hz.
    pub min_hz: u16,
    /// The highest refresh rate, in Hz.
    pub max_hz: u16,
}

impl VrrRange {
    /// The range from `min_hz` to `max_hz`.
    #[must_use]
    pub const fn new(min_hz: u16, max_hz: u16) -> Self {
        Self { min_hz, max_hz }
    }
}

/// Whether the refresh rate of a configuration varies, and between which rates.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Vrr {
    /// The configuration has no variable refresh rate.
    No,
    /// It could run with a variable refresh rate in this range, and does not.
    Permitted(VrrRange),
    /// It runs with a variable refresh rate in this range.
    Enabled(VrrRange),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cea861::vic_to_mode;
    use crate::dmt::dmt_to_mode;
    use crate::mode_source::DmtId;
    use crate::{DisplayIdInterlaceReading, InterlaceDecoding, InterlaceReading};

    fn rgb_range(mode: &VideoMode, interface: SinkInterface) -> SignalRange {
        format_default_range(mode, ColorFormat::Rgb444, interface)
    }

    #[test]
    fn rgb_on_hdmi_is_limited_for_a_ce_mode_only() {
        // VICs 2 (480p), 16 (1080p) and 97 (2160p) are CE modes.
        for vic in [2, 16, 97] {
            let mode = vic_to_mode(vic).unwrap();
            assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Limited);
        }
        // VIC 1 is 640x480; DMT 0x23 is 1280x1024, which no VIC has.
        for mode in [
            vic_to_mode(1).unwrap(),
            dmt_to_mode(DmtId::new(0x23)).unwrap(),
        ] {
            assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Full);
        }
    }

    #[test]
    fn the_range_comes_from_the_timing() {
        // As a KMS or detailed timing holds a mode: with no VIC of its own.
        let mut mode = vic_to_mode(16).unwrap();
        mode.source = None;
        assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Limited);
        // 480i as Linux lists it, 720 wide.
        let mode = horizontal(6, 720, 19, 62, 138, 13_500);
        assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Limited);
    }

    #[test]
    fn a_mode_without_its_timing_is_not_a_ce_mode() {
        let mode = VideoMode::new(1920, 1080, 60_u16, false);
        assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Full);
    }

    #[test]
    fn rgb_on_dvi_is_full_for_every_mode() {
        for vic in [1, 16] {
            let mode = vic_to_mode(vic).unwrap();
            assert_eq!(rgb_range(&mode, SinkInterface::Dvi), SignalRange::Full);
        }
    }

    #[test]
    fn ycbcr_is_limited_for_every_mode_and_sink() {
        for vic in [1, 16] {
            let mode = vic_to_mode(vic).unwrap();
            for encoding in [
                ColorFormat::YCbCr444,
                ColorFormat::YCbCr422,
                ColorFormat::YCbCr420,
            ] {
                for interface in [SinkInterface::Dvi, SinkInterface::Hdmi] {
                    let range = format_default_range(&mode, encoding, interface);
                    assert_eq!(range, SignalRange::Limited);
                }
            }
        }
    }

    #[test]
    fn each_vic_has_its_repetitions() {
        // Every VIC that allows more than sending once, with its repetitions.
        let twice: &[u8] = &[1];
        let up_to_twice: &[u8] = &[0, 1];
        let up_to_ten: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let four: &[u8] = &[0, 1, 3];
        let repeating: [(u8, &[u8]); 36] = [
            (6, twice),
            (7, twice),
            (8, twice),
            (9, twice),
            (10, up_to_ten),
            (11, up_to_ten),
            (12, up_to_ten),
            (13, up_to_ten),
            (14, up_to_twice),
            (15, up_to_twice),
            (21, twice),
            (22, twice),
            (23, twice),
            (24, twice),
            (25, up_to_ten),
            (26, up_to_ten),
            (27, up_to_ten),
            (28, up_to_ten),
            (29, up_to_twice),
            (30, up_to_twice),
            (35, four),
            (36, four),
            (37, four),
            (38, four),
            (44, twice),
            (45, twice),
            (50, twice),
            (51, twice),
            (54, twice),
            (55, twice),
            (58, twice),
            (59, twice),
            // Neighbours and ends of the table, sent once only.
            (0, &[0]),
            (60, &[0]),
            (193, &[0]),
            (255, &[0]),
        ];
        for vic in 0..=u8::MAX {
            let expected = repeating
                .iter()
                .find(|(listed, _)| *listed == vic)
                .map_or(&[0][..], |(_, copies)| copies);
            let got = vic_pixel_repetitions(vic, Vic35Repetitions::default());
            assert!(
                got.iter().map(|r| r.get()).eq(expected.iter().copied()),
                "VIC {vic}: {got:?}"
            );
            assert_eq!(vic_pixel_repetition(vic).get(), expected[0], "VIC {vic}");
        }
    }

    #[test]
    fn the_setting_changes_vics_35_to_38_only() {
        for vic in 0..=u8::MAX {
            let four = vic_pixel_repetitions(vic, Vic35Repetitions::OneTwoOrFour);
            let three = vic_pixel_repetitions(vic, Vic35Repetitions::OneTwoOrThree);
            if (35..=38).contains(&vic) {
                assert!(three.iter().map(|r| r.get()).eq([0, 1, 2]), "VIC {vic}");
            } else {
                assert_eq!(four, three, "VIC {vic}");
            }
        }
    }

    /// VIC `vic`'s mode with its horizontal values and clock replaced.
    fn horizontal(vic: u8, width: u16, front: u16, sync: u16, blank: u16, khz: u32) -> VideoMode {
        let mut mode = vic_to_mode(vic).unwrap();
        mode.width = width;
        mode.h_front_porch = front;
        mode.h_sync_width = sync;
        mode.h_blank = Some(blank);
        mode.pixel_clock_khz = Some(khz);
        // As a caller builds it, without the table's VIC.
        mode.source = None;
        mode
    }

    #[test]
    fn an_unrepeated_form_is_repeated() {
        // 480i and 576i as Linux lists them: 720 wide at half the clock.
        for (vic, mode, repeated) in [
            (
                6,
                horizontal(6, 720, 19, 62, 138, 13_500),
                horizontal(6, 1440, 38, 124, 276, 27_000),
            ),
            (
                21,
                horizontal(21, 720, 12, 63, 144, 13_500),
                horizontal(21, 1440, 24, 126, 288, 27_000),
            ),
        ] {
            assert_eq!(repeated_form(&mode), repeated, "VIC {vic}");
        }
    }

    #[test]
    fn the_modes_own_clock_is_the_one_multiplied() {
        // The 60 Hz variant of 480i, where the table holds the 59.94 Hz one.
        let mut mode = horizontal(6, 720, 19, 62, 138, 13_514);
        mode.refresh_rate = Some(60_u16.into());
        assert_eq!(repeated_form(&mode).pixel_clock_khz, Some(27_028));
    }

    #[test]
    fn a_mode_with_a_four_times_vic_is_repeated_four_times() {
        // VIC 10 is 2880 wide; quartered it is VIC 6's form too, and only a mode that says it
        // is VIC 10 takes VIC 10's width.
        let mut mode = horizontal(6, 720, 19, 62, 138, 13_500);
        mode.source = vic_to_mode(10).unwrap().source;
        let form = repeated_form(&mode);
        assert_eq!((form.width, form.pixel_clock_khz), (2880, Some(54_000)));
        assert_eq!(
            (form.h_front_porch, form.h_sync_width, form.h_blank),
            (76, 248, Some(552))
        );
    }

    #[test]
    fn borders_are_repeated_too() {
        // One pixel of border on each side comes out of the blanking.
        let mut mode = horizontal(6, 720, 19, 62, 136, 13_500);
        mode.h_border = 1;
        let form = repeated_form(&mode);
        assert_eq!(
            (form.width, form.h_border, form.h_blank),
            (1440, 2, Some(272))
        );
    }

    #[test]
    fn every_other_mode_is_unchanged() {
        // 1080p; 480p, which is VIC 2 at its full width; 480i already repeated; a mode without
        // its timing.
        for mode in [
            vic_to_mode(16).unwrap(),
            vic_to_mode(2).unwrap(),
            vic_to_mode(6).unwrap(),
            VideoMode::new(720, 480, 60_u16, true),
        ] {
            assert_eq!(repeated_form(&mode), mode);
        }
    }

    #[test]
    fn an_assumed_interlace_reading_changes_neither_rule() {
        // As a parser gives a DisplayID interlaced timing when nothing settles how to read it.
        let assumed = Some(InterlaceReading::Assumed(InterlaceDecoding::DisplayId(
            DisplayIdInterlaceReading::FrameActive,
        )));
        // 1080i60 and 1080i50.
        for vic in [5, 20] {
            let mut mode = vic_to_mode(vic).unwrap();
            mode.source = None;
            mode.interlace_reading = assumed;
            assert_eq!(rgb_range(&mode, SinkInterface::Hdmi), SignalRange::Limited);
        }
        let mut mode = horizontal(6, 720, 19, 62, 138, 13_500);
        mode.interlace_reading = assumed;
        let form = repeated_form(&mode);
        assert_eq!((form.width, form.pixel_clock_khz), (1440, Some(27_000)));
        // Only the lookup sets the reading aside.
        assert_eq!(form.interlace_reading, assumed);
    }

    #[test]
    fn repeating_twice_changes_nothing_more() {
        let once = repeated_form(&horizontal(6, 720, 19, 62, 138, 13_500));
        assert_eq!(repeated_form(&once), once);
    }

    #[test]
    fn an_audio_stream_keeps_the_values_given() {
        let stream = AudioStream::new(AudioFormat::EnhancedAc3, 2, 192_000);
        assert_eq!(stream.format, AudioFormat::EnhancedAc3);
        assert_eq!((stream.channels, stream.sample_rate_hz), (2, 192_000));
    }

    #[test]
    fn a_vrr_range_keeps_the_values_given() {
        let range = VrrRange::new(48, 144);
        assert_eq!((range.min_hz, range.max_hz), (48, 144));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_vrr_range_serializes_by_field_name() {
        let range = VrrRange::new(48, 144);
        let json = r#"{"min_hz":48,"max_hz":144}"#;
        assert_eq!(serde_json::to_string(&range).unwrap(), json);
        assert_eq!(serde_json::from_str::<VrrRange>(json).unwrap(), range);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn vrr_keeps_its_stored_names() {
        let range = VrrRange::new(48, 144);
        for (value, json) in [
            (Vrr::No, r#""No""#),
            (
                Vrr::Permitted(range),
                r#"{"Permitted":{"min_hz":48,"max_hz":144}}"#,
            ),
            (
                Vrr::Enabled(range),
                r#"{"Enabled":{"min_hz":48,"max_hz":144}}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(serde_json::from_str::<Vrr>(json).unwrap(), value);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn an_audio_stream_serializes_by_field_name() {
        for (stream, json) in [
            (
                AudioStream::new(AudioFormat::Lpcm, 8, 48_000),
                r#"{"format":"Lpcm","channels":8,"sample_rate_hz":48000}"#,
            ),
            (
                AudioStream::new(AudioFormat::Extended(11), 2, 44_100),
                r#"{"format":{"Extended":11},"channels":2,"sample_rate_hz":44100}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&stream).unwrap(), json);
            assert_eq!(serde_json::from_str::<AudioStream>(json).unwrap(), stream);
        }
    }

    #[test]
    fn a_pixel_has_at_most_nine_extra_copies() {
        for extra_copies in 0..=9 {
            let repetition = PixelRepetition::new(extra_copies).unwrap();
            assert_eq!(repetition.get(), extra_copies);
            assert_eq!(PixelRepetition::try_from(extra_copies), Ok(repetition));
            assert_eq!(u8::from(repetition), extra_copies);
        }
        for extra_copies in 10..=u8::MAX {
            assert_eq!(PixelRepetition::new(extra_copies), None);
            assert_eq!(
                PixelRepetition::try_from(extra_copies),
                Err(PixelRepetitionOutOfRange { extra_copies })
            );
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn the_repetition_error_names_the_value_and_the_limit() {
        let error: std::boxed::Box<dyn core::error::Error> =
            PixelRepetition::try_from(10).unwrap_err().into();
        assert_eq!(
            std::format!("{error}"),
            "pixel repetition 10 is out of range (at most 9 extra copies)"
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_repetition_is_checked_when_deserialized() {
        let twice = PixelRepetition::new(1).unwrap();
        assert_eq!(serde_json::to_string(&twice).unwrap(), "1");
        assert_eq!(serde_json::from_str::<PixelRepetition>("1").unwrap(), twice);
        assert!(serde_json::from_str::<PixelRepetition>("10").is_err());
        let error = PixelRepetition::try_from(10).unwrap_err();
        assert_eq!(
            serde_json::to_string(&error).unwrap(),
            r#"{"extra_copies":10}"#
        );
        let back: PixelRepetitionOutOfRange =
            serde_json::from_str(r#"{"extra_copies":10}"#).unwrap();
        assert_eq!(back, error);
    }

    /// Every colorimetry, with whether it fits RGB and whether it fits YCbCr.
    const COLORIMETRIES: [(SignalColorimetry, bool, bool); 12] = [
        (SignalColorimetry::Standard, true, true),
        (SignalColorimetry::Bt601, true, true),
        (SignalColorimetry::Bt709, true, true),
        (SignalColorimetry::XvYcc601, false, true),
        (SignalColorimetry::XvYcc709, false, true),
        (SignalColorimetry::SYcc601, false, true),
        (SignalColorimetry::OpYcc601, false, true),
        (SignalColorimetry::OpRgb, true, false),
        (SignalColorimetry::Bt2020, true, true),
        (SignalColorimetry::Bt2020ConstantLuminance, false, true),
        (SignalColorimetry::DciP3D65, true, false),
        (SignalColorimetry::DciP3Theater, true, false),
    ];

    #[test]
    fn a_colorimetry_fits_the_encodings_it_belongs_to() {
        for (colorimetry, rgb, ycbcr) in COLORIMETRIES {
            assert_eq!(
                colorimetry.fits(ColorFormat::Rgb444),
                rgb,
                "{colorimetry:?}"
            );
            for encoding in [
                ColorFormat::YCbCr444,
                ColorFormat::YCbCr422,
                ColorFormat::YCbCr420,
            ] {
                assert_eq!(colorimetry.fits(encoding), ycbcr, "{colorimetry:?}");
            }
        }
    }

    #[test]
    fn each_transfer_function_has_its_code() {
        for (eotf, code) in [
            (Eotf::TraditionalGammaSdr, 0),
            (Eotf::TraditionalGammaHdr, 1),
            (Eotf::Pq, 2),
            (Eotf::Hlg, 3),
        ] {
            // Does not compile for a new one: add it to `from_code`, to the list above and to
            // the codes without one below.
            match eotf {
                Eotf::TraditionalGammaSdr | Eotf::TraditionalGammaHdr | Eotf::Pq | Eotf::Hlg => {}
            }
            assert_eq!(eotf.code(), code);
            assert_eq!(Eotf::from_code(code), Some(eotf));
        }
        for code in 4..=u8::MAX {
            assert_eq!(Eotf::from_code(code), None, "{code}");
        }
    }

    #[test]
    fn nothing_asked_for_is_the_default_colorimetry() {
        assert_eq!(SignalColorimetry::default(), SignalColorimetry::Standard);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn the_values_serialize_by_name() {
        for (value, json) in [
            (SignalRange::Full, "\"Full\""),
            (SignalRange::Limited, "\"Limited\""),
        ] {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(serde_json::from_str::<SignalRange>(json).unwrap(), value);
        }
        let names = [
            "\"Standard\"",
            "\"Bt601\"",
            "\"Bt709\"",
            "\"XvYcc601\"",
            "\"XvYcc709\"",
            "\"SYcc601\"",
            "\"OpYcc601\"",
            "\"OpRgb\"",
            "\"Bt2020\"",
            "\"Bt2020ConstantLuminance\"",
            "\"DciP3D65\"",
            "\"DciP3Theater\"",
        ];
        for ((value, ..), json) in COLORIMETRIES.into_iter().zip(names) {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(
                serde_json::from_str::<SignalColorimetry>(json).unwrap(),
                value
            );
        }
        // The names cartouche's `Eotf` has had, so that a stored frame still loads.
        for (value, json) in [
            (Eotf::TraditionalGammaSdr, "\"TraditionalGammaSdr\""),
            (Eotf::TraditionalGammaHdr, "\"TraditionalGammaHdr\""),
            (Eotf::Pq, "\"Pq\""),
            (Eotf::Hlg, "\"Hlg\""),
        ] {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(serde_json::from_str::<Eotf>(json).unwrap(), value);
        }
        for (value, json) in [
            (SinkInterface::Dvi, "\"Dvi\""),
            (SinkInterface::Hdmi, "\"Hdmi\""),
        ] {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(serde_json::from_str::<SinkInterface>(json).unwrap(), value);
        }
        for (value, json) in [
            (Vic35Repetitions::OneTwoOrFour, "\"OneTwoOrFour\""),
            (Vic35Repetitions::OneTwoOrThree, "\"OneTwoOrThree\""),
        ] {
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
            assert_eq!(
                serde_json::from_str::<Vic35Repetitions>(json).unwrap(),
                value
            );
        }
    }
}
