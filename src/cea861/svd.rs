//! The Short Video Descriptor byte of a CTA-861 video data block.

use core::ops::RangeInclusive;

/// The descriptor bytes that carry a native indicator: VIC 1–64, with 128 added.
const NATIVE: RangeInclusive<u8> = 129..=192;

/// What the native indicator adds to the VIC of a byte in [`NATIVE`].
const NATIVE_INDICATOR: u8 = 128;

/// The reserved bytes below the native range and at its start: no VIC, with or without the
/// indicator's bit.
const RESERVED_ZERO: u8 = 0;
const RESERVED_ZERO_NATIVE: u8 = NATIVE_INDICATOR;

/// The first of the reserved bytes at the top, which run to 255.
const FIRST_RESERVED_TOP: u8 = 254;

/// One Short Video Descriptor, as a CTA-861 Video Data Block or YCbCr 4:2:0 Video Data
/// Block holds it: one byte.
///
/// | byte | reading |
/// |---|---|
/// | 1–127 | the VIC, not native |
/// | 129–192 | native, VIC = byte − 128 (so 1–64) |
/// | 193–253 | the VIC, not native |
/// | 0, 128, 254, 255 | reserved |
///
/// A reserved byte still occupies its place in the block: the YCbCr 4:2:0 Capability Map
/// counts descriptors, whatever they hold.
///
/// The reading is that of Linux (`4dce97c6c265` `drivers/gpu/drm/drm_edid.c:4625`–`:4632`),
/// NVIDIA's open-gpu-kernel-modules (`a4b95f6a2db0`
/// `src/common/modeset/timing/nvtiming.h:564`, `:707`;
/// `src/common/modeset/timing/nvt_edidext_861.c:654`), libdisplay-info (`548330bca9bd`
/// `cta.c:69`–`:87`) and edid-decode (v4l-utils `d2e89246cefc`
/// `utils/edid-decode/parse-cta-block.cpp:594`–`:605`).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SvdByte {
    /// The byte carries a VIC. Whether that VIC names a timing is
    /// [`vic_to_mode`][crate::cea861::vic_to_mode]'s question.
    #[non_exhaustive]
    Vic {
        /// The Video Identification Code.
        vic: u8,
        /// Whether the sink marks the timing as native to it.
        native: bool,
    },
    /// A reserved byte, as read: it declares no timing.
    Reserved(u8),
}

impl SvdByte {
    /// Decodes one descriptor byte.
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            RESERVED_ZERO | RESERVED_ZERO_NATIVE | FIRST_RESERVED_TOP..=u8::MAX => {
                Self::Reserved(byte)
            }
            _ if byte >= *NATIVE.start() && byte <= *NATIVE.end() => Self::Vic {
                vic: byte - NATIVE_INDICATOR,
                native: true,
            },
            _ => Self::Vic {
                vic: byte,
                native: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vic(vic: u8, native: bool) -> SvdByte {
        SvdByte::Vic { vic, native }
    }

    #[test]
    fn every_range_boundary() {
        for (byte, expected) in [
            (0, SvdByte::Reserved(0)),
            (1, vic(1, false)),
            (64, vic(64, false)),
            (65, vic(65, false)),
            (127, vic(127, false)),
            (128, SvdByte::Reserved(128)),
            (129, vic(1, true)),
            (192, vic(64, true)),
            (193, vic(193, false)),
            (219, vic(219, false)),
            (253, vic(253, false)),
            (254, SvdByte::Reserved(254)),
            (255, SvdByte::Reserved(255)),
        ] {
            assert_eq!(SvdByte::from_byte(byte), expected, "byte {byte}");
        }
    }
}
