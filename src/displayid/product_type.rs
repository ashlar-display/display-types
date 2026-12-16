//! DisplayID display product type constants.
//!
//! These are the values of the `product_type` field in `DisplayIdCapabilities`, read from
//! the product type byte of the DisplayID section header (byte 3 of the extension block).
//! DisplayID 1.x and 2.x define that byte differently: compare against [`v1`] or [`v2`]
//! according to the section's `version`.
//!
//! [`v1`]: crate::displayid::product_type::v1
//! [`v2`]: crate::displayid::product_type::v2

/// DisplayID 1.x product type identifiers (DisplayID 1.3 §2.3, Table 2-7).
///
/// The whole byte is the identifier; 7–255 are reserved.
pub mod v1 {
    /// Extension section: the product type is given in the base section.
    pub const EXTENSION: u8 = 0x00;

    /// Test structure; test equipment only.
    pub const TEST: u8 = 0x01;

    /// Display panel or other transducer, such as an LCD or PDP module.
    pub const DISPLAY_PANEL: u8 = 0x02;

    /// Standalone display device, such as a desktop or TV monitor, which may scale or
    /// convert frame rates but cannot receive RF signals.
    pub const STANDALONE_DISPLAY: u8 = 0x03;

    /// Television receiver: a display product that can receive RF signals.
    pub const TV_RECEIVER: u8 = 0x04;

    /// Repeater or translator, not itself intended as a display device.
    pub const REPEATER_TRANSLATOR: u8 = 0x05;

    /// Direct-drive monitor.
    pub const DIRECT_DRIVE_MONITOR: u8 = 0x06;
}

/// DisplayID 2.x display product primary use cases (DisplayID 2.1a §2, Table 2-3).
///
/// The use case is bits 3:0 of the byte; bits 7:4 are reserved, and 9–15 are reserved
/// use cases.
pub mod v2 {
    /// Extension section with the same primary use case as the base section.
    pub const SAME_AS_BASE: u8 = 0x00;

    /// Test structure; test equipment only.
    pub const TEST: u8 = 0x01;

    /// None of the listed primary use cases: a generic display.
    pub const GENERIC_DISPLAY: u8 = 0x02;

    /// Television display.
    pub const TELEVISION: u8 = 0x03;

    /// Desktop productivity display.
    pub const DESKTOP_PRODUCTIVITY: u8 = 0x04;

    /// Desktop gaming display.
    pub const DESKTOP_GAMING: u8 = 0x05;

    /// Presentation display.
    pub const PRESENTATION: u8 = 0x06;

    /// Head-mounted virtual reality (VR) display.
    pub const HEAD_MOUNTED_VR: u8 = 0x07;

    /// Head-mounted augmented reality (AR) display.
    pub const HEAD_MOUNTED_AR: u8 = 0x08;
}
