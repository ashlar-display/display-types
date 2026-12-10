//! Shared display capability types for display connection negotiation.
//!
#![cfg_attr(
    feature = "alloc",
    doc = " Provides the [`DisplayCapabilities`] struct and all supporting types produced by"
)]
#![cfg_attr(
    not(feature = "alloc"),
    doc = " Provides the `DisplayCapabilities` struct and all supporting types produced by"
)]
//! display data parsers (e.g. EDID, DisplayID) and consumed by negotiation engines.
//!
//! # Feature flags
//!
//! - **`std`** *(default)* — enables `std`-dependent types; implies `alloc`.
//! - **`alloc`** — enables heap-allocated types (`Vec`, `Arc`, `String`) without full `std`.
//! - **`serde`** — derives `Serialize`/`Deserialize` for all public types.
//!
//! With neither `std` nor `alloc` the crate compiles in bare `no_std` mode, exposing
//! only the scalar types (enums and copy structs).
#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

/// Re-exports of `alloc`/`std` collection types used across the crate.
pub mod prelude;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use prelude::{Arc, Box, String, Vec};

/// Color-related model types.
pub mod color;
pub use color::{
    AnalogColorType, Chromaticity, ChromaticityPoint, ColorBitDepth, ColorBitDepths,
    ColorCapabilities, ColorFormat, ColorManagementData, DcmChannel, DigitalColorEncoding,
    DisplayGamma, WhitePoint, color_capabilities_from_edid,
};

/// Input interface model types.
pub mod input;
pub use input::{AnalogSyncLevel, VideoInputFlags, VideoInterface};

/// Display feature flags.
pub mod features;
pub use features::DisplayFeatureFlags;

/// Manufacture date model types.
pub mod manufacture;
pub use manufacture::{ManufactureDate, ManufacturerId, MonitorString};

/// Screen size and aspect ratio.
pub mod screen;
pub use screen::ScreenSize;

/// Video timing formula types.
pub mod timing;
pub use timing::{
    ComputedTiming, CvtAspectRatio, CvtAspectRatios, CvtScaling, CvtSupportParams,
    GtfSecondaryParams, TimingFormula, compute_type_ix_timing, pixel_clock_khz,
};

/// Ordering and grouping a list of modes.
pub mod mode_list;
pub use mode_list::{
    DetailOrder, EEdidOrder, ExactTiming, GroupSlot, Groups, ListOrder, MatchKind, ModeGroup,
    ModeGroups, ModeMatch, ModeMatchExt, ModeOrder, OrderKind, PolicyName, TimingFields,
    group_modes, sort_modes,
};

/// Mode sources: the codes and named timings a declaration carries.
pub mod mode_source;
pub use mode_source::{
    CvtRate, CvtRates, DescriptorPlace, DisplayIdContainer, DisplayIdTiming, DmtId, DtdArea,
    EstablishedIiiTiming, EstablishedIiiTimings, EstablishedTiming, EstablishedTimings, HdmiVic,
    ModeSource, TimingCode, Vic,
};

/// Panel hardware characteristic types.
pub mod panel;
pub use panel::{
    BacklightType, DisplayIdInterface, DisplayIdStereoInterface, DisplayIdTiledTopology,
    DisplayInterfaceType, DisplayTechnology, InterfaceContentProtection, OperatingMode,
    PhysicalOrientation, PowerSequencing, RotationCapability, ScanDirection, StereoSyncInterface,
    StereoViewingMode, SubpixelLayout, TileBezelInfo, TileTopologyBehavior, ZeroPixelLocation,
};

/// Luminance transfer characteristic types.
pub mod transfer;

/// CEA-861 / CTA-861 extension block types.
pub mod cea861;

/// DisplayID 1.x extension block types.
pub mod displayid;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use displayid::DisplayIdCapabilities;
pub use displayid::{
    CustomColorSpaceEotfCombo, DisplayIdImageSize, DisplayIdStereoInterfaceV2,
    DisplayInterfaceFeatures, ImageSizeUnit, StereoTimingCode, StereoTimingCodeType,
    StereoTimingScopeV2,
};

/// Consumer-facing capability types.
pub mod capabilities;
pub use capabilities::{
    CvtAlgorithm, DisplayIdInterlaceReading, DtdBorderReading, DtdInterlaceReading, EdidVersion,
    FieldRule, InterlaceDecoding, InterlaceReading, RefreshRate, Scan, StereoMode, SyncDefinition,
    TypeIiiRate, TypeIxStereoMode, VideoMode,
};
#[cfg(any(feature = "alloc", feature = "std"))]
pub use capabilities::{DisplayCapabilities, ExtensionData, ParseWarning};
pub use cea861::{HdmiForumFrl, HdmiLanes};
pub use transfer::TransferPointEncoding;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use transfer::{DisplayIdTransferCharacteristic, TransferCurve};

/// Resolved display configuration type, for use by drivers and InfoFrame encoders.
pub mod resolved;
pub use resolved::ResolvedDisplayConfig;

// Compiles and runs the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
