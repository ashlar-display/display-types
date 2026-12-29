//! The link types as another crate sees them: named from the root, the error as a value.

use display_types::{
    ColorBitDepth, ColorFormat, DscConfig, FrlRate, HdmiForumFrl, LinkMode, NotAnFrlRate,
    TMDS_SCRAMBLING_THRESHOLD_KHZ, tmds_character_rate_khz,
};

#[test]
fn a_caller_can_name_the_error() {
    let result = FrlRate::try_from(HdmiForumFrl::NotSupported);
    assert_eq!(result, Err(NotAnFrlRate));
    assert!(matches!(result, Err(NotAnFrlRate)));
    let _: &dyn core::error::Error = &NotAnFrlRate;
}

// Here and not beside the type: this crate always has `std` to format with, so the text is
// checked in the builds where the library has none too.
#[test]
fn the_error_says_what_is_missing() {
    assert_eq!(
        NotAnFrlRate.to_string(),
        "FRL is not supported: there is no rate"
    );
}

#[test]
fn a_caller_can_build_a_compressed_link() {
    let link = LinkMode::Frl {
        rate: FrlRate::Rate12Gbps4Lanes,
        dsc: Some(DscConfig::default()),
    };
    assert_eq!(link.lanes().count(), 4);
}

#[test]
fn a_caller_can_have_the_character_rate_as_a_constant() {
    const RATE: Option<u32> =
        tmds_character_rate_khz(148_500, ColorFormat::Rgb444, ColorBitDepth::Depth10);
    assert_eq!(RATE, Some(185_625));
}

#[test]
fn a_caller_can_compare_a_rate_with_the_scrambling_threshold() {
    const RATE: Option<u32> =
        tmds_character_rate_khz(594_000, ColorFormat::Rgb444, ColorBitDepth::Depth8);
    assert!(RATE.is_some_and(|rate| rate > TMDS_SCRAMBLING_THRESHOLD_KHZ));
}
