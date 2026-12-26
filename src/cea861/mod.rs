//! Types decoded from CEA-861 / CTA-861 extension blocks.

/// Audio descriptor types decoded from CEA Audio Data Blocks (tag `0x01`).
pub mod audio;

/// HDMI 1.x Vendor-Specific Data Block types (OUI `0x000C03`).
pub mod hdmi_vsdb;

/// Video Capability Data Block types (extended tag `0x00`).
pub mod video_capability;

/// Colorimetry Data Block types (extended tag `0x05`).
pub mod colorimetry;

/// HDR Static and Dynamic Metadata Data Block types (extended tags `0x06`, `0x07`).
pub mod hdr;

/// Speaker Allocation, Room Configuration, and Speaker Location types.
pub mod speaker;

/// VESA Display Transfer Characteristic Data Block types (standard tag `0x05`).
pub mod vesa_transfer;

/// HDMI Forum Sink Capability Data Block types (extended tags `0x78`, `0x79`).
pub mod hdmi_forum;

/// DisplayID Type VII/VIII/X Video Timing Data Block types and VESA VTB-EXT.
pub mod vtdb;

/// Misc block types: `InfoFrameDescriptor`, `VendorSpecificBlock`, `infoframe_type`.
pub mod misc;

/// Well-known IEEE OUI constants for identifying vendor-specific blocks.
pub mod oui;

/// The types of the mode-to-VIC lookup's answer: its caveats.
pub mod vic_lookup;

mod vic_match;

/// The settings of the mode-to-VIC lookup.
pub mod vic_options;

/// A set of VICs in fixed storage.
pub mod vic_set;

/// The clock tolerance of the mode-to-VIC lookup and its validated values.
pub mod vic_tolerance;

/// VIC-to-VideoMode lookup table for CEA-861 Video Identification Codes.
pub mod vic_table;

/// VESA Display Device Data Block types (extended tag `0x02`).
pub mod vesa_dddb;

/// The Short Video Descriptor byte.
pub mod svd;

/// Top-level CEA-861 capability types: `Cea861Flags`, `HdmiAudioBlock`, `Cea861Capabilities`.
pub mod capabilities;

pub use audio::{AudioFormat, AudioFormatInfo, AudioSampleRates, ShortAudioDescriptor};
pub use capabilities::Cea861Flags;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use capabilities::{
    Audio3dChannels, Audio3dSpeakerAllocation, Cea861Capabilities, HdmiAudioBlock,
};
pub use colorimetry::{ColorimetryBlock, ColorimetryFlags};
pub use hdmi_forum::{
    ForumBlocks, HdmiDscMaxSlices, HdmiForumDsc, HdmiForumFrl, HdmiForumSinkCap, HdmiLanes,
};
pub use hdmi_vsdb::{ContentTypes, HdmiVsdb, HdmiVsdbFlags};
pub use hdr::{HdrDynamicMetadataDescriptor, HdrEotf, HdrStaticMetadata};
#[cfg(any(feature = "alloc", feature = "std"))]
pub use misc::VendorSpecificBlock;
pub use misc::{InfoFrameDescriptor, infoframe_type};
pub use speaker::{
    RoomConfigurationBlock, SpeakerAllocation, SpeakerAllocationFlags, SpeakerAllocationFlags2,
    SpeakerAllocationFlags3, SpeakerLocationEntry,
};
pub use svd::SvdByte;
pub use vesa_dddb::VesaDisplayDeviceBlock;
pub use vesa_transfer::DtcPointEncoding;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use vesa_transfer::VesaTransferCharacteristic;
pub use vic_lookup::{
    NearMiss, NoVic, VicCaveat, VicCaveats, VicMatch, VicMissing, VicQuery, mode_to_vic,
    mode_to_vic_with,
};
pub use vic_options::{
    AspectRule, BorderRule, HdmiVic2Rates, HdmiVic4Rates, InterlaceRule, PolarityRule,
    RepetitionRule, SourceVicRule, VerticalVariants, Vic1Fallback, VicMatchOptions,
};
pub use vic_set::VicSet;
pub use vic_table::{hdmi_vic_to_mode, hdmi_vic_to_vic, vic_to_mode};
pub use vic_tolerance::{
    ClockTolerance, MAX_TOLERANCE_KHZ, MAX_TOLERANCE_PPM, ToleranceKhz, ToleranceOutOfRange,
    TolerancePpm,
};
pub use video_capability::{VideoCapability, VideoCapabilityFlags};
pub use vtdb::{T7VtdbBlock, T10VtdbEntry};
#[cfg(any(feature = "alloc", feature = "std"))]
pub use vtdb::{T8VtdbBlock, T10VtdbBlock, VtbExtBlock};
