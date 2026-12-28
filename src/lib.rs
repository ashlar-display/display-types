//! The shared display vocabulary: capability types, mode sources and the standards' timing
//! tables, for parsing and negotiation.
//!
#![cfg_attr(
    feature = "alloc",
    doc = " Provides the [`DisplayCapabilities`] struct and all supporting types produced by"
)]
#![cfg_attr(
    not(feature = "alloc"),
    doc = " Provides the `DisplayCapabilities` struct and all supporting types produced by"
)]
//! display data parsers (e.g. EDID, DisplayID) and consumed by negotiation engines, and the
//! values a source sends beside the mode and the encoding ([`signal`]) and the link it drives
//! ([`link`]).
//!
//! Beside the types it holds the standards' fixed data: the VIC and DMT timing tables
//! ([`cea861::vic_to_mode`], [`dmt::dmt_to_mode`]), the reverse lookup from a mode to its VIC
//! ([`cea861::mode_to_vic`]; its choices are settings the caller passes), the codes and named timings a mode
//! can be declared by ([`ModeSource`], [`EstablishedTimings`], [`CvtRates`]), and the CVT
//! formulas ([`timing`]). Its functions are pure and make no judgement of their own: they look a code
//! up, compute a formula, decode one field's value from that field's bytes, or say which
//! encodings a colorimetry belongs to ([`SignalColorimetry::fits`]); reading an EDID (walking it, locating and validating fields, warning) is the parser's. Where a list
//! of modes has to be ordered or grouped, [`mode_list`] offers the mechanism and presets,
//! and the caller chooses the policy.
//!
//! # Feature flags
//!
//! - **`std`** *(default)* — enables `std`-dependent types; implies `alloc`.
//! - **`alloc`** — enables heap-allocated types (`Vec`, `Arc`, `String`) without full `std`.
//! - **`serde`** — derives `Serialize`/`Deserialize` for the data types (capabilities,
//!   modes, their sources and codes, the policy kinds a result records), with or without
//!   `alloc`. Not for what orders and groups a list of modes (the `ModeOrder` and
//!   `ModeMatch` policies, `GroupSlot`, `GroupStorage`, `ModeGroups` and the iterators over it), which is
//!   behaviour or borrows the list rather than data.
//!
//! With neither `std` nor `alloc` the crate compiles in bare `no_std` mode. Everything that
//! holds no list is there: the timing tables and formulas, mode sources, ordering and
//! grouping a list of modes (into storage the caller provides), and `DisplayCapabilities`
//! without its list fields.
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
pub use manufacture::{ManufactureDate, ManufacturerId, MonitorString, NotAManufacturerId};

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
    DetailOrder, EEdidOrder, ExactTiming, GroupSlot, GroupStorage, Groups, ListOrder, MatchKind,
    ModeGroup, ModeGroups, ModeMatch, ModeMatchExt, ModeOrder, OrderKind, PolicyName, TimingFields,
    group_modes, sort_modes,
};

/// Mode sources: the codes and named timings a declaration carries.
pub mod mode_source;
pub use mode_source::{
    BaseTimingBits, CvtRate, CvtRates, DescriptorPlace, DisplayIdContainer, DisplayIdTiming, DmtId,
    DtdArea, EstablishedIiiTiming, EstablishedIiiTimings, EstablishedTiming, EstablishedTimings,
    HdmiVic, ModeSource, TimingCode, Vic,
};

/// VESA DMT: ID-to-`VideoMode` lookup and the standard timing and CVT codes of each ID.
pub mod dmt;

/// A short fixed-capacity list of mode sources, in every build.
pub mod source_list;
pub use source_list::{DISPLAYID_PREFERRED_CAPACITY, SourceList};

/// Panel hardware characteristic types.
pub mod panel;
pub use panel::{
    AnalogInterfaceSubtype, BacklightType, DataEnableSettings, DisplayIdInterface,
    DisplayIdTiledTopology, DisplayInterfaceType, DisplayTechnology, InterfaceColorDepths,
    InterfaceContentProtection, LvdsAttributes, OperatingMode, PhysicalOrientation,
    PowerSequencing, RotationCapability, ScanDirection, SpreadSpectrumType, SubpixelLayout,
    TileBezelInfo, TileTopologyBehavior, ZeroPixelLocation,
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
    CustomColorSpaceEotfCombo, DisplayIdImageSize, DisplayIdStereoInterface,
    DisplayInterfaceFeatures, DualInterfaceMirroring, ImageSizeUnit, StackedFrameViews, StereoEye,
    StereoTimingCode, StereoTimingCodeType, StereoTimingScope, StereoViewingMethod,
};

/// Consumer-facing capability types.
pub mod capabilities;
pub use capabilities::{
    AspectCode, CvtAlgorithm, DisplayIdInterlaceReading, DtdBorderReading, DtdInterlaceReading,
    EdidVersion, FieldRule, InterlaceDecoding, InterlaceReading, PictureAspect, RefreshRate, Scan,
    StereoMode, SyncDefinition, TypeIiiRate, TypeIxStereoMode, VideoMode,
};
#[cfg(any(feature = "alloc", feature = "std"))]
pub use capabilities::{DisplayCapabilities, ExtensionData, ParseWarning};
pub use cea861::{HdmiForumFrl, HdmiLanes};
pub use transfer::TransferPointEncoding;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use transfer::{DisplayIdTransferCharacteristic, TransferCurve};

/// What a source sends beside the mode and the encoding.
pub mod signal;
pub use signal::{
    AudioStream, Eotf, PixelRepetition, PixelRepetitionOutOfRange, SignalColorimetry, SignalRange,
    SinkInterface, Vic35Repetitions, Vrr, VrrRange, format_default_range, repeated_form,
    vic_pixel_repetition, vic_pixel_repetitions,
};

pub mod link;
pub use link::{DscConfig, FrlRate, LinkMode, NotAnFrlRate, tmds_character_rate_khz};

/// Resolved display configuration type, for use by drivers and InfoFrame encoders.
pub mod resolved;
pub use resolved::{ChangeKind, ResolvedDisplayConfig};

// Compiles and runs the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
