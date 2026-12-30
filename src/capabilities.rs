use crate::attached::{ExtensionList, WarningList};
use crate::counted::CountedList;
use crate::mode_source::ModeSource;
use crate::transfer_slot::TransferSlot;

/// A reference-counted, type-erased warning value.
///
/// Any type that implements [`core::error::Error`] + [`Send`] + [`Sync`] + `'static` can be
/// wrapped in a `ParseWarning`. The built-in library variants use `EdidWarning`, but
/// custom handlers may push their own error types without wrapping them in `EdidWarning`.
///
/// Using [`Arc`][crate::prelude::Arc] (rather than `Box`) means `ParseWarning` is
/// [`Clone`], which lets warnings be copied from a parsed representation into
/// [`DisplayCapabilities`] without consuming the parsed result.
///
/// To inspect a specific variant, use the inherent `downcast_ref` method of
/// `dyn core::error::Error + Send + Sync + 'static`, which
/// [`iter_warnings`][DisplayCapabilities::iter_warnings] yields:
///
/// ```text
/// for w in caps.iter_warnings() {
///     if let Some(ew) = w.downcast_ref::<EdidWarning>() { ... }
/// }
/// ```
#[cfg(any(feature = "alloc", feature = "std"))]
pub type ParseWarning = crate::prelude::Arc<dyn core::error::Error + Send + Sync + 'static>;

/// Stereo viewing support decoded from DTD byte 17 bits 6, 5, and 0.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StereoMode {
    /// Normal display; no stereo (bits 6–5 = `0b00`; bit 0 is don't-care).
    #[default]
    None,
    /// Field-sequential stereo, right image when stereo sync = 1 (bits 6–5 = `0b01`, bit 0 = 0).
    FieldSequentialRightFirst,
    /// Field-sequential stereo, left image when stereo sync = 1 (bits 6–5 = `0b10`, bit 0 = 0).
    FieldSequentialLeftFirst,
    /// 2-way interleaved stereo, right image on even lines (bits 6–5 = `0b01`, bit 0 = 1).
    TwoWayInterleavedRightEven,
    /// 2-way interleaved stereo, left image on even lines (bits 6–5 = `0b10`, bit 0 = 1).
    TwoWayInterleavedLeftEven,
    /// 4-way interleaved stereo (bits 6–5 = `0b11`, bit 0 = 0).
    FourWayInterleaved,
    /// Side-by-side interleaved stereo (bits 6–5 = `0b11`, bit 0 = 1).
    SideBySideInterleaved,
}

/// How a Detailed Timing Descriptor's blanking was read with respect to its borders.
///
/// EDID 1.3 §3.12 counts the borders in the horizontal and vertical blanking; EDID 1.4
/// §3.12 does not. The two readings give the same mode a different line total, refresh
/// rate and [`h_blank`][VideoMode::h_blank] at the same pixel clock. They differ only for
/// a descriptor with non-zero borders.
///
/// Recorded on [`VideoMode::dtd_border_reading`] when the decoder's caller has settled
/// which reading applies. Not `#[non_exhaustive]`: the standards define exactly
/// these two, and a consumer should match them exhaustively.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtdBorderReading {
    /// The blanking includes the borders (EDID 1.3): the line total is active + blanking,
    /// and `h_blank` is the blanking less both borders.
    Edid13,
    /// The blanking excludes the borders (EDID 1.4): the line total is active + both
    /// borders + blanking, and `h_blank` is the blanking.
    Edid14,
}

/// The scan type of a mode, and for an interlaced mode how its fields share the frame's
/// vertical blanking.
///
/// Not `#[non_exhaustive]`: a consumer should match it exhaustively. [`FieldRule::Unknown`]
/// is the one state of "interlaced, timing not known".
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scan {
    /// Every frame is one scan of all lines.
    #[default]
    Progressive,
    /// Every frame is two fields, each holding alternate lines, with the given field rule.
    Interlaced(FieldRule),
}

/// How the two fields of an interlaced frame share its vertical blanking.
///
/// Not `#[non_exhaustive]`: a consumer should match it exhaustively.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldRule {
    /// The second field has one more blank line than the first: the frame's blanking is
    /// 2 × `v_blank` + 1. Every interlaced format but VIC 39.
    SecondFieldLonger,
    /// Both fields have the same blanking: the frame's blanking is 2 × `v_blank`
    /// (VIC 39, 1080i50 with 1250 lines).
    FieldsEqual,
    /// The producer knows the mode is interlaced but not its vertical timing
    /// (`v_blank` is `None`): a mode known only by its size and rate.
    Unknown,
}

/// The picture aspect ratio a source declares for a format: the shape of the picture, not of
/// the pixel grid. 720×480 is 4:3 as VIC 2 and 16:9 as VIC 3.
///
/// The eight ratios a DisplayID timing can declare (DisplayID 2.1a, Table 4-18).
/// `#[non_exhaustive]`: a later standard may add one.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureAspect {
    /// 1:1.
    R1_1,
    /// 5:4.
    R5_4,
    /// 4:3.
    R4_3,
    /// 15:9.
    R15_9,
    /// 16:9.
    R16_9,
    /// 16:10.
    R16_10,
    /// 64:27.
    R64_27,
    /// 256:135.
    R256_135,
}

/// The DTD image size codes that state an aspect instead of a size, `(width, height)` in
/// the descriptor's millimetre fields: 16 and 9 for 16:9, 4 and 3 for 4:3 (VESA E-EDID,
/// the detailed timing's image size fields).
const DTD_SIZE_CODE_16_9: (u16, u16) = (16, 9);
const DTD_SIZE_CODE_4_3: (u16, u16) = (4, 3);

impl PictureAspect {
    /// The ratio as its name states it: `(width, height)`, so `R16_9` is `(16, 9)`.
    pub const fn ratio(self) -> (u16, u16) {
        match self {
            Self::R1_1 => (1, 1),
            Self::R5_4 => (5, 4),
            Self::R4_3 => (4, 3),
            Self::R15_9 => (15, 9),
            Self::R16_9 => (16, 9),
            Self::R16_10 => (16, 10),
            Self::R64_27 => (64, 27),
            Self::R256_135 => (256, 135),
        }
    }

    /// The aspect a `width` by `height` picture reduces to, if it is one of the eight, or
    /// `None` for any other shape (720×480 is 3:2) and for a zero side.
    ///
    /// This is arithmetic on the sizes, not a declaration: a mode that states no aspect has
    /// none, whatever its size. A parser calls it where the data says the aspect is calculated
    /// from the active size.
    pub const fn from_size(width: u16, height: u16) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let mut i = 0;
        while i < Self::ALL.len() {
            let (w, h) = Self::ALL[i].ratio();
            // width / height == w / h, without division.
            if width as u32 * h as u32 == height as u32 * w as u32 {
                return Some(Self::ALL[i]);
            }
            i += 1;
        }
        None
    }

    /// The aspect a Detailed Timing Descriptor declares by its image size, in millimetres:
    /// 16 × 9 is 16:9 and 4 × 3 is 4:3 (VESA E-EDID, Table 3.21, note 18.2: a display lists
    /// these for a DTV timing in place of a size), and any other size, including 0 × 0, is
    /// a size and declares nothing.
    ///
    /// A parser applies it to the size bytes of a descriptor; a real 16 mm × 9 mm panel
    /// reads as 16:9, which is why a parser keeps the millimetre reading a setting.
    pub const fn from_dtd_image_size(width_mm: u16, height_mm: u16) -> Option<Self> {
        match (width_mm, height_mm) {
            DTD_SIZE_CODE_16_9 => Some(Self::R16_9),
            DTD_SIZE_CODE_4_3 => Some(Self::R4_3),
            _ => None,
        }
    }

    /// The aspect a standard timing's two aspect bits state (bits 7:6 of its second byte):
    /// `00` is 16:10, or 1:1 when `one_to_one` (EDID before 1.3), `01` is 4:3, `10` is 5:4
    /// and `11` is 16:9. Only the low two bits of `bits` are read.
    pub const fn from_standard_timing_bits(bits: u8, one_to_one: bool) -> Self {
        match bits & 0b11 {
            0b00 if one_to_one => Self::R1_1,
            0b00 => Self::R16_10,
            0b01 => Self::R4_3,
            0b10 => Self::R5_4,
            _ => Self::R16_9,
        }
    }

    /// The aspect a CVT 3-byte code's two aspect bits state (bits 3:2 of its second byte):
    /// `00` is 4:3, `01` is 16:9, `10` is 16:10 and `11` is 15:9. Only the low two bits of
    /// `bits` are read.
    pub const fn from_cvt_code_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0b00 => Self::R4_3,
            0b01 => Self::R16_9,
            0b10 => Self::R16_10,
            _ => Self::R15_9,
        }
    }

    /// The aspect a DisplayID Type VI timing's aspect multiplier states, when it is one of
    /// the eight. The multiplier (byte 14) is a ratio in steps of 3/256, from 0 to 2.99
    /// (DisplayID 1.3, Table 4-28), so no ratio but 1:1 is exact: a multiplier names an
    /// aspect when it is the floor or the ceiling of that ratio's value in steps. The eight
    /// ratios are at least five steps apart, so no multiplier names two. Any other
    /// multiplier, 0 included, names none.
    ///
    /// The tolerance is this crate's: the standard defines the field and says nothing of
    /// how a ratio is rounded into it, and no implementation read here takes it as an aspect:
    /// edid-decode uses it for the width of the image's size (v4l-utils `d2e89246cefc`
    /// `utils/edid-decode/parse-displayid-block.cpp:1155`–`:1161`), libdisplay-info
    /// (`548330bca9bd` `displayid.c:669`–`:670`) accepts the block without parsing it, and
    /// Linux and NVIDIA's open-gpu-kernel-modules do not handle Type VI.
    pub const fn from_aspect_multiplier(multiplier: u8) -> Option<Self> {
        let mut i = 0;
        while i < Self::ALL.len() {
            let (w, h) = Self::ALL[i].ratio();
            // The ratio w/h in steps of 3/256 is w * 256 / (h * 3).
            let (num, den) = (w as u32 * 256, h as u32 * 3);
            let (floor, ceil) = (num / den, num.div_ceil(den));
            let m = multiplier as u32;
            if m >= floor && m <= ceil {
                return Some(Self::ALL[i]);
            }
            i += 1;
        }
        None
    }

    /// The eight aspects, in the order of their DisplayID codes 0 to 7.
    const ALL: [Self; 8] = [
        Self::R1_1,
        Self::R5_4,
        Self::R4_3,
        Self::R15_9,
        Self::R16_9,
        Self::R16_10,
        Self::R64_27,
        Self::R256_135,
    ];
}

/// The 4-bit aspect code of a DisplayID timing: bits 3:0 of a Type I, Type III or Type VII
/// timing's byte, and of the CTA video timing block's.
///
/// Values 0 to 7 are the eight ratios of [`PictureAspect`]; 8 and 9 to 15 are not. What 8
/// means depends on the generation, which the block type tells: DisplayID 1.x calls it not
/// defined, 2.x calls it calculated from the active size ([`PictureAspect::from_size`]). The
/// parser, which knows the block type, applies it.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AspectCode {
    /// Values 0 to 7: one of the eight ratios.
    Ratio(PictureAspect),
    /// Value 8: undefined in DisplayID 1.x, calculated from the active size in 2.x.
    Undefined,
    /// Values 9 to 15: reserved. Holds the value.
    Reserved(u8),
}

impl AspectCode {
    /// The value that is [`Undefined`][Self::Undefined]: 8.
    pub const UNDEFINED_VALUE: u8 = 8;

    /// The code in bits 3:0 of `byte`; the upper bits are not part of it.
    pub const fn from_byte(byte: u8) -> Self {
        let code = byte & 0x0F;
        if (code as usize) < PictureAspect::ALL.len() {
            Self::Ratio(PictureAspect::ALL[code as usize])
        } else if code == Self::UNDEFINED_VALUE {
            Self::Undefined
        } else {
            Self::Reserved(code)
        }
    }
}

/// How the decoder of an interlaced descriptor settled its reading.
///
/// Exhaustive: a reading is chosen by the caller, assumed, or not in question.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterlaceReading {
    /// The decoder's caller chose the reading (piaf: a `Fixed` policy).
    Chosen(InterlaceDecoding),
    /// The decoder applied its default where the readings give different modes, and warned.
    Assumed(InterlaceDecoding),
    /// The decoder applied its default where the readings give the same mode.
    Agreed(InterlaceDecoding),
}

/// The ambiguity an [`InterlaceReading`] settles, with the reading applied.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterlaceDecoding {
    /// How an interlaced Detailed Timing Descriptor's vertical values are read.
    Dtd(DtdInterlaceReading),
    /// How an interlaced DisplayID detailed timing's vertical values are read.
    DisplayId(DisplayIdInterlaceReading),
    /// Whether an interlaced DisplayID Type III timing's stored rate is the field or the
    /// frame rate.
    TypeIiiRate(TypeIiiRate),
}

/// How an interlaced Detailed Timing Descriptor's vertical values are read.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtdInterlaceReading {
    /// The vertical values are field lines (default). edid-decode doubles the active lines
    /// (v4l-utils `d2e89246cefc`, `utils/edid-decode/parse-base-block.cpp:1092`–`:1094`);
    /// fbdev doubles active lines, porches and sync (Linux `4dce97c6c265`,
    /// `drivers/video/fbdev/core/fbmon.c:591`–`:596`); NVIDIA keeps the stored values as
    /// field lines (open-gpu-kernel-modules `a4b95f6a2db0`,
    /// `src/common/modeset/timing/nvt_edid.c:558`–`:562`).
    FieldLines,
    /// Field lines only at the seven CEA interlaced sizes, frame lines otherwise: Linux
    /// converts only those sizes and takes any other interlaced DTD as frame lines (Linux
    /// `4dce97c6c265`, `drivers/gpu/drm/drm_edid.c:3516`–`:3542`); the X server does the
    /// same (`3e446104fe60`, `hw/xfree86/modes/xf86EdidModes.c:536`–`:557`).
    FieldLinesAtCeaSizes,
}

/// How an interlaced DisplayID detailed timing's vertical values are read.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayIdInterlaceReading {
    /// Active and blanking in frame lines, front porch and sync per field (default).
    FrameActive,
    /// Every vertical value in field lines: NVIDIA keeps the stored values as a field's
    /// (open-gpu-kernel-modules `a4b95f6a2db0`,
    /// `src/common/modeset/timing/nvt_edidext_displayid.c:519`–`:533`); L4T doubles the
    /// height, porches and sync (OE4T linux-tegra-4.9 `ea4853708c52`,
    /// `nvidia/drivers/video/tegra/dc/edid_disp_id_ext.c:103`–`:108`).
    FieldLines,
    /// Active and blanking in frame lines; front porch, sync and back porch each halved, as
    /// edid-decode does (v4l-utils `d2e89246cefc`,
    /// `utils/edid-decode/parse-displayid-block.cpp:359`–`:364`).
    FrameHalved,
}

/// Whether an interlaced DisplayID Type III timing's stored rate is the field or the frame
/// rate.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeIiiRate {
    /// The stored rate is the field rate (default), as NVIDIA reads it
    /// (open-gpu-kernel-modules `a4b95f6a2db0`,
    /// `src/common/modeset/timing/nvt_edidext_displayid.c:704`–`:741`).
    Field,
    /// The stored rate is the frame rate, CVT's input, as libdisplay-info's tool reads it
    /// (`548330bca9bd`, `di-edid-decode/displayid.c:280`–`:282`).
    Frame,
}

/// CVT formula selector for DisplayID 2.x Type IX (`0x24`) and Type V (`0x11`)
/// Formula-Based Timings.
///
/// Decoded from byte 0 bits 2:0. Identifies which CVT variant the consumer should use
/// to derive blanking parameters and pixel clock from the `(width, height, refresh_rate)`
/// triple stored on [`VideoMode`]. Codes `3`–`7` are reserved by DisplayID 2.x;
/// unknown encodings are surfaced as [`CvtAlgorithm::Reserved`] so a future value
/// does not block decoding of the rest of the descriptor.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvtAlgorithm {
    /// Standard CVT (no reduced blanking) (encoding `0`).
    Cvt,
    /// CVT-RB v1 (encoding `1`).
    CvtRb,
    /// CVT-R2 / CVT-RB v2 (encoding `2`).
    CvtR2,
    /// Reserved encoding (`3`–`7`) preserved verbatim so unknown values do not block
    /// decoding of the rest of the descriptor.
    Reserved(u8),
}

impl CvtAlgorithm {
    /// Decodes the 3-bit CVT algorithm field (Type V/IX descriptor byte 0 bits 2:0).
    /// Upper bits of the input are ignored.
    pub const fn from_bits(b: u8) -> Self {
        match b & 0x07 {
            0 => Self::Cvt,
            1 => Self::CvtRb,
            2 => Self::CvtR2,
            other => Self::Reserved(other),
        }
    }
}

/// Stereo timing mode decoded from Type V (`0x11`) and Type IX (`0x24`) descriptor byte 0
/// bits 6:5. Indicates whether the timing is for a mono display, stereo-only, or
/// user-selectable.
///
/// This is distinct from [`StereoMode`], which describes the specific stereo viewing method
/// decoded from a Detailed Timing Descriptor.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeIxStereoMode {
    /// Mono timing (bits 6:5 = `0b00`).
    Mono,
    /// 3D stereo timing (bits 6:5 = `0b01`).
    Stereo,
    /// Mono or 3D stereo depending on user action (bits 6:5 = `0b10`).
    MonoOrStereoByUser,
    /// Reserved (bits 6:5 = `0b11`).
    Reserved,
}

/// Sync signal definition decoded from DTD byte 17 bits 4–1.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDefinition {
    /// Analog composite sync (bit 4 = 0, bit 3 = 0).
    AnalogComposite {
        /// H-sync pulse present during V-sync (serrations).
        serrations: bool,
        /// Sync on all three RGB signals (`true`) or green only (`false`).
        sync_on_all_rgb: bool,
    },
    /// Bipolar analog composite sync (bit 4 = 0, bit 3 = 1).
    BipolarAnalogComposite {
        /// H-sync pulse present during V-sync (serrations).
        serrations: bool,
        /// Sync on all three RGB signals (`true`) or green only (`false`).
        sync_on_all_rgb: bool,
    },
    /// Digital composite sync on H-sync pin (bit 4 = 1, bit 3 = 0).
    DigitalComposite {
        /// H-sync pulse present during V-sync (serrations).
        serrations: bool,
        /// H-sync polarity outside V-sync: `true` = positive.
        h_sync_positive: bool,
    },
    /// Digital separate sync (bit 4 = 1, bit 3 = 1).
    DigitalSeparate {
        /// V-sync polarity: `true` = positive.
        v_sync_positive: bool,
        /// H-sync polarity: `true` = positive.
        h_sync_positive: bool,
    },
}

/// A display refresh rate expressed as an exact rational number (numerator/denominator in Hz).
///
/// Integer rates (60 Hz, 120 Hz, etc.) use `denom = 1`. NTSC-derived fractional rates use
/// `denom = 1001` (e.g. 60000/1001 ≈ 59.94 Hz, 24000/1001 ≈ 23.976 Hz).
///
/// Always stored in lowest terms: all constructors (including `Deserialize`) apply GCD
/// reduction, so `==`, `Hash`, and `Ord` are consistent and a given rate has exactly one
/// canonical representation.
///
/// Use [`RefreshRate::integral`] for integer rates and [`RefreshRate::fractional`] for all
/// others. `From<u32>` and `From<u16>` are implemented as `integral` conversions, so
/// integer literals work wherever `impl Into<RefreshRate>` is accepted.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(try_from = "RefreshRateRepr", into = "RefreshRateRepr")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RefreshRate {
    numer: u32,
    denom: u32,
}

#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
struct RefreshRateRepr {
    numer: u32,
    denom: u32,
}

#[cfg(feature = "serde")]
impl core::convert::TryFrom<RefreshRateRepr> for RefreshRate {
    type Error = &'static str;
    fn try_from(r: RefreshRateRepr) -> Result<Self, Self::Error> {
        if r.denom == 0 {
            Err("RefreshRate denominator must not be zero")
        } else {
            Ok(Self::fractional(r.numer, r.denom))
        }
    }
}

#[cfg(feature = "serde")]
impl From<RefreshRate> for RefreshRateRepr {
    fn from(r: RefreshRate) -> Self {
        Self {
            numer: r.numer,
            denom: r.denom,
        }
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

impl RefreshRate {
    /// Constructs an integer refresh rate (e.g. `RefreshRate::integral(60)` → 60/1).
    pub fn integral(hz: u32) -> Self {
        Self {
            numer: hz,
            denom: 1,
        }
    }

    /// Constructs an exact rational refresh rate, reduced to lowest terms.
    ///
    /// # Panics
    ///
    /// Panics if `denom` is zero.
    pub fn fractional(numer: u32, denom: u32) -> Self {
        assert!(denom != 0, "RefreshRate denominator must not be zero");
        let g = gcd(numer, denom);
        Self {
            numer: numer / g,
            denom: denom / g,
        }
    }

    /// Constructs a refresh rate from a `numer/denom` ratio in Hz, reduced to lowest terms.
    ///
    /// Useful when the rate is computed from intermediate values that exceed `u32`, such as
    /// `pixel_clock_hz / (h_total × v_total)` for detailed-timing descriptors. Reduces in
    /// `u64` then narrows to `u32`.
    ///
    /// Returns `None` if `denom` is zero or if the reduced fraction does not fit in `u32`.
    ///
    /// ```
    /// use display_types::RefreshRate;
    ///
    /// // NTSC-style fractional rate computed from a large numerator and denominator.
    /// let r = RefreshRate::from_ratio(60_000_000, 1_001_000).unwrap();
    /// assert_eq!(r, RefreshRate::fractional(60_000, 1_001));
    /// ```
    pub fn from_ratio(numer: u64, denom: u64) -> Option<Self> {
        if denom == 0 {
            return None;
        }
        let g = gcd_u64(numer, denom);
        let n = u32::try_from(numer / g).ok()?;
        let d = u32::try_from(denom / g).ok()?;
        Some(Self { numer: n, denom: d })
    }

    /// Numerator of the reduced fraction, in Hz.
    pub fn numer(self) -> u32 {
        self.numer
    }

    /// Denominator of the reduced fraction (1 for integer rates, 1001 for NTSC-derived rates).
    pub fn denom(self) -> u32 {
        self.denom
    }

    /// Returns the rate rounded to the nearest hertz, halves up.
    ///
    /// ```
    /// use display_types::RefreshRate;
    ///
    /// assert_eq!(RefreshRate::fractional(60000, 1001).rounded_hz(), 60);
    /// assert_eq!(RefreshRate::fractional(59, 2).rounded_hz(), 30);
    /// ```
    pub fn rounded_hz(self) -> u32 {
        let numer = u64::from(self.numer);
        let denom = u64::from(self.denom);
        // `denom >= 1`, so the quotient is at most `numer` and fits `u32`.
        ((2 * numer + denom) / (2 * denom)) as u32
    }

    /// Returns the refresh rate as `f64`.
    pub fn as_f64(self) -> f64 {
        self.numer as f64 / self.denom as f64
    }
}

impl PartialOrd for RefreshRate {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl core::cmp::Ord for RefreshRate {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        (self.numer as u64 * other.denom as u64).cmp(&(other.numer as u64 * self.denom as u64))
    }
}

impl core::fmt::Display for RefreshRate {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.denom == 1 {
            write!(f, "{} Hz", self.numer)
        } else {
            write!(f, "{}/{} Hz", self.numer, self.denom)
        }
    }
}

impl From<u32> for RefreshRate {
    fn from(hz: u32) -> Self {
        Self::integral(hz)
    }
}

impl From<u16> for RefreshRate {
    fn from(hz: u16) -> Self {
        Self::integral(hz as u32)
    }
}

/// A display video mode expressed as resolution, refresh rate, and scan type.
///
/// Use [`VideoMode::new`] to construct a mode with only identity fields (the common case
/// for modes decoded from standard timing or SVD entries). Use
/// [`VideoMode::with_detailed_timing`] to add the blanking-interval and signal fields
/// available from a Detailed Timing Descriptor or equivalent.
///
/// # The interlaced convention
///
/// Every producer of a `VideoMode` follows one convention for the vertical fields of an
/// interlaced mode:
///
/// 1. [`height`][Self::height] is the frame's active lines (1080 for 1080i). It may be odd
///    (DisplayID allows it; a field then holds half lines).
/// 2. [`refresh_rate`][Self::refresh_rate] is the field rate (60 for 1080i60). A mode
///    decoded from a descriptor that carries a pixel clock and totals has the rate computed
///    exactly from the clock and the frame total, half line included; a mode from a table
///    ([`vic_to_mode`][crate::cea861::vic_to_mode], [`dmt_to_mode`][crate::dmt::dmt_to_mode])
///    has the table's nominal rate; a mode with a stated rate and no clock has the stated
///    rate.
/// 3. [`scan`][Self::scan] carries the field rule: [`Scan::Interlaced`] holds a
///    [`FieldRule`] saying how the two fields share the frame's vertical blanking.
/// 4. Porches, sync and blanking are the first field's, the field without the extra line:
///    [`v_front_porch`][Self::v_front_porch], [`v_sync_width`][Self::v_sync_width] and
///    [`v_blank`][Self::v_blank] (front porch, sync and back porch of that field, borders
///    excluded, as [`h_blank`][Self::h_blank] excludes them). For a progressive mode
///    `v_blank` is the frame's vertical blanking.
/// 5. The extra line of [`FieldRule::SecondFieldLonger`] is on the second field's back
///    porch. A timing generator that needs both fields' porches takes it from there.
/// 6. [`v_border`][Self::v_border] counts lines per field, as a Detailed Timing Descriptor
///    stores it. An interlaced frame's active lines including borders are
///    `height + 4 × v_border`.
/// 7. The frame total follows: progressive, `height + 2 × v_border + v_blank`; interlaced,
///    `height + 4 × v_border + 2 × v_blank`, plus 1 for `SecondFieldLonger`.
///    [`frame_total_lines`][Self::frame_total_lines] computes it.
///
/// Converting such a mode to a 2D mode without pixel repetition in a DRM-style mode line is
/// then arithmetic: `vdisplay = height`, `vsync_start = height + 2 × v_front_porch`,
/// `vsync_end = vsync_start + 2 × v_sync_width`, `vtotal = frame_total_lines()`.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoMode {
    /// Horizontal resolution in pixels.
    pub width: u16,
    /// Vertical resolution in lines: the frame's active lines, for an interlaced mode too
    /// (1080 for 1080i). It may be odd.
    pub height: u16,
    /// Refresh rate as an exact rational number in Hz, or `None` when unspecified
    /// (e.g. a default-constructed `VideoMode` whose rate has not been set).
    ///
    /// For an interlaced mode this is the field rate (60 for 1080i60), exact when the mode
    /// comes from a descriptor with a pixel clock and totals.
    pub refresh_rate: Option<RefreshRate>,
    /// Progressive, or interlaced with the rule by which the fields share the frame's
    /// vertical blanking (default [`Scan::Progressive`]).
    pub scan: Scan,
    /// Horizontal front porch in pixels (0 when not decoded from a DTD).
    pub h_front_porch: u16,
    /// Horizontal sync pulse width in pixels (0 when not decoded from a DTD).
    pub h_sync_width: u16,
    /// Horizontal blanking in pixels: front porch, sync and back porch, not including
    /// borders (`h_total = width + 2 × h_border + h_blank`).
    ///
    /// `None` when the source does not give it (standard timings, SVDs resolved without a
    /// table, CVT-coded timings before the CVT formula is applied). Set by
    /// [`vic_to_mode`][crate::cea861::vic_to_mode],
    /// [`dmt_to_mode`][crate::dmt::dmt_to_mode], and by parsers via
    /// [`with_h_blank`][Self::with_h_blank]. Link capacity checks that work per line (HDMI
    /// FRL) need it; `pixel_clock_khz` alone does not give it.
    pub h_blank: Option<u16>,
    /// Vertical front porch in lines (0 when not decoded from a DTD). For an interlaced
    /// mode, the first field's.
    pub v_front_porch: u16,
    /// Vertical sync pulse width in lines (0 when not decoded from a DTD). For an
    /// interlaced mode, the first field's.
    pub v_sync_width: u16,
    /// Horizontal border width in pixels on each side of the active area (0 when not from a DTD).
    pub h_border: u8,
    /// Vertical border height in lines on each side of the active area (0 when not from a
    /// DTD). For an interlaced mode this counts lines per field, as a Detailed Timing
    /// Descriptor stores it: the frame's active lines including borders are
    /// `height + 4 × v_border`.
    pub v_border: u8,
    /// Vertical blanking in lines: front porch, sync and back porch, not including borders
    /// (`frame_total = height + 2 × v_border + v_blank` for a progressive mode).
    ///
    /// For an interlaced mode it is the first field's blanking, the field without the extra
    /// line of [`FieldRule::SecondFieldLonger`]; see [`frame_total_lines`][Self::frame_total_lines].
    /// `None` when the source does not give it. Set by
    /// [`vic_to_mode`][crate::cea861::vic_to_mode],
    /// [`dmt_to_mode`][crate::dmt::dmt_to_mode], and by parsers via
    /// [`with_v_blank`][Self::with_v_blank].
    #[cfg_attr(feature = "serde", serde(default))]
    pub v_blank: Option<u16>,
    /// The reading of a Detailed Timing Descriptor's blanking with respect to its borders,
    /// when it was settled.
    ///
    /// `None` when it was not: the mode does not come from a DTD, or the decoder took its
    /// default reading as an assumption (piaf reads EDID 1.3 and warns when the descriptor
    /// has borders). `Some` when the decoder's caller chose the reading; the timing fields
    /// follow it, and a consumer need not consider the other one.
    pub dtd_border_reading: Option<DtdBorderReading>,
    /// How the decoder settled the reading of an ambiguous interlaced descriptor.
    ///
    /// `Some` for every interlaced mode a decoder reads from a descriptor whose vertical
    /// values can be read more than one way (a Detailed Timing Descriptor, a DisplayID
    /// detailed timing, an interlaced DisplayID Type III timing); `None` for progressive
    /// modes, table modes and modes a caller builds.
    #[cfg_attr(feature = "serde", serde(default))]
    pub interlace_reading: Option<InterlaceReading>,
    /// Stereo viewing support (default [`StereoMode::None`] for non-DTD modes).
    pub stereo: StereoMode,
    /// Sync signal definition (`None` for non-DTD modes).
    pub sync: Option<SyncDefinition>,
    /// Pixel clock in kHz (`None` for modes not decoded from a Detailed Timing Descriptor).
    pub pixel_clock_khz: Option<u32>,
    /// The declaration this mode was decoded from, or the table it was taken from.
    ///
    /// `None` for modes constructed directly via [`VideoMode::new`] without a table lookup,
    /// and for a declaration decoded without its EDID block number.
    pub source: Option<ModeSource>,
    /// CVT formula selector for DisplayID 2.x Type V/IX timings (`None` for all other sources).
    /// Consumers can use this to derive blanking and pixel clock from `(width, height,
    /// refresh_rate)` via the named CVT variant.
    pub cvt_algorithm: Option<CvtAlgorithm>,
    /// `true` when the declaration explicitly indicates YCbCr 4:2:0 support for this timing,
    /// in addition to its other encodings. Decoders set it from DisplayID 2.x Type VII byte 3
    /// bit 7 from block revision 2 ("YCC 420 Support", DisplayID 2.1a §4.3.1, Table 4-18)
    /// and, where they read it that way, from the same bit of a Type VII carried in a CTA
    /// data block and of a DisplayID 1.3 Type I (implementations differ on both). `false`
    /// means no support is indicated here, not that there is none: "other data blocks may be
    /// used to indicate support" (same table). It does not mean 4:2:0 only.
    ///
    /// Where else 4:2:0 support is declared: the Display Interface Features data block (a
    /// 4:2:0 colour depth and a minimum pixel rate for the whole display), and the VICs
    /// the YCbCr 4:2:0 Video Data Block lists, which only that format carries
    /// (`Cea861Capabilities::y420_vics`), with the Capability Map. Neither sets this flag.
    /// Defaults to `false` for all other sources.
    pub y420: bool,
    /// `true` when NTSC-style fractional refresh rate (× 1000/1001) is supported alongside
    /// this timing. Decoded from Type V and Type IX descriptor byte 0 bit 3.
    /// Defaults to `false` for all other sources.
    pub ntsc_fractional_refresh: bool,
    /// Per-mode stereo indicator from Type V (`0x11`) and Type IX (`0x24`) descriptor byte 0
    /// bits 6:5. `None` for all other timing sources.
    pub type_ix_stereo: Option<TypeIxStereoMode>,
    /// The picture aspect the source declares for this format (`None` when it declares
    /// none). It is not the shape of the pixel grid: VICs 2 and 3 share 720×480 and differ
    /// only here. [`vic_to_mode`][crate::cea861::vic_to_mode] fills it from the table; a
    /// parser fills it where the data declares one of the eight ratios.
    #[cfg_attr(feature = "serde", serde(default))]
    pub picture_aspect: Option<PictureAspect>,
}

impl VideoMode {
    /// Constructs a `VideoMode` with the given identity fields.
    ///
    /// `interlaced` `true` gives [`Scan::Interlaced`] with [`FieldRule::Unknown`] (a mode
    /// known only by its size and rate), `false` gives [`Scan::Progressive`]; use
    /// [`with_scan`][Self::with_scan] to set a known field rule.
    ///
    /// All blanking-interval fields (`h_front_porch`, `h_sync_width`, `v_front_porch`,
    /// `v_sync_width`, `h_border`, `v_border`) default to `0`, `stereo` defaults to
    /// [`StereoMode::None`], and `sync`, `h_blank` and `v_blank` default to `None`. Use
    /// [`with_detailed_timing`][Self::with_detailed_timing] to set the porches, sync
    /// widths, borders, stereo and sync when decoding from a Detailed Timing Descriptor,
    /// and [`with_h_blank`][Self::with_h_blank] for the horizontal blanking.
    pub fn new(
        width: u16,
        height: u16,
        refresh_rate: impl Into<RefreshRate>,
        interlaced: bool,
    ) -> Self {
        Self {
            width,
            height,
            refresh_rate: Some(refresh_rate.into()),
            scan: if interlaced {
                Scan::Interlaced(FieldRule::Unknown)
            } else {
                Scan::Progressive
            },
            ..Self::default()
        }
    }

    /// Returns `true` when the mode is interlaced, whatever its field rule.
    pub fn is_interlaced(&self) -> bool {
        matches!(self.scan, Scan::Interlaced(_))
    }

    /// Returns `true` when the mode is a stereo timing: [`stereo`][Self::stereo] is not
    /// [`StereoMode::None`], or [`type_ix_stereo`][Self::type_ix_stereo] is
    /// [`TypeIxStereoMode::Stereo`].
    ///
    /// [`MonoOrStereoByUser`][TypeIxStereoMode::MonoOrStereoByUser] can be used as mono, and
    /// [`Mono`][TypeIxStereoMode::Mono] and [`Reserved`][TypeIxStereoMode::Reserved] are not
    /// stereo.
    ///
    /// ```
    /// use display_types::{StereoMode, TypeIxStereoMode, VideoMode};
    ///
    /// let mode = VideoMode::new(1920, 1080, 60u32, false);
    /// assert!(!mode.is_stereo());
    /// assert!(mode.with_type_ix_stereo(TypeIxStereoMode::Stereo).is_stereo());
    /// ```
    pub const fn is_stereo(&self) -> bool {
        !matches!(self.stereo, StereoMode::None)
            || matches!(self.type_ix_stereo, Some(TypeIxStereoMode::Stereo))
    }

    /// The frame's total lines, vertical blanking and borders included, or `None` when the
    /// mode does not give it: [`v_blank`][Self::v_blank] is `None` or the field rule is
    /// [`FieldRule::Unknown`].
    ///
    /// Progressive: `height + 2 × v_border + v_blank`. Interlaced:
    /// `height + 4 × v_border + 2 × v_blank`, plus 1 for [`FieldRule::SecondFieldLonger`].
    ///
    /// ```
    /// use display_types::{FieldRule, Scan, VideoMode};
    ///
    /// let mode = VideoMode::new(1920, 1080, 60u32, true)
    ///     .with_scan(Scan::Interlaced(FieldRule::SecondFieldLonger))
    ///     .with_v_blank(22);
    /// assert_eq!(mode.frame_total_lines(), Some(1125));
    /// ```
    pub fn frame_total_lines(&self) -> Option<u32> {
        let v_blank = u32::from(self.v_blank?);
        let height = u32::from(self.height);
        let border = u32::from(self.v_border);
        match self.scan {
            Scan::Progressive => Some(height + 2 * border + v_blank),
            Scan::Interlaced(FieldRule::Unknown) => None,
            Scan::Interlaced(FieldRule::SecondFieldLonger) => {
                Some(height + 4 * border + 2 * v_blank + 1)
            }
            Scan::Interlaced(FieldRule::FieldsEqual) => Some(height + 4 * border + 2 * v_blank),
        }
    }

    /// Sets the scan type, returning the updated mode.
    ///
    /// The combinations a producer emits: [`Scan::Progressive`] with
    /// [`v_blank`][Self::v_blank] `Some` or `None`;
    /// `Scan::Interlaced(FieldRule::SecondFieldLonger)` or
    /// `Scan::Interlaced(FieldRule::FieldsEqual)` with `v_blank` `Some`;
    /// `Scan::Interlaced(FieldRule::Unknown)` with `v_blank` `None`.
    ///
    /// ```
    /// use display_types::{FieldRule, Scan, VideoMode};
    ///
    /// let mode = VideoMode::new(1920, 1080, 50u32, true)
    ///     .with_scan(Scan::Interlaced(FieldRule::FieldsEqual));
    /// assert!(mode.is_interlaced());
    /// ```
    pub fn with_scan(mut self, scan: Scan) -> Self {
        self.scan = scan;
        self
    }

    /// Sets the vertical blanking in lines (front porch, sync and back porch, not including
    /// borders; the first field's for an interlaced mode), returning the updated mode.
    ///
    /// The combinations a producer emits: a progressive mode with `v_blank` `Some` or
    /// `None`; an interlaced mode with a [`FieldRule`] of `SecondFieldLonger` or
    /// `FieldsEqual` with `Some`; an interlaced mode with `FieldRule::Unknown` with `None`.
    ///
    /// ```
    /// use display_types::VideoMode;
    ///
    /// // 1920×1080 @ 60 Hz progressive: 1125 total lines.
    /// let mode = VideoMode::new(1920, 1080, 60u32, false).with_v_blank(45);
    /// assert_eq!(mode.frame_total_lines(), Some(1125));
    /// ```
    pub fn with_v_blank(mut self, v_blank: u16) -> Self {
        self.v_blank = Some(v_blank);
        self
    }

    /// Records how the decoder settled the reading of an ambiguous interlaced descriptor,
    /// returning the updated mode.
    pub fn with_interlace_reading(mut self, reading: InterlaceReading) -> Self {
        self.interlace_reading = Some(reading);
        self
    }

    /// Sets the exact pixel clock in kHz, returning the updated mode.
    ///
    /// Use this when constructing a [`VideoMode`] from hardware timing registers or a
    /// known-good mode table entry, where the exact pixel clock is available but full
    /// Detailed Timing Descriptor fields are not. The supplied clock is returned verbatim
    /// by [`pixel_clock_khz`][crate::pixel_clock_khz], bypassing the CVT-RB fallback
    /// estimate.
    ///
    /// ```
    /// use display_types::VideoMode;
    /// use display_types::pixel_clock_khz;
    ///
    /// // Custom panel: 1920×1200 @ 60 Hz, exact pixel clock from PLL register.
    /// let mode = VideoMode::new(1920, 1200, 60u32, false).with_pixel_clock(154_000);
    /// assert_eq!(pixel_clock_khz(&mode), 154_000);
    /// ```
    pub fn with_pixel_clock(mut self, pixel_clock_khz: u32) -> Self {
        self.pixel_clock_khz = Some(pixel_clock_khz);
        self
    }

    /// Sets the horizontal blanking in pixels (front porch, sync and back porch, not
    /// including borders), returning the updated mode.
    ///
    /// ```
    /// use display_types::VideoMode;
    ///
    /// // 3840×2160 @ 60 Hz (CTA-861 VIC 97): h_total 4400.
    /// let mode = VideoMode::new(3840, 2160, 60u32, false).with_h_blank(560);
    /// assert_eq!(mode.h_blank, Some(560));
    /// ```
    pub fn with_h_blank(mut self, h_blank: u16) -> Self {
        self.h_blank = Some(h_blank);
        self
    }

    /// Records the settled reading of the Detailed Timing Descriptor's blanking with
    /// respect to its borders, returning the updated mode.
    ///
    /// ```
    /// use display_types::{DtdBorderReading, VideoMode};
    ///
    /// let mode = VideoMode::new(720, 480, 60u32, false)
    ///     .with_dtd_border_reading(DtdBorderReading::Edid14);
    /// assert_eq!(mode.dtd_border_reading, Some(DtdBorderReading::Edid14));
    /// ```
    pub fn with_dtd_border_reading(mut self, reading: DtdBorderReading) -> Self {
        self.dtd_border_reading = Some(reading);
        self
    }

    /// Sets the CVT formula selector, returning the updated mode. Used by DisplayID 2.x
    /// Type IX (`0x24`) descriptors which signal a CVT variant alongside `(width, height,
    /// refresh_rate)`.
    pub fn with_cvt_algorithm(mut self, alg: CvtAlgorithm) -> Self {
        self.cvt_algorithm = Some(alg);
        self
    }

    /// Sets the YCbCr 4:2:0 support flag ([`VideoMode::y420`]), returning the updated mode.
    /// Used by DisplayID decoders that read a timing's "YCC 420 Support" bit.
    pub fn with_y420(mut self, y420: bool) -> Self {
        self.y420 = y420;
        self
    }

    /// Sets the NTSC fractional refresh flag, returning the updated mode. Used by
    /// Type V and Type IX decoders when byte 0 bit 3 is set.
    pub fn with_ntsc_fractional_refresh(mut self, supported: bool) -> Self {
        self.ntsc_fractional_refresh = supported;
        self
    }

    /// Sets the per-mode stereo indicator from Type V/IX byte 0 bits 6:5, returning the
    /// updated mode.
    pub fn with_type_ix_stereo(mut self, stereo: TypeIxStereoMode) -> Self {
        self.type_ix_stereo = Some(stereo);
        self
    }

    /// Sets the picture aspect the source declares, returning the updated mode.
    pub fn with_picture_aspect(mut self, aspect: PictureAspect) -> Self {
        self.picture_aspect = Some(aspect);
        self
    }

    /// Sets the mode source, returning the updated mode.
    ///
    /// Called automatically by [`vic_to_mode`][crate::cea861::vic_to_mode] and
    /// [`dmt_to_mode`][crate::dmt::dmt_to_mode], which set [`ModeSource::Table`]. A parser
    /// sets the declaration it decoded (`ModeSource::Dtd { block, area, index }` for a
    /// Detailed Timing Descriptor), so that the declaration survives into negotiated output.
    pub fn with_source(mut self, source: ModeSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Adds blanking-interval and signal fields decoded from a Detailed Timing Descriptor
    /// or equivalent source, returning the updated mode.
    ///
    /// It does not set [`h_blank`][Self::h_blank]: the descriptor's blanking may include the
    /// borders (EDID 1.3) or not (EDID 1.4), so the decoder sets it with
    /// [`with_h_blank`][Self::with_h_blank] once it has decided.
    ///
    /// The 9-parameter count mirrors the DTD fields directly (EDID §3.10.3 / DisplayID §4.4).
    #[allow(clippy::too_many_arguments)]
    pub fn with_detailed_timing(
        mut self,
        pixel_clock_khz: u32,
        h_front_porch: u16,
        h_sync_width: u16,
        v_front_porch: u16,
        v_sync_width: u16,
        h_border: u8,
        v_border: u8,
        stereo: StereoMode,
        sync: Option<SyncDefinition>,
    ) -> Self {
        self.pixel_clock_khz = Some(pixel_clock_khz);
        self.h_front_porch = h_front_porch;
        self.h_sync_width = h_sync_width;
        self.v_front_porch = v_front_porch;
        self.v_sync_width = v_sync_width;
        self.h_border = h_border;
        self.v_border = v_border;
        self.stereo = stereo;
        self.sync = sync;
        self
    }
}

/// EDID version and revision, decoded from base block bytes 18–19.
///
/// Most displays in use report version 1 with revision 3 or 4.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdidVersion {
    /// EDID version number (byte 18). Always `1` for all current displays.
    pub version: u8,
    /// EDID revision number (byte 19).
    pub revision: u8,
}

impl core::fmt::Display for EdidVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}", self.version, self.revision)
    }
}

/// Trait for typed data that custom handlers store on [`DisplayCapabilities`] with
/// `set_extension_data`.
///
/// A blanket implementation covers any type that is `Any + Debug + Send + Sync`, so consumers
/// do not need to implement this trait manually — `#[derive(Debug)]` on a `Send + Sync` type
/// is sufficient.
#[cfg(any(feature = "alloc", feature = "std"))]
pub trait ExtensionData: core::any::Any + core::fmt::Debug + Send + Sync {
    /// Returns `self` as `&dyn Any` to enable downcasting.
    fn as_any(&self) -> &dyn core::any::Any;
}

#[cfg(any(feature = "alloc", feature = "std"))]
impl<T: core::any::Any + core::fmt::Debug + Send + Sync> ExtensionData for T {
    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// Consumer-facing display capability model produced by a display data parser.
///
/// All fields defined by the relevant standard are decoded and exposed here.
/// No field is omitted because it appears obscure or unlikely to be needed — that
/// judgement belongs to the consumer, not the library.
///
/// Fields are `Option` where the underlying data may be absent or undecodable.
/// `None` means the value was not present or could not be reliably determined; it does
/// not imply the field is unimportant. The library never invents or defaults data.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Default)]
pub struct DisplayCapabilities {
    /// Three-character PNP manufacturer ID (e.g. `GSM` for LG, `SAM` for Samsung).
    pub manufacturer: Option<crate::manufacture::ManufacturerId>,
    /// Manufacture date or model year.
    pub manufacture_date: Option<crate::manufacture::ManufactureDate>,
    /// EDID version and revision.
    pub edid_version: Option<EdidVersion>,
    /// Manufacturer-assigned product code.
    pub product_code: Option<u16>,
    /// Manufacturer-assigned serial number, if encoded numerically in the base block.
    pub serial_number: Option<u32>,
    /// Serial number string from the monitor serial number descriptor (`0xFF`), if present.
    pub serial_number_string: Option<crate::manufacture::MonitorString>,
    /// Human-readable display name from the monitor name descriptor, if present.
    pub display_name: Option<crate::manufacture::MonitorString>,
    /// Unspecified ASCII text strings from `0xFE` descriptors, in descriptor slot order.
    ///
    /// Up to four entries (one per descriptor slot). Each slot is `None` if the corresponding
    /// descriptor was not a `0xFE` entry.
    pub unspecified_text: [Option<crate::manufacture::MonitorString>; 4],
    /// Additional white points from the `0xFB` descriptor.
    ///
    /// Up to two entries (the EDID `0xFB` descriptor has two fixed slots). Each slot is
    /// `None` if the corresponding entry was unused (index byte `0x00`).
    pub white_points: [Option<crate::color::WhitePoint>; 2],
    /// `true` if the display uses a digital input interface.
    pub digital: bool,
    /// Color bit depth per primary channel.
    /// `None` for analog displays or when the field is undefined or reserved.
    pub color_bit_depth: Option<crate::color::ColorBitDepth>,
    /// The color bit depth the EDID base block states, where
    /// [`color_bit_depth`][Self::color_bit_depth] can hold what a later block states instead.
    /// It is the `base_depth` of
    /// [`color_capabilities_from_edid`][crate::color_capabilities_from_edid].
    /// `None` for analog displays, when the field is undefined or reserved, and from a parser
    /// that does not record it. Do not put `color_bit_depth` in its place: that may be a later
    /// block's.
    #[cfg_attr(feature = "serde", serde(default))]
    pub base_color_bit_depth: Option<crate::color::ColorBitDepth>,
    /// Physical display technology (e.g. TFT, OLED, PDP).
    /// `None` when the Display Device Data Block is absent.
    pub display_technology: Option<crate::panel::DisplayTechnology>,
    /// Technology-specific sub-type code (raw, 0–15).
    /// `None` when the Display Device Data Block is absent.
    pub display_subtype: Option<u8>,
    /// Panel operating mode (continuous or non-continuous refresh).
    /// `None` when the Display Device Data Block is absent.
    pub operating_mode: Option<crate::panel::OperatingMode>,
    /// Backlight type.
    /// `None` when the Display Device Data Block is absent.
    pub backlight_type: Option<crate::panel::BacklightType>,
    /// Whether the panel uses a Data Enable (DE) signal.
    /// `None` when the Display Device Data Block is absent.
    pub data_enable_used: Option<bool>,
    /// Data Enable signal polarity: `true` = positive, `false` = negative.
    /// Valid only when `data_enable_used` is `Some(true)`.
    /// `None` when the Display Device Data Block is absent.
    pub data_enable_positive: Option<bool>,
    /// Native pixel format `(width_px, height_px)`.
    /// `None` when the Display Device Data Block is absent or either dimension is zero.
    pub native_pixels: Option<(u16, u16)>,
    /// Panel aspect ratio encoded as `(AR − 1) × 100` (raw byte).
    /// For example `77` represents approximately 16:9 (AR ≈ 1.77). `None` when the block is absent.
    pub panel_aspect_ratio_100: Option<u8>,
    /// Physical mounting orientation of the panel.
    /// `None` when the Display Device Data Block is absent.
    pub physical_orientation: Option<crate::panel::PhysicalOrientation>,
    /// Panel rotation capability.
    /// `None` when the Display Device Data Block is absent.
    pub rotation_capability: Option<crate::panel::RotationCapability>,
    /// Location of the zero (origin) pixel in the framebuffer.
    /// `None` when the Display Device Data Block is absent.
    pub zero_pixel_location: Option<crate::panel::ZeroPixelLocation>,
    /// Fast-scan direction relative to H-sync.
    /// `None` when the Display Device Data Block is absent.
    pub scan_direction: Option<crate::panel::ScanDirection>,
    /// Sub-pixel color filter arrangement.
    /// `None` when the Display Device Data Block is absent.
    pub subpixel_layout: Option<crate::panel::SubpixelLayout>,
    /// Pixel pitch `(horizontal_hundredths_mm, vertical_hundredths_mm)` in 0.01 mm units.
    /// `None` when the Display Device Data Block is absent or either pitch is zero.
    pub pixel_pitch_hundredths_mm: Option<(u8, u8)>,
    /// Pixel response time in milliseconds.
    /// `None` when the Display Device Data Block is absent or the value is zero.
    pub pixel_response_time_ms: Option<u8>,
    /// The power sequence delays of an Interface Power Sequencing Data Block (DisplayID 1.3
    /// §4.10). `None` when the block is absent or its payload is not 6 bytes.
    pub power_sequencing: Option<crate::panel::PowerSequencing>,
    // Read through `transfer_characteristic` and `transfer_characteristic_dropped`.
    #[cfg_attr(feature = "serde", serde(default))]
    transfer_characteristic: TransferSlot,
    /// A Display Interface Data Block (DisplayID 1.3 §4.12). `None` when the block is absent
    /// or its payload is not 10 bytes.
    pub display_id_interface: Option<crate::panel::DisplayIdInterface>,
    /// Tiled display topology.
    /// `None` when the Tiled Display Topology Data Block is absent.
    pub tiled_topology: Option<crate::panel::DisplayIdTiledTopology>,
    /// CIE xy chromaticity coordinates for the color primaries and white point.
    pub chromaticity: crate::color::Chromaticity,
    /// Display gamma. `None` if the display did not specify a gamma value.
    pub gamma: Option<crate::color::DisplayGamma>,
    /// Display feature support flags.
    pub display_features: Option<crate::features::DisplayFeatureFlags>,
    /// Supported color encoding formats. Only populated for EDID 1.4+ digital displays.
    pub digital_color_encoding: Option<crate::color::DigitalColorEncoding>,
    /// Color type for analog displays; `None` for the undefined value (`0b11`).
    pub analog_color_type: Option<crate::color::AnalogColorType>,
    /// Video interface type.
    /// `None` for analog displays or when the field is undefined or reserved.
    pub video_interface: Option<crate::input::VideoInterface>,
    /// Analog sync and video white levels. Only populated for analog displays.
    pub analog_sync_level: Option<crate::input::AnalogSyncLevel>,
    /// Physical screen dimensions or aspect ratio.
    /// `None` when both bytes are zero (undefined).
    pub screen_size: Option<crate::screen::ScreenSize>,
    /// Minimum supported vertical refresh rate in Hz.
    pub min_v_rate: Option<u16>,
    /// Maximum supported vertical refresh rate in Hz.
    pub max_v_rate: Option<u16>,
    /// Minimum supported horizontal scan rate in kHz.
    pub min_h_rate_khz: Option<u16>,
    /// Maximum supported horizontal scan rate in kHz.
    pub max_h_rate_khz: Option<u16>,
    /// Maximum pixel clock in MHz.
    pub max_pixel_clock_mhz: Option<u16>,
    /// Image size of the preferred timing, in millimetres `(width_mm, height_mm)`: the size
    /// in the descriptor that [`preferred_timing`][Self::preferred_timing] is decoded from.
    ///
    /// More precise than [`screen_size`][Self::screen_size] (which is in cm). `None` when
    /// the EDID has no preferred timing or that descriptor gives no size (either axis 0).
    /// A descriptor's size of 16 × 9 or 4 × 3 mm declares an aspect
    /// ([`PictureAspect::from_dtd_image_size`]) and is no size: a parser that reads it so
    /// reports `None` here and sets the mode's `picture_aspect`.
    /// It can be `Some` while `preferred_timing` is `None`: the descriptor gives a size but
    /// its geometry does not decode (which the decoder reports as a warning). Other
    /// descriptors' sizes do not fill it, and neither does DisplayID's image size (in
    /// `DisplayIdCapabilities::image_size`).
    ///
    /// # Known gap
    ///
    /// Each descriptor's own image size is not decoded yet. So an EDID 1.3 or earlier without
    /// the preferred-timing feature bit, which has no preferred timing, reports no image size
    /// here even when its first timing descriptor gives one (some EDID 1.3 monitors clear
    /// the bit). Until per-descriptor sizes are added, read it from the base block: in the
    /// first timing descriptor, bytes 12 and 13 hold the low 8 bits of the width and height
    /// in mm, and byte 14 their high 4 bits (width in the upper nibble).
    pub preferred_image_size_mm: Option<(u16, u16)>,
    /// The preferred timing: the base block's first timing descriptor (non-zero pixel
    /// clock), wherever it sits, with its full timing and source
    /// `ModeSource::Dtd { block: 0, area: DtdArea::Descriptors, index: 0 }`.
    ///
    /// EDID 1.4 and later always have one; EDID 1.3 and earlier only when
    /// [`DisplayFeatureFlags::PREFERRED_TIMING`][crate::features::DisplayFeatureFlags::PREFERRED_TIMING]
    /// is set in [`display_features`][Self::display_features]. `None` when the EDID has no
    /// preferred timing, the base block holds no timing descriptor, or the descriptor's
    /// geometry does not decode; the decoder reports the last two as warnings. Extension
    /// blocks never fill it. With `alloc` the same declaration is also in
    /// [`supported_modes`][Self::supported_modes], with the same source, beside any other
    /// declaration of the mode.
    ///
    /// Available without `alloc` too, where no list is kept.
    ///
    /// Set by the base block's decoder, together with
    /// [`preferred_image_size_mm`][Self::preferred_image_size_mm], replacing earlier values.
    /// A step that corrects both (a quirk fix) runs after that decoder; a custom decoder that
    /// replaces it sets both. Extension decoders leave both alone (a preferred flag in
    /// another block belongs in that block's own data).
    pub preferred_timing: Option<VideoMode>,
    /// The base block's timing bit sets as read (established, Established Timings III, CVT
    /// 3-byte codes), every bit included: the raw record behind those declarations.
    ///
    /// Available in every build. Set by the base block's decoder; `None` until it runs.
    pub timing_bits: Option<crate::mode_source::BaseTimingBits>,
    /// The [`ModeSource`] of each DisplayID timing whose preferred bit is
    /// set, in address order: what the sink declares, whatever a source then uses first.
    ///
    /// Available in every build. A source is recorded whether or not its timing gave a mode
    /// (an undecodable descriptor, or one a full static mode list dropped), so a lookup of a
    /// source in [`supported_modes`][Self::supported_modes] can find nothing. A timing
    /// without an EDID block records nothing. Sources that did not fit are counted in
    /// [`dropped`][crate::SourceList::dropped]. Which timing
    /// [`preferred_timing`][Self::preferred_timing] names is not decided here.
    #[cfg_attr(feature = "serde", serde(default))]
    pub displayid_preferred: crate::SourceList<{ crate::DISPLAYID_PREFERRED_CAPACITY }>,
    /// Video timing formula reported in the display range limits descriptor.
    pub timing_formula: Option<crate::timing::TimingFormula>,
    /// DCM polynomial coefficients.
    pub color_management: Option<crate::color::ColorManagementData>,
    // Read through `supported_modes`, written through `push_mode`, `set_modes` and
    // `sort_modes`.
    #[cfg_attr(feature = "serde", serde(default))]
    supported_modes: CountedList<VideoMode>,
    // Read through `modes_order`; only `sort_modes` records an order.
    #[cfg_attr(feature = "serde", serde(default))]
    modes_order: crate::OrderKind,
    // Non-fatal conditions from the parser and all handlers: read through `iter_warnings`.
    // Not serialized; a custom handler maps warnings to a serializable form.
    #[cfg_attr(feature = "serde", serde(skip))]
    warnings: WarningList,
    // Typed data attached by extension handlers, keyed by extension tag byte. Not serialized.
    #[cfg_attr(feature = "serde", serde(skip))]
    // Holds nothing without `alloc`, where no method reads it.
    #[cfg_attr(not(any(feature = "alloc", feature = "std")), allow(dead_code))]
    extension_data: ExtensionList,
}

impl DisplayCapabilities {
    /// The non-fatal conditions reported while the display data was read. Always empty
    /// without `alloc`, where there is nowhere to keep them:
    /// [`warnings_dropped`][Self::warnings_dropped] says how many were given.
    pub fn iter_warnings(
        &self,
    ) -> impl Iterator<Item = &(dyn core::error::Error + Send + Sync + 'static)> {
        self.warnings.iter()
    }

    /// How many warnings were given to this value and not kept, or added with
    /// [`add_warnings_dropped`][Self::add_warnings_dropped], up to `u16::MAX`. It is not
    /// serialized.
    pub fn warnings_dropped(&self) -> u16 {
        self.warnings.dropped()
    }

    /// Adds a warning after those held. Without `alloc` it is counted and not kept.
    pub fn push_warning(&mut self, w: impl core::error::Error + Send + Sync + 'static) {
        self.warnings.push(w);
    }

    /// Counts `count` more warnings as dropped: for a decoder that had to collect them
    /// elsewhere and could not keep them all.
    pub fn add_warnings_dropped(&mut self, count: u16) {
        self.warnings.add_dropped(count);
    }

    /// Whether a transfer characteristic was given to this value and not kept: always
    /// `false` with `alloc`. Without it, where there is nowhere to keep one, only loading
    /// serialized data that has one sets this. It is not serialized.
    pub fn transfer_characteristic_dropped(&self) -> bool {
        self.transfer_characteristic.dropped()
    }

    /// The video modes decoded from the display data, one entry per declaration;
    /// [`modes_order`][Self::modes_order] says what is recorded about their order. Always
    /// empty without `alloc`, where
    /// there is nowhere to keep them. An empty list does not say the display declares no
    /// mode: see [`modes_dropped`][Self::modes_dropped].
    pub fn supported_modes(&self) -> &[VideoMode] {
        self.supported_modes.as_slice()
    }

    /// How many modes were given to this value and not kept, up to `u16::MAX`: always 0
    /// with `alloc`. It counts what this value was given, which without `alloc` need not be
    /// every mode the display declares. It is not serialized.
    pub fn modes_dropped(&self) -> u16 {
        self.supported_modes.dropped()
    }

    /// The [`ModeOrder`][crate::ModeOrder] recorded for the list, so a result can say how
    /// its list was ordered. [`OrderKind::List`][crate::OrderKind::List] (the default)
    /// records no order beyond the list's own: nothing sorted it by another,
    /// [`push_mode`][Self::push_mode], `set_modes` or `take_modes` changed it since, or a
    /// later sort panicked. Entries held may still be in an earlier sort's order. A serialized result without the field (from
    /// before it existed) loads as [`OrderKind::List`][crate::OrderKind::List].
    pub fn modes_order(&self) -> crate::OrderKind {
        self.modes_order
    }

    /// Adds a mode after those held, and sets [`modes_order`][Self::modes_order] back to
    /// [`OrderKind::List`][crate::OrderKind::List]. Without `alloc` the mode is counted and
    /// not kept.
    pub fn push_mode(&mut self, mode: VideoMode) {
        self.supported_modes.push(mode);
        self.modes_order = crate::OrderKind::List;
    }

    /// Sorts the list by `order`, stably, with [`sort_modes`][crate::sort_modes], and records
    /// the order's kind. If `order` panics, no order is left recorded.
    pub fn sort_modes<O: crate::ModeOrder + ?Sized>(&mut self, order: &O) {
        self.modes_order = crate::OrderKind::List;
        crate::sort_modes(self.supported_modes.as_mut_slice(), order);
        self.modes_order = order.kind();
    }
}

#[cfg(any(feature = "alloc", feature = "std"))]
impl DisplayCapabilities {
    /// The display's luminance transfer function. `None` when the Transfer Characteristics
    /// Block is absent.
    pub fn transfer_characteristic(
        &self,
    ) -> Option<&crate::transfer::DisplayIdTransferCharacteristic> {
        self.transfer_characteristic.get()
    }

    /// Sets the transfer function, or removes it with `None`.
    pub fn set_transfer_characteristic(
        &mut self,
        characteristic: Option<crate::transfer::DisplayIdTransferCharacteristic>,
    ) {
        self.transfer_characteristic.set(characteristic);
    }

    /// Replaces the list, and sets [`modes_order`][Self::modes_order] back to
    /// [`OrderKind::List`][crate::OrderKind::List]. With
    /// [`take_modes`][Self::take_modes] this is how held modes are edited.
    pub fn set_modes(&mut self, modes: crate::prelude::Vec<VideoMode>) {
        self.supported_modes.set(modes);
        self.modes_order = crate::OrderKind::List;
    }

    /// Takes the list out, leaving an empty one, and sets
    /// [`modes_order`][Self::modes_order] back to [`OrderKind::List`][crate::OrderKind::List].
    pub fn take_modes(&mut self) -> crate::prelude::Vec<VideoMode> {
        self.modes_order = crate::OrderKind::List;
        self.supported_modes.take()
    }

    /// Groups [`supported_modes`][Self::supported_modes] into modes by `rule`, with
    /// [`group_modes`][crate::group_modes]: which declarations are one mode is the caller's
    /// rule ([`ExactTiming`][crate::ExactTiming] or its own), and each group's representative
    /// is chosen by an order when it is read ([`ModeGroup::representative`]).
    ///
    /// The groups follow the list's order ([`modes_order`][Self::modes_order]). The storage
    /// holds a slot per declaration, so every declaration is grouped
    /// ([`ModeGroups::ungrouped`] is 0) up to [`GroupSlot::MAX_CAPACITY`] (65,535)
    /// declarations; past that the rest are counted as ungrouped, as
    /// [`group_modes`][crate::group_modes] does with any storage.
    ///
    /// [`ModeGroup::representative`]: crate::ModeGroup::representative
    /// [`ModeGroups::ungrouped`]: crate::ModeGroups::ungrouped
    /// [`GroupSlot::MAX_CAPACITY`]: crate::GroupSlot::MAX_CAPACITY
    pub fn mode_groups<M: crate::ModeMatch + ?Sized>(
        &self,
        rule: &M,
    ) -> crate::ModeGroups<core::slice::Iter<'_, VideoMode>, crate::prelude::Vec<crate::GroupSlot>>
    {
        let mut storage = crate::prelude::Vec::new();
        storage.resize(self.supported_modes().len(), crate::GroupSlot::EMPTY);
        crate::group_modes(self.supported_modes(), rule, storage)
    }

    /// The warnings as they are held, for copying or downcasting the `Arc`s.
    pub fn warnings(&self) -> &[ParseWarning] {
        self.warnings.as_slice()
    }

    /// Adds warnings that are already wrapped, after those held.
    /// [`push_warning`][Self::push_warning] would wrap each a second time, and it would no
    /// longer downcast.
    pub fn append_warnings(&mut self, warnings: impl IntoIterator<Item = ParseWarning>) {
        self.warnings.append(warnings);
    }

    /// Takes the warnings out. [`warnings_dropped`][Self::warnings_dropped] is left as it
    /// is, so taking them, filtering and appending keeps the count.
    pub fn take_warnings(&mut self) -> crate::prelude::Vec<ParseWarning> {
        self.warnings.take()
    }

    /// The extension data entries, each with its tag, in the order held: setting a tag that
    /// is held keeps its place, and one taken or removed and set again goes last.
    pub fn iter_extension_data(&self) -> impl Iterator<Item = (u8, &dyn ExtensionData)> {
        self.extension_data
            .entries
            .iter()
            .map(|(tag, data)| (*tag, &**data))
    }

    /// Removes the extension data entry for `tag`, whatever its type, and says whether
    /// there was one.
    pub fn remove_extension_data(&mut self, tag: u8) -> bool {
        let entries = &mut self.extension_data.entries;
        let before = entries.len();
        entries.retain(|(t, _)| *t != tag);
        entries.len() != before
    }

    /// Store typed data from a handler, keyed by an extension tag.
    /// Replaces any previously stored entry for the same tag.
    pub fn set_extension_data<T: ExtensionData>(&mut self, tag: u8, data: T) {
        if let Some(entry) = self
            .extension_data
            .entries
            .iter_mut()
            .find(|(t, _)| *t == tag)
        {
            entry.1 = crate::prelude::Arc::new(data);
        } else {
            self.extension_data
                .entries
                .push((tag, crate::prelude::Arc::new(data)));
        }
    }

    /// Retrieve typed data previously stored by a handler for the given tag.
    /// Returns `None` if no data is stored for the tag or the type does not match.
    pub fn get_extension_data<T: core::any::Any>(&self, tag: u8) -> Option<&T> {
        self.extension_data
            .entries
            .iter()
            .find(|(t, _)| *t == tag)
            // `**data` deref-chains through `&` then through Arc's Deref to reach
            // `dyn ExtensionData`, forcing vtable dispatch for `as_any()`.
            // Calling `.as_any()` on `&Arc<dyn ExtensionData>` would hit the blanket
            // `ExtensionData` impl for Arc itself and return the wrong TypeId.
            .and_then(|(_, data)| (**data).as_any().downcast_ref::<T>())
    }

    /// Removes the extension data entry for `tag` and returns it as `T`.
    ///
    /// Intended for take-mutate-restore patterns where multiple input sources contribute
    /// to a single extension's capability struct (e.g. CTA-861 data delivered both via
    /// the CEA-861 extension block and via the DisplayID 2.x CTA DisplayID block 0x81).
    /// The caller mutates the returned value and stores it back with
    /// [`set_extension_data`][Self::set_extension_data].
    ///
    /// Returns `None` if no entry exists for `tag` or the stored type is not `T`.
    /// When the type does not match, the entry is left in place.
    pub fn take_extension_data<T: ExtensionData + Clone>(&mut self, tag: u8) -> Option<T> {
        let entries = &mut self.extension_data.entries;
        let pos = entries.iter().position(|(t, _)| *t == tag)?;
        // Peek before removing — type mismatch must not destroy the entry.
        (*entries[pos].1).as_any().downcast_ref::<T>()?;
        let (_, arc) = entries.remove(pos);
        (*arc).as_any().downcast_ref::<T>().cloned()
    }
}

#[cfg(test)]
mod refresh_rate_tests {
    use super::*;

    #[test]
    fn integral_has_unit_denominator() {
        let r = RefreshRate::integral(60);
        assert_eq!(r.numer(), 60);
        assert_eq!(r.denom(), 1);
    }

    #[test]
    fn fractional_reduces_to_lowest_terms() {
        let r = RefreshRate::fractional(120, 2);
        assert_eq!(r.numer(), 60);
        assert_eq!(r.denom(), 1);

        let ntsc = RefreshRate::fractional(60000, 1001);
        assert_eq!(ntsc.numer(), 60000);
        assert_eq!(ntsc.denom(), 1001);
    }

    #[test]
    #[should_panic(expected = "RefreshRate denominator must not be zero")]
    fn fractional_panics_on_zero_denominator() {
        let _ = RefreshRate::fractional(60, 0);
    }

    #[test]
    fn equality_is_canonical() {
        assert_eq!(RefreshRate::integral(60), RefreshRate::fractional(120, 2));
        assert_ne!(
            RefreshRate::integral(60),
            RefreshRate::fractional(60000, 1001)
        );
    }

    #[test]
    fn ord_uses_cross_multiplication() {
        let ntsc = RefreshRate::fractional(60000, 1001);
        let sixty = RefreshRate::integral(60);
        let fiftynine = RefreshRate::integral(59);
        assert!(ntsc < sixty);
        assert!(ntsc > fiftynine);
        assert_eq!(
            sixty.cmp(&RefreshRate::fractional(120, 2)),
            core::cmp::Ordering::Equal
        );
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn display_formats_integer_and_fractional() {
        extern crate alloc;
        use alloc::format;
        assert_eq!(format!("{}", RefreshRate::integral(60)), "60 Hz");
        assert_eq!(
            format!("{}", RefreshRate::fractional(60000, 1001)),
            "60000/1001 Hz"
        );
    }

    #[test]
    fn from_integer_uses_integral() {
        let from_u32: RefreshRate = 144u32.into();
        let from_u16: RefreshRate = 60u16.into();
        assert_eq!(from_u32, RefreshRate::integral(144));
        assert_eq!(from_u16, RefreshRate::integral(60));
    }

    #[test]
    fn as_f64_normalises() {
        let delta = RefreshRate::fractional(60000, 1001).as_f64() - 59.94;
        assert!(delta.abs() < 0.01);
    }

    #[test]
    fn from_ratio_reduces_large_values() {
        // 1080p@59.94: pc = 148_352 kHz, h_total × v_total = 2200 × 1125 = 2_475_000
        // 148_352_000 / 2_475_000 = 59.9402… (non-canonical reduction).
        let r = RefreshRate::from_ratio(148_352_000, 2_475_000).unwrap();
        // gcd(148_352_000, 2_475_000) = 1000 → 148_352 / 2_475
        assert_eq!(r.numer(), 148_352);
        assert_eq!(r.denom(), 2_475);
    }

    #[test]
    fn from_ratio_canonicalises_integer_rate() {
        // 60 Hz exact: pc = 148_500 kHz, total = 2_475_000 → 148_500_000 / 2_475_000 = 60.
        let r = RefreshRate::from_ratio(148_500_000, 2_475_000).unwrap();
        assert_eq!(r, RefreshRate::integral(60));
    }

    #[test]
    fn from_ratio_returns_none_on_zero_denominator() {
        assert_eq!(RefreshRate::from_ratio(60, 0), None);
    }

    #[test]
    fn from_ratio_handles_zero_numerator() {
        let r = RefreshRate::from_ratio(0, 1000).unwrap();
        assert_eq!(r, RefreshRate::integral(0));
    }

    #[test]
    fn rounded_hz_rounds_to_nearest_halves_up() {
        assert_eq!(RefreshRate::integral(60).rounded_hz(), 60);
        assert_eq!(RefreshRate::fractional(60000, 1001).rounded_hz(), 60);
        assert_eq!(RefreshRate::fractional(36007, 250).rounded_hz(), 144);
        assert_eq!(RefreshRate::fractional(723, 5).rounded_hz(), 145);
        assert_eq!(RefreshRate::fractional(59, 2).rounded_hz(), 30);
    }

    #[test]
    fn rounded_hz_does_not_overflow_at_the_extremes() {
        assert_eq!(RefreshRate::integral(u32::MAX).rounded_hz(), u32::MAX);
        assert_eq!(RefreshRate::fractional(u32::MAX, 2).rounded_hz(), 1 << 31);
    }

    #[test]
    fn from_ratio_returns_none_when_reduced_exceeds_u32() {
        // Coprime values both ≥ 2^32 cannot reduce into u32.
        let big = u64::from(u32::MAX) + 2;
        assert_eq!(RefreshRate::from_ratio(big, big - 1), None);
    }
}

#[cfg(test)]
#[cfg(any(feature = "alloc", feature = "std"))]
mod extension_data_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct Foo(u32);

    #[derive(Debug, Clone, PartialEq)]
    struct Bar(u32);

    #[test]
    fn take_extension_data_returns_and_removes_entry() {
        let mut caps = DisplayCapabilities::default();
        caps.set_extension_data(0x70, Foo(42));
        let taken: Foo = caps.take_extension_data(0x70).expect("entry present");
        assert_eq!(taken, Foo(42));
        assert!(caps.get_extension_data::<Foo>(0x70).is_none());
    }

    #[test]
    fn take_extension_data_returns_none_for_missing_tag() {
        let mut caps = DisplayCapabilities::default();
        assert!(caps.take_extension_data::<Foo>(0x70).is_none());
    }

    #[test]
    fn take_extension_data_leaves_entry_on_type_mismatch() {
        let mut caps = DisplayCapabilities::default();
        caps.set_extension_data(0x70, Foo(7));
        // Wrong type — must return None and not destroy the entry.
        assert!(caps.take_extension_data::<Bar>(0x70).is_none());
        // Entry still retrievable as the original type.
        assert_eq!(caps.get_extension_data::<Foo>(0x70), Some(&Foo(7)));
    }

    #[test]
    fn take_extension_data_round_trip_via_set() {
        let mut caps = DisplayCapabilities::default();
        caps.set_extension_data(0x70, Foo(1));
        let mut foo: Foo = caps.take_extension_data(0x70).unwrap();
        foo.0 += 1;
        caps.set_extension_data(0x70, foo);
        assert_eq!(caps.get_extension_data::<Foo>(0x70), Some(&Foo(2)));
    }
}

#[cfg(all(test, feature = "serde"))]
mod serde_tests {
    use super::*;

    fn preferred_1080p60() -> VideoMode {
        VideoMode::new(1920, 1080, 60u32, false)
            .with_pixel_clock(148_500)
            .with_source(ModeSource::Dtd {
                block: 0,
                area: crate::DtdArea::Descriptors,
                index: 0,
            })
    }

    #[test]
    fn picture_aspect_is_none_until_set() {
        let mode = VideoMode::new(720, 480, 60_u16, false);
        assert_eq!(mode.picture_aspect, None);
        let wide = mode.with_picture_aspect(PictureAspect::R16_9);
        assert_eq!(wide.picture_aspect, Some(PictureAspect::R16_9));
    }

    #[test]
    fn preferred_timing_round_trips() {
        let caps = DisplayCapabilities {
            preferred_timing: Some(preferred_1080p60()),
            ..Default::default()
        };
        let json = serde_json::to_string(&caps).unwrap();
        let back: DisplayCapabilities = serde_json::from_str(&json).unwrap();
        assert_eq!(back.preferred_timing, Some(preferred_1080p60()));
    }

    fn round_trip<T>(value: T)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + core::fmt::Debug,
    {
        let json = serde_json::to_string(&value).unwrap();
        let back: T = serde_json::from_str(&json).unwrap();
        assert_eq!(back, value);
    }

    #[test]
    fn scan_and_field_rule_round_trip() {
        round_trip(Scan::Progressive);
        for rule in [
            FieldRule::SecondFieldLonger,
            FieldRule::FieldsEqual,
            FieldRule::Unknown,
        ] {
            round_trip(rule);
            round_trip(Scan::Interlaced(rule));
        }
    }

    #[test]
    fn interlace_reading_types_round_trip() {
        let decodings = [
            InterlaceDecoding::Dtd(DtdInterlaceReading::FieldLines),
            InterlaceDecoding::Dtd(DtdInterlaceReading::FieldLinesAtCeaSizes),
            InterlaceDecoding::DisplayId(DisplayIdInterlaceReading::FrameActive),
            InterlaceDecoding::DisplayId(DisplayIdInterlaceReading::FieldLines),
            InterlaceDecoding::DisplayId(DisplayIdInterlaceReading::FrameHalved),
            InterlaceDecoding::TypeIiiRate(TypeIiiRate::Field),
            InterlaceDecoding::TypeIiiRate(TypeIiiRate::Frame),
        ];
        for d in decodings {
            round_trip(d);
            round_trip(InterlaceReading::Chosen(d));
            round_trip(InterlaceReading::Assumed(d));
            round_trip(InterlaceReading::Agreed(d));
        }
        round_trip(DtdInterlaceReading::FieldLinesAtCeaSizes);
        round_trip(DisplayIdInterlaceReading::FrameHalved);
        round_trip(TypeIiiRate::Frame);
    }

    /// A dump written before `displayid_preferred` existed loads with an empty list.
    #[test]
    fn dump_without_displayid_preferred_still_loads() {
        let mut caps = DisplayCapabilities::default();
        caps.displayid_preferred.push(crate::ModeSource::Svd {
            block: 1,
            index: 0,
            vic: crate::Vic::new(16),
        });
        let mut value = serde_json::to_value(caps).unwrap();
        assert!(
            value
                .as_object_mut()
                .unwrap()
                .remove("displayid_preferred")
                .is_some()
        );
        let back: DisplayCapabilities = serde_json::from_value(value).unwrap();
        assert!(back.displayid_preferred.is_empty());
        assert_eq!(back.displayid_preferred.dropped(), 0);
    }

    #[test]
    fn dump_without_preferred_timing_still_loads() {
        let mut value = serde_json::to_value(DisplayCapabilities::default()).unwrap();
        value.as_object_mut().unwrap().remove("preferred_timing");
        let back: DisplayCapabilities = serde_json::from_value(value).unwrap();
        assert_eq!(back.preferred_timing, None);
    }

    /// A dump written before `modes_order` existed (0.6.0) loads, its list taken as kept as
    /// declared.
    #[cfg(any(feature = "alloc", feature = "std"))]
    #[test]
    fn dump_without_modes_order_still_loads() {
        let caps = DisplayCapabilities {
            modes_order: crate::OrderKind::Detail,
            ..Default::default()
        };
        let mut value = serde_json::to_value(caps).unwrap();
        let fields = value.as_object_mut().unwrap();
        assert!(fields.remove("modes_order").is_some());
        let back: DisplayCapabilities = serde_json::from_value(value).unwrap();
        assert_eq!(back.modes_order, crate::OrderKind::List);
    }
}

#[cfg(test)]
mod video_mode_tests {
    use super::*;

    fn mode(height: u16, v_blank: Option<u16>, scan: Scan, v_border: u8) -> VideoMode {
        let mut m = VideoMode::new(1920, height, 60u32, false).with_scan(scan);
        m.v_blank = v_blank;
        m.v_border = v_border;
        m
    }

    #[test]
    fn new_maps_the_flag_to_a_scan() {
        assert_eq!(VideoMode::new(1, 1, 60u32, false).scan, Scan::Progressive);
        assert_eq!(
            VideoMode::new(1, 1, 60u32, true).scan,
            Scan::Interlaced(FieldRule::Unknown)
        );
        assert_eq!(VideoMode::default().scan, Scan::Progressive);
        assert!(!VideoMode::new(1, 1, 60u32, false).is_interlaced());
        assert!(VideoMode::new(1, 1, 60u32, true).is_interlaced());
    }

    #[test]
    fn a_mode_is_stereo_by_either_field() {
        let mono = VideoMode::new(1920, 1080, 60u32, false);
        assert!(!mono.is_stereo());
        for stereo in [
            StereoMode::FieldSequentialRightFirst,
            StereoMode::FieldSequentialLeftFirst,
            StereoMode::TwoWayInterleavedRightEven,
            StereoMode::TwoWayInterleavedLeftEven,
            StereoMode::FourWayInterleaved,
            StereoMode::SideBySideInterleaved,
        ] {
            let mut mode = mono.clone();
            mode.stereo = stereo;
            assert!(mode.is_stereo(), "{stereo:?}");
            // The other field does not take it back.
            let mode = mode.with_type_ix_stereo(TypeIxStereoMode::Mono);
            assert!(mode.is_stereo(), "{stereo:?}");
        }
        for (type_ix, expected) in [
            (TypeIxStereoMode::Mono, false),
            (TypeIxStereoMode::Stereo, true),
            (TypeIxStereoMode::MonoOrStereoByUser, false),
            (TypeIxStereoMode::Reserved, false),
        ] {
            let mode = mono.clone().with_type_ix_stereo(type_ix);
            assert_eq!(mode.is_stereo(), expected, "{type_ix:?}");
        }
    }

    #[test]
    fn frame_total_lines_follows_the_field_rule() {
        let longer = Scan::Interlaced(FieldRule::SecondFieldLonger);
        let equal = Scan::Interlaced(FieldRule::FieldsEqual);
        assert_eq!(
            mode(1080, Some(22), longer, 0).frame_total_lines(),
            Some(1125)
        );
        assert_eq!(
            mode(1080, Some(85), equal, 0).frame_total_lines(),
            Some(1250)
        );
        assert_eq!(
            mode(1080, Some(45), Scan::Progressive, 0).frame_total_lines(),
            Some(1125)
        );
        assert_eq!(
            mode(480, Some(22), longer, 2).frame_total_lines(),
            Some(533)
        );
    }

    #[test]
    fn frame_total_lines_is_none_without_the_timing() {
        let unknown = Scan::Interlaced(FieldRule::Unknown);
        assert_eq!(mode(1080, Some(22), unknown, 0).frame_total_lines(), None);
        assert_eq!(mode(1080, None, unknown, 0).frame_total_lines(), None);
        let longer = Scan::Interlaced(FieldRule::SecondFieldLonger);
        assert_eq!(mode(1080, None, longer, 0).frame_total_lines(), None);
        assert_eq!(
            mode(1080, None, Scan::Progressive, 0).frame_total_lines(),
            None
        );
    }
}

#[cfg(test)]
mod aspect_tests {
    use super::{AspectCode, PictureAspect};
    use PictureAspect::{R1_1, R4_3, R5_4, R15_9, R16_9, R16_10, R64_27, R256_135};

    #[test]
    fn the_code_is_the_ratio_for_0_to_7_and_the_upper_bits_are_ignored() {
        let expected = [R1_1, R5_4, R4_3, R15_9, R16_9, R16_10, R64_27, R256_135];
        for (code, aspect) in expected.into_iter().enumerate() {
            let code = u8::try_from(code).unwrap();
            assert_eq!(AspectCode::from_byte(code), AspectCode::Ratio(aspect));
            // A byte's upper bits are other fields: interlace, stereo, preferred.
            assert_eq!(
                AspectCode::from_byte(code | 0xF0),
                AspectCode::Ratio(aspect)
            );
        }
    }

    #[test]
    fn eight_is_undefined_and_9_to_15_are_reserved() {
        assert_eq!(AspectCode::from_byte(8), AspectCode::Undefined);
        assert_eq!(AspectCode::from_byte(0x58), AspectCode::Undefined);
        for code in 9..=15 {
            assert_eq!(
                AspectCode::from_byte(code),
                AspectCode::Reserved(code),
                "{code}"
            );
            assert_eq!(
                AspectCode::from_byte(code | 0x40),
                AspectCode::Reserved(code)
            );
        }
    }

    #[test]
    fn the_ratio_is_the_name() {
        let named = [
            (R1_1, (1, 1)),
            (R5_4, (5, 4)),
            (R4_3, (4, 3)),
            (R15_9, (15, 9)),
            (R16_9, (16, 9)),
            (R16_10, (16, 10)),
            (R64_27, (64, 27)),
            (R256_135, (256, 135)),
        ];
        for (aspect, ratio) in named {
            assert_eq!(aspect.ratio(), ratio);
            // A picture of exactly that size reduces back to it.
            assert_eq!(PictureAspect::from_size(ratio.0, ratio.1), Some(aspect));
        }
    }

    #[test]
    fn a_type_vi_aspect_multiplier_names_the_ratio_it_rounds_from() {
        // Each ratio in steps of 3/256, worked by hand: 1:1 is 85.3, 5:4 is 106.7, 4:3 is
        // 113.8, 16:10 is 136.5, 15:9 is 142.2, 16:9 is 151.7, 256:135 is 161.8 and 64:27
        // is 202.3. Both neighbours of each are named, truncated or rounded.
        let named = [
            (85, R1_1),
            (86, R1_1),
            (106, R5_4),
            (107, R5_4),
            (113, R4_3),
            (114, R4_3),
            (136, R16_10),
            (137, R16_10),
            (142, R15_9),
            (143, R15_9),
            (151, R16_9),
            (152, R16_9),
            (161, R256_135),
            (162, R256_135),
            (202, R64_27),
            (203, R64_27),
        ];
        for (m, aspect) in named {
            assert_eq!(
                PictureAspect::from_aspect_multiplier(m),
                Some(aspect),
                "{m}"
            );
        }
        // Between ratios, beyond them, and zero.
        for m in [
            0, 1, 84, 87, 105, 108, 112, 115, 135, 138, 141, 144, 150, 153, 160, 163, 201, 204, 255,
        ] {
            assert_eq!(PictureAspect::from_aspect_multiplier(m), None, "{m}");
        }
    }

    #[test]
    fn aspect_bits_of_a_standard_timing_and_a_cvt_code() {
        let std = |b, one| PictureAspect::from_standard_timing_bits(b, one);
        assert_eq!(std(0b00, false), R16_10);
        assert_eq!(std(0b00, true), R1_1);
        assert_eq!(std(0b01, false), R4_3);
        assert_eq!(std(0b10, true), R5_4);
        assert_eq!(std(0b11, false), R16_9);
        // Only two bits are read, and 1:1 belongs to `00` alone.
        assert_eq!(std(0b1101, true), R4_3);
        let cvt = PictureAspect::from_cvt_code_bits;
        assert_eq!(
            [cvt(0), cvt(1), cvt(2), cvt(3)],
            [R4_3, R16_9, R16_10, R15_9]
        );
        assert_eq!(cvt(0b0110), R16_10);
    }

    #[test]
    fn a_dtd_image_size_of_16_by_9_or_4_by_3_millimetres_declares_an_aspect() {
        assert_eq!(PictureAspect::from_dtd_image_size(16, 9), Some(R16_9));
        assert_eq!(PictureAspect::from_dtd_image_size(4, 3), Some(R4_3));
        // Any other size is a size, even one of the same shape (160 × 90 is a real panel),
        // and so is the swapped pair or no size.
        for (w, h) in [
            (160, 90),
            (9, 16),
            (3, 4),
            (16, 10),
            (0, 0),
            (16, 0),
            (0, 9),
            (400, 300),
        ] {
            assert_eq!(PictureAspect::from_dtd_image_size(w, h), None, "{w}x{h}");
        }
    }

    #[test]
    fn a_size_reduces_to_one_of_the_eight_or_to_none() {
        // Sizes worked out by hand: width = height × ratio.
        for (width, height, aspect) in [
            (1920, 1080, R16_9),
            (640, 480, R4_3),
            (1280, 1024, R5_4),
            (1920, 1200, R16_10),
            (1920, 1152, R15_9),
            (2560, 1080, R64_27),
            (4096, 2160, R256_135),
            (480, 480, R1_1),
            (u16::MAX, u16::MAX, R1_1),
        ] {
            assert_eq!(
                PictureAspect::from_size(width, height),
                Some(aspect),
                "{width}x{height}"
            );
        }
        // 720x480 is 3:2, 1366x768 is 683:384, 1x2 is 1:2: none of the eight.
        for (width, height) in [(720, 480), (1366, 768), (1, 2), (u16::MAX, u16::MAX - 1)] {
            assert_eq!(
                PictureAspect::from_size(width, height),
                None,
                "{width}x{height}"
            );
        }
        assert_eq!(PictureAspect::from_size(0, 1080), None);
        assert_eq!(PictureAspect::from_size(1920, 0), None);
    }
}

#[cfg(test)]
mod mode_list_tests {
    use super::*;
    use crate::{DetailOrder, OrderKind};

    fn mode(width: u16) -> VideoMode {
        VideoMode::new(width, 480, 60u32, false)
    }

    fn kept(caps: &DisplayCapabilities) -> usize {
        caps.supported_modes().len() + usize::from(caps.modes_dropped())
    }

    #[test]
    fn a_pushed_mode_is_kept_or_counted() {
        let mut caps = DisplayCapabilities::default();
        caps.push_mode(mode(640));
        assert_eq!(kept(&caps), 1);
        let stored = usize::from(cfg!(any(feature = "alloc", feature = "std")));
        assert_eq!(caps.supported_modes().len(), stored);
    }

    #[test]
    fn only_sorting_records_an_order() {
        let mut caps = DisplayCapabilities::default();
        caps.push_mode(mode(640));
        caps.sort_modes(&DetailOrder);
        assert_eq!(caps.modes_order(), OrderKind::Detail);
        caps.push_mode(mode(800));
        assert_eq!(caps.modes_order(), OrderKind::List);
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn modes_are_sorted_taken_and_set() {
        let mut caps = DisplayCapabilities::default();
        caps.push_mode(mode(640));
        caps.push_mode(mode(800));
        let wider_first = |a: &VideoMode, b: &VideoMode| b.width.cmp(&a.width);
        caps.sort_modes(&wider_first);
        assert_eq!(caps.supported_modes(), [mode(800), mode(640)]);
        assert_eq!(caps.modes_order(), OrderKind::Custom(None));
        let mut modes = caps.take_modes();
        assert_eq!(caps.modes_order(), OrderKind::List);
        assert!(caps.supported_modes().is_empty());
        modes.pop();
        caps.sort_modes(&DetailOrder);
        caps.set_modes(modes);
        assert_eq!(caps.supported_modes(), [mode(800)]);
        assert_eq!(caps.modes_order(), OrderKind::List);
    }

    #[test]
    #[cfg(feature = "std")]
    fn a_sort_that_panics_leaves_no_order_recorded() {
        let mut caps = DisplayCapabilities::default();
        caps.push_mode(mode(640));
        caps.push_mode(mode(800));
        caps.sort_modes(&DetailOrder);
        let panics = |_: &VideoMode, _: &VideoMode| -> core::cmp::Ordering { panic!("order") };
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            caps.sort_modes(&panics);
        }));
        assert!(unwound.is_err());
        assert_eq!(caps.modes_order(), OrderKind::List);
    }

    /// The fields and their order are what a positional format reads, so they are the same
    /// in every build: an empty list is written where none is kept.
    #[test]
    #[cfg(feature = "serde")]
    fn the_list_and_its_order_are_written_in_every_build() {
        let json = serde_json::to_string(&DisplayCapabilities::default()).unwrap();
        let tail = r#""color_management":null,"supported_modes":[],"modes_order":"List""#;
        assert!(json.contains(tail), "{json}");
    }

    /// Data a build without `alloc` wrote earlier has neither field, and a build without
    /// `alloc` counts the modes of data that has them.
    #[test]
    #[cfg(feature = "serde")]
    fn capabilities_load_with_and_without_the_list() {
        let mut value = serde_json::to_value(DisplayCapabilities::default()).unwrap();
        let fields = value.as_object_mut().unwrap();
        fields["supported_modes"] = serde_json::json!([serde_json::to_value(mode(640)).unwrap()]);
        let with: DisplayCapabilities = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(kept(&with), 1);

        let fields = value.as_object_mut().unwrap();
        fields.remove("supported_modes").unwrap();
        fields.remove("modes_order").unwrap();
        let without: DisplayCapabilities = serde_json::from_value(value).unwrap();
        assert_eq!(kept(&without), 0);
        assert_eq!(without.modes_order(), OrderKind::List);
    }
}

#[cfg(test)]
mod transfer_characteristic_tests {
    use super::*;

    /// A positional format names no field, so a value one build wrote is read by another only
    /// if both have the same fields. The bytes are what a build with `alloc` writes for one
    /// mode: every build loads them and finds that mode.
    #[test]
    #[cfg(feature = "serde")]
    fn a_positional_dump_loads_in_every_build() {
        const DUMP: &[u8] = &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 1, 128, 5, 224, 3, 1, 60, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0,
        ];
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            let mut caps = DisplayCapabilities::default();
            caps.push_mode(VideoMode::new(640, 480, 60u32, false));
            let mut buffer = [0; 256];
            let written = postcard::to_slice(&caps, &mut buffer).unwrap();
            assert_eq!(written, DUMP);
        }
        // Bytes left over would be a field this build does not have: `from_bytes` ignores them.
        let (back, left): (DisplayCapabilities, _) = postcard::take_from_bytes(DUMP).unwrap();
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(
            back.supported_modes().len() + usize::from(back.modes_dropped()),
            1
        );
        assert_eq!(back.modes_order(), crate::OrderKind::List);
        assert!(!back.transfer_characteristic_dropped());
    }

    #[test]
    #[cfg(feature = "serde")]
    fn a_loaded_characteristic_is_kept_or_flagged() {
        let mut value = serde_json::to_value(DisplayCapabilities::default()).unwrap();
        value["transfer_characteristic"] =
            serde_json::json!({"encoding": "Bits8", "curve": {"Luminance": [0.0, 1.0]}});
        let back: DisplayCapabilities = serde_json::from_value(value).unwrap();
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            assert!(back.transfer_characteristic().is_some());
            assert!(!back.transfer_characteristic_dropped());
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        assert!(back.transfer_characteristic_dropped());
    }

    #[test]
    fn nothing_is_given_or_dropped_at_first() {
        let caps = DisplayCapabilities::default();
        assert!(!caps.transfer_characteristic_dropped());
        #[cfg(any(feature = "alloc", feature = "std"))]
        assert!(caps.transfer_characteristic().is_none());
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn a_characteristic_is_set_and_removed() {
        use crate::transfer::{
            DisplayIdTransferCharacteristic, TransferCurve, TransferPointEncoding,
        };
        let curve = TransferCurve::Luminance(crate::prelude::Vec::from([0.0, 1.0]));
        let given = DisplayIdTransferCharacteristic::new(TransferPointEncoding::Bits8, curve);
        let mut caps = DisplayCapabilities::default();
        caps.set_transfer_characteristic(Some(given.clone()));
        assert_eq!(caps.transfer_characteristic(), Some(&given));
        assert!(!caps.transfer_characteristic_dropped());
        caps.set_transfer_characteristic(None);
        assert!(caps.transfer_characteristic().is_none());
    }
}

#[cfg(test)]
mod attached_tests {
    use super::*;

    #[derive(Debug)]
    struct Odd(u8);

    impl core::fmt::Display for Odd {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            write!(f, "odd {}", self.0)
        }
    }

    impl core::error::Error for Odd {}

    fn counted(caps: &DisplayCapabilities) -> usize {
        caps.iter_warnings().count() + usize::from(caps.warnings_dropped())
    }

    #[test]
    fn a_pushed_warning_is_kept_or_counted() {
        let mut caps = DisplayCapabilities::default();
        assert_eq!(counted(&caps), 0);
        caps.push_warning(Odd(7));
        assert_eq!(counted(&caps), 1);
        let kept = caps.iter_warnings().filter_map(|w| w.downcast_ref::<Odd>());
        let stored = usize::from(cfg!(any(feature = "alloc", feature = "std")));
        assert_eq!(
            kept.map(|odd| usize::from(odd.0 == 7)).sum::<usize>(),
            stored
        );
    }

    #[test]
    fn added_drops_are_counted_and_saturate() {
        let mut caps = DisplayCapabilities::default();
        caps.add_warnings_dropped(3);
        caps.add_warnings_dropped(2);
        assert_eq!(caps.warnings_dropped(), 5);
        caps.add_warnings_dropped(u16::MAX);
        assert_eq!(caps.warnings_dropped(), u16::MAX);
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn warnings_are_taken_and_appended_without_wrapping_again() {
        let mut caps = DisplayCapabilities::default();
        caps.push_warning(Odd(1));
        caps.push_warning(Odd(2));
        caps.add_warnings_dropped(4);
        assert_eq!(caps.warnings().len(), 2);
        let taken = caps.take_warnings();
        assert!(caps.warnings().is_empty());
        caps.append_warnings(taken.into_iter().skip(1));
        let kept = caps.iter_warnings().next().unwrap();
        assert_eq!(kept.downcast_ref::<Odd>().unwrap().0, 2);
        assert_eq!(caps.warnings_dropped(), 4);

        caps.push_warning(Odd(3));
        let again = caps.warnings().to_vec();
        caps.append_warnings(again);
        let held = caps.iter_warnings().filter_map(|w| w.downcast_ref::<Odd>());
        let held: crate::prelude::Vec<u8> = held.map(|odd| odd.0).collect();
        assert_eq!(held, [2, 3, 2, 3]);
    }

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn extension_data_is_listed_and_removed() {
        let mut caps = DisplayCapabilities::default();
        assert!(!caps.remove_extension_data(2));
        caps.set_extension_data(2, 7u8);
        caps.set_extension_data(0x70, 9u16);
        let mut entries = caps.iter_extension_data();
        let (tag, data) = entries.next().unwrap();
        assert_eq!((tag, data.as_any().downcast_ref::<u8>()), (2, Some(&7)));
        assert_eq!(entries.next().unwrap().0, 0x70);
        assert!(entries.next().is_none());
        drop(entries);
        let tags = |caps: &DisplayCapabilities| {
            let tags = caps.iter_extension_data().map(|(tag, _)| tag);
            tags.collect::<crate::prelude::Vec<_>>()
        };
        caps.set_extension_data(2, 8u8);
        assert_eq!(tags(&caps), [2, 0x70]);
        let taken: u8 = caps.take_extension_data(2).unwrap();
        caps.set_extension_data(2, taken);
        assert_eq!(tags(&caps), [0x70, 2]);
        assert!(caps.remove_extension_data(2));
        assert!(caps.get_extension_data::<u8>(2).is_none());
        assert_eq!(caps.get_extension_data::<u16>(0x70), Some(&9));
    }

    /// Whether the value's type implements the trait. The inherent method is chosen over the
    /// trait's only where its bound holds.
    macro_rules! implements {
        ($value:expr, $($bound:tt)+) => {{
            struct Probe<T>(core::marker::PhantomData<T>);
            // Not called where the bound holds.
            #[allow(dead_code)]
            trait Otherwise {
                fn holds(&self) -> bool {
                    false
                }
            }
            impl<T> Otherwise for Probe<T> {}
            #[allow(dead_code)]
            impl<T: $($bound)+> Probe<T> {
                fn holds(&self) -> bool {
                    true
                }
            }
            fn probe<T>(_: &T) -> Probe<T> {
                Probe(core::marker::PhantomData)
            }
            probe(&$value).holds()
        }};
    }

    /// The same in every build, so that a bound does not stop holding when a dependency
    /// enables `alloc`.
    #[test]
    fn auto_traits_do_not_depend_on_alloc() {
        use core::panic::{RefUnwindSafe, UnwindSafe};
        let caps = DisplayCapabilities::default();
        assert!(implements!(caps, Send));
        assert!(implements!(caps, Sync));
        assert!(implements!(caps, Unpin));
        assert!(!implements!(caps, UnwindSafe));
        assert!(!implements!(caps, RefUnwindSafe));

        let warnings = caps.iter_warnings();
        assert!(implements!(warnings, Send));
        assert!(implements!(warnings, Sync));
        assert!(implements!(warnings, Unpin));
        assert!(!implements!(warnings, UnwindSafe));
        assert!(!implements!(warnings, RefUnwindSafe));

        let stereo = crate::DisplayIdStereoInterface::new(
            0x10,
            crate::StereoTimingScope::ListedTimingCodesOnly,
            crate::StereoViewingMethod::Proprietary,
        );
        assert!(implements!(stereo, Send));
        assert!(implements!(stereo, Sync));
        assert!(implements!(stereo, Unpin));
        assert!(implements!(stereo, UnwindSafe));
        assert!(implements!(stereo, RefUnwindSafe));
    }
}

#[cfg(all(test, feature = "serde"))]
mod base_color_bit_depth_tests {
    use super::*;

    #[test]
    fn the_base_depth_is_kept_and_data_without_one_loads() {
        let mut caps = DisplayCapabilities::default();
        assert_eq!(caps.base_color_bit_depth, None);
        caps.base_color_bit_depth = Some(crate::color::ColorBitDepth::Depth10);
        let mut value = serde_json::to_value(&caps).unwrap();
        let back: DisplayCapabilities = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(
            back.base_color_bit_depth,
            Some(crate::color::ColorBitDepth::Depth10)
        );
        value
            .as_object_mut()
            .unwrap()
            .remove("base_color_bit_depth");
        let back: DisplayCapabilities = serde_json::from_value(value).unwrap();
        assert_eq!(back.base_color_bit_depth, None);
    }
}
