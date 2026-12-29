use crate::Eotf;

bitflags::bitflags! {
    /// Electro-Optical Transfer Functions (EOTFs) supported by the display,
    /// from the HDR Static Metadata Data Block (extended tag `0x06`).
    ///
    /// The bit of each is at the position of its [`Eotf::code`]. [`declares`][Self::declares]
    /// asks for one [`Eotf`].
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct HdrEotf: u8 {
        /// Traditional gamma — SDR luminance range.
        const SDR    = 1 << Eotf::TraditionalGammaSdr.code();
        /// Traditional gamma — HDR luminance range.
        const HDR    = 1 << Eotf::TraditionalGammaHdr.code();
        /// SMPTE ST 2084 (PQ / HDR10).
        const ST2084 = 1 << Eotf::Pq.code();
        /// Hybrid Log-Gamma (HLG).
        const HLG    = 1 << Eotf::Hlg.code();
    }
}

impl HdrEotf {
    /// Whether the sink declares this transfer function.
    ///
    /// ```
    /// use display_types::Eotf;
    /// use display_types::cea861::HdrEotf;
    ///
    /// let hdr10_display = HdrEotf::SDR | HdrEotf::ST2084;
    /// assert!(hdr10_display.declares(Eotf::Pq));
    /// assert!(!hdr10_display.declares(Eotf::Hlg));
    /// ```
    #[must_use]
    pub const fn declares(self, eotf: Eotf) -> bool {
        self.contains(Self::flag(eotf))
    }

    /// The flag of one transfer function. Every one by name, so that a new one needs a flag.
    const fn flag(eotf: Eotf) -> Self {
        match eotf {
            Eotf::TraditionalGammaSdr => Self::SDR,
            Eotf::TraditionalGammaHdr => Self::HDR,
            Eotf::Pq => Self::ST2084,
            Eotf::Hlg => Self::HLG,
        }
    }
}

/// Decoded HDR Static Metadata Data Block (extended tag `0x06`).
///
/// A parser may read a luminance byte of 0 as no value and leave that field `None`. piaf does
/// so by default, and can read it by the formula instead (its `HdrLuminanceZero`).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)] // no Eq: contains f32
pub struct HdrStaticMetadata {
    /// Supported EOTFs (tone-mapping curves).
    pub eotf: HdrEotf,
    /// Static Metadata Descriptor type bitmap (usually bit 0 = Type 1 / MaxCLL/MaxFALL).
    pub static_metadata_descriptors: u8,
    /// Desired content maximum luminance in cd/m², decoded from byte 3.
    ///
    /// Encoded as `50 × 2^(raw / 32)`. `None` when the byte is absent or read as no value.
    pub max_luminance: Option<f32>,
    /// Desired content maximum frame-average light level (MaxFALL) in cd/m².
    ///
    /// Same encoding as `max_luminance`, and `None` in the same cases.
    pub max_fall: Option<f32>,
    /// Desired content minimum luminance in cd/m², decoded from byte 5.
    ///
    /// Encoded as `max_luminance × (raw / 255)² / 100`. `None` when the byte is absent or
    /// read as no value, and when `max_luminance` is `None`.
    pub min_luminance: Option<f32>,
}

/// One entry from an HDR Dynamic Metadata Data Block (extended tag `0x07`).
///
/// Each descriptor identifies the HDR dynamic metadata technology supported
/// (e.g. HDR10+ / SMPTE ST 2094, or Dolby Vision).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdrDynamicMetadataDescriptor {
    /// Application type identifier (bits 5–0 of the descriptor byte).
    ///
    /// `1` = SMPTE ST 2094 (HDR10+); `2` = Dolby Vision.
    pub application_type: u8,
    /// Application metadata version (bits 7–6 of the descriptor byte).
    pub application_version: u8,
}

impl HdrDynamicMetadataDescriptor {
    /// Constructs an `HdrDynamicMetadataDescriptor`.
    pub fn new(application_type: u8, application_version: u8) -> Self {
        Self {
            application_type,
            application_version,
        }
    }
}

impl HdrStaticMetadata {
    /// Constructs an `HdrStaticMetadata`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        eotf: HdrEotf,
        static_metadata_descriptors: u8,
        max_luminance: Option<f32>,
        max_fall: Option<f32>,
        min_luminance: Option<f32>,
    ) -> Self {
        Self {
            eotf,
            static_metadata_descriptors,
            max_luminance,
            max_fall,
            min_luminance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_transfer_function_is_declared_by_its_own_bit() {
        const FUNCTIONS: [(Eotf, HdrEotf, u8); 4] = [
            (Eotf::TraditionalGammaSdr, HdrEotf::SDR, 0x01),
            (Eotf::TraditionalGammaHdr, HdrEotf::HDR, 0x02),
            (Eotf::Pq, HdrEotf::ST2084, 0x04),
            (Eotf::Hlg, HdrEotf::HLG, 0x08),
        ];
        for (eotf, flag, bit) in FUNCTIONS {
            assert_eq!(flag.bits(), bit);
            for (other, ..) in FUNCTIONS {
                assert_eq!(flag.declares(other), other == eotf, "{flag:?} {other:?}");
            }
            assert!(HdrEotf::all().declares(eotf));
            assert!(!HdrEotf::empty().declares(eotf));
        }
    }

    #[test]
    fn hdr_static_metadata_new_keeps_each_luminance_in_its_field() {
        let m = HdrStaticMetadata::new(
            HdrEotf::SDR | HdrEotf::ST2084,
            0x01,
            Some(1000.0),
            Some(400.0),
            Some(0.05),
        );
        assert_eq!(m.eotf, HdrEotf::SDR | HdrEotf::ST2084);
        assert_eq!(m.static_metadata_descriptors, 0x01);
        assert_eq!(m.max_luminance, Some(1000.0));
        assert_eq!(m.max_fall, Some(400.0));
        assert_eq!(m.min_luminance, Some(0.05));
    }
}
