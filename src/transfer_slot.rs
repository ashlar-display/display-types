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

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;

    #[test]
    fn an_empty_slot_is_written_as_none() {
        use serde_test::{Token, assert_ser_tokens};
        assert_ser_tokens(&TransferSlot::default(), &[Token::None]);
    }

    #[test]
    fn null_is_nothing_given() {
        let slot: TransferSlot = serde_json::from_str("null").unwrap();
        assert!(!slot.dropped());
        #[cfg(any(feature = "alloc", feature = "std"))]
        assert!(slot.get().is_none());
    }

    #[test]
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
