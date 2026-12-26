//! A set of VICs in fixed storage, in every build.

use core::fmt;

use super::SvdByte;

/// A set of Video Identification Codes: 32 bytes, no allocation.
///
/// For the lists of VICs a sink declares, where only membership counts: which formats it takes
/// in YCbCr 4:2:0, for example. The order of a list and its native flags are not kept.
///
/// It holds only codes that can be a VIC, 1 to 127 and 193 to 253 (see [`SvdByte`]). The lists
/// of `Cea861Capabilities` (a type of the `alloc` builds) keep reserved bytes too, and
/// collecting such a list leaves them out:
///
/// ```
/// use display_types::cea861::VicSet;
///
/// let listed: [(u8, bool); 3] = [(16, true), (0, false), (97, false)];
/// let set: VicSet = listed.iter().map(|&(vic, _native)| vic).collect();
/// assert!(set.contains(97));
/// assert_eq!(set.len(), 2);
/// ```
///
/// **It takes VICs, not descriptor bytes.** In a Short Video Descriptor, a VIC from 1 to 64 that
/// is marked native has 128 added: byte 144 is VIC 16. Given as it stands, such a byte is no VIC
/// and is left out, so a caller that reads a data block itself decodes each byte first:
///
/// ```
/// use display_types::cea861::{SvdByte, VicSet};
///
/// let bytes = [144, 4];
/// let set: VicSet = bytes
///     .into_iter()
///     .filter_map(|byte| match SvdByte::from_byte(byte) {
///         SvdByte::Vic { vic, .. } => Some(vic),
///         SvdByte::Reserved(_) => None,
///     })
///     .collect();
/// assert!(set.contains(16) && set.contains(4));
/// ```
///
/// Whether a code names a timing is [`vic_to_mode`][crate::cea861::vic_to_mode]'s question.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VicSet([u8; VicSet::BYTES]);

impl VicSet {
    /// One bit for each value of a byte.
    const BYTES: usize = 32;

    /// The empty set.
    #[must_use]
    pub const fn new() -> Self {
        Self([0; Self::BYTES])
    }

    /// The byte that holds `code`'s bit, and the bit.
    const fn position(code: u8) -> (usize, u8) {
        ((code / 8) as usize, 1 << (code % 8))
    }

    /// Whether `code` can be a VIC.
    const fn is_vic(code: u8) -> bool {
        matches!(SvdByte::from_byte(code), SvdByte::Vic { native: false, .. })
    }

    /// Adds `vic`, returning whether the set now holds it. So a VIC it already held gives
    /// `true`, where the standard library's `HashSet::insert` gives `false`.
    ///
    /// `false` for a code that cannot be a VIC, which is not stored: 0, 128 to 192, 254 and
    /// 255. A descriptor byte from 129 to 192 is a VIC with the native indicator, which
    /// [`SvdByte::from_byte`] takes apart first.
    pub const fn insert(&mut self, vic: u8) -> bool {
        if !Self::is_vic(vic) {
            return false;
        }
        let (byte, bit) = Self::position(vic);
        self.0[byte] |= bit;
        true
    }

    /// Whether the set holds `vic`.
    #[must_use]
    pub const fn contains(&self, vic: u8) -> bool {
        let (byte, bit) = Self::position(vic);
        self.0[byte] & bit != 0
    }

    /// The VICs in the set, in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        (0..=u8::MAX).filter(|&vic| self.contains(vic))
    }

    /// How many VICs the set holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Whether the set holds no VIC.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::new()
    }
}

impl FromIterator<u8> for VicSet {
    /// The VICs among `codes`; a code that cannot be one is left out, as by
    /// [`insert`][VicSet::insert]. `codes` are VICs, not descriptor bytes (see [`VicSet`]).
    fn from_iter<I: IntoIterator<Item = u8>>(codes: I) -> Self {
        let mut set = Self::new();
        for code in codes {
            set.insert(code);
        }
        set
    }
}

impl fmt::Debug for VicSet {
    /// The VICs, not the bytes: `{16, 97}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

#[cfg(feature = "serde")]
mod wire {
    //! The wire form is the list of VICs in ascending order. Written by hand so that a dump
    //! shows VICs and not bits, without a `Vec`, so that it builds without `alloc`.

    use core::fmt;

    use serde::de::{self, SeqAccess, Visitor};
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::VicSet;

    impl Serialize for VicSet {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut seq = serializer.serialize_seq(Some(self.len()))?;
            for vic in self.iter() {
                seq.serialize_element(&vic)?;
            }
            seq.end()
        }
    }

    impl<'de> Deserialize<'de> for VicSet {
        /// Takes the VICs in any order. A code that cannot be a VIC is an error, not left out:
        /// no set was written with one.
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct V;

            impl<'de> Visitor<'de> for V {
                type Value = VicSet;

                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("a list of VICs")
                }

                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<VicSet, A::Error> {
                    let mut set = VicSet::new();
                    while let Some(vic) = seq.next_element::<u8>()? {
                        if !set.insert(vic) {
                            return Err(de::Error::custom(format_args!("{vic} is not a VIC")));
                        }
                    }
                    Ok(set)
                }
            }

            deserializer.deserialize_seq(V)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_every_vic_and_no_other_code() {
        for code in 0..=u8::MAX {
            let vic = matches!(code, 1..=127 | 193..=253);
            let mut set = VicSet::new();
            assert_eq!(set.insert(code), vic, "{code}");
            assert_eq!(set.insert(code), vic, "{code} again");
            for other in 0..=u8::MAX {
                assert_eq!(set.contains(other), vic && other == code, "{code}, {other}");
            }
        }
    }

    #[test]
    fn it_lists_its_vics_once_and_in_order() {
        let set: VicSet = [219, 16, 1, 16, 0, 253, 193, 144, 127]
            .into_iter()
            .collect();
        assert!(set.iter().eq([1, 16, 127, 193, 219, 253]));
        assert_eq!(set.len(), 6);
        assert!(!set.is_empty());
    }

    #[test]
    fn a_new_set_is_empty() {
        const EMPTY: VicSet = VicSet::new();
        assert!(EMPTY.is_empty());
        assert_eq!((EMPTY.len(), EMPTY), (0, VicSet::default()));
    }

    #[test]
    fn it_is_thirty_two_bytes() {
        assert_eq!(core::mem::size_of::<VicSet>(), 32);
    }

    #[cfg(feature = "std")]
    #[test]
    fn debug_shows_the_vics() {
        let set: VicSet = [97, 16].into_iter().collect();
        assert_eq!(std::format!("{set:?}"), "{16, 97}");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn it_serializes_as_a_list_of_vics() {
        let set: VicSet = [97, 16].into_iter().collect();
        assert_eq!(serde_json::to_string(&set).unwrap(), "[16,97]");
        assert_eq!(serde_json::from_str::<VicSet>("[97,16]").unwrap(), set);
        assert!(serde_json::from_str::<VicSet>("[]").unwrap().is_empty());
        for not_a_vic in ["[0]", "[16,128]", "[192]", "[254]", "[256]"] {
            assert!(serde_json::from_str::<VicSet>(not_a_vic).is_err());
        }
    }

    /// A binary format writes the declared length before the list; JSON does not show it.
    #[cfg(feature = "serde")]
    #[test]
    fn it_declares_how_many_vics_follow() {
        use serde_test::{Token, assert_tokens};

        let set: VicSet = [97, 16].into_iter().collect();
        assert_tokens(
            &set,
            &[
                Token::Seq { len: Some(2) },
                Token::U8(16),
                Token::U8(97),
                Token::SeqEnd,
            ],
        );
    }

    #[cfg(all(feature = "serde", feature = "std"))]
    #[test]
    fn a_refusal_says_what_is_wrong() {
        let error = serde_json::from_str::<VicSet>("16").unwrap_err();
        assert!(std::format!("{error}").contains("a list of VICs"));
        let error = serde_json::from_str::<VicSet>("[16,128]").unwrap_err();
        assert!(std::format!("{error}").contains("128 is not a VIC"));
    }
}
