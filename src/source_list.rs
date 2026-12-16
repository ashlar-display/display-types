//! A short fixed-capacity list of [`ModeSource`]s, for facts about declarations that must
//! be recorded in every build, `alloc` or not.

use crate::ModeSource;

/// The sort key of a source's block: `None` (a table lookup, no EDID block) after every
/// block.
const fn block_key(source: &ModeSource) -> u16 {
    match source.block() {
        Some(block) => block as u16,
        None => u16::MAX,
    }
}

/// How many [`ModeSource`]s a decoder records for the DisplayID timings a sink marks
/// preferred.
///
/// Eight is four times the most any of 167 real EDIDs declares (two: tiled and multi-rate
/// panels), and DisplayID lets a display mark several timings preferred, so the list has
/// room before the overflow count is needed.
pub const DISPLAYID_PREFERRED_CAPACITY: usize = 8;

/// Up to `N` [`ModeSource`]s in address order, with the number that did not fit.
///
/// Available in every build: the storage is an array, no allocation. [`push`][Self::push]
/// keeps the list ordered by the source's EDID block ([`ModeSource::block`]), stably (a
/// source goes after every entry of the same block), with a source that has no block last.
/// When the list is full the entry that sorts last is dropped and counted in
/// [`dropped`][Self::dropped]; the count saturates at 65,535.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceList<const N: usize> {
    sources: [Option<ModeSource>; N],
    len: u8,
    dropped: u16,
}

impl<const N: usize> SourceList<N> {
    /// The capacity must fit the `u8` length.
    const CAPACITY_FITS: () = assert!(N <= u8::MAX as usize, "SourceList capacity is at most 255");

    /// An empty list.
    pub const fn new() -> Self {
        let () = Self::CAPACITY_FITS;
        Self {
            sources: [None; N],
            len: 0,
            dropped: 0,
        }
    }

    /// Adds `source` in order, returning whether it is stored.
    ///
    /// When the list is full the entry that then sorts last is dropped and counted: the new
    /// one if it ties with the last or sorts after it (then `false`), otherwise the old last
    /// (then `true`).
    pub fn push(&mut self, source: ModeSource) -> bool {
        let len = usize::from(self.len);
        let key = block_key(&source);
        let mut at = 0;
        while at < len {
            match &self.sources[at] {
                Some(held) if block_key(held) <= key => at += 1,
                _ => break,
            }
        }
        if at >= N {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        let end = if len == N {
            self.dropped = self.dropped.saturating_add(1);
            N - 1
        } else {
            self.len += 1;
            len
        };
        let mut i = end;
        while i > at {
            self.sources[i] = self.sources[i - 1];
            i -= 1;
        }
        self.sources[at] = Some(source);
        true
    }

    /// The stored sources, in order.
    pub fn iter(&self) -> impl Iterator<Item = &ModeSource> + '_ {
        self.sources[..usize::from(self.len)].iter().flatten()
    }

    /// How many sources are stored.
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether no source is stored (some may still have been [dropped][Self::dropped]).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether `source` is stored.
    pub fn contains(&self, source: &ModeSource) -> bool {
        self.iter().any(|held| held == source)
    }

    /// How many sources did not fit, and so are not stored.
    pub const fn dropped(&self) -> u16 {
        self.dropped
    }
}

impl<const N: usize> Default for SourceList<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "serde")]
mod wire {
    //! The wire form `{ "sources": [..], "dropped": n }`, the stored entries only. Written by
    //! hand because derive cannot fill an `[_; N]` for a generic `N`, and without a `Vec`
    //! so it builds without `alloc`.

    use super::SourceList;
    use crate::ModeSource;
    use core::fmt;
    use serde::de::{self, SeqAccess, Visitor};
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    struct Sources<'a, const N: usize>(&'a SourceList<N>);

    impl<const N: usize> Serialize for Sources<'_, N> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
            for source in self.0.iter() {
                seq.serialize_element(source)?;
            }
            seq.end()
        }
    }

    #[derive(Serialize)]
    #[serde(rename = "SourceList")]
    struct Out<'a, const N: usize> {
        sources: Sources<'a, N>,
        dropped: u16,
    }

    impl<const N: usize> Serialize for SourceList<N> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            Out {
                sources: Sources(self),
                dropped: self.dropped,
            }
            .serialize(serializer)
        }
    }

    /// The stored entries as read, which must already be in address order, as
    /// [`push`][SourceList::push] keeps them: an out-of-order list is an error, not
    /// re-sorted, so a damaged or hand-edited dump is not silently repaired.
    struct Stored<const N: usize>(SourceList<N>);

    impl<'de, const N: usize> Deserialize<'de> for Stored<N> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct V<const N: usize>;

            impl<'de, const N: usize> Visitor<'de> for V<N> {
                type Value = Stored<N>;

                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "a list of at most {N} mode sources")
                }

                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Stored<N>, A::Error> {
                    let mut list = SourceList::<N>::new();
                    while let Some(source) = seq.next_element::<ModeSource>()? {
                        if usize::from(list.len) == N {
                            return Err(de::Error::custom(format_args!(
                                "more than {N} mode sources in a list of capacity {N}"
                            )));
                        }
                        let previous = list.sources[..usize::from(list.len)]
                            .last()
                            .and_then(Option::as_ref);
                        if previous.is_some_and(|previous| {
                            super::block_key(previous) > super::block_key(&source)
                        }) {
                            return Err(de::Error::custom(
                                "mode sources are not in address order (by EDID block, a source with no block last)",
                            ));
                        }
                        list.sources[usize::from(list.len)] = Some(source);
                        list.len += 1;
                    }
                    Ok(Stored(list))
                }
            }

            deserializer.deserialize_seq(V::<N>)
        }
    }

    #[derive(Deserialize)]
    #[serde(rename = "SourceList")]
    struct In<const N: usize> {
        sources: Stored<N>,
        #[serde(default)]
        dropped: u16,
    }

    impl<'de, const N: usize> Deserialize<'de> for SourceList<N> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            let In { sources, dropped } = In::<N>::deserialize(deserializer)?;
            Ok(Self {
                dropped,
                ..sources.0
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TimingCode, Vic};

    /// A source in EDID block `block`; `index` tells entries of one block apart.
    fn at(block: u8, index: u8) -> ModeSource {
        ModeSource::Svd {
            block,
            index,
            vic: Vic::new(16),
        }
    }

    fn tableless() -> ModeSource {
        ModeSource::Table(TimingCode::Vic(Vic::new(16)))
    }

    fn stored<const N: usize>(list: &SourceList<N>) -> &[Option<ModeSource>] {
        &list.sources[..list.len()]
    }

    #[test]
    fn a_later_block_pushed_first_ends_up_last() {
        let mut list = SourceList::<4>::new();
        assert!(list.push(at(2, 0)));
        assert!(list.push(at(1, 0)));
        assert_eq!(stored(&list), [Some(at(1, 0)), Some(at(2, 0))]);
    }

    #[test]
    fn one_block_keeps_the_order_pushed() {
        let mut list = SourceList::<4>::new();
        list.push(at(1, 1));
        list.push(at(1, 0));
        list.push(at(0, 5));
        assert_eq!(
            stored(&list),
            [Some(at(0, 5)), Some(at(1, 1)), Some(at(1, 0))]
        );
    }

    #[test]
    fn a_source_without_a_block_sorts_after_every_block() {
        let mut list = SourceList::<4>::new();
        list.push(tableless());
        list.push(at(200, 0));
        assert_eq!(stored(&list), [Some(at(200, 0)), Some(tableless())]);
    }

    #[test]
    fn a_full_list_drops_and_counts_the_one_that_sorts_last() {
        let mut list = SourceList::<2>::new();
        assert!(list.push(at(1, 0)));
        assert!(list.push(at(2, 0)));
        // Ties with the last: the new one goes.
        assert!(!list.push(at(2, 1)));
        assert_eq!(
            (stored(&list), list.dropped()),
            (&[Some(at(1, 0)), Some(at(2, 0))][..], 1)
        );
        // Sorts before the last: the old last goes.
        assert!(list.push(at(0, 0)));
        assert_eq!(
            (stored(&list), list.dropped()),
            (&[Some(at(0, 0)), Some(at(1, 0))][..], 2)
        );
    }

    #[test]
    fn dropped_saturates() {
        let mut list = SourceList::<1>::new();
        list.push(at(0, 0));
        list.dropped = u16::MAX;
        assert!(!list.push(at(1, 0)));
        assert_eq!(list.dropped(), u16::MAX);
    }

    #[test]
    fn a_list_of_none_drops_everything() {
        let mut list = SourceList::<0>::new();
        assert!(!list.push(at(0, 0)));
        assert!(list.is_empty());
        assert_eq!((list.len(), list.dropped()), (0, 1));
    }

    #[test]
    fn contains_finds_stored_sources_only() {
        let mut list = SourceList::<1>::new();
        list.push(at(0, 0));
        list.push(at(1, 0));
        assert!(list.contains(&at(0, 0)));
        assert!(!list.contains(&at(1, 0)));
        assert_eq!(SourceList::<3>::default(), SourceList::new());
    }

    #[cfg(feature = "serde")]
    mod wire {
        use super::*;

        #[test]
        fn round_trips_with_the_count() {
            let mut list = SourceList::<2>::new();
            list.push(at(1, 0));
            list.push(at(0, 0));
            list.push(at(3, 0));
            let json = serde_json::to_value(list).unwrap();
            assert_eq!(json["dropped"], 1);
            assert_eq!(json["sources"].as_array().unwrap().len(), 2);
            let back: SourceList<2> = serde_json::from_value(json).unwrap();
            assert_eq!(back, list);
        }

        #[test]
        fn dropped_defaults_to_zero() {
            let back: SourceList<2> = serde_json::from_str(r#"{"sources":[]}"#).unwrap();
            assert_eq!(back, SourceList::new());
        }

        /// A dump out of address order is an error, not re-sorted; ties (same block) and a
        /// source with no block last are in order.
        #[test]
        fn an_out_of_order_list_is_an_error() {
            let json = |sources: &[ModeSource]| {
                serde_json::to_string(&serde_json::json!({ "sources": sources })).unwrap()
            };
            let parse =
                |sources: &[ModeSource]| serde_json::from_str::<SourceList<4>>(&json(sources));
            assert!(parse(&[at(1, 0), at(0, 0)]).is_err());
            assert!(parse(&[at(0, 0), tableless(), at(1, 0)]).is_err());
            assert!(
                parse(&[at(2, 0), at(1, 0)]).unwrap_err().is_data(),
                "data, not syntax"
            );

            assert!(
                parse(&[at(0, 0), at(1, 1), at(1, 0), tableless()]).is_ok(),
                "a tie keeps push order"
            );
            assert!(
                parse(&[at(0, 0), at(0, 0)]).is_ok(),
                "duplicates are allowed, as push allows them"
            );
            assert!(parse(&[]).is_ok());
        }

        #[test]
        fn more_sources_than_the_capacity_is_an_error() {
            let mut one = SourceList::<2>::new();
            one.push(at(0, 0));
            one.push(at(1, 0));
            let json = serde_json::to_string(&one).unwrap();
            assert!(serde_json::from_str::<SourceList<1>>(&json).is_err());
            assert!(serde_json::from_str::<SourceList<2>>(&json).is_ok());
        }
    }
}
