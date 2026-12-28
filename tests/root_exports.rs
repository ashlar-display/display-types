//! What is named at the crate root in every build, with and without `alloc`.

use display_types::DisplayCapabilities;

#[test]
fn display_capabilities_is_at_the_root() {
    assert_eq!(DisplayCapabilities::default().product_code, None);
}
