//! The link a source drives.

use core::fmt;

use crate::cea861::{HdmiForumFrl, HdmiLanes};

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
/// fields, such as JSON, what is stored now stays loadable when the struct gains some; a format
/// that stores values by position, such as postcard, does not give that.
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[cfg(feature = "std")]
    #[test]
    fn the_error_says_what_is_missing() {
        assert_eq!(
            std::format!("{NotAnFrlRate}"),
            "FRL is not supported: there is no rate"
        );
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
