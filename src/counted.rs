//! A list whose room depends on the build: any number of entries with `alloc`, none without,
//! where what it is given is counted instead. The type that holds one has the same fields,
//! methods and serialized form in every build.

#[cfg(not(any(feature = "alloc", feature = "std")))]
use core::marker::PhantomData;

#[cfg(any(feature = "alloc", feature = "std"))]
use crate::prelude::Vec;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CountedList<T> {
    #[cfg(any(feature = "alloc", feature = "std"))]
    items: Vec<T>,
    // Gives the list without storage the auto traits of the one with it.
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    items: PhantomData<T>,
    dropped: u16,
}

impl<T> CountedList<T> {
    pub(crate) const fn new() -> Self {
        Self {
            #[cfg(any(feature = "alloc", feature = "std"))]
            items: Vec::new(),
            #[cfg(not(any(feature = "alloc", feature = "std")))]
            items: PhantomData,
            dropped: 0,
        }
    }

    /// Stores `item`, or without `alloc` counts it as dropped.
    pub(crate) fn push(&mut self, item: T) {
        #[cfg(any(feature = "alloc", feature = "std"))]
        self.items.push(item);
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            drop(item);
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    pub(crate) fn as_slice(&self) -> &[T] {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            &self.items
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            &[]
        }
    }

    pub(crate) fn dropped(&self) -> u16 {
        self.dropped
    }

    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            &mut self.items
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            &mut []
        }
    }

    /// Replaces the stored entries. The count is left as it is.
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn set(&mut self, items: Vec<T>) {
        self.items = items;
    }

    /// Takes the stored entries out. The count is left as it is.
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn take(&mut self) -> Vec<T> {
        core::mem::take(&mut self.items)
    }
}

impl<T> Default for CountedList<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// As a slice prints, with the count after it where something was dropped.
impl<T: core::fmt::Debug> core::fmt::Debug for CountedList<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_slice(), f)?;
        if self.dropped > 0 {
            write!(f, " ({} dropped)", self.dropped)?;
        }
        Ok(())
    }
}

/// The stored entries as a sequence, as a `Vec` is written. The count is not written.
#[cfg(feature = "serde")]
impl<T: serde::Serialize> serde::Serialize for CountedList<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.as_slice())
    }
}

/// Every entry is read as a `T`, in a build without room for it too: there it is counted.
/// A positional format can only be read that way.
#[cfg(feature = "serde")]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for CountedList<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<T>(core::marker::PhantomData<T>);

        impl<'de, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for Entries<T> {
            type Value = CountedList<T>;

            fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str("a sequence")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = CountedList::new();
                while let Some(item) = seq.next_element()? {
                    list.push(item);
                }
                Ok(list)
            }
        }

        deserializer.deserialize_seq(Entries(core::marker::PhantomData))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> CountedList<u8> {
        let mut list = CountedList::new();
        list.push(7);
        list.push(9);
        list
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn with_alloc_every_entry_is_stored() {
        let list = two();
        assert_eq!(list.as_slice(), [7, 9]);
        assert_eq!(list.dropped(), 0);
    }

    #[test]
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    fn without_alloc_every_entry_is_counted() {
        let mut list = two();
        assert!(list.as_slice().is_empty());
        assert_eq!(list.dropped(), 2);
        list.dropped = u16::MAX;
        list.push(1);
        assert_eq!(list.dropped(), u16::MAX);
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn prints_as_a_slice() {
        use crate::alloc::format;
        assert_eq!(format!("{:?}", two()), "[7, 9]");
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn lists_with_different_entries_are_not_equal() {
        let mut other = two();
        other.as_mut_slice().reverse();
        assert_ne!(two(), other);
    }

    #[test]
    fn lists_that_dropped_different_numbers_are_not_equal() {
        let mut other = two();
        assert_eq!(two(), other);
        other.dropped += 1;
        assert_ne!(two(), other);
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn entries_are_changed_replaced_and_taken() {
        use crate::alloc::vec;
        let mut list = two();
        list.as_mut_slice().reverse();
        assert_eq!(list.as_slice(), [9, 7]);
        list.dropped = 4;
        list.set(vec![1]);
        assert_eq!(list.as_slice(), [1]);
        assert_eq!(list.take(), [1]);
        assert!(list.as_slice().is_empty());
        assert_eq!(list.dropped(), 4);
    }

    #[test]
    fn prints_what_was_dropped() {
        use core::fmt::Write;
        let mut list = CountedList::<u8>::new();
        list.dropped = 3;
        let mut out = Buffer::default();
        write!(out, "{list:?}").unwrap();
        assert_eq!(&out.bytes[..out.len], b"[] (3 dropped)");
    }

    /// A place to print into without `alloc`.
    #[derive(Default)]
    struct Buffer {
        bytes: [u8; 32],
        len: usize,
    }

    impl core::fmt::Write for Buffer {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let end = self.len + s.len();
            self.bytes
                .get_mut(self.len..end)
                .ok_or(core::fmt::Error)?
                .copy_from_slice(s.as_bytes());
            self.len = end;
            Ok(())
        }
    }

    #[test]
    #[cfg(feature = "serde")]
    fn anything_but_a_sequence_is_refused_by_name() {
        use serde_test::{Token, assert_de_tokens_error};
        assert_de_tokens_error::<CountedList<u8>>(
            &[Token::U8(7)],
            "invalid type: integer `7`, expected a sequence",
        );
    }

    #[test]
    #[cfg(all(feature = "serde", any(feature = "alloc", feature = "std")))]
    fn is_written_and_read_as_a_sequence() {
        use serde_test::{Token, assert_tokens};
        assert_tokens(
            &two(),
            &[
                Token::Seq { len: Some(2) },
                Token::U8(7),
                Token::U8(9),
                Token::SeqEnd,
            ],
        );
    }

    #[test]
    #[cfg(all(feature = "serde", not(any(feature = "alloc", feature = "std"))))]
    fn without_alloc_entries_read_are_counted_and_none_is_written() {
        use serde_test::{Token, assert_de_tokens, assert_ser_tokens};
        assert_de_tokens(
            &two(),
            &[
                Token::Seq { len: Some(2) },
                Token::U8(7),
                Token::U8(9),
                Token::SeqEnd,
            ],
        );
        assert_ser_tokens(&two(), &[Token::Seq { len: Some(0) }, Token::SeqEnd]);
    }
}
