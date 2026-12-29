//! The settings of the mode-to-VIC lookup, one enum each.
//!
//! Each setting is a place where the public implementations that look a VIC up by timing do
//! not agree, or where the standard leaves the choice to the implementer. The default is the
//! behaviour most of them share, or a chosen one where none does; every other behaviour is a
//! value, so a caller replacing one of those implementations can keep its results.
//!
//! Changing a default is a breaking change of the crate: what the lookup returns under the
//! defaults is what the sink sees as the VIC in a frame.

use super::vic_tolerance::{ClockTolerance, TolerancePpm};

macro_rules! setting {
    ($(#[$meta:meta])* $name:ident { $(#[$dmeta:meta])* $default:ident $(, $(#[$vmeta:meta])* $variant:ident)* $(,)? }) => {
        $(#[$meta])*
        #[non_exhaustive]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub enum $name {
            $(#[$dmeta])*
            #[default]
            $default,
            $($(#[$vmeta])* $variant,)*
        }
    };
}

setting! {
    /// Which vertical timings a pixel-repeated 240- or 288-line VIC accepts.
    ///
    /// VICs 8, 9, 12, 13 (240 lines) and 23, 24, 27, 28 (288 lines) have more than one
    /// vertical timing in the public implementations, differing in one or two lines of
    /// vertical front porch. The table holds the shortest.
    VerticalVariants {
        /// Every variant any implementation uses. A match through a row other than the
        /// table's carries `VicCaveat::VerticalVariant`. Chosen: of the implementations that
        /// match by timing, Linux accepts every variant, Tegra only its own and NVIDIA only
        /// its own.
        AnyFrontPorch,
        /// Tegra's rows only.
        LongestFrontPorch,
        /// NVIDIA's rows only.
        NvidiaRows,
    }
}

setting! {
    /// How a mode's borders are treated.
    ///
    /// No VIC has borders.
    BorderRule {
        /// A mode's borders count as blanking: its size is compared without them, its totals
        /// with them, and the match carries `VicCaveat::BordersAsBlanking`.
        AsBlanking,
        /// NVIDIA's behaviour: a mode with borders matches no VIC.
        Reject,
    }
}

setting! {
    /// What a difference in interlace (progressive against interlaced) does.
    ///
    /// Only the scan flag is left out of the comparison under `Report` and `Ignore`. The
    /// vertical blanking is per field for an interlaced mode and for the frame for a
    /// progressive one, so a mode whose flag is wrong and whose blanking is the other's still
    /// differs in `V_BLANK` and has no VIC under any of the three.
    InterlaceRule {
        /// A difference is no match.
        Compare,
        /// A difference is a match carrying `VicCaveat::InterlaceDiffers`.
        Report,
        /// Interlace is not compared (Qualcomm's behaviour).
        Ignore,
    }
}

setting! {
    /// What a difference in sync polarity does.
    ///
    /// Polarity can be compared only when `sync` is `DigitalSeparate`; otherwise nothing is
    /// compared, `Reject` does not reject, and the match carries `VicCaveat::PolarityUnchecked`
    /// under `Report` and `Reject`.
    PolarityRule {
        /// A difference is a match carrying `VicCaveat::PolarityDiffers`. Chosen: Linux and
        /// Tegra compare, NVIDIA and Qualcomm do not.
        Report,
        /// A difference is no match (Linux's and Tegra's behaviour).
        Reject,
        /// Polarity is not compared and nothing is reported (NVIDIA's and Qualcomm's).
        Ignore,
    }
}

setting! {
    /// What a VIC the mode already carries (from a sink's list, say) is worth against its timing.
    SourceVicRule {
        /// The timing is matched as for any mode and the carried VIC is checked against the
        /// result.
        TimingDecides,
        /// The carried VIC is returned with `VicCaveat::TimingUnchecked` and nothing else is
        /// read (NVIDIA's behaviour).
        Trust,
    }
}

setting! {
    /// Which rates HDMI_VIC 4 (4096×2160 at 24 Hz) covers.
    HdmiVic4Rates {
        /// 24 Hz and its ×1000/1001 rate, 23.976 Hz.
        BothRates,
        /// 24 Hz only (NVIDIA's table): a 4096×2160 timing at 23.976 Hz is VIC 98 with no
        /// HDMI_VIC.
        IntegerOnly,
    }
}

setting! {
    /// Which rates HDMI_VIC 2 (3840×2160 at 25 Hz) covers.
    ///
    /// The setting decides only whether a match carries the HDMI_VIC: a 24.975 Hz clock is
    /// inside VIC 94's window under the default tolerance (VIC 94 has no ×1000/1001 rate, so
    /// it matches at its integral rate), and this says whether that match is also HDMI_VIC 2.
    /// Under the exact-clock tolerances a 24.975 Hz clock matches no VIC 94 at all, so the
    /// setting is not reached there.
    HdmiVic2Rates {
        /// 25 Hz only.
        IntegerOnly,
        /// 25 Hz and 24.975 Hz (Tegra scales a mode flagged ×1000/1001 back up before its
        /// HDMI_VIC lookup).
        BothRates,
    }
}

setting! {
    /// Whether any 640×480 progressive timing at a rounded 60 Hz is VIC 1.
    Vic1Fallback {
        /// VIC 1 is the VIC of VIC 1's own timing, like any other.
        TimingOnly,
        /// NVIDIA's behaviour: any 640×480 progressive timing whose rate rounds to 60 Hz is
        /// VIC 1, whatever its porches; the match carries `VicCaveat::Vic1Fallback`.
        AnyRoundedRate60,
    }
}

setting! {
    /// How the unrepeated form of a pixel-repeated VIC is read.
    ///
    /// A pixel-repeated VIC (the table holds VIC 6 at 1440 wide and 27 MHz) has an
    /// unrepeated form (720 wide, 13.5 MHz) that is the same video format.
    RepetitionRule {
        /// The unrepeated form matches the VIC, with `VicCaveat::PixelRepetitionImplied`.
        /// Chosen: no implementation maps it, and it is the same format before repetition.
        Implied,
        /// A match at the table's full width only (Linux's, NVIDIA's, Qualcomm's and
        /// Tegra's behaviour).
        Reject,
    }
}

setting! {
    /// What a stated picture aspect that is neither member's of the VIC's aspect pair does.
    ///
    /// Also what an aspect stated for a VIC with no pair does (4:3 on a 1920×1080p60 timing).
    AspectRule {
        /// The member whose aspect is nearer the stated one in ratio (the lower VIC when
        /// equally near), with `VicCaveat::AspectDiffers` whenever the returned VIC's own
        /// aspect is not the stated one. Chosen: it always returns a VIC and never drops
        /// one the timing carries.
        NearestMember,
        /// NVIDIA's measure: for each member, the width that member's height would give at
        /// the stated aspect, rounded half up, against that member's own width, and the
        /// second member only when its difference is smaller. It never reads the aspect for
        /// a VIC with no pair, and still reports `AspectDiffers`.
        NvidiaPair,
        /// The lower VIC, with `VicCaveat::AspectDiffers` (Tegra's behaviour).
        FirstMatch,
        /// A stated aspect that is neither member's is no match: `NoVic::AspectMismatch`
        /// (Linux's behaviour).
        Strict,
    }
}

/// The settings of the mode-to-VIC lookup, all of them.
///
/// [`new`][Self::new] gives the defaults, which is what the shorthand lookup uses; a
/// `with_*` method changes one setting. `Copy` and `const`, so a caller can keep its settings
/// in a `static`. A caller that passes its options explicitly does not move when a default
/// changes in a later release (a table correction still reaches it).
///
/// `#[non_exhaustive]`: a setting added later takes the existing behaviour as its default,
/// which changes no outcome.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VicMatchOptions {
    /// How closely the pixel clock must match.
    pub clock_tolerance: ClockTolerance,
    /// Which vertical timings a 240- or 288-line VIC accepts.
    pub vertical_variants: VerticalVariants,
    /// How a mode's borders are treated.
    pub borders: BorderRule,
    /// What a difference in interlace does.
    pub interlace: InterlaceRule,
    /// What a difference in sync polarity does.
    pub polarity: PolarityRule,
    /// What a VIC the mode carries is worth against its timing.
    pub source_vic: SourceVicRule,
    /// Which rates HDMI_VIC 4 covers.
    pub hdmi_vic_4: HdmiVic4Rates,
    /// Which rates HDMI_VIC 2 covers.
    pub hdmi_vic_2: HdmiVic2Rates,
    /// Whether any 640×480 timing at a rounded 60 Hz is VIC 1.
    pub vic_1_fallback: Vic1Fallback,
    /// How the unrepeated form of a pixel-repeated VIC is read.
    pub repetition: RepetitionRule,
    /// What a stated aspect that is neither member's of the VIC's pair does.
    pub aspect_rule: AspectRule,
}

impl VicMatchOptions {
    /// The default settings.
    pub const fn new() -> Self {
        Self {
            clock_tolerance: ClockTolerance::RelativePpm(TolerancePpm::DEFAULT),
            vertical_variants: VerticalVariants::AnyFrontPorch,
            borders: BorderRule::AsBlanking,
            interlace: InterlaceRule::Compare,
            polarity: PolarityRule::Report,
            source_vic: SourceVicRule::TimingDecides,
            hdmi_vic_4: HdmiVic4Rates::BothRates,
            hdmi_vic_2: HdmiVic2Rates::IntegerOnly,
            vic_1_fallback: Vic1Fallback::TimingOnly,
            repetition: RepetitionRule::Implied,
            aspect_rule: AspectRule::NearestMember,
        }
    }

    /// Sets [`clock_tolerance`][Self::clock_tolerance], returning the updated options.
    #[must_use]
    pub const fn with_clock_tolerance(mut self, clock_tolerance: ClockTolerance) -> Self {
        self.clock_tolerance = clock_tolerance;
        self
    }

    /// Sets [`vertical_variants`][Self::vertical_variants], returning the updated options.
    #[must_use]
    pub const fn with_vertical_variants(mut self, vertical_variants: VerticalVariants) -> Self {
        self.vertical_variants = vertical_variants;
        self
    }

    /// Sets [`borders`][Self::borders], returning the updated options.
    #[must_use]
    pub const fn with_borders(mut self, borders: BorderRule) -> Self {
        self.borders = borders;
        self
    }

    /// Sets [`interlace`][Self::interlace], returning the updated options.
    #[must_use]
    pub const fn with_interlace(mut self, interlace: InterlaceRule) -> Self {
        self.interlace = interlace;
        self
    }

    /// Sets [`polarity`][Self::polarity], returning the updated options.
    #[must_use]
    pub const fn with_polarity(mut self, polarity: PolarityRule) -> Self {
        self.polarity = polarity;
        self
    }

    /// Sets [`source_vic`][Self::source_vic], returning the updated options.
    #[must_use]
    pub const fn with_source_vic(mut self, source_vic: SourceVicRule) -> Self {
        self.source_vic = source_vic;
        self
    }

    /// Sets [`hdmi_vic_4`][Self::hdmi_vic_4], returning the updated options.
    #[must_use]
    pub const fn with_hdmi_vic_4(mut self, hdmi_vic_4: HdmiVic4Rates) -> Self {
        self.hdmi_vic_4 = hdmi_vic_4;
        self
    }

    /// Sets [`hdmi_vic_2`][Self::hdmi_vic_2], returning the updated options.
    #[must_use]
    pub const fn with_hdmi_vic_2(mut self, hdmi_vic_2: HdmiVic2Rates) -> Self {
        self.hdmi_vic_2 = hdmi_vic_2;
        self
    }

    /// Sets [`vic_1_fallback`][Self::vic_1_fallback], returning the updated options.
    #[must_use]
    pub const fn with_vic_1_fallback(mut self, vic_1_fallback: Vic1Fallback) -> Self {
        self.vic_1_fallback = vic_1_fallback;
        self
    }

    /// Sets [`repetition`][Self::repetition], returning the updated options.
    #[must_use]
    pub const fn with_repetition(mut self, repetition: RepetitionRule) -> Self {
        self.repetition = repetition;
        self
    }

    /// Sets [`aspect_rule`][Self::aspect_rule], returning the updated options.
    #[must_use]
    pub const fn with_aspect_rule(mut self, aspect_rule: AspectRule) -> Self {
        self.aspect_rule = aspect_rule;
        self
    }
}

impl Default for VicMatchOptions {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_defaults_to_the_documented_value() {
        assert_eq!(VerticalVariants::default(), VerticalVariants::AnyFrontPorch);
        assert_eq!(BorderRule::default(), BorderRule::AsBlanking);
        assert_eq!(InterlaceRule::default(), InterlaceRule::Compare);
        assert_eq!(PolarityRule::default(), PolarityRule::Report);
        assert_eq!(SourceVicRule::default(), SourceVicRule::TimingDecides);
        assert_eq!(HdmiVic4Rates::default(), HdmiVic4Rates::BothRates);
        assert_eq!(HdmiVic2Rates::default(), HdmiVic2Rates::IntegerOnly);
        assert_eq!(Vic1Fallback::default(), Vic1Fallback::TimingOnly);
        assert_eq!(RepetitionRule::default(), RepetitionRule::Implied);
        assert_eq!(AspectRule::default(), AspectRule::NearestMember);
    }

    /// Settings held in a `static`, as a caller without `alloc` would.
    static PINNED: VicMatchOptions = VicMatchOptions::new()
        .with_polarity(PolarityRule::Reject)
        .with_aspect_rule(AspectRule::Strict);

    #[test]
    fn new_is_the_defaults_and_each_with_changes_only_its_setting() {
        let defaults = VicMatchOptions::new();
        assert_eq!(defaults, VicMatchOptions::default());
        assert_eq!(defaults.clock_tolerance, ClockTolerance::default());
        assert_eq!(defaults.vertical_variants, VerticalVariants::default());
        assert_eq!(defaults.borders, BorderRule::default());
        assert_eq!(defaults.interlace, InterlaceRule::default());
        assert_eq!(defaults.polarity, PolarityRule::default());
        assert_eq!(defaults.source_vic, SourceVicRule::default());
        assert_eq!(defaults.hdmi_vic_4, HdmiVic4Rates::default());
        assert_eq!(defaults.hdmi_vic_2, HdmiVic2Rates::default());
        assert_eq!(defaults.vic_1_fallback, Vic1Fallback::default());
        assert_eq!(defaults.repetition, RepetitionRule::default());
        assert_eq!(defaults.aspect_rule, AspectRule::default());

        // From options with no setting at its default, so that a setter that reset another
        // would show.
        macro_rules! changes_only {
            ($base:expr, $with:ident, $field:ident, $value:expr) => {{
                let base = $base;
                let mut expected = base;
                expected.$field = $value;
                assert_eq!(base.$with($value), expected);
            }};
        }
        let changed = VicMatchOptions {
            clock_tolerance: ClockTolerance::RoundedRate,
            vertical_variants: VerticalVariants::NvidiaRows,
            borders: BorderRule::Reject,
            interlace: InterlaceRule::Ignore,
            polarity: PolarityRule::Ignore,
            source_vic: SourceVicRule::Trust,
            hdmi_vic_4: HdmiVic4Rates::IntegerOnly,
            hdmi_vic_2: HdmiVic2Rates::BothRates,
            vic_1_fallback: Vic1Fallback::AnyRoundedRate60,
            repetition: RepetitionRule::Reject,
            aspect_rule: AspectRule::Strict,
        };
        changes_only!(
            defaults,
            with_clock_tolerance,
            clock_tolerance,
            ClockTolerance::RoundedRate
        );
        changes_only!(
            changed,
            with_clock_tolerance,
            clock_tolerance,
            ClockTolerance::default()
        );
        changes_only!(
            defaults,
            with_vertical_variants,
            vertical_variants,
            VerticalVariants::NvidiaRows
        );
        changes_only!(
            changed,
            with_vertical_variants,
            vertical_variants,
            VerticalVariants::default()
        );
        changes_only!(defaults, with_borders, borders, BorderRule::Reject);
        changes_only!(changed, with_borders, borders, BorderRule::default());
        changes_only!(defaults, with_interlace, interlace, InterlaceRule::Ignore);
        changes_only!(changed, with_interlace, interlace, InterlaceRule::default());
        changes_only!(defaults, with_polarity, polarity, PolarityRule::Ignore);
        changes_only!(changed, with_polarity, polarity, PolarityRule::default());
        changes_only!(defaults, with_source_vic, source_vic, SourceVicRule::Trust);
        changes_only!(
            changed,
            with_source_vic,
            source_vic,
            SourceVicRule::default()
        );
        changes_only!(
            defaults,
            with_hdmi_vic_4,
            hdmi_vic_4,
            HdmiVic4Rates::IntegerOnly
        );
        changes_only!(
            changed,
            with_hdmi_vic_4,
            hdmi_vic_4,
            HdmiVic4Rates::default()
        );
        changes_only!(
            defaults,
            with_hdmi_vic_2,
            hdmi_vic_2,
            HdmiVic2Rates::BothRates
        );
        changes_only!(
            changed,
            with_hdmi_vic_2,
            hdmi_vic_2,
            HdmiVic2Rates::default()
        );
        changes_only!(
            defaults,
            with_vic_1_fallback,
            vic_1_fallback,
            Vic1Fallback::AnyRoundedRate60
        );
        changes_only!(
            changed,
            with_vic_1_fallback,
            vic_1_fallback,
            Vic1Fallback::default()
        );
        changes_only!(
            defaults,
            with_repetition,
            repetition,
            RepetitionRule::Reject
        );
        changes_only!(
            changed,
            with_repetition,
            repetition,
            RepetitionRule::default()
        );
        changes_only!(defaults, with_aspect_rule, aspect_rule, AspectRule::Strict);
        changes_only!(
            changed,
            with_aspect_rule,
            aspect_rule,
            AspectRule::default()
        );
    }

    #[test]
    fn options_in_a_static_keep_their_settings_and_the_rest_default() {
        assert_eq!(PINNED.polarity, PolarityRule::Reject);
        assert_eq!(PINNED.aspect_rule, AspectRule::Strict);
        assert_eq!(
            PINNED,
            VicMatchOptions::new()
                .with_aspect_rule(AspectRule::Strict)
                .with_polarity(PolarityRule::Reject)
        );
        assert_ne!(PINNED, VicMatchOptions::new());
    }
}
