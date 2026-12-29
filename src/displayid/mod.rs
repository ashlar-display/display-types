//! Types decoded from DisplayID 1.x and 2.x extension blocks (EDID extension tag `0x70`).

#[cfg(any(feature = "alloc", feature = "std"))]
use crate::Vec;
use crate::counted::CountedList;

/// DisplayID 1.x and 2.x data block tag constants.
pub mod tag;

/// DisplayID 1.x product type and 2.x primary use case constants.
pub mod product_type;

/// A single CIE chromaticity coordinate pair encoded as 12-bit fixed-point integers.
///
/// Used by DisplayID 2.x block 0x21. Each raw value is in the range `0..4096`, representing
/// a coordinate in `[0.0, 1.0)` with scale factor `2⁻¹²` (divide by 4096 to normalise).
/// The encoding may use CIE 1931 (x, y) or CIE 1976 (u', v') coordinates depending on
/// the `color_space_cie1976` flag in [`DisplayParamsV2`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChromaticityPoint12 {
    /// Raw 12-bit x (or u') value.
    pub x_raw: u16,
    /// Raw 12-bit y (or v') value.
    pub y_raw: u16,
}

impl ChromaticityPoint12 {
    /// First coordinate (x or u'), normalised to `[0.0, 1.0)`.
    pub fn x(&self) -> f32 {
        self.x_raw as f32 / 4096.0
    }

    /// Second coordinate (y or v'), normalised to `[0.0, 1.0)`.
    pub fn y(&self) -> f32 {
        self.y_raw as f32 / 4096.0
    }
}

/// Factory-calibrated color primaries and white point from DisplayID 2.x block 0x21.
///
/// Chromaticity values use 12-bit fixed-point encoding; see [`ChromaticityPoint12`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chromaticity12 {
    /// Primary color 1 (red) chromaticity.
    pub primary1: ChromaticityPoint12,
    /// Primary color 2 (green) chromaticity.
    pub primary2: ChromaticityPoint12,
    /// Primary color 3 (blue) chromaticity.
    pub primary3: ChromaticityPoint12,
    /// White point chromaticity.
    pub white: ChromaticityPoint12,
}

/// Display parameters decoded from DisplayID 2.x block 0x21.
///
/// Contains factory-calibrated colorimetry (12-bit chromaticity), HDR luminance
/// levels, color depth, display technology, and gamma. Luminance values are
/// transmitted on-wire as IEEE 754 half-precision (`f16`) and converted to `f32`
/// by the decoder before storage. The image size is in
/// `DisplayIdCapabilities::image_size` (`alloc`/`std`), and the pixel count on
/// [`DisplayCapabilities`][crate::DisplayCapabilities] as `native_pixels`.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DisplayParamsV2 {
    /// Factory-calibrated chromaticity for the three primaries and white point.
    pub chromaticity: Chromaticity12,
    /// `true` if chromaticity values use CIE 1976 (u', v') coordinates;
    /// `false` (default) for CIE 1931 (x, y).
    pub color_space_cie1976: bool,
    /// Maximum luminance at full-screen coverage in cd/m². `None` if not specified.
    pub max_luminance_full: Option<f32>,
    /// Maximum luminance at 10% screen coverage in cd/m². `None` if not specified.
    pub max_luminance_10pct: Option<f32>,
    /// Minimum luminance in cd/m². `None` if not specified.
    pub min_luminance: Option<f32>,
    /// `true` if non-zero luminance values are source guidance rather than guaranteed minima.
    pub luminance_guidance: bool,
    /// Color bit depth per channel (6, 8, 10, 12, 14, or 16). `None` if not defined.
    pub color_bit_depth: Option<u8>,
    /// Display technology decoded from byte 10 of block 0x21.
    pub display_technology: DisplayTechnology,
    /// Gamma EOTF in range 1.00–3.54. `None` if unspecified (stored byte `0xFF`).
    pub gamma: Option<f32>,
    /// Scan orientation decoded from bits 2:0 of byte 11 of block 0x21.
    pub scan_orientation: ScanOrientation,
    /// `true` if audio output uses an external jack rather than integrated speakers.
    pub audio_external: bool,
}

/// Display technology family, decoded from byte 10 of DisplayID 2.x block 0x21.
///
/// Unknown byte values are preserved via [`DisplayTechnology::Other`] so a
/// future value (e.g. LCoS, microLED) does not make the containing block un-decodable.
///
/// `Other` is `#[non_exhaustive]` and cannot be constructed outside this crate; use
/// [`from_byte`][Self::from_byte] (which canonicalises known bytes) or [`other`][Self::other]
/// (which rejects known bytes) so that every value satisfies the invariant
/// `from_byte(t.as_byte()) == t`.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayTechnology {
    /// Not specified (byte value `0x00`).
    #[default]
    Unspecified,
    /// Active-matrix LCD (byte value `0x01`).
    Amlcd,
    /// Active-matrix OLED (byte value `0x02`).
    Amoled,
    /// Reserved or vendor-specific value the decoder did not recognise. Construction
    /// is restricted to this crate; external callers must go through [`from_byte`][Self::from_byte]
    /// or [`other`][Self::other].
    #[non_exhaustive]
    Other(u8),
}

impl DisplayTechnology {
    /// Decodes the raw byte 10 value, mapping known bytes to their named variant.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0x00 => Self::Unspecified,
            0x01 => Self::Amlcd,
            0x02 => Self::Amoled,
            other => Self::Other(other),
        }
    }

    /// Constructs an `Other(b)` for a non-canonical byte value.
    ///
    /// Returns `None` for `0x00`, `0x01`, and `0x02` — those bytes have named variants
    /// and constructing `Other` for them would break the round-trip invariant
    /// `from_byte(t.as_byte()) == t`. Callers decoding raw EDID bytes should use
    /// [`from_byte`][Self::from_byte] instead.
    pub fn other(b: u8) -> Option<Self> {
        match b {
            0x00..=0x02 => None,
            x => Some(Self::Other(x)),
        }
    }

    /// Returns the raw byte 10 representation.
    pub fn as_byte(self) -> u8 {
        match self {
            Self::Unspecified => 0x00,
            Self::Amlcd => 0x01,
            Self::Amoled => 0x02,
            Self::Other(b) => b,
        }
    }
}

/// Pixel scan orientation, decoded from bits 2:0 of byte 11 of DisplayID 2.x block 0x21.
///
/// Each variant names the fast (pixel) axis followed by the slow (line) axis. For example,
/// [`LeftRightTopBottom`][Self::LeftRightTopBottom] means pixels are painted left-to-right
/// within a line and lines advance top-to-bottom — the conventional raster order.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanOrientation {
    /// Left-to-right, top-to-bottom (`0b000`). Default raster order.
    #[default]
    LeftRightTopBottom,
    /// Right-to-left, top-to-bottom (`0b001`).
    RightLeftTopBottom,
    /// Top-to-bottom, right-to-left (`0b010`).
    TopBottomRightLeft,
    /// Bottom-to-top, right-to-left (`0b011`).
    BottomTopRightLeft,
    /// Right-to-left, bottom-to-top (`0b100`).
    RightLeftBottomTop,
    /// Left-to-right, bottom-to-top (`0b101`).
    LeftRightBottomTop,
    /// Bottom-to-top, left-to-right (`0b110`).
    BottomTopLeftRight,
    /// Top-to-bottom, left-to-right (`0b111`).
    TopBottomLeftRight,
}

impl ScanOrientation {
    /// Decodes bits 2:0 of byte 11. Upper bits are ignored.
    pub fn from_bits(b: u8) -> Self {
        match b & 0b111 {
            0b000 => Self::LeftRightTopBottom,
            0b001 => Self::RightLeftTopBottom,
            0b010 => Self::TopBottomRightLeft,
            0b011 => Self::BottomTopRightLeft,
            0b100 => Self::RightLeftBottomTop,
            0b101 => Self::LeftRightBottomTop,
            0b110 => Self::BottomTopLeftRight,
            _ => Self::TopBottomLeftRight,
        }
    }

    /// Returns the 3-bit encoding (bits 2:0).
    pub fn as_bits(self) -> u8 {
        match self {
            Self::LeftRightTopBottom => 0b000,
            Self::RightLeftTopBottom => 0b001,
            Self::TopBottomRightLeft => 0b010,
            Self::BottomTopRightLeft => 0b011,
            Self::RightLeftBottomTop => 0b100,
            Self::LeftRightBottomTop => 0b101,
            Self::BottomTopLeftRight => 0b110,
            Self::TopBottomLeftRight => 0b111,
        }
    }
}

/// Dynamic video timing range decoded from DisplayID 2.x block 0x25.
///
/// Pixel clocks are in 1 kHz steps; vertical refresh rates cover the full 9-bit range
/// introduced in block revision 1.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DynamicTimingRange {
    /// Minimum pixel clock in kHz (3-byte LE field).
    pub min_pixel_clock_khz: u32,
    /// Maximum pixel clock in kHz (3-byte LE field).
    pub max_pixel_clock_khz: u32,
    /// Minimum vertical refresh rate in Hz.
    pub min_v_rate_hz: u8,
    /// Maximum vertical refresh rate in Hz (9-bit value; upper 2 bits from revision-1 flag byte).
    pub max_v_rate_hz: u16,
    /// Seamless variable refresh rate supported (fixed H pixel rate, dynamic V blanking).
    pub vrr_supported: bool,
}

bitflags::bitflags! {
    /// Color depths supported for full-bandwidth encodings (RGB and YCbCr 4:4:4) per
    /// DisplayID 2.x block 0x26 bytes 0–1. Bit positions match the on-wire encoding.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ColorDepthsFull: u8 {
        /// 6 bits per channel.
        const BPC_6  = 0x01;
        /// 8 bits per channel.
        const BPC_8  = 0x02;
        /// 10 bits per channel.
        const BPC_10 = 0x04;
        /// 12 bits per channel.
        const BPC_12 = 0x08;
        /// 14 bits per channel.
        const BPC_14 = 0x10;
        /// 16 bits per channel.
        const BPC_16 = 0x20;
    }
}

bitflags::bitflags! {
    /// Color depths supported for chroma-subsampled YCbCr encodings (4:2:2 and 4:2:0)
    /// per DisplayID 2.x block 0x26 bytes 2–3. 6 bpc is not representable: subsampled
    /// formats start at 8 bpc. Bit positions match the on-wire encoding.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ColorDepthsSubsampled: u8 {
        /// 8 bits per channel.
        const BPC_8  = 0x01;
        /// 10 bits per channel.
        const BPC_10 = 0x02;
        /// 12 bits per channel.
        const BPC_12 = 0x04;
        /// 14 bits per channel.
        const BPC_14 = 0x08;
        /// 16 bits per channel.
        const BPC_16 = 0x10;
    }
}

/// A custom `(color space, EOTF)` pairing from DisplayID 2.x block 0x26 payload bytes 9+.
///
/// Constructed via [`CustomColorSpaceEotfCombo::new`].
///
/// Each byte encodes one pair: bits 7:4 = color space index, bits 3:0 = EOTF index.
/// Index values are defined by DisplayID 2.x §4.6:
///
/// Color space: 0 = follow interface, 1 = sRGB, 2 = BT.601, 3 = BT.709,
/// 4 = Adobe RGB, 5 = DCI-P3, 6 = BT.2020, 7 = custom.
///
/// EOTF: 0 = follow interface, 1 = sRGB, 2 = BT.601, 3 = BT.1886,
/// 4 = Adobe RGB, 5 = DCI-P3, 6 = BT.2020, 7 = gamma (from display params),
/// 8 = SMPTE ST 2084, 9 = hybrid log-gamma, 10 = custom.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CustomColorSpaceEotfCombo {
    /// Color space index (bits 7:4 of the wire byte), values 0–7.
    pub color_space: u8,
    /// EOTF index (bits 3:0 of the wire byte), values 0–10.
    pub eotf: u8,
}

impl CustomColorSpaceEotfCombo {
    /// Constructs a custom combo from raw nibble values.
    pub fn new(color_space: u8, eotf: u8) -> Self {
        Self { color_space, eotf }
    }
}

/// The code type of a [`StereoTimingCode`] list in a Stereo Display Interface block (DisplayID
/// 1.3 Table 4-63, 2.x `27h` the same): bits 7:6 of the list's header byte.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoTimingCodeType {
    /// VESA Display Monitor Timings identifier (bits 7:6 = `0b00`).
    Dmt,
    /// CTA-861 Video Identification Code (bits 7:6 = `0b01`).
    Vic,
    /// HDMI Forum VIC (bits 7:6 = `0b10`).
    HdmiVic,
    /// A reserved code type (bits 7:6 = `0b11`): its codes are kept, their table unknown.
    Reserved,
}

/// One timing code from a list in a Stereo Display Interface block (1.x `10h`, 2.x `27h`).
///
/// Constructed via [`StereoTimingCode::new`].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StereoTimingCode {
    /// Table to look up `code` in.
    pub code_type: StereoTimingCodeType,
    /// 1-byte timing code (DMT ID, CTA VIC, or HDMI VIC).
    pub code: u8,
}

impl StereoTimingCode {
    /// Constructs a timing code entry.
    pub fn new(code_type: StereoTimingCodeType, code: u8) -> Self {
        Self { code_type, code }
    }
}

/// Display interface features decoded from DisplayID 2.x block 0x26.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DisplayInterfaceFeatures {
    /// Color depths supported for RGB encoding (payload byte 0).
    pub color_depth_rgb: ColorDepthsFull,
    /// Color depths supported for YCbCr 4:4:4 encoding (payload byte 1).
    pub color_depth_ycbcr444: ColorDepthsFull,
    /// Color depths supported for YCbCr 4:2:2 encoding (payload byte 2).
    pub color_depth_ycbcr422: ColorDepthsSubsampled,
    /// Color depths supported for YCbCr 4:2:0 encoding (payload byte 3).
    pub color_depth_ycbcr420: ColorDepthsSubsampled,
    /// Minimum pixel rate for YCbCr 4:2:0 in units of 74.25 MP/s (payload byte 4). `0` = all modes supported.
    pub min_ycbcr420_pixel_rate: u8,
    /// Audio capability flags (payload byte 5). Stored as a raw byte: bits 5–7 advertise
    /// 32/44.1/48 kHz sample-rate support, lower bits carry audio override and additional
    /// flags whose semantics this crate does not yet typify.
    pub audio_flags: u8,
    /// Color space and EOTF defined-combinations bitmask (payload byte 6). Each set bit
    /// indicates support for one of DisplayID 2.x's pre-defined `(color space, EOTF)` pairs.
    /// Stored as a raw byte; bit positions match the DisplayID 2.x §4.6 table (bit 0 = sRGB, etc.).
    pub color_space_eotf_combos: u8,
    /// Custom color space and EOTF combinations (payload bytes 9+, up to 7 entries).
    /// The count of valid entries is in [`DisplayInterfaceFeatures::custom_color_space_eotf_count`].
    /// Payload byte 8 is the count; each subsequent byte encodes one combo (bits 7:4 =
    /// color space index, bits 3:0 = EOTF index). See [`CustomColorSpaceEotfCombo`].
    pub custom_color_space_eotf_combos: [CustomColorSpaceEotfCombo; 7],
    /// Number of valid entries in [`DisplayInterfaceFeatures::custom_color_space_eotf_combos`] (0–7).
    pub custom_color_space_eotf_count: u8,
}

/// The eye a stereo method's parameter names: which half of the frame, which part of the sync
/// signal or which interface carries which eye (DisplayID 1.3 §4.13, 2.x §4.6).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoEye {
    /// Left eye view.
    Left,
    /// Right eye view.
    Right,
}

/// Mirroring applied to one of the dual interfaces in [`StereoViewingMethod::DualInterface`]
/// (bits 2:1 of its parameter).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualInterfaceMirroring {
    /// No mirroring applied.
    None,
    /// Image is mirrored across the vertical axis (left/right swap).
    LeftRight,
    /// Image is mirrored across the horizontal axis (top/bottom swap).
    TopBottom,
    /// Reserved (`11b`).
    Reserved,
}

/// Which timings a Stereo Display Interface block applies to (DisplayID 1.3 Table 4-64; 2.x
/// `27h` the same): bits 7:6 of the block's revision byte. Bit 6 set means the block lists
/// timing codes, decoded into
/// [`DisplayIdStereoInterface::timing_codes`].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoTimingScope {
    /// The timings that report 3D capability (`00b`).
    ExplicitTimingsOnly,
    /// Those and the timing codes listed in the block (`01b`).
    ExplicitAndListedTimings,
    /// Every timing listed in any timing block (`10b`).
    AllListedTimings,
    /// Only the timing codes listed in the block (`11b`).
    ListedTimingCodesOnly,
}

impl StereoTimingScope {
    /// Decodes the scope from bits 7:6 of the block's revision byte.
    pub fn from_revision(revision: u8) -> Self {
        match revision >> 6 {
            0b00 => Self::ExplicitTimingsOnly,
            0b01 => Self::ExplicitAndListedTimings,
            0b10 => Self::AllListedTimings,
            _ => Self::ListedTimingCodesOnly,
        }
    }

    /// Whether the block lists timing codes (bit 6 set).
    pub fn has_timing_codes(self) -> bool {
        matches!(
            self,
            Self::ExplicitAndListedTimings | Self::ListedTimingCodesOnly
        )
    }
}

/// Which eye the top of a stacked frame carries: the Stacked Frame method's parameter, bit 0
/// (DisplayID 1.3 §4.13.7; 2.0 Table 4-35 and 2.1a Table 4-38 the same), in the reading the
/// decoder was set to.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackedFrameViews {
    /// Bit 0 = 0: the top portion is the left-eye view, the bottom the right.
    LeftOnTop,
    /// Bit 0 = 1, which the standard reserves.
    Reserved,
    /// Bit 0 = 1 read as the top portion being the right-eye view, a reading of the reserved
    /// value.
    RightOnTop,
    /// The parameter is not read: the method code is kept without it.
    NotRead,
}

/// A stereo interface method and its parameters (DisplayID 1.3 §4.13.1, Table 4-65; 2.0 and
/// 2.1a §4.6.1 the same), the method code at payload byte 1.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoViewingMethod {
    /// `00h`, field sequential. Bit 0 of the parameter names the eye whose image is sent while
    /// stereo sync is high: 0 the left, 1 the right.
    FieldSequential {
        /// The eye whose image is sent while stereo sync is high.
        eye_on_high_half: StereoEye,
    },
    /// `01h`, side-by-side. Bit 0 names the eye in the left half: 0 the left, 1 the right.
    SideBySide {
        /// The eye whose view is the left half of the frame.
        left_half: StereoEye,
    },
    /// `02h`, pixel interleaved: an 8 × 8 pattern, a byte per line from the top, bit 7 the
    /// leftmost pixel, a set bit a left-eye pixel.
    PixelInterleaved {
        /// The pattern's eight lines.
        pattern: [u8; 8],
    },
    /// `03h`, dual interface, left and right separate. Bit 0 names the eye this interface
    /// carries (the standard: 1 the left, 0 the right), bits 2:1 the mirroring.
    DualInterface {
        /// The eye this interface carries, in the reading the decoder was set to.
        eye: StereoEye,
        /// The mirroring applied to this interface's image.
        mirroring: DualInterfaceMirroring,
    },
    /// `04h`, multi-view: the number of views and a view interleaving method code.
    MultiView {
        /// The number of views.
        view_count: u8,
        /// The view interleaving method code.
        interleaving_method_code: u8,
    },
    /// `05h`, stacked frame.
    StackedFrame {
        /// Which eye the top portion carries.
        views: StackedFrameViews,
    },
    /// `FFh`, proprietary: the parameters are in a vendor-specific block.
    Proprietary,
    /// A reserved method code (`06h`–`FEh`), kept without parameters.
    Reserved(u8),
}

/// A Stereo Display Interface Data Block: DisplayID 1.3 §4.13 (tag `10h`) or DisplayID 2.0
/// and 2.1a §4.6 (tag `27h`), one layout.
///
#[cfg_attr(
    feature = "alloc",
    doc = " Stored in [`DisplayIdCapabilities::stereo_interfaces`], one per block."
)]
#[cfg_attr(
    not(feature = "alloc"),
    doc = " Stored in `DisplayIdCapabilities::stereo_interfaces`, one per block."
)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayIdStereoInterface {
    /// The block's tag: `10h` (DisplayID 1.x) or `27h` (2.x).
    pub tag: u8,
    /// Which timings the block applies to.
    pub timing_scope: StereoTimingScope,
    /// The stereo interface method and its parameters.
    pub method: StereoViewingMethod,
    // Read through `timing_codes`, written through `push_timing_code`.
    #[cfg_attr(feature = "serde", serde(default))]
    timing_codes: CountedList<StereoTimingCode>,
}

impl DisplayIdStereoInterface {
    /// A block with `tag`, `timing_scope` and `method`, and no timing codes.
    pub fn new(tag: u8, timing_scope: StereoTimingScope, method: StereoViewingMethod) -> Self {
        Self {
            tag,
            timing_scope,
            method,
            timing_codes: CountedList::new(),
        }
    }

    /// Whether the block lists timing codes: [`StereoTimingScope::has_timing_codes`].
    pub fn has_timing_codes(&self) -> bool {
        self.timing_scope.has_timing_codes()
    }

    /// The block's timing codes, in order. Always empty without `alloc`, where there is
    /// nowhere to keep them; with it, empty when nothing gave the value a code, as when
    /// [`has_timing_codes`][Self::has_timing_codes] is `false` or the decoder was set not to
    /// read them. An empty list does not say the block listed none: see
    /// [`timing_codes_dropped`][Self::timing_codes_dropped].
    pub fn timing_codes(&self) -> &[StereoTimingCode] {
        self.timing_codes.as_slice()
    }

    /// How many timing codes were given to this value and not kept, up to `u16::MAX`: always
    /// 0 with `alloc`. It counts what this value was given. It is not serialized, so a value
    /// saved and loaded again has no record of what was dropped before.
    pub fn timing_codes_dropped(&self) -> u16 {
        self.timing_codes.dropped()
    }

    /// Adds a timing code after those held. Without `alloc` it is counted and not kept.
    pub fn push_timing_code(&mut self, code: StereoTimingCode) {
        self.timing_codes.push(code);
    }
}

/// Vendor-specific data block from DisplayID 2.x block 0x7E (§4.10).
///
/// The payload is an IEEE OUI identifying the vendor followed by `n` bytes of
/// vendor-defined data whose semantics this crate does not interpret. Consumers
/// match on `oui` to dispatch to a vendor-specific parser of their choice.
///
/// Multiple 0x7E blocks may appear in a single section — each is decoded and
/// appended to `DisplayIdCapabilities::vendor_specific` in payload order.
#[non_exhaustive]
#[cfg(any(feature = "alloc", feature = "std"))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayIdVendorSpecific {
    /// 3-byte IEEE OUI identifying the vendor (e.g. `[0x00, 0xD0, 0x46]` = Dolby).
    /// Bytes are stored in the order they appear in the payload (high-order byte first).
    pub oui: [u8; 3],
    /// Opaque vendor-defined payload following the OUI. Empty when the block carries
    /// only the OUI with no further data.
    pub data: Vec<u8>,
}

/// The image size from a DisplayID Display Parameters block (1.x `0x01`, 2.x `0x21`), in the
/// unit the block declares.
///
/// Block `0x01` is always in tenths of a millimetre; block `0x21` declares tenths or whole
/// millimetres (bit 7 of its revision byte). [`tenths_mm`][Self::tenths_mm] gives both in
/// the same unit, exactly.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayIdImageSize {
    /// Horizontal image size, in [`unit`][Self::unit]s.
    pub width: u16,
    /// Vertical image size, in [`unit`][Self::unit]s.
    pub height: u16,
    /// The unit of `width` and `height`.
    pub unit: ImageSizeUnit,
}

impl DisplayIdImageSize {
    /// Constructs an image size of `width` × `height` in `unit`s.
    pub const fn new(width: u16, height: u16, unit: ImageSizeUnit) -> Self {
        Self {
            width,
            height,
            unit,
        }
    }

    /// Width and height in tenths of a millimetre, whichever unit the block declared.
    ///
    /// ```
    /// use display_types::{DisplayIdImageSize, ImageSizeUnit};
    ///
    /// let size = DisplayIdImageSize::new(597, 336, ImageSizeUnit::Millimetre);
    /// assert_eq!(size.tenths_mm(), (5970, 3360));
    /// ```
    pub const fn tenths_mm(&self) -> (u32, u32) {
        let scale = match self.unit {
            ImageSizeUnit::TenthMillimetre => 1,
            ImageSizeUnit::Millimetre => 10,
        };
        (self.width as u32 * scale, self.height as u32 * scale)
    }
}

/// The unit of a [`DisplayIdImageSize`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSizeUnit {
    /// Tenths of a millimetre (0.1 mm).
    TenthMillimetre,
    /// Whole millimetres.
    Millimetre,
}

/// Rich capabilities extracted from a DisplayID 1.x or 2.x extension section.
///
/// Stored in `DisplayCapabilities` via `set_extension_data(0x70, ...)` by the dynamic
/// pipeline; retrieve with `caps.get_extension_data::<DisplayIdCapabilities>(0x70)`.
#[non_exhaustive]
#[cfg(any(feature = "alloc", feature = "std"))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayIdCapabilities {
    /// DisplayID version byte (0x10–0x1F for v1.x, 0x20 for v2.x).
    pub version: u8,
    /// Display product type: the section header's product type byte, byte 3 of the
    /// extension block. Its values depend on `version`: see [`product_type::v1`] and
    /// [`product_type::v2`].
    pub product_type: u8,
    /// IEEE OUI from the 2.x Product Identification block (0x20). Not a PNP ID.
    pub manufacturer_oui: Option<[u8; 3]>,
    /// Display parameters from 2.x block 0x21 (chromaticity, luminance, gamma).
    pub display_params_v2: Option<DisplayParamsV2>,
    /// Image size from the Display Parameters block (1.x `0x01`, 2.x `0x21`). `None` when
    /// there is no such block or it leaves either axis undefined (0).
    pub image_size: Option<DisplayIdImageSize>,
    /// Dynamic video timing range from 2.x block 0x25.
    pub dynamic_timing_range: Option<DynamicTimingRange>,
    /// Display interface features from 2.x block 0x26.
    pub interface_features: Option<DisplayInterfaceFeatures>,
    /// The Stereo Display Interface blocks (1.x `0x10`, 2.x `0x27`), in the order the EDID
    /// holds them, as many as the decoder was set to keep. Empty when there is none.
    pub stereo_interfaces: Vec<DisplayIdStereoInterface>,
    /// ContainerID UUID from 2.x block 0x29 (16 raw bytes).
    pub container_id: Option<[u8; 16]>,
    /// Vendor-specific data blocks from 2.x block 0x7E, in payload order.
    /// Empty when no 0x7E blocks were present.
    pub vendor_specific: Vec<DisplayIdVendorSpecific>,
}

#[cfg(any(feature = "alloc", feature = "std"))]
impl DisplayIdCapabilities {
    /// Constructs a `DisplayIdCapabilities`.
    pub fn new(version: u8, product_type: u8) -> Self {
        Self {
            version,
            product_type,
            manufacturer_oui: None,
            display_params_v2: None,
            image_size: None,
            dynamic_timing_range: None,
            interface_features: None,
            stereo_interfaces: Vec::new(),
            container_id: None,
            vendor_specific: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stereo timing scope is bits 7:6 of the revision byte (DisplayID 1.3 Table 4-64);
    /// bit 6 means the block lists timing codes. The revision bits below are ignored.
    #[test]
    fn stereo_timing_scope_from_bits_7_6() {
        let cases = [
            (0x01, StereoTimingScope::ExplicitTimingsOnly, false),
            (0x41, StereoTimingScope::ExplicitAndListedTimings, true),
            (0x87, StereoTimingScope::AllListedTimings, false),
            (0xC0, StereoTimingScope::ListedTimingCodesOnly, true),
        ];
        for (revision, scope, listed) in cases {
            assert_eq!(StereoTimingScope::from_revision(revision), scope);
            assert_eq!(scope.has_timing_codes(), listed);
        }
    }

    #[test]
    fn chromaticity_point_normalises_raw_to_unit_interval() {
        let white_d65 = ChromaticityPoint12 {
            x_raw: 1294, // ≈ 0.3158
            y_raw: 1347, // ≈ 0.3289
        };
        assert!((white_d65.x() - 0.31591797).abs() < 1e-6);
        assert!((white_d65.y() - 0.32885742).abs() < 1e-6);
    }

    #[test]
    fn chromaticity_point_endpoints() {
        let zero = ChromaticityPoint12::default();
        assert_eq!(zero.x(), 0.0);
        assert_eq!(zero.y(), 0.0);

        let max = ChromaticityPoint12 {
            x_raw: 4095,
            y_raw: 4095,
        };
        assert!(max.x() < 1.0);
        assert!(max.y() < 1.0);
    }

    #[test]
    fn display_technology_decodes_known_bytes() {
        assert_eq!(
            DisplayTechnology::from_byte(0x00),
            DisplayTechnology::Unspecified
        );
        assert_eq!(DisplayTechnology::from_byte(0x01), DisplayTechnology::Amlcd);
        assert_eq!(
            DisplayTechnology::from_byte(0x02),
            DisplayTechnology::Amoled
        );
    }

    #[test]
    fn display_technology_preserves_unknown_bytes() {
        assert_eq!(
            DisplayTechnology::from_byte(0x42),
            DisplayTechnology::Other(0x42)
        );
        assert_eq!(DisplayTechnology::Other(0x42).as_byte(), 0x42);
    }

    #[test]
    fn display_technology_round_trips() {
        for b in [0x00u8, 0x01, 0x02, 0x55, 0xFF] {
            let t = DisplayTechnology::from_byte(b);
            assert_eq!(t.as_byte(), b);
            assert_eq!(DisplayTechnology::from_byte(t.as_byte()), t);
        }
    }

    #[test]
    fn display_technology_other_rejects_canonical_bytes() {
        assert_eq!(DisplayTechnology::other(0x00), None);
        assert_eq!(DisplayTechnology::other(0x01), None);
        assert_eq!(DisplayTechnology::other(0x02), None);
    }

    #[test]
    fn display_technology_other_accepts_reserved_bytes() {
        assert_eq!(
            DisplayTechnology::other(0x42),
            Some(DisplayTechnology::Other(0x42))
        );
        assert_eq!(
            DisplayTechnology::other(0xFF),
            Some(DisplayTechnology::Other(0xFF))
        );
    }

    #[test]
    fn scan_orientation_round_trips_all_eight_codes() {
        for bits in 0u8..8 {
            let orient = ScanOrientation::from_bits(bits);
            assert_eq!(orient.as_bits(), bits);
        }
    }

    #[test]
    fn scan_orientation_codes_name_their_directions() {
        use ScanOrientation::*;
        let codes = [
            LeftRightTopBottom,
            RightLeftTopBottom,
            TopBottomRightLeft,
            BottomTopRightLeft,
            RightLeftBottomTop,
            LeftRightBottomTop,
            BottomTopLeftRight,
            TopBottomLeftRight,
        ];
        for (code, orientation) in (0u8..).zip(codes) {
            assert_eq!(ScanOrientation::from_bits(code), orientation);
            assert_eq!(orientation.as_bits(), code);
        }
    }

    #[test]
    fn color_depths_each_have_their_own_bit() {
        type Full = ColorDepthsFull;
        type Sub = ColorDepthsSubsampled;
        let full = [
            Full::BPC_6,
            Full::BPC_8,
            Full::BPC_10,
            Full::BPC_12,
            Full::BPC_14,
            Full::BPC_16,
        ];
        for (bit, depth) in (0..).zip(full) {
            assert_eq!(depth.bits(), 1 << bit);
        }
        let subsampled = [
            Sub::BPC_8,
            Sub::BPC_10,
            Sub::BPC_12,
            Sub::BPC_14,
            Sub::BPC_16,
        ];
        for (bit, depth) in (0..).zip(subsampled) {
            assert_eq!(depth.bits(), 1 << bit);
        }
    }

    #[test]
    fn scan_orientation_ignores_upper_bits() {
        assert_eq!(
            ScanOrientation::from_bits(0b1111_1000),
            ScanOrientation::LeftRightTopBottom
        );
        assert_eq!(
            ScanOrientation::from_bits(0b1111_1111),
            ScanOrientation::TopBottomLeftRight
        );
    }

    #[test]
    fn defaults_match_raster_convention() {
        assert_eq!(DisplayTechnology::default(), DisplayTechnology::Unspecified);
        assert_eq!(
            ScanOrientation::default(),
            ScanOrientation::LeftRightTopBottom
        );
    }

    #[test]
    fn color_depths_full_bit_layout() {
        // Wire byte 0b0010_1010 = 8 + 12 + 16 bpc.
        let depths = ColorDepthsFull::from_bits_truncate(0b0010_1010);
        assert!(depths.contains(ColorDepthsFull::BPC_8));
        assert!(depths.contains(ColorDepthsFull::BPC_12));
        assert!(depths.contains(ColorDepthsFull::BPC_16));
        assert!(!depths.contains(ColorDepthsFull::BPC_6));
        assert!(!depths.contains(ColorDepthsFull::BPC_10));
        assert!(!depths.contains(ColorDepthsFull::BPC_14));
        assert_eq!(depths.bits(), 0b0010_1010);
    }

    #[test]
    fn color_depths_subsampled_bit_layout() {
        // Wire byte 0b0001_0101 = 8 + 12 + 16 bpc (no 6 bpc bit).
        let depths = ColorDepthsSubsampled::from_bits_truncate(0b0001_0101);
        assert!(depths.contains(ColorDepthsSubsampled::BPC_8));
        assert!(depths.contains(ColorDepthsSubsampled::BPC_12));
        assert!(depths.contains(ColorDepthsSubsampled::BPC_16));
        assert!(!depths.contains(ColorDepthsSubsampled::BPC_10));
        assert!(!depths.contains(ColorDepthsSubsampled::BPC_14));
        assert_eq!(depths.bits(), 0b0001_0101);
    }

    #[test]
    fn color_depths_default_is_empty() {
        assert!(ColorDepthsFull::default().is_empty());
        assert!(ColorDepthsSubsampled::default().is_empty());
        assert!(
            DisplayInterfaceFeatures::default()
                .color_depth_rgb
                .is_empty()
        );
    }

    #[test]
    fn color_depths_subsampled_truncates_reserved_bits() {
        // Bit 5 is reserved for subsampled; from_bits_truncate drops it.
        let depths = ColorDepthsSubsampled::from_bits_truncate(0b0011_1111);
        assert_eq!(depths.bits(), 0b0001_1111);
    }

    fn stereo_block() -> DisplayIdStereoInterface {
        DisplayIdStereoInterface::new(
            0x10,
            StereoTimingScope::ListedTimingCodesOnly,
            StereoViewingMethod::Proprietary,
        )
    }

    #[test]
    fn a_pushed_timing_code_is_kept_or_counted() {
        let code = StereoTimingCode::new(StereoTimingCodeType::Vic, 16);
        let mut block = stereo_block();
        block.push_timing_code(code);
        if cfg!(any(feature = "alloc", feature = "std")) {
            assert_eq!(block.timing_codes(), [code]);
            assert_eq!(block.timing_codes_dropped(), 0);
        } else {
            assert_eq!(block.timing_codes(), []);
            assert_eq!(block.timing_codes_dropped(), 1);
        }
    }

    /// The fields and their order are what a positional format reads, so they are the same
    /// in every build: an empty list is written where none is kept.
    #[test]
    #[cfg(feature = "serde")]
    fn a_stereo_block_writes_the_same_fields_in_every_build() {
        use serde_test::{Token, assert_tokens};
        assert_tokens(
            &stereo_block(),
            &[
                Token::Struct {
                    name: "DisplayIdStereoInterface",
                    len: 4,
                },
                Token::Str("tag"),
                Token::U8(0x10),
                Token::Str("timing_scope"),
                Token::UnitVariant {
                    name: "StereoTimingScope",
                    variant: "ListedTimingCodesOnly",
                },
                Token::Str("method"),
                Token::UnitVariant {
                    name: "StereoViewingMethod",
                    variant: "Proprietary",
                },
                Token::Str("timing_codes"),
                Token::Seq { len: Some(0) },
                Token::SeqEnd,
                Token::StructEnd,
            ],
        );
    }

    #[test]
    #[cfg(feature = "serde")]
    fn a_stereo_block_loads_with_and_without_its_timing_codes() {
        let with = r#"{"tag":16,"timing_scope":"ListedTimingCodesOnly","method":"Proprietary",
            "timing_codes":[{"code_type":"Vic","code":16}]}"#;
        let mut expected = stereo_block();
        expected.push_timing_code(StereoTimingCode::new(StereoTimingCodeType::Vic, 16));
        assert_eq!(
            serde_json::from_str::<DisplayIdStereoInterface>(with).unwrap(),
            expected
        );
        // As a build without `alloc` wrote it before this field was in every build.
        let without = r#"{"tag":16,"timing_scope":"ListedTimingCodesOnly","method":"Proprietary"}"#;
        assert_eq!(
            serde_json::from_str::<DisplayIdStereoInterface>(without).unwrap(),
            stereo_block()
        );
    }
}
