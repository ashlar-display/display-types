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
