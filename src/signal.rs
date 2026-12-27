//! What a source sends beside the mode and the encoding: range, colorimetry and transfer
//! function, pixel repetition, audio and a variable refresh rate, and the kind of sink it sends
//! them to.
//!
//! These are the values themselves. How each is written into an InfoFrame is the InfoFrame
//! crate's, and which one to use is the negotiation engine's or the caller's, who start from
//! [`format_default_range`] for the range.

use core::fmt;

use crate::cea861::{AudioFormat, mode_to_vic};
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

/// The default quantization range of `mode` in `encoding` on a DVI or HDMI link: what to send
/// when nobody chose a range.
///
/// - YCbCr is limited.
/// - RGB to an HDMI sink is limited for a CE mode, one whose VIC is above 1, and full for any
///   other. The VIC is the one [`mode_to_vic`] finds; a mode it finds none for, one without its
///   full timing included, is not a CE mode here.
/// - RGB to a DVI sink is full.
///
/// An InfoFrame that leaves its RGB range at "default" means the range this gives for an HDMI
/// sink.
///
/// The CE rule: torvalds/linux `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:6062`–`:6069`, which
/// `:7655`–`:7659` uses to say "default"; `OE4T/linux-tegra-4.9` `ea4853708c52`
/// `nvidia/drivers/video/tegra/dc/edid.c:924`–`:934`; `LineageOS/android_kernel_qcom_msm8998`
/// `d152ec623891` `drivers/video/fbdev/msm/mdss_hdmi_util.c:589`–`:599`. Dissent: NVIDIA's
/// driver sends full range for every RGB mode unless asked (open-gpu-kernel-modules
/// `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-dpy.c:2706`–`:2707`,
/// `nvkms-modeset.c:332`–`:336`), and Tegra's sends it for a CE mode too where the sink's RGB
/// range is selectable (`edid.c:925`).
///
/// Full for DVI: `drivers/gpu/drm/display/drm_hdmi_state_helper.c:394`–`:397` and
/// `drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_connector.c:749`–`:751`. Dissent: Tegra's
/// driver does not ask whether the sink is DVI, and sends it a CE mode limited as it does an
/// HDMI one (`edid.c:924`–`:934`,
/// `nvidia/drivers/video/tegra/dc/hdmi2.0.c:1794`–`:1798`).
///
/// Limited for YCbCr: `drm_hdmi_state_helper.c:385`–`:386` and
/// `src/nvidia-modeset/src/nvkms-evo.c:2666`–`:2670`. Dissent: Qualcomm's driver signals full
/// range for a mode that is not CE (`drivers/video/fbdev/msm/mdss_hdmi_panel.c:216`–`:225`), and
/// Tegra's sends it where the sink's YCbCr range is selectable (`edid.c:936`–`:938`).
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
            mode_to_vic(mode).is_ok_and(|found| found.vic > LAST_IT_VIC)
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
/// One value, where [`HdrEotf`][crate::cea861::HdrEotf] is the set a sink declares.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Eotf {
    /// Traditional gamma, SDR luminance range.
    TraditionalGammaSdr,
    /// Traditional gamma, HDR luminance range.
    TraditionalGammaHdr,
    /// SMPTE ST 2084 (Perceptual Quantizer, PQ), which HDR10 uses.
    Pq,
    /// Hybrid Log-Gamma (HLG), ITU-R BT.2100.
    Hlg,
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
    }
}
