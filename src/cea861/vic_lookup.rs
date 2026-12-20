//! The lookup from a mode to the VIC that carries its timing: the types of its answer.
//!
//! This holds the caveats a match carries and the ways a lookup can fail; the match and the
//! lookup itself are beside it as they are written.

use core::fmt;

use crate::TimingFields;

/// One thing a match could not check, or found to differ, that its caller may want to know.
///
/// A caveat is not an error: the match stands. A caller gates on the caveats it cares about
/// by name, never on the set being empty, because a later version may raise a new one
/// (`#[non_exhaustive]`; adding a caveat is not a breaking change). A caveat carries no data
/// today; making one carry data would turn [`VicCaveats`] into a list, a breaking release.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VicCaveat {
    /// The mode's sync polarities differ from the VIC's, under `PolarityRule::Report`.
    PolarityDiffers,
    /// Polarity could not be compared, under `Report` or `Reject`: `sync` is `None`, or
    /// composite or analog (no vertical polarity). Such a mode is not rejected.
    PolarityUnchecked,
    /// The mode's interlace differs from the VIC's, under `InterlaceRule::Report`.
    InterlaceDiffers,
    /// The mode has borders, which were counted as blanking.
    BordersAsBlanking,
    /// The mode's vertical timing is a variant other than the table's (shortest) row.
    VerticalVariant,
    /// The VIC the mode carries is not the one returned: the timing is another VIC's, or the
    /// caller's chosen aspect picked the carried VIC's pair member.
    SourceVicDiffers,
    /// The returned VIC's own aspect is not the one stated (the chosen aspect, else
    /// `picture_aspect`), or the carried VIC's aspect contradicts it.
    AspectDiffers,
    /// VIC 1 was returned by `Vic1Fallback::AnyRoundedRate60` for a timing that is not VIC 1's.
    Vic1Fallback,
    /// The mode is a stereo timing (`stereo` set, or `type_ix_stereo` `Stereo`) and was
    /// matched as a 2D timing.
    StereoIgnored,
    /// The match is by the clock and the mode's stated `refresh_rate` is more than 0.5% from
    /// the rate matched; the clock decided.
    RateDisagrees,
    /// The mode is the unrepeated form of a pixel-repeated VIC, under
    /// `RepetitionRule::Implied`.
    PixelRepetitionImplied,
    /// The frame total could not be compared: no `v_blank`, or `FieldRule::Unknown`.
    VerticalTotalUnchecked,
    /// Only width, height, interlace and rate were compared: a carried VIC with no detailed
    /// timing, or `SourceVicRule::Trust`, which compares nothing. `PolarityUnchecked` is not
    /// raised with it.
    TimingUnchecked,
}

impl VicCaveat {
    /// Every caveat this version knows. Private: a list a caller could hold in an array type
    /// would break when it grows. [`VicCaveats::iter_caveats`] is the public way.
    const ALL: &'static [VicCaveat] = &[
        Self::PolarityDiffers,
        Self::PolarityUnchecked,
        Self::InterlaceDiffers,
        Self::BordersAsBlanking,
        Self::VerticalVariant,
        Self::SourceVicDiffers,
        Self::AspectDiffers,
        Self::Vic1Fallback,
        Self::StereoIgnored,
        Self::RateDisagrees,
        Self::PixelRepetitionImplied,
        Self::VerticalTotalUnchecked,
        Self::TimingUnchecked,
    ];

    /// The one flag of [`VicCaveats`] this caveat is.
    ///
    /// An exhaustive `match`, so a caveat added without a flag does not compile.
    pub const fn flag(self) -> VicCaveats {
        match self {
            Self::PolarityDiffers => VicCaveats::POLARITY_DIFFERS,
            Self::PolarityUnchecked => VicCaveats::POLARITY_UNCHECKED,
            Self::InterlaceDiffers => VicCaveats::INTERLACE_DIFFERS,
            Self::BordersAsBlanking => VicCaveats::BORDERS_AS_BLANKING,
            Self::VerticalVariant => VicCaveats::VERTICAL_VARIANT,
            Self::SourceVicDiffers => VicCaveats::SOURCE_VIC_DIFFERS,
            Self::AspectDiffers => VicCaveats::ASPECT_DIFFERS,
            Self::Vic1Fallback => VicCaveats::VIC1_FALLBACK,
            Self::StereoIgnored => VicCaveats::STEREO_IGNORED,
            Self::RateDisagrees => VicCaveats::RATE_DISAGREES,
            Self::PixelRepetitionImplied => VicCaveats::PIXEL_REPETITION_IMPLIED,
            Self::VerticalTotalUnchecked => VicCaveats::VERTICAL_TOTAL_UNCHECKED,
            Self::TimingUnchecked => VicCaveats::TIMING_UNCHECKED,
        }
    }
}

impl fmt::Display for VicCaveat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PolarityDiffers => "the sync polarities differ from the VIC's",
            Self::PolarityUnchecked => "the sync polarities could not be compared",
            Self::InterlaceDiffers => "the interlace differs from the VIC's",
            Self::BordersAsBlanking => "the borders were counted as blanking",
            Self::VerticalVariant => "the vertical timing is a variant of the VIC's",
            Self::SourceVicDiffers => "the VIC the mode carries is not the one returned",
            Self::AspectDiffers => "the VIC's own aspect is not the one stated",
            Self::Vic1Fallback => "VIC 1 was returned as a fallback for another timing",
            Self::StereoIgnored => "a stereo timing was matched as a 2D timing",
            Self::RateDisagrees => "the stated refresh rate disagrees with the matched clock",
            Self::PixelRepetitionImplied => "the unrepeated form of a pixel-repeated VIC",
            Self::VerticalTotalUnchecked => "the frame total could not be compared",
            Self::TimingUnchecked => "only the size, interlace and rate were compared",
        })
    }
}

/// What a mode lacked that a match needs. See [`NoVic::Undetermined`].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VicMissing {
    /// No blanking and no carried VIC.
    DetailedTiming,
    /// Blanking or sync without all the porches and sync widths, and no carried VIC.
    Porches,
    /// No pixel clock and no refresh rate.
    ClockAndRate,
    /// A check that reads the rate has none: `ClockTolerance::RoundedRate`, or the reduced
    /// check of a carried VIC.
    RefreshRate,
    /// An interlace reading its decoder assumed, so the frame total is not known.
    InterlaceReading,
}

impl fmt::Display for VicMissing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DetailedTiming => "a detailed timing (blanking) or a carried VIC",
            Self::Porches => "every porch and sync width",
            Self::ClockAndRate => "a pixel clock or a refresh rate",
            Self::RefreshRate => "a refresh rate",
            Self::InterlaceReading => "a settled interlace reading",
        })
    }
}

/// The VIC a mode came nearest to, and the compared fields in which it differs.
///
/// The nearest VIC is the one with the fewest differing fields, the lowest VIC on a tie
/// (a pair shares its timing, so the lower member).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NearMiss {
    /// The nearest VIC.
    pub vic: u8,
    /// The compared fields in which the mode differs from it.
    pub differs: TimingFields,
}

impl NearMiss {
    /// A near miss at `vic`, differing in `differs`.
    pub const fn new(vic: u8, differs: TimingFields) -> Self {
        Self { vic, differs }
    }
}

/// Why a mode has no VIC.
///
/// Distinct variants because the caller does different things: an unusable mode is repaired
/// or dropped, a timing that is nobody's is sent as VIC 0, a carried VIC that disagrees with
/// the timing is a sink or decoder fault to report.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoVic {
    /// The timing is no VIC's. `nearest` says how near it came.
    NotACtaTiming {
        /// The VIC that differs in the fewest compared fields, and those fields.
        nearest: NearMiss,
    },
    /// The mode lacks what a match needs.
    Undetermined {
        /// What is lacking.
        missing: VicMissing,
    },
    /// The mode says it is VIC `vic` (or that VIC's HDMI_VIC), and its timing is no VIC's;
    /// without a detailed timing, its width, height, scan or rate differ from `vic`'s.
    SourceVicMismatch {
        /// The VIC the mode carries.
        vic: u8,
        /// The fields in which the mode differs from that VIC.
        differs: TimingFields,
    },
    /// The timing is VIC `vic`'s, and the mode's `picture_aspect` is neither its nor its
    /// pair's, under `AspectRule::Strict`.
    AspectMismatch {
        /// The VIC whose timing the mode has.
        vic: u8,
    },
}

impl fmt::Display for NoVic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotACtaTiming { nearest } => write!(
                f,
                "the timing is no VIC's (nearest: VIC {}, differing in {})",
                nearest.vic, nearest.differs
            ),
            Self::Undetermined { missing } => {
                write!(f, "the mode lacks what a VIC match needs: {missing}")
            }
            Self::SourceVicMismatch { vic, differs } => {
                write!(f, "the mode says it is VIC {vic}, but differs in {differs}")
            }
            Self::AspectMismatch { vic } => write!(
                f,
                "the timing is VIC {vic}'s, but the stated aspect is neither its nor its pair's"
            ),
        }
    }
}

impl core::error::Error for NoVic {}

bitflags::bitflags! {
    /// The caveats a match carries: a set of [`VicCaveat`]s, `Copy` and without allocation.
    ///
    /// A `u32`, so a caveat added later gets a flag of its own without changing the type:
    /// thirteen bits are in use. [`iter_caveats`][Self::iter_caveats] yields the [`VicCaveat`]s in the set (`iter` is
    /// `bitflags`' own, which yields the set's flags).
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct VicCaveats: u32 {
        /// [`VicCaveat::PolarityDiffers`].
        const POLARITY_DIFFERS = 1 << 0;
        /// [`VicCaveat::PolarityUnchecked`].
        const POLARITY_UNCHECKED = 1 << 1;
        /// [`VicCaveat::InterlaceDiffers`].
        const INTERLACE_DIFFERS = 1 << 2;
        /// [`VicCaveat::BordersAsBlanking`].
        const BORDERS_AS_BLANKING = 1 << 3;
        /// [`VicCaveat::VerticalVariant`].
        const VERTICAL_VARIANT = 1 << 4;
        /// [`VicCaveat::SourceVicDiffers`].
        const SOURCE_VIC_DIFFERS = 1 << 5;
        /// [`VicCaveat::AspectDiffers`].
        const ASPECT_DIFFERS = 1 << 6;
        /// [`VicCaveat::Vic1Fallback`].
        const VIC1_FALLBACK = 1 << 7;
        /// [`VicCaveat::StereoIgnored`].
        const STEREO_IGNORED = 1 << 8;
        /// [`VicCaveat::RateDisagrees`].
        const RATE_DISAGREES = 1 << 9;
        /// [`VicCaveat::PixelRepetitionImplied`].
        const PIXEL_REPETITION_IMPLIED = 1 << 10;
        /// [`VicCaveat::VerticalTotalUnchecked`].
        const VERTICAL_TOTAL_UNCHECKED = 1 << 11;
        /// [`VicCaveat::TimingUnchecked`].
        const TIMING_UNCHECKED = 1 << 12;
    }
}

impl VicCaveats {
    /// Whether the set holds `caveat`.
    pub const fn has(self, caveat: VicCaveat) -> bool {
        self.contains(caveat.flag())
    }

    /// The caveats in the set, in the order of their flags.
    pub fn iter_caveats(self) -> impl Iterator<Item = VicCaveat> {
        VicCaveat::ALL.iter().copied().filter(move |c| self.has(*c))
    }
}

impl From<VicCaveat> for VicCaveats {
    fn from(caveat: VicCaveat) -> Self {
        caveat.flag()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_caveat_round_trips_through_the_set_and_its_display() {
        let mut seen = VicCaveats::empty();
        let mut messages = std::collections::BTreeSet::new();
        for &caveat in VicCaveat::ALL {
            let flag = caveat.flag();
            assert_eq!(flag.bits().count_ones(), 1, "{caveat:?} is one flag");
            assert!(!seen.intersects(flag), "{caveat:?} shares a flag");
            seen |= flag;
            assert!(VicCaveats::from(caveat).has(caveat));
            assert_eq!(flag.iter_caveats().collect::<std::vec::Vec<_>>(), [caveat]);
            assert!(
                messages.insert(std::format!("{caveat}")),
                "{caveat:?} repeats a message"
            );
        }
        // Every flag the set defines belongs to a listed caveat, and the other way round.
        assert_eq!(seen, VicCaveats::all());
        assert_eq!(VicCaveat::ALL.len(), 13);
    }

    #[test]
    fn a_set_lists_its_caveats_in_flag_order() {
        let set = VicCaveats::TIMING_UNCHECKED | VicCaveats::POLARITY_DIFFERS;
        let listed: std::vec::Vec<_> = set.iter_caveats().collect();
        assert_eq!(
            listed,
            [VicCaveat::PolarityDiffers, VicCaveat::TimingUnchecked]
        );
        assert_eq!(VicCaveats::empty().iter_caveats().count(), 0);
        assert_eq!(VicCaveats::default(), VicCaveats::empty());
    }

    #[test]
    fn timing_fields_display_lists_the_names_in_flag_order() {
        assert_eq!(std::format!("{}", TimingFields::empty()), "none");
        assert_eq!(std::format!("{}", TimingFields::WIDTH), "width");
        let set = TimingFields::V_FRONT_PORCH | TimingFields::WIDTH | TimingFields::H_BLANK;
        assert_eq!(std::format!("{set}"), "width, v front porch, h blank");
    }

    #[test]
    fn a_miss_says_its_nearest_vic_and_the_fields() {
        let miss = NoVic::NotACtaTiming {
            nearest: NearMiss::new(16, TimingFields::V_FRONT_PORCH | TimingFields::V_BLANK),
        };
        assert_eq!(
            std::format!("{miss}"),
            "the timing is no VIC's (nearest: VIC 16, differing in v front porch, v blank)"
        );
    }

    #[test]
    fn each_no_vic_has_its_own_message() {
        let all = [
            NoVic::Undetermined {
                missing: VicMissing::ClockAndRate,
            },
            NoVic::SourceVicMismatch {
                vic: 4,
                differs: TimingFields::WIDTH | TimingFields::HEIGHT,
            },
            NoVic::AspectMismatch { vic: 16 },
        ];
        let messages: std::vec::Vec<_> = all.iter().map(|e| std::format!("{e}")).collect();
        assert_eq!(
            messages,
            [
                "the mode lacks what a VIC match needs: a pixel clock or a refresh rate",
                "the mode says it is VIC 4, but differs in width, height",
                "the timing is VIC 16's, but the stated aspect is neither its nor its pair's",
            ]
        );
        let _: &dyn core::error::Error = &all[0];
    }
}
