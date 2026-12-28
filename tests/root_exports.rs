//! Public paths that must resolve in every build, with and without `alloc`.

use display_types::DisplayCapabilities;
use display_types::cea861::{
    Audio3dChannels, Audio3dSpeakerAllocation, SpeakerAllocation, SpeakerAllocationFlags,
    SpeakerAllocationFlags2, SpeakerAllocationFlags3,
};

#[test]
fn display_capabilities_is_at_the_root() {
    assert_eq!(DisplayCapabilities::default().product_code, None);
}

#[test]
fn audio_3d_types_are_in_cea861() {
    let speakers = SpeakerAllocation::new(
        SpeakerAllocationFlags::empty(),
        SpeakerAllocationFlags2::empty(),
        SpeakerAllocationFlags3::empty(),
    );
    let allocation = Audio3dSpeakerAllocation::new(Audio3dChannels::Ch10_2, speakers);
    assert_eq!(allocation.channels, Audio3dChannels::Ch10_2);
}
