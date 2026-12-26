//! The link types as another crate sees them: named from the root, the error as a value.

use display_types::{DscConfig, FrlRate, HdmiForumFrl, LinkMode, NotAnFrlRate};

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
