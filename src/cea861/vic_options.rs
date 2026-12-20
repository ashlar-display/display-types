//! The settings of the mode-to-VIC lookup, one enum each.
//!
//! Each setting is a place where the public implementations that look a VIC up by timing do
//! not agree, or where the standard leaves the choice to the implementer. The default is the
//! behaviour most of them share, or a chosen one where none does; every other behaviour is a
//! value, so a caller replacing one of those implementations can keep its results.
//!
//! Changing a default is a breaking change of the crate: what the lookup returns under the
//! defaults is what the sink sees as the VIC in a frame.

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
    /// The setting matters under the exact-clock tolerances: a 24.975 Hz clock is inside
    /// HDMI_VIC 2's window under the default tolerance either way.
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
}
