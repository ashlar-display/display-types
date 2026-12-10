//! Where a [`VideoMode`] was declared: the codes and named timings a
//! mode source carries.
//!
//! A code newtype ([`DmtId`], [`Vic`], [`HdmiVic`]) holds a timing code as the data carries
//! it, every value included (0 too). Whether a code names a timing is the table lookup's
//! question ([`dmt_to_mode`][crate::cea861::dmt_to_mode],
//! [`vic_to_mode`][crate::cea861::vic_to_mode]), not the constructor's, so a code that names
//! nothing can still be recorded and reported.
//!
//! Each newtype stores the code in two bytes: DisplayID 2.1a §4.3.2 (Table 4-19, Timing
//! Code Size) allows a 2-byte code for DMT, CTA VIC and HDMI VIC alike, and a byte array
//! keeps the alignment of the types that hold one at 1. With the `serde` feature a code
//! serializes as a number.
//!
//! A timing enum ([`EstablishedTiming`], [`EstablishedIiiTiming`], [`CvtRate`]) names one
//! bit of a bit set that declares timings, so a declaration names its timing rather than a
//! bit number, and each bit's address is written once, in the enum.

/// Defines a two-byte timing code newtype with `new`, `get`, the `u16` conversions and a
/// `Debug` that prints the number.
macro_rules! timing_code {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[cfg_attr(feature = "serde", serde(from = "u16", into = "u16"))]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; 2]);

        impl $name {
            /// The code `code`, as the data carries it.
            pub const fn new(code: u16) -> Self {
                Self(code.to_be_bytes())
            }

            /// The code as a number.
            pub const fn get(self) -> u16 {
                u16::from_be_bytes(self.0)
            }
        }

        impl From<u16> for $name {
            fn from(code: u16) -> Self {
                Self::new(code)
            }
        }

        impl From<$name> for u16 {
            fn from(code: $name) -> u16 {
                code.get()
            }
        }

        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.debug_tuple(stringify!($name)).field(&self.get()).finish()
            }
        }
    };
}

timing_code! {
    /// A VESA Display Monitor Timings identifier.
    ///
    /// DMT 1.13 Table 2-1 assigns 01h–58h; the type holds any two-byte value.
    DmtId
}

timing_code! {
    /// A CTA-861 Video Identification Code.
    ///
    /// Short Video Descriptors carry one byte; a DisplayID timing code may carry two.
    Vic
}

timing_code! {
    /// An HDMI Video Identification Code, as the HDMI Vendor-Specific Data Block lists them.
    ///
    /// A DisplayID timing code may carry two bytes.
    HdmiVic
}

/// One bit of the Established Timings I & II (E-EDID A.2 Table 3.18, bytes 23h–25h).
///
/// The discriminant is the bit's position in the three bytes read as one word, most
/// significant first: byte 23h bit 7 is 23, byte 25h bit 7 is 7. Byte 25h bits 6–0
/// ("Reserved for Manufacturer Specified Timings") name no timing and have no variant.
///
/// Names give size and rate as the table writes them; `I` marks the interlaced timing.
/// libdisplay-info (`548330bca9bd`, `edid.c:308`–`:327`) and edid-decode (v4l-utils
/// `d2e89246cefc`, `utils/edid-decode/parse-base-block.cpp:252`–`:278`) read the same bits.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum EstablishedTiming {
    /// 720 × 400 @ 70 Hz (IBM, VGA); byte 23h bit 7.
    M720x400At70 = 23,
    /// 720 × 400 @ 88 Hz (IBM, XGA2); byte 23h bit 6.
    M720x400At88 = 22,
    /// 640 × 480 @ 60 Hz (IBM, VGA); byte 23h bit 5.
    M640x480At60 = 21,
    /// 640 × 480 @ 67 Hz (Apple, Mac II); byte 23h bit 4.
    M640x480At67 = 20,
    /// 640 × 480 @ 72 Hz; byte 23h bit 3.
    M640x480At72 = 19,
    /// 640 × 480 @ 75 Hz; byte 23h bit 2.
    M640x480At75 = 18,
    /// 800 × 600 @ 56 Hz; byte 23h bit 1.
    M800x600At56 = 17,
    /// 800 × 600 @ 60 Hz; byte 23h bit 0.
    M800x600At60 = 16,
    /// 800 × 600 @ 72 Hz; byte 24h bit 7.
    M800x600At72 = 15,
    /// 800 × 600 @ 75 Hz; byte 24h bit 6.
    M800x600At75 = 14,
    /// 832 × 624 @ 75 Hz (Apple, Mac II); byte 24h bit 5.
    M832x624At75 = 13,
    /// 1024 × 768 @ 87 Hz, interlaced (IBM); byte 24h bit 4.
    M1024x768At87I = 12,
    /// 1024 × 768 @ 60 Hz; byte 24h bit 3.
    M1024x768At60 = 11,
    /// 1024 × 768 @ 70 Hz; byte 24h bit 2.
    M1024x768At70 = 10,
    /// 1024 × 768 @ 75 Hz; byte 24h bit 1.
    M1024x768At75 = 9,
    /// 1280 × 1024 @ 75 Hz; byte 24h bit 0.
    M1280x1024At75 = 8,
    /// 1152 × 870 @ 75 Hz (Apple, Mac II); byte 25h bit 7.
    M1152x870At75 = 7,
}

impl EstablishedTiming {
    /// Every timing, in address order (byte 23h bit 7 first).
    pub const ALL: [Self; 17] = [
        Self::M720x400At70,
        Self::M720x400At88,
        Self::M640x480At60,
        Self::M640x480At67,
        Self::M640x480At72,
        Self::M640x480At75,
        Self::M800x600At56,
        Self::M800x600At60,
        Self::M800x600At72,
        Self::M800x600At75,
        Self::M832x624At75,
        Self::M1024x768At87I,
        Self::M1024x768At60,
        Self::M1024x768At70,
        Self::M1024x768At75,
        Self::M1280x1024At75,
        Self::M1152x870At75,
    ];

    /// The bit as E-EDID addresses it: `(byte, bit)`, the byte an offset in the base block
    /// (23h–25h).
    pub const fn address(self) -> (u8, u8) {
        let position = self as u8;
        (0x25 - position / 8, position % 8)
    }

    /// The DMT timing this bit declares, by DMT 1.13's ID; `None` for the IBM and Apple
    /// formats DMT does not list (720 × 400 @ 70 and 88 Hz, 640 × 480 @ 67 Hz,
    /// 832 × 624 @ 75 Hz, 1152 × 870 @ 75 Hz).
    ///
    /// Fixed by the standard: a decoder's settings that read a bit as some other DMT
    /// timing (1152 × 870 as 1152 × 864) do not change it.
    pub const fn dmt_id(self) -> Option<DmtId> {
        let id = match self {
            Self::M720x400At70
            | Self::M720x400At88
            | Self::M640x480At67
            | Self::M832x624At75
            | Self::M1152x870At75 => return None,
            Self::M640x480At60 => 0x04,
            Self::M640x480At72 => 0x05,
            Self::M640x480At75 => 0x06,
            Self::M800x600At56 => 0x08,
            Self::M800x600At60 => 0x09,
            Self::M800x600At72 => 0x0A,
            Self::M800x600At75 => 0x0B,
            Self::M1024x768At87I => 0x0F,
            Self::M1024x768At60 => 0x10,
            Self::M1024x768At70 => 0x11,
            Self::M1024x768At75 => 0x12,
            Self::M1280x1024At75 => 0x24,
        };
        Some(DmtId::new(id))
    }
}

/// One bit of an Established Timings III descriptor (E-EDID A.2 Table 3.36, tag F7h,
/// descriptor bytes 6–11).
///
/// The discriminant is the bit's position in the six bytes read as one word, most
/// significant first: byte 6 bit 7 is 47, byte 11 bit 4 is 4. Byte 11 bits 3–0 are
/// reserved and have no variant.
///
/// Every bit is a DMT timing; `Rb` marks reduced blanking, as the table's "(RB)" does.
/// libdisplay-info (`548330bca9bd`, `edid.c:757`–`:808`) and edid-decode (v4l-utils
/// `d2e89246cefc`, `utils/edid-decode/parse-base-block.cpp:282`–`:333`) give the same DMT
/// IDs in the same order.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum EstablishedIiiTiming {
    /// 640 × 350 @ 85 Hz; byte 6 bit 7.
    M640x350At85 = 47,
    /// 640 × 400 @ 85 Hz; byte 6 bit 6.
    M640x400At85 = 46,
    /// 720 × 400 @ 85 Hz; byte 6 bit 5.
    M720x400At85 = 45,
    /// 640 × 480 @ 85 Hz; byte 6 bit 4.
    M640x480At85 = 44,
    /// 848 × 480 @ 60 Hz; byte 6 bit 3.
    M848x480At60 = 43,
    /// 800 × 600 @ 85 Hz; byte 6 bit 2.
    M800x600At85 = 42,
    /// 1024 × 768 @ 85 Hz; byte 6 bit 1.
    M1024x768At85 = 41,
    /// 1152 × 864 @ 75 Hz; byte 6 bit 0.
    M1152x864At75 = 40,
    /// 1280 × 768 @ 60 Hz, reduced blanking; byte 7 bit 7.
    M1280x768At60Rb = 39,
    /// 1280 × 768 @ 60 Hz; byte 7 bit 6.
    M1280x768At60 = 38,
    /// 1280 × 768 @ 75 Hz; byte 7 bit 5.
    M1280x768At75 = 37,
    /// 1280 × 768 @ 85 Hz; byte 7 bit 4.
    M1280x768At85 = 36,
    /// 1280 × 960 @ 60 Hz; byte 7 bit 3.
    M1280x960At60 = 35,
    /// 1280 × 960 @ 85 Hz; byte 7 bit 2.
    M1280x960At85 = 34,
    /// 1280 × 1024 @ 60 Hz; byte 7 bit 1.
    M1280x1024At60 = 33,
    /// 1280 × 1024 @ 85 Hz; byte 7 bit 0.
    M1280x1024At85 = 32,
    /// 1360 × 768 @ 60 Hz; byte 8 bit 7.
    M1360x768At60 = 31,
    /// 1440 × 900 @ 60 Hz, reduced blanking; byte 8 bit 6.
    M1440x900At60Rb = 30,
    /// 1440 × 900 @ 60 Hz; byte 8 bit 5.
    M1440x900At60 = 29,
    /// 1440 × 900 @ 75 Hz; byte 8 bit 4.
    M1440x900At75 = 28,
    /// 1440 × 900 @ 85 Hz; byte 8 bit 3.
    M1440x900At85 = 27,
    /// 1400 × 1050 @ 60 Hz, reduced blanking; byte 8 bit 2.
    M1400x1050At60Rb = 26,
    /// 1400 × 1050 @ 60 Hz; byte 8 bit 1.
    M1400x1050At60 = 25,
    /// 1400 × 1050 @ 75 Hz; byte 8 bit 0.
    M1400x1050At75 = 24,
    /// 1400 × 1050 @ 85 Hz; byte 9 bit 7.
    M1400x1050At85 = 23,
    /// 1680 × 1050 @ 60 Hz, reduced blanking; byte 9 bit 6.
    M1680x1050At60Rb = 22,
    /// 1680 × 1050 @ 60 Hz; byte 9 bit 5.
    M1680x1050At60 = 21,
    /// 1680 × 1050 @ 75 Hz; byte 9 bit 4.
    M1680x1050At75 = 20,
    /// 1680 × 1050 @ 85 Hz; byte 9 bit 3.
    M1680x1050At85 = 19,
    /// 1600 × 1200 @ 60 Hz; byte 9 bit 2.
    M1600x1200At60 = 18,
    /// 1600 × 1200 @ 65 Hz; byte 9 bit 1.
    M1600x1200At65 = 17,
    /// 1600 × 1200 @ 70 Hz; byte 9 bit 0.
    M1600x1200At70 = 16,
    /// 1600 × 1200 @ 75 Hz; byte 10 bit 7.
    M1600x1200At75 = 15,
    /// 1600 × 1200 @ 85 Hz; byte 10 bit 6.
    M1600x1200At85 = 14,
    /// 1792 × 1344 @ 60 Hz; byte 10 bit 5.
    M1792x1344At60 = 13,
    /// 1792 × 1344 @ 75 Hz; byte 10 bit 4.
    M1792x1344At75 = 12,
    /// 1856 × 1392 @ 60 Hz; byte 10 bit 3.
    M1856x1392At60 = 11,
    /// 1856 × 1392 @ 75 Hz; byte 10 bit 2.
    M1856x1392At75 = 10,
    /// 1920 × 1200 @ 60 Hz, reduced blanking; byte 10 bit 1.
    M1920x1200At60Rb = 9,
    /// 1920 × 1200 @ 60 Hz; byte 10 bit 0.
    M1920x1200At60 = 8,
    /// 1920 × 1200 @ 75 Hz; byte 11 bit 7.
    M1920x1200At75 = 7,
    /// 1920 × 1200 @ 85 Hz; byte 11 bit 6.
    M1920x1200At85 = 6,
    /// 1920 × 1440 @ 60 Hz; byte 11 bit 5.
    M1920x1440At60 = 5,
    /// 1920 × 1440 @ 75 Hz; byte 11 bit 4.
    M1920x1440At75 = 4,
}

impl EstablishedIiiTiming {
    /// Every timing, in address order (byte 6 bit 7 first).
    pub const ALL: [Self; 44] = [
        Self::M640x350At85,
        Self::M640x400At85,
        Self::M720x400At85,
        Self::M640x480At85,
        Self::M848x480At60,
        Self::M800x600At85,
        Self::M1024x768At85,
        Self::M1152x864At75,
        Self::M1280x768At60Rb,
        Self::M1280x768At60,
        Self::M1280x768At75,
        Self::M1280x768At85,
        Self::M1280x960At60,
        Self::M1280x960At85,
        Self::M1280x1024At60,
        Self::M1280x1024At85,
        Self::M1360x768At60,
        Self::M1440x900At60Rb,
        Self::M1440x900At60,
        Self::M1440x900At75,
        Self::M1440x900At85,
        Self::M1400x1050At60Rb,
        Self::M1400x1050At60,
        Self::M1400x1050At75,
        Self::M1400x1050At85,
        Self::M1680x1050At60Rb,
        Self::M1680x1050At60,
        Self::M1680x1050At75,
        Self::M1680x1050At85,
        Self::M1600x1200At60,
        Self::M1600x1200At65,
        Self::M1600x1200At70,
        Self::M1600x1200At75,
        Self::M1600x1200At85,
        Self::M1792x1344At60,
        Self::M1792x1344At75,
        Self::M1856x1392At60,
        Self::M1856x1392At75,
        Self::M1920x1200At60Rb,
        Self::M1920x1200At60,
        Self::M1920x1200At75,
        Self::M1920x1200At85,
        Self::M1920x1440At60,
        Self::M1920x1440At75,
    ];

    /// The bit as E-EDID addresses it: `(byte, bit)`, the byte an offset in the 18-byte
    /// descriptor (6–11).
    pub const fn address(self) -> (u8, u8) {
        let position = self as u8;
        (11 - position / 8, position % 8)
    }

    /// The DMT timing this bit declares, by DMT 1.13's ID.
    pub const fn dmt_id(self) -> DmtId {
        DmtId::new(match self {
            Self::M640x350At85 => 0x01,
            Self::M640x400At85 => 0x02,
            Self::M720x400At85 => 0x03,
            Self::M640x480At85 => 0x07,
            Self::M848x480At60 => 0x0E,
            Self::M800x600At85 => 0x0C,
            Self::M1024x768At85 => 0x13,
            Self::M1152x864At75 => 0x15,
            Self::M1280x768At60Rb => 0x16,
            Self::M1280x768At60 => 0x17,
            Self::M1280x768At75 => 0x18,
            Self::M1280x768At85 => 0x19,
            Self::M1280x960At60 => 0x20,
            Self::M1280x960At85 => 0x21,
            Self::M1280x1024At60 => 0x23,
            Self::M1280x1024At85 => 0x25,
            Self::M1360x768At60 => 0x27,
            Self::M1440x900At60Rb => 0x2E,
            Self::M1440x900At60 => 0x2F,
            Self::M1440x900At75 => 0x30,
            Self::M1440x900At85 => 0x31,
            Self::M1400x1050At60Rb => 0x29,
            Self::M1400x1050At60 => 0x2A,
            Self::M1400x1050At75 => 0x2B,
            Self::M1400x1050At85 => 0x2C,
            Self::M1680x1050At60Rb => 0x39,
            Self::M1680x1050At60 => 0x3A,
            Self::M1680x1050At75 => 0x3B,
            Self::M1680x1050At85 => 0x3C,
            Self::M1600x1200At60 => 0x33,
            Self::M1600x1200At65 => 0x34,
            Self::M1600x1200At70 => 0x35,
            Self::M1600x1200At75 => 0x36,
            Self::M1600x1200At85 => 0x37,
            Self::M1792x1344At60 => 0x3E,
            Self::M1792x1344At75 => 0x3F,
            Self::M1856x1392At60 => 0x41,
            Self::M1856x1392At75 => 0x42,
            Self::M1920x1200At60Rb => 0x44,
            Self::M1920x1200At60 => 0x45,
            Self::M1920x1200At75 => 0x46,
            Self::M1920x1200At85 => 0x47,
            Self::M1920x1440At60 => 0x49,
            Self::M1920x1440At75 => 0x4A,
        })
    }
}

/// One supported-rate bit of a CVT 3-byte code (E-EDID A.2 §3.10.3.8, Table 3.35: the
/// code's third byte, bits 4–0).
///
/// The discriminant is the bit's position in that byte. The byte's place depends on the
/// code (descriptor byte 8, 11, 14 or 17 in an F8h descriptor, or within a VTB-EXT block),
/// so the bit is all the type fixes. libdisplay-info (`548330bca9bd`, `edid.c:978`–`:982`)
/// and edid-decode (v4l-utils `d2e89246cefc`,
/// `utils/edid-decode/parse-base-block.cpp:469`–`:487`) read the same bits.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum CvtRate {
    /// 50 Hz, standard blanking; bit 4.
    At50 = 4,
    /// 60 Hz, standard blanking; bit 3.
    At60 = 3,
    /// 75 Hz, standard blanking; bit 2.
    At75 = 2,
    /// 85 Hz, standard blanking; bit 1.
    At85 = 1,
    /// 60 Hz, reduced blanking; bit 0.
    At60Rb = 0,
}

impl CvtRate {
    /// Every rate, in address order (bit 4 first).
    pub const ALL: [Self; 5] = [Self::At50, Self::At60, Self::At75, Self::At85, Self::At60Rb];

    /// The bit's position in the code's third byte.
    pub const fn bit(self) -> u8 {
        self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_round_trips_every_value() {
        for code in [0, 1, 0x58, 0xFF, 0x100, 0x1234, u16::MAX] {
            assert_eq!(DmtId::new(code).get(), code);
            assert_eq!(Vic::new(code).get(), code);
            assert_eq!(HdmiVic::new(code).get(), code);
            assert_eq!(u16::from(Vic::from(code)), code);
        }
    }

    #[test]
    fn order_is_numeric() {
        assert!(Vic::new(0xFF) < Vic::new(0x100));
        assert!(DmtId::new(1) < DmtId::new(0x58));
    }

    #[test]
    fn debug_prints_the_number() {
        extern crate std;
        assert_eq!(std::format!("{:?}", Vic::new(16)), "Vic(16)");
        assert_eq!(std::format!("{:?}", DmtId::new(0x52)), "DmtId(82)");
        assert_eq!(std::format!("{:?}", HdmiVic::new(1)), "HdmiVic(1)");
    }

    #[test]
    fn size_and_alignment_are_bytes() {
        assert_eq!(core::mem::size_of::<Vic>(), 2);
        assert_eq!(core::mem::align_of::<Vic>(), 1);
    }

    /// E-EDID A.2 Table 3.18: (timing, byte, bit, DMT ID).
    const TABLE_3_18: [(EstablishedTiming, u8, u8, Option<u16>); 17] = {
        use EstablishedTiming::*;
        [
            (M720x400At70, 0x23, 7, None),
            (M720x400At88, 0x23, 6, None),
            (M640x480At60, 0x23, 5, Some(0x04)),
            (M640x480At67, 0x23, 4, None),
            (M640x480At72, 0x23, 3, Some(0x05)),
            (M640x480At75, 0x23, 2, Some(0x06)),
            (M800x600At56, 0x23, 1, Some(0x08)),
            (M800x600At60, 0x23, 0, Some(0x09)),
            (M800x600At72, 0x24, 7, Some(0x0A)),
            (M800x600At75, 0x24, 6, Some(0x0B)),
            (M832x624At75, 0x24, 5, None),
            (M1024x768At87I, 0x24, 4, Some(0x0F)),
            (M1024x768At60, 0x24, 3, Some(0x10)),
            (M1024x768At70, 0x24, 2, Some(0x11)),
            (M1024x768At75, 0x24, 1, Some(0x12)),
            (M1280x1024At75, 0x24, 0, Some(0x24)),
            (M1152x870At75, 0x25, 7, None),
        ]
    };

    /// E-EDID A.2 Table 3.36: (timing, byte, bit, DMT ID).
    const TABLE_3_36: [(EstablishedIiiTiming, u8, u8, u16); 44] = {
        use EstablishedIiiTiming::*;
        [
            (M640x350At85, 6, 7, 0x01),
            (M640x400At85, 6, 6, 0x02),
            (M720x400At85, 6, 5, 0x03),
            (M640x480At85, 6, 4, 0x07),
            (M848x480At60, 6, 3, 0x0E),
            (M800x600At85, 6, 2, 0x0C),
            (M1024x768At85, 6, 1, 0x13),
            (M1152x864At75, 6, 0, 0x15),
            (M1280x768At60Rb, 7, 7, 0x16),
            (M1280x768At60, 7, 6, 0x17),
            (M1280x768At75, 7, 5, 0x18),
            (M1280x768At85, 7, 4, 0x19),
            (M1280x960At60, 7, 3, 0x20),
            (M1280x960At85, 7, 2, 0x21),
            (M1280x1024At60, 7, 1, 0x23),
            (M1280x1024At85, 7, 0, 0x25),
            (M1360x768At60, 8, 7, 0x27),
            (M1440x900At60Rb, 8, 6, 0x2E),
            (M1440x900At60, 8, 5, 0x2F),
            (M1440x900At75, 8, 4, 0x30),
            (M1440x900At85, 8, 3, 0x31),
            (M1400x1050At60Rb, 8, 2, 0x29),
            (M1400x1050At60, 8, 1, 0x2A),
            (M1400x1050At75, 8, 0, 0x2B),
            (M1400x1050At85, 9, 7, 0x2C),
            (M1680x1050At60Rb, 9, 6, 0x39),
            (M1680x1050At60, 9, 5, 0x3A),
            (M1680x1050At75, 9, 4, 0x3B),
            (M1680x1050At85, 9, 3, 0x3C),
            (M1600x1200At60, 9, 2, 0x33),
            (M1600x1200At65, 9, 1, 0x34),
            (M1600x1200At70, 9, 0, 0x35),
            (M1600x1200At75, 10, 7, 0x36),
            (M1600x1200At85, 10, 6, 0x37),
            (M1792x1344At60, 10, 5, 0x3E),
            (M1792x1344At75, 10, 4, 0x3F),
            (M1856x1392At60, 10, 3, 0x41),
            (M1856x1392At75, 10, 2, 0x42),
            (M1920x1200At60Rb, 10, 1, 0x44),
            (M1920x1200At60, 10, 0, 0x45),
            (M1920x1200At75, 11, 7, 0x46),
            (M1920x1200At85, 11, 6, 0x47),
            (M1920x1440At60, 11, 5, 0x49),
            (M1920x1440At75, 11, 4, 0x4A),
        ]
    };

    /// E-EDID A.2 Table 3.35, the code's third byte: (rate, bit).
    const TABLE_3_35: [(CvtRate, u8); 5] = [
        (CvtRate::At50, 4),
        (CvtRate::At60, 3),
        (CvtRate::At75, 2),
        (CvtRate::At85, 1),
        (CvtRate::At60Rb, 0),
    ];

    #[test]
    fn established_timings_match_table_3_18() {
        for (i, &(timing, byte, bit, dmt)) in TABLE_3_18.iter().enumerate() {
            assert_eq!(EstablishedTiming::ALL[i], timing);
            assert_eq!(timing.address(), (byte, bit), "{timing:?}");
            assert_eq!(timing.dmt_id(), dmt.map(DmtId::new), "{timing:?}");
        }
    }

    #[test]
    fn established_iii_timings_match_table_3_36() {
        for (i, &(timing, byte, bit, dmt)) in TABLE_3_36.iter().enumerate() {
            assert_eq!(EstablishedIiiTiming::ALL[i], timing);
            assert_eq!(timing.address(), (byte, bit), "{timing:?}");
            assert_eq!(timing.dmt_id(), DmtId::new(dmt), "{timing:?}");
        }
    }

    #[test]
    fn cvt_rates_match_table_3_35() {
        for (i, &(rate, bit)) in TABLE_3_35.iter().enumerate() {
            assert_eq!(CvtRate::ALL[i], rate);
            assert_eq!(rate.bit(), bit, "{rate:?}");
        }
    }

    /// Reads a timing's name (`M1280x768At60Rb`): width, height, rate, interlaced, reduced
    /// blanking.
    fn parse_name(name: &str) -> (u16, u16, u32, bool, bool) {
        let rest = name.strip_prefix('M').unwrap();
        let (width, rest) = rest.split_once('x').unwrap();
        let (height, rest) = rest.split_once("At").unwrap();
        let (rate, interlaced, rb) = if let Some(rate) = rest.strip_suffix("Rb") {
            (rate, false, true)
        } else if let Some(rate) = rest.strip_suffix('I') {
            (rate, true, false)
        } else {
            (rest, false, false)
        };
        (
            width.parse().unwrap(),
            height.parse().unwrap(),
            rate.parse().unwrap(),
            interlaced,
            rb,
        )
    }

    /// The DMT timing behind `id` has the size, rate, scan and blanking `name` says.
    fn assert_name_matches_dmt(name: &str, id: DmtId) {
        use crate::{RefreshRate, Scan};
        let (width, height, rate, interlaced, rb) = parse_name(name);
        let mode = crate::cea861::dmt_to_mode(id.get()).unwrap();
        assert_eq!((mode.width, mode.height), (width, height), "{name}");
        assert_eq!(
            mode.refresh_rate,
            Some(RefreshRate::integral(rate)),
            "{name}"
        );
        assert_eq!(
            matches!(mode.scan, Scan::Interlaced(_)),
            interlaced,
            "{name}"
        );
        // DMT's reduced-blanking timings are CVT reduced blanking v1: RB_H_BLANK 160 and
        // RB_H_SYNC 32 (CVT 1.2 §5.4). The blank alone is not enough: DMT 0x04,
        // 640 × 480 @ 60 Hz, has a 160-pixel blank too.
        let cvt_rb = mode.h_blank == Some(160) && mode.h_sync_width == 32;
        assert_eq!(cvt_rb, rb, "{name}");
    }

    #[test]
    fn names_match_the_dmt_timing() {
        extern crate std;
        for timing in EstablishedTiming::ALL {
            if let Some(id) = timing.dmt_id() {
                assert_name_matches_dmt(&std::format!("{timing:?}"), id);
            }
        }
        for timing in EstablishedIiiTiming::ALL {
            assert_name_matches_dmt(&std::format!("{timing:?}"), timing.dmt_id());
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn timings_serialize_by_name() {
        assert_eq!(
            serde_json::to_string(&EstablishedIiiTiming::M1280x768At60Rb).unwrap(),
            "\"M1280x768At60Rb\""
        );
        assert_eq!(
            serde_json::from_str::<EstablishedTiming>("\"M1024x768At87I\"").unwrap(),
            EstablishedTiming::M1024x768At87I
        );
        assert_eq!(
            serde_json::to_string(&CvtRate::At60Rb).unwrap(),
            "\"At60Rb\""
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serializes_as_a_number() {
        assert_eq!(serde_json::to_string(&Vic::new(16)).unwrap(), "16");
        assert_eq!(serde_json::to_string(&DmtId::new(0x100)).unwrap(), "256");
        assert_eq!(
            serde_json::from_str::<HdmiVic>("0").unwrap(),
            HdmiVic::new(0)
        );
    }
}
