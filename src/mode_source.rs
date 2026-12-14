//! Where a [video mode][crate::VideoMode] was declared: the codes and named timings a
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
//!
//! A flags type ([`EstablishedTimings`], [`EstablishedIiiTimings`], [`CvtRates`]) holds a
//! whole bit set as read, reserved and manufacturer bits included: the raw record a
//! diagnostic tool asks for. Its timing constants are built from the enum's discriminants
//! and named after its variants. With the `serde` feature a human-readable format writes the
//! names (`M640X480_AT60 | M800X600_AT60`), any other format the integer.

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
    /// DMT 1.13 Table 2-1 assigns 01h–58h; the type holds any two-byte value. A DisplayID
    /// Type VIII block's 2-byte DMT timing code (DisplayID 2.1a §4.3.2) is not always read as
    /// one: edid-decode looks it up by its first byte as a DMT ID (v4l-utils `d2e8924`,
    /// `utils/edid-decode/parse-base-block.cpp:335`), NVIDIA's open-gpu-kernel-modules as a
    /// Standard Timing 2-byte code, DMT 1.13 Table 2-1's other column (`a4b95f6`,
    /// `src/common/modeset/timing/nvt_dmt.c:192`). A decoder that reads it as a DMT ID stores
    /// both bytes here.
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

/// Orders a named-bit enum in address order, as its `ALL` lists the bits: the first byte
/// first and, within a byte, bit 7 first. That is the reverse of the discriminant (the
/// bit's position in the word read most significant first), which a derived `Ord` would
/// follow.
macro_rules! address_order {
    ($name:ident) => {
        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Ord for $name {
            fn cmp(&self, other: &Self) -> core::cmp::Ordering {
                (*other as u8).cmp(&(*self as u8))
            }
        }
    };
}

/// One bit of the Established Timings I & II (E-EDID A.2 Table 3.18, bytes 23h–25h).
///
/// The discriminant is the bit's position in the three bytes read as one word, most
/// significant first: byte 23h bit 7 is 23, byte 25h bit 7 is 7. Byte 25h bits 6–0
/// ("Reserved for Manufacturer Specified Timings") name no timing and have no variant.
/// The timings are ordered by address, as [`ALL`][Self::ALL] lists them (23h bit 7 first),
/// not by discriminant.
///
/// Names give size and rate as the table writes them; `I` marks the interlaced timing.
/// libdisplay-info (`548330bca9bd`, `edid.c:308`–`:327`) and edid-decode (v4l-utils
/// `d2e89246cefc`, `utils/edid-decode/parse-base-block.cpp:252`–`:278`) read the same bits.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

address_order!(EstablishedTiming);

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
        /// The last of the three bytes (E-EDID A.2 Table 3.18), whose bit 0 is position 0.
        const LAST_BYTE: u8 = 0x25;
        let position = self as u8;
        (LAST_BYTE - position / 8, position % 8)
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

    /// The active size Table 3.18 gives, `(width, height)` in pixels and lines; for the
    /// interlaced timing the frame's lines, as [`VideoMode`][crate::VideoMode] counts them.
    pub const fn size(self) -> (u16, u16) {
        match self {
            Self::M720x400At70 | Self::M720x400At88 => (720, 400),
            Self::M640x480At60 | Self::M640x480At67 | Self::M640x480At72 | Self::M640x480At75 => {
                (640, 480)
            }
            Self::M800x600At56 | Self::M800x600At60 | Self::M800x600At72 | Self::M800x600At75 => {
                (800, 600)
            }
            Self::M832x624At75 => (832, 624),
            Self::M1024x768At87I
            | Self::M1024x768At60
            | Self::M1024x768At70
            | Self::M1024x768At75 => (1024, 768),
            Self::M1280x1024At75 => (1280, 1024),
            Self::M1152x870At75 => (1152, 870),
        }
    }

    /// The refresh rate Table 3.18 gives, in hertz; for the interlaced timing the field
    /// rate, as [`VideoMode`][crate::VideoMode] counts it.
    pub const fn refresh_hz(self) -> u16 {
        match self {
            Self::M640x480At60 | Self::M800x600At60 | Self::M1024x768At60 => 60,
            Self::M640x480At67 => 67,
            Self::M720x400At70 | Self::M1024x768At70 => 70,
            Self::M640x480At72 | Self::M800x600At72 => 72,
            Self::M640x480At75
            | Self::M800x600At75
            | Self::M832x624At75
            | Self::M1024x768At75
            | Self::M1280x1024At75
            | Self::M1152x870At75 => 75,
            Self::M800x600At56 => 56,
            Self::M1024x768At87I => 87,
            Self::M720x400At88 => 88,
        }
    }
}

/// One bit of an Established Timings III descriptor (E-EDID A.2 Table 3.36, tag F7h,
/// descriptor bytes 6–11).
///
/// The discriminant is the bit's position in the six bytes read as one word, most
/// significant first: byte 6 bit 7 is 47, byte 11 bit 4 is 4. Byte 11 bits 3–0 are
/// reserved and have no variant. The timings are ordered by address, as
/// [`ALL`][Self::ALL] lists them (byte 6 bit 7 first), not by discriminant.
///
/// Every bit is a DMT timing; `Rb` marks reduced blanking, as the table's "(RB)" does.
/// libdisplay-info (`548330bca9bd`, `edid.c:757`–`:808`) and edid-decode (v4l-utils
/// `d2e89246cefc`, `utils/edid-decode/parse-base-block.cpp:282`–`:333`) give the same DMT
/// IDs in the same order.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

address_order!(EstablishedIiiTiming);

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
        /// The last of the six bytes (E-EDID A.2 Table 3.36), whose bit 0 is position 0.
        const LAST_BYTE: u8 = 11;
        let position = self as u8;
        (LAST_BYTE - position / 8, position % 8)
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
/// so the bit is all the type fixes. The rates are ordered as [`ALL`][Self::ALL] lists
/// them (bit 4 first, as Table 3.35 does), not by discriminant. libdisplay-info
/// (`548330bca9bd`, `edid.c:978`–`:982`) and edid-decode (v4l-utils `d2e89246cefc`,
/// `utils/edid-decode/parse-base-block.cpp:469`–`:487`) read the same bits.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

address_order!(CvtRate);

impl CvtRate {
    /// Every rate, in address order (bit 4 first).
    pub const ALL: [Self; 5] = [Self::At50, Self::At60, Self::At75, Self::At85, Self::At60Rb];

    /// The bit's position in the code's third byte.
    pub const fn bit(self) -> u8 {
        self as u8
    }

    /// The vertical rate Table 3.35 gives the bit, in hertz: 60 for both 60 Hz bits, the
    /// blanking being the variant's.
    pub const fn refresh_hz(self) -> u16 {
        match self {
            Self::At50 => 50,
            Self::At60 | Self::At60Rb => 60,
            Self::At75 => 75,
            Self::At85 => 85,
        }
    }
}

bitflags::bitflags! {
    /// The Established Timings I & II bytes (E-EDID A.2 Table 3.18, base block 23h–25h), as
    /// read: the raw record of which bits a sink sets.
    ///
    /// The three bytes are one word, most significant first: byte 23h bit 7 is bit 23, byte
    /// 25h bit 0 is bit 0. Each timing's flag is built from its [`EstablishedTiming`]
    /// discriminant and named after it. Every bit has a name: byte 25h bits 6–0, "Reserved
    /// for Manufacturer Specified Timings", are `MANUFACTURER_6`…`MANUFACTURER_0`.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct EstablishedTimings: u32 {
        /// [`EstablishedTiming::M720x400At70`].
        const M720X400_AT70 = 1 << EstablishedTiming::M720x400At70 as u32;
        /// [`EstablishedTiming::M720x400At88`].
        const M720X400_AT88 = 1 << EstablishedTiming::M720x400At88 as u32;
        /// [`EstablishedTiming::M640x480At60`].
        const M640X480_AT60 = 1 << EstablishedTiming::M640x480At60 as u32;
        /// [`EstablishedTiming::M640x480At67`].
        const M640X480_AT67 = 1 << EstablishedTiming::M640x480At67 as u32;
        /// [`EstablishedTiming::M640x480At72`].
        const M640X480_AT72 = 1 << EstablishedTiming::M640x480At72 as u32;
        /// [`EstablishedTiming::M640x480At75`].
        const M640X480_AT75 = 1 << EstablishedTiming::M640x480At75 as u32;
        /// [`EstablishedTiming::M800x600At56`].
        const M800X600_AT56 = 1 << EstablishedTiming::M800x600At56 as u32;
        /// [`EstablishedTiming::M800x600At60`].
        const M800X600_AT60 = 1 << EstablishedTiming::M800x600At60 as u32;
        /// [`EstablishedTiming::M800x600At72`].
        const M800X600_AT72 = 1 << EstablishedTiming::M800x600At72 as u32;
        /// [`EstablishedTiming::M800x600At75`].
        const M800X600_AT75 = 1 << EstablishedTiming::M800x600At75 as u32;
        /// [`EstablishedTiming::M832x624At75`].
        const M832X624_AT75 = 1 << EstablishedTiming::M832x624At75 as u32;
        /// [`EstablishedTiming::M1024x768At87I`].
        const M1024X768_AT87_I = 1 << EstablishedTiming::M1024x768At87I as u32;
        /// [`EstablishedTiming::M1024x768At60`].
        const M1024X768_AT60 = 1 << EstablishedTiming::M1024x768At60 as u32;
        /// [`EstablishedTiming::M1024x768At70`].
        const M1024X768_AT70 = 1 << EstablishedTiming::M1024x768At70 as u32;
        /// [`EstablishedTiming::M1024x768At75`].
        const M1024X768_AT75 = 1 << EstablishedTiming::M1024x768At75 as u32;
        /// [`EstablishedTiming::M1280x1024At75`].
        const M1280X1024_AT75 = 1 << EstablishedTiming::M1280x1024At75 as u32;
        /// [`EstablishedTiming::M1152x870At75`].
        const M1152X870_AT75 = 1 << EstablishedTiming::M1152x870At75 as u32;
        /// Byte 25h bit 6, reserved for a manufacturer specified timing.
        const MANUFACTURER_6 = 1 << 6;
        /// Byte 25h bit 5, reserved for a manufacturer specified timing.
        const MANUFACTURER_5 = 1 << 5;
        /// Byte 25h bit 4, reserved for a manufacturer specified timing.
        const MANUFACTURER_4 = 1 << 4;
        /// Byte 25h bit 3, reserved for a manufacturer specified timing.
        const MANUFACTURER_3 = 1 << 3;
        /// Byte 25h bit 2, reserved for a manufacturer specified timing.
        const MANUFACTURER_2 = 1 << 2;
        /// Byte 25h bit 1, reserved for a manufacturer specified timing.
        const MANUFACTURER_1 = 1 << 1;
        /// Byte 25h bit 0, reserved for a manufacturer specified timing.
        const MANUFACTURER_0 = 1 << 0;
    }
}

impl EstablishedTimings {
    /// The flags in bytes 23h–25h, `bytes[0]` being byte 23h.
    pub const fn from_bytes(bytes: [u8; 3]) -> Self {
        Self::from_bits_retain(u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]))
    }

    /// The timings whose bits are set, in address order; the manufacturer bits name none.
    pub fn timings(self) -> impl Iterator<Item = EstablishedTiming> {
        EstablishedTiming::ALL
            .into_iter()
            .filter(move |&timing| self.contains(timing.into()))
    }
}

impl From<EstablishedTiming> for EstablishedTimings {
    fn from(timing: EstablishedTiming) -> Self {
        Self::from_bits_retain(1 << timing as u32)
    }
}

bitflags::bitflags! {
    /// The timing bytes of an Established Timings III descriptor (E-EDID A.2 Table 3.36,
    /// descriptor bytes 6–11), as read: the raw record of which bits a sink sets.
    ///
    /// The six bytes are one word, most significant first: byte 6 bit 7 is bit 47, byte 11
    /// bit 0 is bit 0. Each timing's flag is built from its [`EstablishedIiiTiming`]
    /// discriminant and named after it. Every bit has a name: byte 11 bits 3–0, reserved, are
    /// `RESERVED_3`…`RESERVED_0`.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct EstablishedIiiTimings: u64 {
        /// [`EstablishedIiiTiming::M640x350At85`].
        const M640X350_AT85 = 1 << EstablishedIiiTiming::M640x350At85 as u64;
        /// [`EstablishedIiiTiming::M640x400At85`].
        const M640X400_AT85 = 1 << EstablishedIiiTiming::M640x400At85 as u64;
        /// [`EstablishedIiiTiming::M720x400At85`].
        const M720X400_AT85 = 1 << EstablishedIiiTiming::M720x400At85 as u64;
        /// [`EstablishedIiiTiming::M640x480At85`].
        const M640X480_AT85 = 1 << EstablishedIiiTiming::M640x480At85 as u64;
        /// [`EstablishedIiiTiming::M848x480At60`].
        const M848X480_AT60 = 1 << EstablishedIiiTiming::M848x480At60 as u64;
        /// [`EstablishedIiiTiming::M800x600At85`].
        const M800X600_AT85 = 1 << EstablishedIiiTiming::M800x600At85 as u64;
        /// [`EstablishedIiiTiming::M1024x768At85`].
        const M1024X768_AT85 = 1 << EstablishedIiiTiming::M1024x768At85 as u64;
        /// [`EstablishedIiiTiming::M1152x864At75`].
        const M1152X864_AT75 = 1 << EstablishedIiiTiming::M1152x864At75 as u64;
        /// [`EstablishedIiiTiming::M1280x768At60Rb`].
        const M1280X768_AT60_RB = 1 << EstablishedIiiTiming::M1280x768At60Rb as u64;
        /// [`EstablishedIiiTiming::M1280x768At60`].
        const M1280X768_AT60 = 1 << EstablishedIiiTiming::M1280x768At60 as u64;
        /// [`EstablishedIiiTiming::M1280x768At75`].
        const M1280X768_AT75 = 1 << EstablishedIiiTiming::M1280x768At75 as u64;
        /// [`EstablishedIiiTiming::M1280x768At85`].
        const M1280X768_AT85 = 1 << EstablishedIiiTiming::M1280x768At85 as u64;
        /// [`EstablishedIiiTiming::M1280x960At60`].
        const M1280X960_AT60 = 1 << EstablishedIiiTiming::M1280x960At60 as u64;
        /// [`EstablishedIiiTiming::M1280x960At85`].
        const M1280X960_AT85 = 1 << EstablishedIiiTiming::M1280x960At85 as u64;
        /// [`EstablishedIiiTiming::M1280x1024At60`].
        const M1280X1024_AT60 = 1 << EstablishedIiiTiming::M1280x1024At60 as u64;
        /// [`EstablishedIiiTiming::M1280x1024At85`].
        const M1280X1024_AT85 = 1 << EstablishedIiiTiming::M1280x1024At85 as u64;
        /// [`EstablishedIiiTiming::M1360x768At60`].
        const M1360X768_AT60 = 1 << EstablishedIiiTiming::M1360x768At60 as u64;
        /// [`EstablishedIiiTiming::M1440x900At60Rb`].
        const M1440X900_AT60_RB = 1 << EstablishedIiiTiming::M1440x900At60Rb as u64;
        /// [`EstablishedIiiTiming::M1440x900At60`].
        const M1440X900_AT60 = 1 << EstablishedIiiTiming::M1440x900At60 as u64;
        /// [`EstablishedIiiTiming::M1440x900At75`].
        const M1440X900_AT75 = 1 << EstablishedIiiTiming::M1440x900At75 as u64;
        /// [`EstablishedIiiTiming::M1440x900At85`].
        const M1440X900_AT85 = 1 << EstablishedIiiTiming::M1440x900At85 as u64;
        /// [`EstablishedIiiTiming::M1400x1050At60Rb`].
        const M1400X1050_AT60_RB = 1 << EstablishedIiiTiming::M1400x1050At60Rb as u64;
        /// [`EstablishedIiiTiming::M1400x1050At60`].
        const M1400X1050_AT60 = 1 << EstablishedIiiTiming::M1400x1050At60 as u64;
        /// [`EstablishedIiiTiming::M1400x1050At75`].
        const M1400X1050_AT75 = 1 << EstablishedIiiTiming::M1400x1050At75 as u64;
        /// [`EstablishedIiiTiming::M1400x1050At85`].
        const M1400X1050_AT85 = 1 << EstablishedIiiTiming::M1400x1050At85 as u64;
        /// [`EstablishedIiiTiming::M1680x1050At60Rb`].
        const M1680X1050_AT60_RB = 1 << EstablishedIiiTiming::M1680x1050At60Rb as u64;
        /// [`EstablishedIiiTiming::M1680x1050At60`].
        const M1680X1050_AT60 = 1 << EstablishedIiiTiming::M1680x1050At60 as u64;
        /// [`EstablishedIiiTiming::M1680x1050At75`].
        const M1680X1050_AT75 = 1 << EstablishedIiiTiming::M1680x1050At75 as u64;
        /// [`EstablishedIiiTiming::M1680x1050At85`].
        const M1680X1050_AT85 = 1 << EstablishedIiiTiming::M1680x1050At85 as u64;
        /// [`EstablishedIiiTiming::M1600x1200At60`].
        const M1600X1200_AT60 = 1 << EstablishedIiiTiming::M1600x1200At60 as u64;
        /// [`EstablishedIiiTiming::M1600x1200At65`].
        const M1600X1200_AT65 = 1 << EstablishedIiiTiming::M1600x1200At65 as u64;
        /// [`EstablishedIiiTiming::M1600x1200At70`].
        const M1600X1200_AT70 = 1 << EstablishedIiiTiming::M1600x1200At70 as u64;
        /// [`EstablishedIiiTiming::M1600x1200At75`].
        const M1600X1200_AT75 = 1 << EstablishedIiiTiming::M1600x1200At75 as u64;
        /// [`EstablishedIiiTiming::M1600x1200At85`].
        const M1600X1200_AT85 = 1 << EstablishedIiiTiming::M1600x1200At85 as u64;
        /// [`EstablishedIiiTiming::M1792x1344At60`].
        const M1792X1344_AT60 = 1 << EstablishedIiiTiming::M1792x1344At60 as u64;
        /// [`EstablishedIiiTiming::M1792x1344At75`].
        const M1792X1344_AT75 = 1 << EstablishedIiiTiming::M1792x1344At75 as u64;
        /// [`EstablishedIiiTiming::M1856x1392At60`].
        const M1856X1392_AT60 = 1 << EstablishedIiiTiming::M1856x1392At60 as u64;
        /// [`EstablishedIiiTiming::M1856x1392At75`].
        const M1856X1392_AT75 = 1 << EstablishedIiiTiming::M1856x1392At75 as u64;
        /// [`EstablishedIiiTiming::M1920x1200At60Rb`].
        const M1920X1200_AT60_RB = 1 << EstablishedIiiTiming::M1920x1200At60Rb as u64;
        /// [`EstablishedIiiTiming::M1920x1200At60`].
        const M1920X1200_AT60 = 1 << EstablishedIiiTiming::M1920x1200At60 as u64;
        /// [`EstablishedIiiTiming::M1920x1200At75`].
        const M1920X1200_AT75 = 1 << EstablishedIiiTiming::M1920x1200At75 as u64;
        /// [`EstablishedIiiTiming::M1920x1200At85`].
        const M1920X1200_AT85 = 1 << EstablishedIiiTiming::M1920x1200At85 as u64;
        /// [`EstablishedIiiTiming::M1920x1440At60`].
        const M1920X1440_AT60 = 1 << EstablishedIiiTiming::M1920x1440At60 as u64;
        /// [`EstablishedIiiTiming::M1920x1440At75`].
        const M1920X1440_AT75 = 1 << EstablishedIiiTiming::M1920x1440At75 as u64;
        /// Byte 11 bit 3, reserved.
        const RESERVED_3 = 1 << 3;
        /// Byte 11 bit 2, reserved.
        const RESERVED_2 = 1 << 2;
        /// Byte 11 bit 1, reserved.
        const RESERVED_1 = 1 << 1;
        /// Byte 11 bit 0, reserved.
        const RESERVED_0 = 1 << 0;
    }
}

impl EstablishedIiiTimings {
    /// The flags in descriptor bytes 6–11, `bytes[0]` being byte 6.
    pub const fn from_bytes(bytes: [u8; 6]) -> Self {
        let [b6, b7, b8, b9, b10, b11] = bytes;
        Self::from_bits_retain(u64::from_be_bytes([0, 0, b6, b7, b8, b9, b10, b11]))
    }

    /// The timings whose bits are set, in address order; the reserved bits name none.
    pub fn timings(self) -> impl Iterator<Item = EstablishedIiiTiming> {
        EstablishedIiiTiming::ALL
            .into_iter()
            .filter(move |&timing| self.contains(timing.into()))
    }
}

impl From<EstablishedIiiTiming> for EstablishedIiiTimings {
    fn from(timing: EstablishedIiiTiming) -> Self {
        Self::from_bits_retain(1 << timing as u64)
    }
}

bitflags::bitflags! {
    /// The third byte of a CVT 3-byte code (E-EDID A.2 Table 3.35), as read: the supported
    /// rates (bits 4–0), the preferred rate (bits 6–5) and a reserved bit (7).
    ///
    /// Each rate's flag is built from its [`CvtRate`] discriminant and named after it. Every
    /// bit has a name: the preferred rate is a two-bit field, read with
    /// [`preferred_rate_hz`][Self::preferred_rate_hz], whose bits are `PREFERRED_RATE_1`
    /// (bit 6) and `PREFERRED_RATE_0` (bit 5).
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct CvtRates: u8 {
        /// Bit 7, reserved (Table 3.35: "shall be set to '0'").
        const RESERVED_7 = 1 << 7;
        /// Bit 6, the high bit of the preferred rate.
        const PREFERRED_RATE_1 = 1 << 6;
        /// Bit 5, the low bit of the preferred rate.
        const PREFERRED_RATE_0 = 1 << 5;
        /// [`CvtRate::At50`].
        const AT50 = 1 << CvtRate::At50 as u8;
        /// [`CvtRate::At60`].
        const AT60 = 1 << CvtRate::At60 as u8;
        /// [`CvtRate::At75`].
        const AT75 = 1 << CvtRate::At75 as u8;
        /// [`CvtRate::At85`].
        const AT85 = 1 << CvtRate::At85 as u8;
        /// [`CvtRate::At60Rb`].
        const AT60_RB = 1 << CvtRate::At60Rb as u8;
    }
}

impl CvtRates {
    /// The flags in a code's third byte.
    pub const fn from_byte(byte: u8) -> Self {
        Self::from_bits_retain(byte)
    }

    /// The supported rates whose bits are set, in address order (bit 4 first).
    pub fn rates(self) -> impl Iterator<Item = CvtRate> {
        CvtRate::ALL
            .into_iter()
            .filter(move |&rate| self.contains(rate.into()))
    }

    /// The preferred vertical rate in Hz, from bits 6–5: 50, 60, 75 or 85.
    ///
    /// 60 Hz names no blanking: Table 3.35's notes prefer reduced blanking when both 60 Hz
    /// rates are supported. The table requires the preferred rate to be among the supported
    /// ones; this reads the field as it is and does not check that.
    pub const fn preferred_rate_hz(self) -> u8 {
        match (
            self.contains(Self::PREFERRED_RATE_1),
            self.contains(Self::PREFERRED_RATE_0),
        ) {
            (false, false) => 50,
            (false, true) => 60,
            (true, false) => 75,
            (true, true) => 85,
        }
    }
}

impl From<CvtRate> for CvtRates {
    fn from(rate: CvtRate) -> Self {
        Self::from_bits_retain(1 << rate as u8)
    }
}

/// The base block's timing bit sets, as read: the raw record behind its established, Established
/// Timings III and CVT 3-byte declarations, every bit included.
///
/// A declaration's [`ModeSource`] names one bit; this record keeps the whole bytes, so it
/// also holds what declares no mode: byte 25h's manufacturer bits, Established Timings III's
/// reserved bits, and each CVT code's preferred rate ([`CvtRates::preferred_rate_hz`]). Its
/// arrays are indexed as the sources are: [`established_iii`][Self::established_iii] by the
/// descriptor slot ([`ModeSource::EstablishedIii`]'s `slot`), [`cvt`][Self::cvt] by the slot
/// and then the code's position in the descriptor ([`ModeSource::Cvt3Byte`]'s `place` and
/// `index`).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseTimingBits {
    /// Bytes 23h–25h.
    pub established: EstablishedTimings,
    /// Bytes 6–11 of each descriptor slot holding an Established Timings III descriptor
    /// (tag F7h); `None` for any other slot.
    pub established_iii: [Option<EstablishedIiiTimings>; 4],
    /// The third byte of each CVT 3-byte code in a CVT descriptor (tag F8h), by slot and then
    /// code; `None` for a slot without one and for a code the parser reads as unused (E-EDID
    /// Table 3.35 fills an undefined code #2–#4 with `00 00 00`).
    pub cvt: [[Option<CvtRates>; 4]; 4],
}

impl BaseTimingBits {
    /// A record of the established timings, with no Established Timings III or CVT
    /// descriptor.
    pub const fn new(established: EstablishedTimings) -> Self {
        Self {
            established,
            established_iii: [None; 4],
            cvt: [[None; 4]; 4],
        }
    }
}

/// Where a [`VideoMode`][crate::VideoMode] was declared: one declaration, by its place in
/// the EDID and the code it carries, or the timing table it was taken from.
///
/// Each kind of declaration has its own variant, as the standards define the encodings, so
/// matching one variant sees every declaration of that encoding. A code field is what the
/// standard maps the declaration to, fixed by its bits or bytes: a decoder's settings that
/// change the mode a declaration decodes to do not change its source. Properties of a
/// declaration (an SVD's native bit, a preferred bit) are not part of it.
///
/// Numbering: `block` is the EDID block, 0 for the base block and `n` for the `n`th block
/// after it, as edid-decode numbers them. `slot` is one of the base block's four 18-byte
/// descriptor slots, 0–3, counting every slot. `index` counts from 0, per block and per kind
/// unless the variant says otherwise. The ranges are documented, not enforced.
///
/// [`vic_to_mode`][crate::cea861::vic_to_mode] and [`dmt_to_mode`][crate::cea861::dmt_to_mode]
/// set [`Table`][Self::Table]; a parser sets the located variants through
/// [`VideoMode::with_source`][crate::VideoMode::with_source]. Modes built directly with
/// [`VideoMode::new`][crate::VideoMode::new] have none.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModeSource {
    /// A bit of the Established Timings I & II (base block 23h–25h).
    Established {
        /// The timing the bit declares.
        timing: EstablishedTiming,
    },
    /// A bit of an Established Timings III descriptor (tag F7h).
    EstablishedIii {
        /// The descriptor's slot, 0–3.
        slot: u8,
        /// The timing the bit declares.
        timing: EstablishedIiiTiming,
    },
    /// A standard timing (2-byte code).
    Standard {
        /// `None` for the base block's bytes 26h–35h (`index` 0–7); otherwise an FAh
        /// descriptor (`index` 0–5) or a VTB-EXT block (`index` 0–60).
        place: Option<DescriptorPlace>,
        /// The code's position in its place.
        index: u8,
        /// The DMT timing whose standard timing code (DMT 1.13 Table 2-1) the two bytes are;
        /// `None` for a code DMT does not list.
        dmt_id: Option<DmtId>,
    },
    /// One supported rate of a CVT 3-byte code: a code declares up to five modes.
    Cvt3Byte {
        /// An F8h descriptor (`index` 0–3) or a VTB-EXT block (`index` 0–39).
        place: DescriptorPlace,
        /// The code's position in its place.
        index: u8,
        /// The rate bit this declaration is.
        rate: CvtRate,
    },
    /// A Detailed Timing Descriptor or Detailed Timing Block.
    Dtd {
        /// The EDID block holding it.
        block: u8,
        /// Which part of the block holds it.
        area: DtdArea,
        /// With [`DtdArea::Descriptors`], the position among the block's timing descriptors
        /// (non-zero pixel clock; display descriptors are not counted). In the base block that
        /// is edid-decode's numbering; edid-decode carries its count on into extension blocks,
        /// while this index restarts in each block. With [`DtdArea::VtbExt`], the position
        /// among the VTB-EXT block's Detailed Timing Blocks.
        index: u8,
    },
    /// A CTA-861 Short Video Descriptor.
    Svd {
        /// The EDID block holding its data block (a CTA or a DisplayID extension).
        block: u8,
        /// The SVD's position in `Cea861Capabilities::vics`, one list across all the EDID's
        /// CTA data blocks: the index the Y420 Capability Map's bits count.
        index: u8,
        /// The VIC the SVD carries.
        vic: Vic,
    },
    /// A VIC of a CTA-861 YCbCr 4:2:0 Video Data Block: a 4:2:0-only declaration.
    Y420Vdb {
        /// The EDID block holding the data block.
        block: u8,
        /// The VIC's position in `Cea861Capabilities::y420_vics`, one list across the EDID.
        index: u8,
        /// The VIC.
        vic: Vic,
    },
    /// A DisplayID timing, in a DisplayID section or carried in a CTA data block.
    DisplayId {
        /// The EDID block holding it.
        block: u8,
        /// What carries it.
        container: DisplayIdContainer,
        /// The timing data block's type.
        timing: DisplayIdTiming,
        /// The position among the block's timings of that type, counted across data blocks
        /// of the type.
        index: u8,
        /// The code, for the coded types (Type IV, Type VIII, and the VESA and CEA timing
        /// bitmaps); `None` for the others.
        code: Option<TimingCode>,
    },
    /// A mode taken from a timing table by its code, not from an EDID.
    Table(TimingCode),
    /// A declaration a custom extension handler decodes.
    Extension {
        /// The EDID block holding it.
        block: u8,
        /// The extension block's tag (byte 0).
        tag: u8,
        /// The declaration's position, as the handler numbers them.
        index: u8,
    },
}

impl ModeSource {
    /// The CTA-861 VIC the declaration carries: an SVD's or a Y420 VDB's, or a DisplayID or
    /// table code that is a VIC.
    pub const fn vic(&self) -> Option<Vic> {
        match *self {
            Self::Svd { vic, .. } | Self::Y420Vdb { vic, .. } => Some(vic),
            Self::DisplayId {
                code: Some(code), ..
            }
            | Self::Table(code) => code.vic(),
            _ => None,
        }
    }

    /// The HDMI VIC the declaration carries: a DisplayID or table code that is one.
    pub const fn hdmi_vic(&self) -> Option<HdmiVic> {
        match *self {
            Self::DisplayId {
                code: Some(code), ..
            }
            | Self::Table(code) => code.hdmi_vic(),
            _ => None,
        }
    }

    /// The DMT timing the declaration names: an established bit's (by Tables 3.18 and 3.36),
    /// a standard timing's (by DMT 1.13 Table 2-1), or a DisplayID or table code that is a
    /// DMT ID.
    pub const fn dmt_id(&self) -> Option<DmtId> {
        match *self {
            Self::Established { timing } => timing.dmt_id(),
            Self::EstablishedIii { timing, .. } => Some(timing.dmt_id()),
            Self::Standard { dmt_id, .. } => dmt_id,
            Self::DisplayId {
                code: Some(code), ..
            }
            | Self::Table(code) => code.dmt_id(),
            _ => None,
        }
    }

    /// The EDID block holding the declaration: 0 for the kinds only the base block has,
    /// `None` for [`Table`][Self::Table].
    pub const fn block(&self) -> Option<u8> {
        match *self {
            Self::Established { .. } | Self::EstablishedIii { .. } => Some(0),
            Self::Standard { place: None, .. } => Some(0),
            Self::Standard {
                place: Some(place), ..
            }
            | Self::Cvt3Byte { place, .. } => Some(place.block()),
            Self::Dtd { block, .. }
            | Self::Svd { block, .. }
            | Self::Y420Vdb { block, .. }
            | Self::DisplayId { block, .. }
            | Self::Extension { block, .. } => Some(block),
            Self::Table(_) => None,
        }
    }
}

/// Where a standard timing or a CVT 3-byte code sits outside the base block's standard
/// timing bytes: the encodings are the same in both places.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescriptorPlace {
    /// A base-block display descriptor (FAh for standard timings, F8h for CVT codes).
    Descriptor {
        /// The descriptor's slot, 0–3.
        slot: u8,
    },
    /// A VESA Video Timing Block Extension.
    VtbExt {
        /// The EDID block holding it.
        block: u8,
    },
}

impl DescriptorPlace {
    /// The EDID block: 0 for a descriptor.
    pub const fn block(self) -> u8 {
        match self {
            Self::Descriptor { .. } => 0,
            Self::VtbExt { block } => block,
        }
    }
}

/// Which part of an EDID block holds a detailed timing.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DtdArea {
    /// The block's 18-byte descriptors: the base block's four slots or a CTA extension's
    /// DTD area.
    Descriptors,
    /// The Detailed Timing Blocks of a VESA Video Timing Block Extension.
    VtbExt,
}

/// What carries a DisplayID timing.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayIdContainer {
    /// A DisplayID section (a DisplayID extension block, or a DisplayID structure).
    Section,
    /// A CTA-861 data block carrying a DisplayID timing descriptor (Type VII, VIII or X).
    CtaDataBlock,
}

/// The DisplayID timing data block a timing comes from.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayIdTiming {
    /// Type I, detailed (DisplayID 1.3 §4.4.1).
    TypeI,
    /// Type II, detailed (DisplayID 1.3 §4.4.2).
    TypeII,
    /// Type III, short (DisplayID 1.3 §4.4.3).
    TypeIII,
    /// Type IV, timing codes (DisplayID 1.3 §4.4.4).
    TypeIV,
    /// Type V, short descriptor (DisplayID 1.3 §4.4.5).
    TypeV,
    /// Type VI, detailed descriptor (DisplayID 1.3 §4.4.6).
    TypeVI,
    /// Type VII, detailed (DisplayID 2.1a §4.3.1).
    TypeVII,
    /// Type VIII, enumerated timing codes (DisplayID 2.1a §4.3.2).
    TypeVIII,
    /// Type IX, formula-based (DisplayID 2.1a §4.3.3).
    TypeIX,
    /// Type X, formula-based (DisplayID 2.1a §4.3.4).
    TypeX,
    /// The VESA Timing Standard bitmap, DMT timings (DisplayID 1.3 §4.5.1).
    VesaTimings,
    /// The CEA Timing Standard bitmap, VICs (DisplayID 1.3 §4.5.2).
    CtaTimings,
}

/// A timing code of any of the three tables.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimingCode {
    /// A VESA DMT ID.
    Dmt(DmtId),
    /// A CTA-861 VIC.
    Vic(Vic),
    /// An HDMI VIC.
    HdmiVic(HdmiVic),
}

impl TimingCode {
    /// The code if it is a VIC.
    pub const fn vic(self) -> Option<Vic> {
        match self {
            Self::Vic(vic) => Some(vic),
            _ => None,
        }
    }

    /// The code if it is an HDMI VIC.
    pub const fn hdmi_vic(self) -> Option<HdmiVic> {
        match self {
            Self::HdmiVic(hdmi_vic) => Some(hdmi_vic),
            _ => None,
        }
    }

    /// The code if it is a DMT ID.
    pub const fn dmt_id(self) -> Option<DmtId> {
        match self {
            Self::Dmt(dmt_id) => Some(dmt_id),
            _ => None,
        }
    }
}

// `Display`: text for people, lower case without a full stop. Not covered by semver, unlike
// the `serde` form. Numbering counts from 1, as edid-decode does; the fields count from 0.

/// `DMT 0x52`, in hex as edid-decode writes DMT IDs.
impl core::fmt::Display for DmtId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "DMT {:#04x}", self.get())
    }
}

/// `VIC 16`.
impl core::fmt::Display for Vic {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "VIC {}", self.get())
    }
}

/// `HDMI VIC 1`.
impl core::fmt::Display for HdmiVic {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "HDMI VIC {}", self.get())
    }
}

/// The code's own `Display`: `DMT 0x52`, `VIC 16`, `HDMI VIC 1`.
impl core::fmt::Display for TimingCode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Dmt(code) => code.fmt(f),
            Self::Vic(code) => code.fmt(f),
            Self::HdmiVic(code) => code.fmt(f),
        }
    }
}

/// `60 Hz`, `60 Hz reduced blanking`.
impl core::fmt::Display for CvtRate {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::At50 => "50 Hz",
            Self::At60 => "60 Hz",
            Self::At75 => "75 Hz",
            Self::At85 => "85 Hz",
            Self::At60Rb => "60 Hz reduced blanking",
        })
    }
}

/// The type as DisplayID names it: `Type VII`, `VESA Timing Standard`.
impl core::fmt::Display for DisplayIdTiming {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::TypeI => "Type I",
            Self::TypeII => "Type II",
            Self::TypeIII => "Type III",
            Self::TypeIV => "Type IV",
            Self::TypeV => "Type V",
            Self::TypeVI => "Type VI",
            Self::TypeVII => "Type VII",
            Self::TypeVIII => "Type VIII",
            Self::TypeIX => "Type IX",
            Self::TypeX => "Type X",
            Self::VesaTimings => "VESA Timing Standard",
            Self::CtaTimings => "CEA Timing Standard",
        })
    }
}

/// Names the declaration for a person, after edid-decode's wording where it has one:
/// `block 0, DTD 1`. Numbers count from 1 (`slot` 1 is `descriptor 2`, `index` 0 is
/// `DTD 1`); a bit is named by its address in E-EDID's notation for it: a base-block offset
/// in hex (`established timing 23h bit 5`), a byte of an Established Timings III descriptor
/// in decimal, as Table 3.36 numbers them (`established timing III byte 6 bit 7`). A code
/// the declaration carries follows in brackets (`(DMT 0x04)`, `(VIC 16)`).
///
/// An SVD's number is its position in the EDID's one list of SVDs, as `index` is, not its
/// position in the block. The text is not covered by semver; the `serde` form is.
impl core::fmt::Display for ModeSource {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        /// `place` before a kind's name: `block 0, descriptor 2, ` or `block 2, VTB-EXT `.
        fn place(f: &mut core::fmt::Formatter<'_>, place: DescriptorPlace) -> core::fmt::Result {
            match place {
                DescriptorPlace::Descriptor { slot } => {
                    write!(f, "block 0, descriptor {}, ", u16::from(slot) + 1)
                }
                DescriptorPlace::VtbExt { block } => write!(f, "block {block}, VTB-EXT "),
            }
        }
        /// ` (DMT 0x04)` when there is a code.
        fn code(
            f: &mut core::fmt::Formatter<'_>,
            code: Option<impl core::fmt::Display>,
        ) -> core::fmt::Result {
            match code {
                Some(code) => write!(f, " ({code})"),
                None => Ok(()),
            }
        }
        let n = |index: u8| u16::from(index) + 1;
        match *self {
            Self::Established { timing } => {
                let (byte, bit) = timing.address();
                write!(f, "block 0, established timing {byte:02X}h bit {bit}")?;
                code(f, timing.dmt_id())
            }
            Self::EstablishedIii { slot, timing } => {
                let (byte, bit) = timing.address();
                write!(
                    f,
                    "block 0, descriptor {}, established timing III byte {byte} bit {bit}",
                    n(slot)
                )?;
                code(f, Some(timing.dmt_id()))
            }
            Self::Standard {
                place: p,
                index,
                dmt_id,
            } => {
                match p {
                    None => f.write_str("block 0, ")?,
                    Some(p) => place(f, p)?,
                }
                write!(f, "standard timing {}", n(index))?;
                code(f, dmt_id)
            }
            Self::Cvt3Byte {
                place: p,
                index,
                rate,
            } => {
                place(f, p)?;
                write!(f, "CVT code {} at {rate}", n(index))
            }
            Self::Dtd { block, area, index } => match area {
                DtdArea::Descriptors => write!(f, "block {block}, DTD {}", n(index)),
                DtdArea::VtbExt => write!(f, "block {block}, VTB-EXT DTD {}", n(index)),
            },
            Self::Svd { block, index, vic } => {
                write!(f, "block {block}, SVD {} ({vic})", n(index))
            }
            Self::Y420Vdb { block, index, vic } => {
                write!(f, "block {block}, Y420 VDB entry {} ({vic})", n(index))
            }
            Self::DisplayId {
                block,
                container,
                timing,
                index,
                code: c,
            } => {
                let carrier = match container {
                    DisplayIdContainer::Section => "",
                    DisplayIdContainer::CtaDataBlock => "CTA data block ",
                };
                write!(
                    f,
                    "block {block}, {carrier}DisplayID {timing} timing {}",
                    n(index)
                )?;
                code(f, c)
            }
            Self::Table(c) => write!(f, "table ({c})"),
            Self::Extension { block, tag, index } => write!(
                f,
                "block {block}, extension tag {tag:#04x}, declaration {}",
                n(index)
            ),
        }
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

    /// E-EDID A.2 Table 3.35, the code's third byte: (rate, bit, hertz).
    const TABLE_3_35: [(CvtRate, u8, u16); 5] = [
        (CvtRate::At50, 4, 50),
        (CvtRate::At60, 3, 60),
        (CvtRate::At75, 2, 75),
        (CvtRate::At85, 1, 85),
        (CvtRate::At60Rb, 0, 60),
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
        for (i, &(rate, bit, hz)) in TABLE_3_35.iter().enumerate() {
            assert_eq!(CvtRate::ALL[i], rate);
            assert_eq!(rate.bit(), bit, "{rate:?}");
            assert_eq!(rate.refresh_hz(), hz, "{rate:?}");
        }
    }

    /// Each list is strictly ascending under the type's `Ord`, so the order is `ALL`'s, the
    /// address order, and not the discriminants' (which descend along `ALL`).
    fn assert_ordered_as_listed<T: Ord + core::fmt::Debug>(all: &[T]) {
        for pair in all.windows(2) {
            assert!(pair[0] < pair[1], "{:?} before {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn named_bits_are_ordered_by_address() {
        assert_ordered_as_listed(&EstablishedTiming::ALL);
        assert_ordered_as_listed(&EstablishedIiiTiming::ALL);
        assert_ordered_as_listed(&CvtRate::ALL);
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

    /// Every established timing's size and rate are the ones its name gives, which
    /// `names_match_the_dmt_timing` checks against DMT where DMT lists the timing.
    #[test]
    fn established_size_and_rate_match_the_name() {
        extern crate std;
        for timing in EstablishedTiming::ALL {
            let (width, height, rate, _, _) = parse_name(&std::format!("{timing:?}"));
            assert_eq!(timing.size(), (width, height), "{timing:?}");
            assert_eq!(u32::from(timing.refresh_hz()), rate, "{timing:?}");
        }
    }

    /// Sets bit `bit` of byte `byte` in a block of bytes that starts at address `first`.
    fn with_bit<const N: usize>(first: u8, byte: u8, bit: u8) -> [u8; N] {
        let mut bytes = [0; N];
        bytes[usize::from(byte - first)] = 1 << bit;
        bytes
    }

    #[test]
    fn established_flags_read_each_bit_at_its_address() {
        extern crate std;
        use std::vec::Vec;
        for &(timing, byte, bit, _) in &TABLE_3_18 {
            let flags = EstablishedTimings::from_bytes(with_bit(0x23, byte, bit));
            assert_eq!(flags, timing.into(), "{timing:?}");
            assert_eq!(flags.timings().collect::<Vec<_>>(), [timing]);
        }
        // Byte 25h bits 6–0 name no timing.
        let manufacturer = EstablishedTimings::from_bytes([0, 0, 0x7F]);
        assert_eq!(manufacturer.timings().count(), 0);
        assert!(manufacturer.contains(EstablishedTimings::MANUFACTURER_6));
        assert!(manufacturer.contains(EstablishedTimings::MANUFACTURER_0));
    }

    #[test]
    fn established_iii_flags_read_each_bit_at_its_address() {
        extern crate std;
        use std::vec::Vec;
        for &(timing, byte, bit, _) in &TABLE_3_36 {
            let flags = EstablishedIiiTimings::from_bytes(with_bit(6, byte, bit));
            assert_eq!(flags, timing.into(), "{timing:?}");
            assert_eq!(flags.timings().collect::<Vec<_>>(), [timing]);
        }
        // Byte 11 bits 3–0 are reserved.
        let reserved = EstablishedIiiTimings::from_bytes([0, 0, 0, 0, 0, 0x0F]);
        assert_eq!(reserved.timings().count(), 0);
        assert!(reserved.contains(EstablishedIiiTimings::RESERVED_3));
        assert!(reserved.contains(EstablishedIiiTimings::RESERVED_0));
    }

    #[test]
    fn base_timing_bits_start_with_no_descriptor_records() {
        let established = EstablishedTimings::from_bytes([0x21, 0x08, 0x01]);
        let bits = BaseTimingBits::new(established);
        assert_eq!(bits.established, established);
        assert_eq!(bits.established_iii, [None; 4]);
        assert_eq!(bits.cvt, [[None; 4]; 4]);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn base_timing_bits_keep_every_bit_through_serde() {
        // A manufacturer bit and a CVT code's preferred rate: bits no mode declares.
        let mut bits = BaseTimingBits::new(EstablishedTimings::MANUFACTURER_0);
        bits.cvt[1][2] = Some(CvtRates::from_byte(0x29)); // 60 Hz preferred; 60 Hz, 60 Hz RB
        bits.established_iii[3] = Some(EstablishedIiiTimings::RESERVED_0);
        let json = serde_json::to_string(&bits).unwrap();
        assert_eq!(serde_json::from_str::<BaseTimingBits>(&json).unwrap(), bits);
    }

    #[test]
    fn cvt_rates_read_each_bit_and_the_preferred_rate() {
        extern crate std;
        use std::vec::Vec;
        for &(rate, bit, _) in &TABLE_3_35 {
            let flags = CvtRates::from_byte(1 << bit);
            assert_eq!(flags, rate.into(), "{rate:?}");
            assert_eq!(flags.rates().collect::<Vec<_>>(), [rate]);
        }
        // Table 3.35, bits 6–5: 00 50 Hz, 01 60 Hz, 10 75 Hz, 11 85 Hz.
        for (field, hz) in [(0b00, 50), (0b01, 60), (0b10, 75), (0b11, 85)] {
            let flags = CvtRates::from_byte(field << 5);
            assert_eq!(flags.preferred_rate_hz(), hz);
            assert_eq!(flags.rates().count(), 0);
        }
        // A real code's byte: 60 Hz preferred, 60 Hz standard and reduced blanking.
        let flags = CvtRates::from_byte(0b0010_1001);
        assert_eq!(flags.preferred_rate_hz(), 60);
        assert_eq!(
            flags.rates().collect::<Vec<_>>(),
            [CvtRate::At60, CvtRate::At60Rb]
        );
    }

    #[test]
    fn every_flag_bit_is_named() {
        // A raw record names every bit it holds, so `iter()` never yields an unnamed rest.
        assert_eq!(EstablishedTimings::all().bits(), 0x00FF_FFFF);
        assert_eq!(EstablishedIiiTimings::all().bits(), 0xFFFF_FFFF_FFFF);
        assert_eq!(CvtRates::all().bits(), 0xFF);
    }

    #[test]
    fn flag_names_are_the_timing_names() {
        extern crate std;
        use std::string::String;
        // `M1280x768At60Rb` → `M1280X768_AT60_RB`, `At60Rb` → `AT60_RB`.
        fn screaming(name: &str) -> String {
            let mut out = String::new();
            for (i, c) in name.char_indices() {
                if c.is_ascii_uppercase() && i > 0 {
                    out.push('_');
                }
                out.push(c.to_ascii_uppercase());
            }
            out.replace('x', "X")
        }
        for timing in EstablishedTiming::ALL {
            let flag = EstablishedTimings::from(timing);
            let (name, _) = flag.iter_names().next().unwrap();
            assert_eq!(name, screaming(&std::format!("{timing:?}")));
        }
        for timing in EstablishedIiiTiming::ALL {
            let flag = EstablishedIiiTimings::from(timing);
            let (name, _) = flag.iter_names().next().unwrap();
            assert_eq!(name, screaming(&std::format!("{timing:?}")));
        }
        for rate in CvtRate::ALL {
            let (name, _) = CvtRates::from(rate).iter_names().next().unwrap();
            assert_eq!(name, screaming(&std::format!("{rate:?}")));
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn flags_serialize_as_text_in_human_readable_formats() {
        let flags = EstablishedTimings::M640X480_AT60 | EstablishedTimings::M800X600_AT60;
        let json = serde_json::to_string(&flags).unwrap();
        assert_eq!(json, "\"M640X480_AT60 | M800X600_AT60\"");
        assert_eq!(
            serde_json::from_str::<EstablishedTimings>(&json).unwrap(),
            flags
        );
        let rates = CvtRates::from_byte(0b0010_1001);
        assert_eq!(
            serde_json::to_string(&rates).unwrap(),
            "\"PREFERRED_RATE_0 | AT60 | AT60_RB\""
        );
    }

    #[test]
    fn accessors_read_the_code_each_kind_carries() {
        let svd = ModeSource::Svd {
            block: 1,
            index: 3,
            vic: Vic::new(16),
        };
        assert_eq!(svd.vic(), Some(Vic::new(16)));
        assert_eq!(
            (svd.dmt_id(), svd.hdmi_vic(), svd.block()),
            (None, None, Some(1))
        );

        let y420 = ModeSource::Y420Vdb {
            block: 2,
            index: 0,
            vic: Vic::new(97),
        };
        assert_eq!((y420.vic(), y420.block()), (Some(Vic::new(97)), Some(2)));

        let est = ModeSource::Established {
            timing: EstablishedTiming::M1024x768At60,
        };
        assert_eq!(
            (est.dmt_id(), est.block()),
            (Some(DmtId::new(0x10)), Some(0))
        );
        let apple = ModeSource::Established {
            timing: EstablishedTiming::M1152x870At75,
        };
        assert_eq!(apple.dmt_id(), None);

        let est3 = ModeSource::EstablishedIii {
            slot: 2,
            timing: EstablishedIiiTiming::M1280x768At60Rb,
        };
        assert_eq!(
            (est3.dmt_id(), est3.block()),
            (Some(DmtId::new(0x16)), Some(0))
        );

        let std_base = ModeSource::Standard {
            place: None,
            index: 7,
            dmt_id: Some(DmtId::new(0x23)),
        };
        assert_eq!(
            (std_base.dmt_id(), std_base.block()),
            (Some(DmtId::new(0x23)), Some(0))
        );
        let std_vtb = ModeSource::Standard {
            place: Some(DescriptorPlace::VtbExt { block: 3 }),
            index: 0,
            dmt_id: None,
        };
        assert_eq!((std_vtb.dmt_id(), std_vtb.block()), (None, Some(3)));

        let cvt = ModeSource::Cvt3Byte {
            place: DescriptorPlace::Descriptor { slot: 1 },
            index: 0,
            rate: CvtRate::At60Rb,
        };
        assert_eq!(
            (cvt.dmt_id(), cvt.vic(), cvt.block()),
            (None, None, Some(0))
        );

        let dtd = ModeSource::Dtd {
            block: 1,
            area: DtdArea::VtbExt,
            index: 0,
        };
        assert_eq!(
            (dtd.vic(), dtd.dmt_id(), dtd.block()),
            (None, None, Some(1))
        );

        let did = |code| ModeSource::DisplayId {
            block: 1,
            container: DisplayIdContainer::Section,
            timing: DisplayIdTiming::TypeVIII,
            index: 0,
            code,
        };
        assert_eq!(
            did(Some(TimingCode::Vic(Vic::new(118)))).vic(),
            Some(Vic::new(118))
        );
        assert_eq!(
            did(Some(TimingCode::HdmiVic(HdmiVic::new(1)))).hdmi_vic(),
            Some(HdmiVic::new(1))
        );
        assert_eq!(
            did(Some(TimingCode::Dmt(DmtId::new(0x52)))).dmt_id(),
            Some(DmtId::new(0x52))
        );
        let detailed = did(None);
        assert_eq!(
            (detailed.vic(), detailed.dmt_id(), detailed.block()),
            (None, None, Some(1))
        );

        let table = ModeSource::Table(TimingCode::Vic(Vic::new(16)));
        assert_eq!((table.vic(), table.block()), (Some(Vic::new(16)), None));
        let table = ModeSource::Table(TimingCode::Dmt(DmtId::new(0x52)));
        assert_eq!(table.dmt_id(), Some(DmtId::new(0x52)));
        let table = ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(4)));
        assert_eq!(table.hdmi_vic(), Some(HdmiVic::new(4)));

        let ext = ModeSource::Extension {
            block: 4,
            tag: 0x70,
            index: 2,
        };
        assert_eq!(
            (ext.vic(), ext.dmt_id(), ext.hdmi_vic(), ext.block()),
            (None, None, None, Some(4))
        );
    }

    #[test]
    fn display_names_each_declaration() {
        extern crate std;
        use std::string::ToString;
        let cases: [(ModeSource, &str); 17] = [
            (
                ModeSource::Established {
                    timing: EstablishedTiming::M640x480At60,
                },
                "block 0, established timing 23h bit 5 (DMT 0x04)",
            ),
            (
                ModeSource::Established {
                    timing: EstablishedTiming::M1152x870At75,
                },
                "block 0, established timing 25h bit 7",
            ),
            (
                ModeSource::EstablishedIii {
                    slot: 1,
                    timing: EstablishedIiiTiming::M640x350At85,
                },
                "block 0, descriptor 2, established timing III byte 6 bit 7 (DMT 0x01)",
            ),
            (
                ModeSource::Standard {
                    place: None,
                    index: 7,
                    dmt_id: Some(DmtId::new(0x23)),
                },
                "block 0, standard timing 8 (DMT 0x23)",
            ),
            (
                ModeSource::Standard {
                    place: Some(DescriptorPlace::Descriptor { slot: 1 }),
                    index: 2,
                    dmt_id: None,
                },
                "block 0, descriptor 2, standard timing 3",
            ),
            (
                ModeSource::Standard {
                    place: Some(DescriptorPlace::VtbExt { block: 2 }),
                    index: 0,
                    dmt_id: None,
                },
                "block 2, VTB-EXT standard timing 1",
            ),
            (
                ModeSource::Cvt3Byte {
                    place: DescriptorPlace::Descriptor { slot: 1 },
                    index: 0,
                    rate: CvtRate::At60Rb,
                },
                "block 0, descriptor 2, CVT code 1 at 60 Hz reduced blanking",
            ),
            (
                ModeSource::Cvt3Byte {
                    place: DescriptorPlace::VtbExt { block: 2 },
                    index: 0,
                    rate: CvtRate::At50,
                },
                "block 2, VTB-EXT CVT code 1 at 50 Hz",
            ),
            (
                ModeSource::Dtd {
                    block: 0,
                    area: DtdArea::Descriptors,
                    index: 0,
                },
                "block 0, DTD 1",
            ),
            (
                ModeSource::Dtd {
                    block: 2,
                    area: DtdArea::VtbExt,
                    index: 0,
                },
                "block 2, VTB-EXT DTD 1",
            ),
            (
                ModeSource::Svd {
                    block: 1,
                    index: 3,
                    vic: Vic::new(16),
                },
                "block 1, SVD 4 (VIC 16)",
            ),
            (
                ModeSource::Y420Vdb {
                    block: 1,
                    index: 0,
                    vic: Vic::new(97),
                },
                "block 1, Y420 VDB entry 1 (VIC 97)",
            ),
            (
                ModeSource::DisplayId {
                    block: 1,
                    container: DisplayIdContainer::Section,
                    timing: DisplayIdTiming::TypeVIII,
                    index: 0,
                    code: Some(TimingCode::Vic(Vic::new(118))),
                },
                "block 1, DisplayID Type VIII timing 1 (VIC 118)",
            ),
            (
                ModeSource::DisplayId {
                    block: 1,
                    container: DisplayIdContainer::CtaDataBlock,
                    timing: DisplayIdTiming::TypeVII,
                    index: 0,
                    code: None,
                },
                "block 1, CTA data block DisplayID Type VII timing 1",
            ),
            (
                ModeSource::Table(TimingCode::Dmt(DmtId::new(0x52))),
                "table (DMT 0x52)",
            ),
            (
                ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(1))),
                "table (HDMI VIC 1)",
            ),
            (
                ModeSource::Extension {
                    block: 3,
                    tag: 0x70,
                    index: 2,
                },
                "block 3, extension tag 0x70, declaration 3",
            ),
        ];
        for (source, text) in cases {
            assert_eq!(source.to_string(), text);
        }
        // The top of each range: numbering past 255 does not wrap.
        let last = ModeSource::Dtd {
            block: 255,
            area: DtdArea::Descriptors,
            index: 255,
        };
        assert_eq!(last.to_string(), "block 255, DTD 256");
        assert_eq!(DmtId::new(0x100).to_string(), "DMT 0x100");
        assert_eq!(
            DisplayIdTiming::VesaTimings.to_string(),
            "VESA Timing Standard"
        );
    }

    #[test]
    fn table_lookups_set_table() {
        let mode = crate::cea861::vic_to_mode(16).unwrap();
        assert_eq!(mode.source.and_then(|s| s.vic()), Some(Vic::new(16)));
        let mode = crate::cea861::dmt_to_mode(0x52).unwrap();
        assert_eq!(
            mode.source,
            Some(ModeSource::Table(TimingCode::Dmt(DmtId::new(0x52))))
        );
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
