//! The link a source drives.

use core::fmt;

use crate::cea861::{HdmiForumFrl, HdmiLanes};
use crate::{ColorBitDepth, ColorFormat};

/// How a source drives the link.
///
/// Only an FRL link has a place for Display Stream Compression, because drivers use it there
/// alone. NVIDIA's clears the compression settings of any other link (open-gpu-kernel-modules
/// `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-hdmi.c:2639`–`:2643`). Amlogic's leaves
/// compression off for a mode it sends over TMDS (`CoreELEC/common_drivers` `44c281f03228`
/// `drivers/media/vout/hdmitx_common/hdmitx_common.c:1042`, `:1053`–`:1056`). amdgpu reads an
/// HDMI sink's compression support on FRL only (torvalds/linux `4dce97c6c265`
/// `drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_connector.c:1176`–`:1177`,
/// `:1200`–`:1204`, `:1599`).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkMode {
    /// TMDS.
    Tmds,
    /// Fixed Rate Link.
    Frl {
        /// The rate of the link.
        rate: FrlRate,
        /// Compression of the video, where the link has it.
        dsc: Option<DscConfig>,
    },
}

impl LinkMode {
    /// The data lanes the link carries: three for TMDS, and for FRL as
    /// [`FrlRate::lanes`] gives them.
    #[must_use]
    pub fn lanes(self) -> HdmiLanes {
        match self {
            Self::Tmds => HdmiForumFrl::NotSupported.lanes(),
            Self::Frl { rate, .. } => rate.lanes(),
        }
    }
}

/// The rate of a Fixed Rate Link: how fast each lane runs and how many lanes carry data.
///
/// These are [`HdmiForumFrl`]'s rates without
/// [`NotSupported`](HdmiForumFrl::NotSupported), for a value that only exists where the link is
/// FRL. A sink's declaration stays an [`HdmiForumFrl`]. Ordered by bandwidth, and serialized
/// under the same names.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrlRate {
    /// 3 Gbps per lane on 3 lanes (≈ 9 Gbps total).
    Rate3Gbps3Lanes,
    /// 6 Gbps per lane on 3 lanes (≈ 18 Gbps).
    Rate6Gbps3Lanes,
    /// 6 Gbps per lane on 4 lanes (≈ 24 Gbps).
    Rate6Gbps4Lanes,
    /// 8 Gbps per lane on 4 lanes (≈ 32 Gbps).
    Rate8Gbps4Lanes,
    /// 10 Gbps per lane on 4 lanes (≈ 40 Gbps).
    Rate10Gbps4Lanes,
    /// 12 Gbps per lane on 4 lanes (≈ 48 Gbps).
    Rate12Gbps4Lanes,
}

impl FrlRate {
    /// The data lanes a link at this rate carries, as [`HdmiForumFrl::lanes`] gives them.
    #[must_use]
    pub fn lanes(self) -> HdmiLanes {
        HdmiForumFrl::from(self).lanes()
    }
}

impl From<FrlRate> for HdmiForumFrl {
    fn from(rate: FrlRate) -> Self {
        match rate {
            FrlRate::Rate3Gbps3Lanes => Self::Rate3Gbps3Lanes,
            FrlRate::Rate6Gbps3Lanes => Self::Rate6Gbps3Lanes,
            FrlRate::Rate6Gbps4Lanes => Self::Rate6Gbps4Lanes,
            FrlRate::Rate8Gbps4Lanes => Self::Rate8Gbps4Lanes,
            FrlRate::Rate10Gbps4Lanes => Self::Rate10Gbps4Lanes,
            FrlRate::Rate12Gbps4Lanes => Self::Rate12Gbps4Lanes,
        }
    }
}

impl TryFrom<HdmiForumFrl> for FrlRate {
    type Error = NotAnFrlRate;

    /// Fails for [`HdmiForumFrl::NotSupported`], which names no rate.
    fn try_from(declared: HdmiForumFrl) -> Result<Self, Self::Error> {
        // Every value by name, so that a new rate has to be placed here.
        match declared {
            HdmiForumFrl::NotSupported => Err(NotAnFrlRate),
            HdmiForumFrl::Rate3Gbps3Lanes => Ok(Self::Rate3Gbps3Lanes),
            HdmiForumFrl::Rate6Gbps3Lanes => Ok(Self::Rate6Gbps3Lanes),
            HdmiForumFrl::Rate6Gbps4Lanes => Ok(Self::Rate6Gbps4Lanes),
            HdmiForumFrl::Rate8Gbps4Lanes => Ok(Self::Rate8Gbps4Lanes),
            HdmiForumFrl::Rate10Gbps4Lanes => Ok(Self::Rate10Gbps4Lanes),
            HdmiForumFrl::Rate12Gbps4Lanes => Ok(Self::Rate12Gbps4Lanes),
        }
    }
}

/// [`HdmiForumFrl::NotSupported`] was given where an FRL rate is needed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotAnFrlRate;

impl fmt::Display for NotAnFrlRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FRL is not supported: there is no rate")
    }
}

impl core::error::Error for NotAnFrlRate {}

/// Display Stream Compression on a link: where a link has one, the video on it is compressed.
///
/// It holds no compression parameters, such as the number of slices or the bits per pixel, so
/// it says that compression is used and not how.
///
/// Serialized as a struct with no fields, not as a unit value. In a format that names its
/// fields, such as JSON, what is stored now stays loadable when the struct gains some; in other
/// formats it may not.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DscConfig {}

impl DscConfig {
    /// Compression with no parameters stated.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

/// The rate as [`HdmiForumFrl`] states it, [`NotSupported`](HdmiForumFrl::NotSupported) for
/// TMDS, as a PHY is told it.
impl From<LinkMode> for HdmiForumFrl {
    fn from(link: LinkMode) -> Self {
        match link {
            LinkMode::Tmds => Self::NotSupported,
            LinkMode::Frl { rate, .. } => rate.into(),
        }
    }
}

/// The TMDS character rate, in kHz, above which a TMDS link is scrambled: 340 MHz. The sink is
/// told over SCDC. torvalds/linux `4dce97c6c265`
/// `drivers/gpu/drm/i915/display/intel_hdmi.c:2437`–`:2440`,
/// `drivers/gpu/drm/amd/display/dc/link/protocols/link_ddc.c:575`, `:604`–`:605`,
/// `drivers/gpu/drm/nouveau/dispnv50/disp.c:797` and `drivers/gpu/drm/vc4/vc4_hdmi.c:140`.
///
/// Drivers differ on a rate of exactly 340 MHz, so whether such a link is scrambled is for the
/// code that compares to say. Those above do not scramble it; Tegra's and MediaTek's do
/// (`drivers/gpu/drm/tegra/sor.c:2202`, `drivers/gpu/drm/mediatek/mtk_hdmi_v2.c:746`).
///
/// A slower link can be scrambled too, where the sink declares that it takes that
/// ([`HdmiForumSinkCap::lte_340mcsc_scramble`][crate::cea861::HdmiForumSinkCap::lte_340mcsc_scramble];
/// `intel_hdmi.c:2434`–`:2435`).
///
/// [`tmds_character_rate_khz`] gives the rate to compare.
pub const TMDS_SCRAMBLING_THRESHOLD_KHZ: u32 = 340_000;

/// The TMDS character rate of an HDMI link, in kHz and rounded up, for video in `encoding` at
/// `depth`.
///
/// `pixel_clock_khz` is the pixel clock with any pixel repetition in it, neither halved for
/// YCbCr 4:2:0 nor scaled for the depth. For 480i it is 27 000, not the 13 500 that Linux's
/// mode list holds beside a double-clock flag (torvalds/linux `4dce97c6c265`
/// `drivers/gpu/drm/drm_edid.c:842`–`:847`).
///
/// The rate is the pixel clock times the depth over 8 bits (×5/4 at 10 bits, ×3/2 at 12, ×2 at
/// 16), halved for YCbCr 4:2:0. YCbCr 4:2:2 runs at the pixel clock, at every depth that has a
/// rate (torvalds/linux `drivers/gpu/drm/display/drm_hdmi_helper.c:235`–`:267` and
/// `drivers/gpu/drm/amd/display/dc/core/dc_resource.c:4064`–`:4094`;
/// `CoreELEC/common_drivers` `44c281f03228`
/// `drivers/media/vout/hdmitx_common/hdmitx_common.c:971`–`:995`; `Xilinx/embeddedsw`
/// `5aebf0defbcc` `XilinxProcessorIPLib/drivers/v_hdmitx/src/xv_hdmitx.c:400`–`:432`).
/// Dissent: amdgpu's check of a sink's TMDS limit multiplies the 4:2:2 clock by the depth, and
/// lowers the depth to fit
/// (`drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_connector.c:846`–`:871`, `:985`–`:986`).
///
/// Rounding up to the next kHz is chosen; none of the drivers above does it. Against a limit in
/// whole kHz it gives the verdict the exact rate would: 340 000.5 kHz is above 340 000.
///
/// For single-link DVI, RGB at 8 bits runs at the pixel clock, which is what this gives for it
/// (torvalds/linux `drivers/gpu/drm/display/drm_hdmi_state_helper.c:425`–`:429`,
/// `dc_resource.c:4100`–`:4105`). The function describes no other DVI format.
///
/// `None`:
///
/// - for 6 and 14 bits, which HDMI does not carry: Amlogic's and Xilinx's drivers take 8, 10,
///   12 and 16 (`drivers/media/vout/hdmitx_common/hdmitx_format_para.c:12`–`:17`;
///   `xv_hdmitx.c:722`–`:725`);
/// - for YCbCr 4:2:2 at 16 bits. Linux's helper refuses it (`drm_hdmi_helper.c:243`–`:244`),
///   and neither amdgpu nor NVIDIA's driver sends an HDMI format above 12 bits
///   (`drivers/gpu/drm/amd/display/dc/dio/dcn10/dcn10_link_encoder.c:632`–`:633`,
///   `dc/resource/dcn10/dcn10_resource.c:753`; open-gpu-kernel-modules `a4b95f6a2db0`
///   `src/nvidia-modeset/src/nvkms-dpy.c:3603`–`:3617`, `:3633`–`:3652`, `:3782`–`:3805`).
///   Dissent: Amlogic's takes it (`drivers/drm/meson_hdmi.c:1899`–`:1903`, `:1932`–`:1936`), as
///   does Xilinx's, which stores 12 (`xv_hdmitx.c:739`–`:741`); both give the pixel clock,
///   which asking at 12 bits gives here;
/// - for a rate above `u32::MAX` kHz.
#[must_use]
pub const fn tmds_character_rate_khz(
    pixel_clock_khz: u32,
    encoding: ColorFormat,
    depth: ColorBitDepth,
) -> Option<u32> {
    // The depth over 8 bits, as a fraction. Every depth and encoding by name, so that a new one
    // has to be placed here.
    let (num, den): (u64, u64) = match depth {
        ColorBitDepth::Depth8 => (1, 1),
        ColorBitDepth::Depth10 => (5, 4),
        ColorBitDepth::Depth12 => (3, 2),
        ColorBitDepth::Depth16 => (2, 1),
        ColorBitDepth::Depth6 | ColorBitDepth::Depth14 => return None,
    };
    let (num, den) = match encoding {
        ColorFormat::Rgb444 | ColorFormat::YCbCr444 => (num, den),
        ColorFormat::YCbCr420 => (num, den * 2),
        ColorFormat::YCbCr422 => {
            if matches!(depth, ColorBitDepth::Depth16) {
                return None;
            }
            (1, 1)
        }
    };
    let rate = (pixel_clock_khz as u64 * num).div_ceil(den);
    if rate > u32::MAX as u64 {
        None
    } else {
        Some(rate as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_character_rate_follows_the_depth_and_the_encoding() {
        use ColorBitDepth::{Depth6, Depth8, Depth10, Depth12, Depth14, Depth16};
        use ColorFormat::{Rgb444, YCbCr420, YCbCr422, YCbCr444};

        // At 148.5 MHz, for 6, 8, 10, 12, 14 and 16 bits.
        let full = [
            None,
            Some(148_500),
            Some(185_625),
            Some(222_750),
            None,
            Some(297_000),
        ];
        let half = [
            None,
            Some(74_250),
            Some(92_813),
            Some(111_375),
            None,
            Some(148_500),
        ];
        let flat = [
            None,
            Some(148_500),
            Some(148_500),
            Some(148_500),
            None,
            None,
        ];
        let depths = [Depth6, Depth8, Depth10, Depth12, Depth14, Depth16];
        for (encoding, rates) in [
            (Rgb444, full),
            (YCbCr444, full),
            (YCbCr420, half),
            (YCbCr422, flat),
        ] {
            for (depth, rate) in depths.into_iter().zip(rates) {
                assert_eq!(
                    tmds_character_rate_khz(148_500, encoding, depth),
                    rate,
                    "{encoding:?} at {depth:?}"
                );
            }
        }
    }

    #[test]
    fn the_scrambling_threshold_is_340_mhz() {
        assert_eq!(TMDS_SCRAMBLING_THRESHOLD_KHZ, 340_000);
    }

    #[test]
    fn a_character_rate_is_rounded_up() {
        let rate =
            |clock, encoding| tmds_character_rate_khz(clock, encoding, ColorBitDepth::Depth10);
        // 272 001.25, which rounding to the nearest would take down; 74 250.625 is a half of an
        // odd clock, times 5/4.
        assert_eq!(rate(217_601, ColorFormat::Rgb444), Some(272_002));
        assert_eq!(rate(118_801, ColorFormat::YCbCr420), Some(74_251));
    }

    #[test]
    fn a_character_rate_past_u32_is_none() {
        let rate = |depth| tmds_character_rate_khz(u32::MAX, ColorFormat::Rgb444, depth);
        assert_eq!(rate(ColorBitDepth::Depth8), Some(u32::MAX));
        assert_eq!(rate(ColorBitDepth::Depth10), None);
    }

    /// Each rate beside its `Max_FRL_Rate` value and its lane count, lowest first.
    const RATES: [(FrlRate, u8, usize); 6] = [
        (FrlRate::Rate3Gbps3Lanes, 1, 3),
        (FrlRate::Rate6Gbps3Lanes, 2, 3),
        (FrlRate::Rate6Gbps4Lanes, 3, 4),
        (FrlRate::Rate8Gbps4Lanes, 4, 4),
        (FrlRate::Rate10Gbps4Lanes, 5, 4),
        (FrlRate::Rate12Gbps4Lanes, 6, 4),
    ];

    #[test]
    fn each_rate_converts_both_ways() {
        for (rate, raw, lanes) in RATES {
            let declared = HdmiForumFrl::from_raw(raw);
            assert_eq!(FrlRate::try_from(declared), Ok(rate));
            assert_eq!(HdmiForumFrl::from(rate), declared);
            assert_eq!(rate.lanes().count(), lanes);
        }
    }

    #[test]
    fn not_supported_is_no_rate() {
        assert_eq!(
            FrlRate::try_from(HdmiForumFrl::NotSupported),
            Err(NotAnFrlRate)
        );
    }

    #[test]
    fn rates_order_by_bandwidth() {
        assert!(RATES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_rate_is_stored_under_the_declarations_name() {
        for (rate, raw, _) in RATES {
            let stored = serde_json::to_string(&HdmiForumFrl::from_raw(raw)).unwrap();
            assert_eq!(serde_json::from_str::<FrlRate>(&stored).unwrap(), rate);
            assert_eq!(serde_json::to_string(&rate).unwrap(), stored);
        }
        assert!(serde_json::from_str::<FrlRate>(r#""NotSupported""#).is_err());
    }

    #[test]
    fn a_link_has_the_lanes_of_its_kind() {
        assert_eq!(LinkMode::Tmds.lanes().count(), 3);
        for (rate, _, lanes) in RATES {
            for dsc in [None, Some(DscConfig::new())] {
                assert_eq!(LinkMode::Frl { rate, dsc }.lanes().count(), lanes);
            }
        }
    }

    #[test]
    fn a_link_states_its_rate_as_a_declaration_does() {
        assert_eq!(
            HdmiForumFrl::from(LinkMode::Tmds),
            HdmiForumFrl::NotSupported
        );
        for (rate, raw, _) in RATES {
            let link = LinkMode::Frl { rate, dsc: None };
            assert_eq!(HdmiForumFrl::from(link), HdmiForumFrl::from_raw(raw));
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_link_keeps_its_stored_names() {
        let frl = |dsc| LinkMode::Frl {
            rate: FrlRate::Rate6Gbps4Lanes,
            dsc,
        };
        for (link, stored) in [
            (LinkMode::Tmds, r#""Tmds""#),
            (
                frl(None),
                r#"{"Frl":{"rate":"Rate6Gbps4Lanes","dsc":null}}"#,
            ),
            (
                frl(Some(DscConfig::new())),
                r#"{"Frl":{"rate":"Rate6Gbps4Lanes","dsc":{}}}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&link).unwrap(), stored);
            assert_eq!(serde_json::from_str::<LinkMode>(stored).unwrap(), link);
        }
    }

    /// Named fields can be added and old data still load; `null` could not become a struct.
    #[cfg(feature = "serde")]
    #[test]
    fn compression_is_stored_as_an_empty_map() {
        let dsc = DscConfig::new();
        assert_eq!(serde_json::to_string(&dsc).unwrap(), "{}");
        assert_eq!(serde_json::from_str::<DscConfig>("{}").unwrap(), dsc);
        assert!(serde_json::from_str::<DscConfig>("null").is_err());
    }
}
