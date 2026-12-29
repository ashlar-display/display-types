//! The storage of the DisplayID transfer characteristic: its type exists only with `alloc`,
//! and the field is there in every build.

#[cfg(any(feature = "alloc", feature = "std"))]
use crate::transfer::DisplayIdTransferCharacteristic;

/// With `alloc`, the characteristic if there is one. Without it, only whether one was given
/// and could not be kept.
#[derive(Clone, Default)]
pub(crate) struct TransferSlot {
    #[cfg(any(feature = "alloc", feature = "std"))]
    value: Option<DisplayIdTransferCharacteristic>,
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    dropped: bool,
}

impl TransferSlot {
    pub(crate) fn dropped(&self) -> bool {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            false
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            self.dropped
        }
    }

    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn get(&self) -> Option<&DisplayIdTransferCharacteristic> {
        self.value.as_ref()
    }

    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn set(&mut self, value: Option<DisplayIdTransferCharacteristic>) {
        self.value = value;
    }
}

impl core::fmt::Debug for TransferSlot {
    /// As the `Option` it stands for, saying so when there was something to keep.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            core::fmt::Debug::fmt(&self.value, f)
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            f.write_str(if self.dropped {
                "None (one dropped)"
            } else {
                "None"
            })
        }
    }
}

/// Written as the `Option` it stands for, none without `alloc`.
#[cfg(feature = "serde")]
impl serde::Serialize for TransferSlot {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            self.value.serialize(serializer)
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            serializer.serialize_none()
        }
    }
}

/// Without `alloc`, a characteristic in a self-describing format is skipped and remembered.
/// A positional format cannot skip a type the build does not have: the load is an error.
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for TransferSlot {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            Ok(Self {
                value: serde::Deserialize::deserialize(deserializer)?,
            })
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            let given: Option<serde::de::IgnoredAny> =
                serde::Deserialize::deserialize(deserializer)?;
            Ok(Self {
                dropped: given.is_some(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn prints_as_the_option_it_stands_for() {
        use crate::alloc::format;
        use crate::transfer::{TransferCurve, TransferPointEncoding};
        let mut slot = TransferSlot::default();
        assert_eq!(format!("{slot:?}"), "None");
        let curve = TransferCurve::Luminance(crate::prelude::Vec::new());
        let given = DisplayIdTransferCharacteristic::new(TransferPointEncoding::Bits8, curve);
        slot.set(Some(given.clone()));
        assert_eq!(format!("{slot:?}"), format!("{:?}", Some(given)));
    }

    #[test]
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    fn prints_that_one_was_dropped() {
        use core::fmt::Write;
        struct Buffer([u8; 32], usize);
        impl Write for Buffer {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let end = self.1 + s.len();
                let room = self.0.get_mut(self.1..end).ok_or(core::fmt::Error)?;
                room.copy_from_slice(s.as_bytes());
                self.1 = end;
                Ok(())
            }
        }
        for (dropped, text) in [(false, "None"), (true, "None (one dropped)")] {
            let mut buffer = Buffer([0; 32], 0);
            write!(buffer, "{:?}", TransferSlot { dropped }).unwrap();
            assert_eq!(&buffer.0[..buffer.1], text.as_bytes());
        }
    }

    #[test]
    #[cfg(feature = "serde")]
    fn an_empty_slot_is_written_as_none() {
        use serde_test::{Token, assert_ser_tokens};
        assert_ser_tokens(&TransferSlot::default(), &[Token::None]);
    }

    #[test]
    #[cfg(feature = "serde")]
    fn null_is_nothing_given() {
        let slot: TransferSlot = serde_json::from_str("null").unwrap();
        assert!(!slot.dropped());
        #[cfg(any(feature = "alloc", feature = "std"))]
        assert!(slot.get().is_none());
    }

    #[test]
    #[cfg(feature = "serde")]
    fn a_characteristic_is_kept_or_remembered() {
        let json = r#"{"encoding":"Bits8","curve":{"Luminance":[0.0,1.0]}}"#;
        let slot: TransferSlot = serde_json::from_str(json).unwrap();
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            assert!(!slot.dropped());
            assert_eq!(serde_json::to_string(&slot).unwrap(), json);
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            assert!(slot.dropped());
        }
    }
}
