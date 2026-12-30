/// A single CIE xy chromaticity coordinate pair, decoded from the EDID base block.
///
/// Values are stored as raw 10-bit integers. Use [`x`][Self::x] and [`y`][Self::y]
/// to obtain the normalised `f32` coordinates in the range `[0.0, 1.0)`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChromaticityPoint {
    /// Raw 10-bit x value.
    pub x_raw: u16,
    /// Raw 10-bit y value.
    pub y_raw: u16,
}

impl ChromaticityPoint {
    /// CIE x coordinate, normalised to `[0.0, 1.0)`.
    pub fn x(&self) -> f32 {
        self.x_raw as f32 / 1024.0
    }

    /// CIE y coordinate, normalised to `[0.0, 1.0)`.
    pub fn y(&self) -> f32 {
        self.y_raw as f32 / 1024.0
    }
}

/// CIE xy chromaticity coordinates for a display's color primaries and white point,
/// decoded from EDID base block bytes `0x19`–`0x22`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chromaticity {
    /// Red primary chromaticity.
    pub red: ChromaticityPoint,
    /// Green primary chromaticity.
    pub green: ChromaticityPoint,
    /// Blue primary chromaticity.
    pub blue: ChromaticityPoint,
    /// White point chromaticity.
    pub white: ChromaticityPoint,
}

/// An additional white point entry from a `0xFB` descriptor.
///
/// Displays that support multiple white points (e.g. for HDR or wide-gamut modes)
/// encode supplementary white points here, beyond the primary white point in the
/// chromaticity block.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhitePoint {
    /// White point index number (1–255), assigned by the manufacturer.
    pub index: u8,
    /// CIE xy chromaticity of this white point.
    pub chromaticity: ChromaticityPoint,
    /// Gamma for this white point. `None` if unspecified (`0xFF`).
    pub gamma: Option<DisplayGamma>,
}

/// Display gamma, decoded from EDID base block byte `0x17`.
///
/// Gamma is encoded as `(value * 100) - 100`, so a stored byte of `120` represents
/// gamma 2.20. A byte value of `0xFF` means gamma is undefined; use `None` on
/// [`DisplayCapabilities`][crate::DisplayCapabilities] in that case.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayGamma(u8);

impl DisplayGamma {
    /// Decodes EDID byte `0x17` into a `DisplayGamma`.
    ///
    /// Returns `None` if the byte is `0xFF` (gamma not specified).
    pub fn from_edid_byte(byte: u8) -> Option<Self> {
        if byte == 0xFF { None } else { Some(Self(byte)) }
    }

    /// Returns the raw encoded byte.
    pub fn raw(&self) -> u8 {
        self.0
    }

    /// Returns the gamma value as a floating-point number (e.g. `2.20`).
    pub fn value(&self) -> f32 {
        (self.0 as f32 + 100.0) / 100.0
    }
}

/// Supported color encoding formats for a digital display, decoded from EDID base block
/// byte `0x18` bits 4–3.
///
/// Defined for EDID 1.4+ digital inputs. On EDID 1.3 displays this field has a different
/// meaning and is not decoded here.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalColorEncoding {
    /// Only RGB 4:4:4 is supported.
    Rgb444,
    /// RGB 4:4:4 and YCbCr 4:4:4 are supported.
    Rgb444YCbCr444,
    /// RGB 4:4:4 and YCbCr 4:2:2 are supported.
    Rgb444YCbCr422,
    /// RGB 4:4:4, YCbCr 4:4:4, and YCbCr 4:2:2 are supported.
    Rgb444YCbCr444YCbCr422,
}

/// A single color encoding format, used to describe a specific negotiated or candidate
/// configuration.
///
/// Unlike [`DigitalColorEncoding`], which models the 2-bit EDID base block field and therefore
/// only expresses combinations present in that field, `ColorFormat` names each encoding
/// individually. It covers YCbCr 4:2:0, which is signaled through CEA/CTA extension blocks
/// rather than the base block.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorFormat {
    /// RGB 4:4:4.
    Rgb444,
    /// YCbCr 4:4:4.
    YCbCr444,
    /// YCbCr 4:2:2.
    YCbCr422,
    /// YCbCr 4:2:0.
    YCbCr420,
}

/// Display color type for an analog display, decoded from EDID base block byte `0x18` bits 4–3.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogColorType {
    /// Monochrome or grayscale display.
    Monochrome,
    /// RGB color display.
    Rgb,
    /// Non-RGB multicolor display.
    NonRgb,
}

/// Color bit depth per primary color channel, decoded from EDID base block byte `0x14` bits 6–4.
///
/// Only valid for digital input displays. `None` is used for the undefined (0b000) and
/// reserved (0b111) values.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorBitDepth {
    /// 6 bits per primary color channel.
    Depth6,
    /// 8 bits per primary color channel.
    Depth8,
    /// 10 bits per primary color channel.
    Depth10,
    /// 12 bits per primary color channel.
    Depth12,
    /// 14 bits per primary color channel.
    Depth14,
    /// 16 bits per primary color channel.
    Depth16,
}

impl ColorBitDepth {
    /// Returns the number of bits per primary color channel.
    pub fn bits_per_primary(&self) -> u8 {
        match self {
            Self::Depth6 => 6,
            Self::Depth8 => 8,
            Self::Depth10 => 10,
            Self::Depth12 => 12,
            Self::Depth14 => 14,
            Self::Depth16 => 16,
        }
    }
}

/// Bit depths supported for a given color encoding, as a compact bitset.
///
/// Used as the per-format field in [`ColorCapabilities`].
/// An empty set means the color format is not supported at all.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColorBitDepths(u8);

impl ColorBitDepths {
    /// No bit depths supported (format absent).
    pub const NONE: Self = Self(0);
    /// 6 bits per primary color channel.
    pub const BPC_6: Self = Self(1 << 0);
    /// 8 bits per primary color channel.
    pub const BPC_8: Self = Self(1 << 1);
    /// 10 bits per primary color channel.
    pub const BPC_10: Self = Self(1 << 2);
    /// 12 bits per primary color channel.
    pub const BPC_12: Self = Self(1 << 3);
    /// 14 bits per primary color channel.
    pub const BPC_14: Self = Self(1 << 4);
    /// 16 bits per primary color channel.
    pub const BPC_16: Self = Self(1 << 5);

    /// Returns `true` if this set contains no supported bit depths.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns a new set that also includes `depth`.
    pub const fn with(self, depth: ColorBitDepth) -> Self {
        Self(self.0 | Self::flag(depth).0)
    }

    /// Returns a set with the depths of both.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if `depth` is in this set.
    pub const fn supports(self, depth: ColorBitDepth) -> bool {
        self.0 & Self::flag(depth).0 != 0
    }

    const fn flag(depth: ColorBitDepth) -> Self {
        match depth {
            ColorBitDepth::Depth6 => Self::BPC_6,
            ColorBitDepth::Depth8 => Self::BPC_8,
            ColorBitDepth::Depth10 => Self::BPC_10,
            ColorBitDepth::Depth12 => Self::BPC_12,
            ColorBitDepth::Depth14 => Self::BPC_14,
            ColorBitDepth::Depth16 => Self::BPC_16,
        }
    }
}

/// Supported color format and bit-depth combinations for a display.
///
/// Each field holds the set of bit depths the sink accepts for that color format.
/// An empty [`ColorBitDepths`] means the format is not supported at all.
///
/// This replaces the scattered `DigitalColorEncoding` + `color_bit_depth` + Deep Color
/// booleans with a single structure that can answer "does this sink accept
/// (YCbCr 4:2:0, 10 bpc)?" directly.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColorCapabilities {
    /// Supported bit depths for RGB 4:4:4.
    pub rgb444: ColorBitDepths,
    /// Supported bit depths for YCbCr 4:4:4.
    pub ycbcr444: ColorBitDepths,
    /// Supported bit depths for YCbCr 4:2:2.
    pub ycbcr422: ColorBitDepths,
    /// Supported bit depths for YCbCr 4:2:0.
    pub ycbcr420: ColorBitDepths,
}

impl ColorCapabilities {
    /// No format at all: every set is empty. Equal to the `Default`, and usable in a `const`,
    /// where the fields can then be set.
    ///
    /// ```
    /// use display_types::{ColorBitDepth, ColorBitDepths, ColorCapabilities};
    ///
    /// const RGB_8: ColorCapabilities = {
    ///     let mut color = ColorCapabilities::new();
    ///     color.rgb444 = ColorBitDepths::NONE.with(ColorBitDepth::Depth8);
    ///     color
    /// };
    /// assert!(RGB_8.rgb444.supports(ColorBitDepth::Depth8));
    /// ```
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rgb444: ColorBitDepths::NONE,
            ycbcr444: ColorBitDepths::NONE,
            ycbcr422: ColorBitDepths::NONE,
            ycbcr420: ColorBitDepths::NONE,
        }
    }

    /// Returns the supported bit depths for the given color format.
    pub const fn for_format(&self, format: ColorFormat) -> ColorBitDepths {
        match format {
            ColorFormat::Rgb444 => self.rgb444,
            ColorFormat::YCbCr444 => self.ycbcr444,
            ColorFormat::YCbCr422 => self.ycbcr422,
            ColorFormat::YCbCr420 => self.ycbcr420,
        }
    }
}

/// Derives [`ColorCapabilities`] from the raw EDID fields that encode color support.
///
/// Combines five EDID/HDMI sources into a single coherent map:
///
/// - `encoding` — EDID base block byte `0x18` bits 4–3: which base formats are declared. An
///   EDID 1.4 digital base block has this field and an older one does not, so `Some` also
///   says the version, which decides the 4:2:2 depths.
/// - `cta_flags` — the CTA-861 extension's flags
///   (`Cea861Capabilities::flags`): YCbCr 4:4:4 and
///   4:2:2.
/// - `base_depth` — EDID base block byte `0x14` bits 6–4: native input bit depth.
///   Gives the RGB depth when `hdmi_vsdb` is absent (a sink that is not HDMI), and bounds
///   4:2:2 on EDID 1.4.
/// - `hdmi_vsdb` — HDMI 1.x VSDB flags: deep color depths for RGB and YCbCr 4:4:4, and without
///   EDID 1.4 how deep 4:2:2 goes.
/// - `dc_420` — the deep color depths for YCbCr 4:2:0, from the HDMI Forum block or blocks
///   that count ([`HdmiForumSinkCap::dc_420`][crate::cea861::HdmiForumSinkCap::dc_420]).
///
/// # YCbCr 4:4:4 and 4:2:2
///
/// Either declaration counts, the base block's or the CTA extension's: torvalds/linux
/// `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:6641`–`:6646` and `:7020`–`:7023`;
/// open-gpu-kernel-modules `a4b95f6a2db0` `src/nvidia-modeset/src/nvkms-dpy.c:182`–`:222`.
/// Dissent: NVIDIA's driver finds a 4:2:2 depth for an HDMI sink with an EDID 1.4 base block
/// only where that block declares 4:2:2 (`nvkms-dpy.c:3633`–`:3636`). A caller that wants
/// this leaves [`Cea861Flags::YCBCR_422`][crate::cea861::Cea861Flags::YCBCR_422] out for
/// such a sink.
///
/// Pass the flags of an extension of revision 2 or later (`Cea861Capabilities::revision`,
/// with `alloc`). From an older one neither Amlogic's
/// driver (`CoreELEC/common_drivers` `44c281f03228`
/// `drivers/media/vout/hdmitx_common/hdmitx_edid_parse.c:1896`) nor NVIDIA's
/// (`src/common/modeset/timing/nvt_edidext_861.c:1675`–`:1682`) reads either. Dissent: Linux
/// reads them at any revision (`drm_edid.c:6643`–`:6646`).
///
/// # RGB and YCbCr 4:4:4 depths
///
/// Where there is a VSDB its deep color flags decide them, on an EDID 1.4 sink too: NVIDIA's
/// `nvkms-dpy.c:3782`–`:3805` and HiSilicon's (`device_soc_hisilicon` `1ee91262fff0`
/// `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/mkp/drv_hdmi_intf.c:314`–`:323`).
/// Dissent: Linux bounds them by the base block's depth there as well (`drm_edid.c:6991`–
/// `:7012`, `drivers/gpu/drm/drm_atomic.c:581`–`:583`). A caller that wants this keeps, on such
/// a sink, 8 and the depths no deeper than `base_depth`.
///
/// 4:4:4 goes beyond 8 bits only where the VSDB sets `DC_Y444`, and then as deep as RGB:
/// torvalds/linux `drm_edid.c:6448`–`:6450` and HiSilicon's `drv_hdmi_intf.c:321`–`:322`.
/// Dissent: NVIDIA's driver takes the deep color flags for 4:4:4 without it
/// (`nvkms-dpy.c:3795`–`:3805`). A caller that wants this sets
/// [`ColorCapabilities::ycbcr444`], where there is a VSDB and it is not empty, to `rgb444`'s
/// depths.
///
/// # YCbCr 4:2:2 depths
///
/// At most 12 (`drivers/gpu/drm/display/drm_hdmi_state_helper.c:511`–`:514`), and no deeper
/// than a bound that the base block's version decides:
///
/// - **EDID 1.4** (`encoding` is `Some`): `base_depth`, 8 where that is `None`; the VSDB's deep
///   color flags do not count. torvalds/linux `drm_edid.c:6991`–`:7012` and
///   `drivers/gpu/drm/drm_atomic.c:581`–`:583`; NVIDIA's `nvkms-dpy.c:3603`–`:3617` and
///   `:3633`–`:3636`.
/// - **Otherwise**: the deepest in [`ColorCapabilities::rgb444`], so the VSDB's deep color flags
///   where there is a VSDB: torvalds/linux `drm_edid.c:6412`–`:6446`, and what Amlogic's driver
///   picks from them unasked, 10 at most (`CoreELEC/common_drivers` `44c281f03228`
///   `drivers/drm/meson_hdmi.c:392`–`:399`).
///
/// Dissent: drivers that take a deeper 4:2:2 than the sink declares. Amlogic's accepts any depth
/// it is asked for (`drivers/media/vout/hdmitx_common/hdmitx_check_valid.c:423`–`:425`).
/// HiSilicon's turns a 10 or 12 bit setting off for 4:2:2, and its comment says 4:2:2 goes out
/// at 12 bits by default; nothing in that step reads the sink's depth
/// (`drv_hdmi_intf.c:592`–`:619`). NVIDIA's, without an
/// EDID 1.4 base block, goes to its own limit, 10 unless raised to 12
/// (`nvkms-dpy.c:3640`–`:3650`, open-gpu-kernel-modules
/// `kernel-open/nvidia-modeset/nvidia-modeset-linux.c:95`). A caller that wants this sets
/// [`ColorCapabilities::ycbcr422`], where it is not empty, to the depths it allows.
///
/// # Sinks that are not HDMI
///
/// These are the sink's declarations. An HDMI source sends a DVI sink, one with no HDMI VSDB,
/// RGB at 8 bits whatever they say: torvalds/linux `drm_hdmi_state_helper.c:425`–`:429`,
/// NVIDIA's `nvkms-dpy.c:3782`–`:3795` and Amlogic's `hdmitx_check_valid.c:314`–`:322`. This
/// function does not apply that, since it cannot tell such a sink from a DisplayPort one, which
/// has no HDMI VSDB either.
///
/// # YCbCr 4:2:0
///
/// [`ColorCapabilities::ycbcr420`] gives the depths at which the sink takes 4:2:0, not the modes
/// it takes it for. Those are said per mode: the CTA-861 YCbCr 4:2:0 Video Data Block and
/// Capability Map Data Block list them, and so does a declaration's
/// [`VideoMode::y420`][crate::VideoMode::y420].
///
/// The depths are `dc_420`'s, with 8 added where it holds any. A sink that lists a mode takes
/// 4:2:0 at 8 bits with no deep color too, so a caller adds [`ColorBitDepths::BPC_8`] to
/// [`ColorCapabilities::ycbcr420`] when a list names one.
pub fn color_capabilities_from_edid(
    encoding: Option<DigitalColorEncoding>,
    base_depth: Option<ColorBitDepth>,
    cta_flags: Option<crate::cea861::Cea861Flags>,
    hdmi_vsdb: Option<&crate::cea861::HdmiVsdb>,
    dc_420: ColorBitDepths,
) -> ColorCapabilities {
    use crate::cea861::{Cea861Flags, HdmiVsdbFlags};

    let (ycbcr444_base, ycbcr422_base) = match encoding {
        None | Some(DigitalColorEncoding::Rgb444) => (false, false),
        Some(DigitalColorEncoding::Rgb444YCbCr444) => (true, false),
        Some(DigitalColorEncoding::Rgb444YCbCr422) => (false, true),
        Some(DigitalColorEncoding::Rgb444YCbCr444YCbCr422) => (true, true),
    };

    let cta = cta_flags.unwrap_or(Cea861Flags::empty());
    let ycbcr444_declared = ycbcr444_base || cta.contains(Cea861Flags::YCBCR_444);
    let ycbcr422_declared = ycbcr422_base || cta.contains(Cea861Flags::YCBCR_422);

    // RGB: always 8 bpc; deep color depths from VSDB flags.
    // Without VSDB, fall back to the base block bit depth declaration.
    let rgb444 = if let Some(vsdb) = hdmi_vsdb {
        let mut d = ColorBitDepths::BPC_8;
        if vsdb.flags.contains(HdmiVsdbFlags::DC_30BIT) {
            d = d.with(ColorBitDepth::Depth10);
        }
        if vsdb.flags.contains(HdmiVsdbFlags::DC_36BIT) {
            d = d.with(ColorBitDepth::Depth12);
        }
        if vsdb.flags.contains(HdmiVsdbFlags::DC_48BIT) {
            d = d.with(ColorBitDepth::Depth16);
        }
        d
    } else {
        base_depth.map_or(ColorBitDepths::BPC_8, |d| ColorBitDepths::BPC_8.with(d))
    };

    // YCbCr 4:4:4: deep color only when DC_Y444 is set alongside the RGB deep color flags.
    let ycbcr444 = if ycbcr444_declared {
        let dc_y444 = hdmi_vsdb.is_some_and(|v| v.flags.contains(HdmiVsdbFlags::DC_Y444));
        if dc_y444 {
            rgb444
        } else {
            ColorBitDepths::BPC_8
        }
    } else {
        ColorBitDepths::NONE
    };

    // YCbCr 4:2:2: no deeper than the base block's depth where it has an `encoding`, being
    // EDID 1.4, and than RGB goes where it does not.
    let ycbcr422 = if ycbcr422_declared {
        let bound = match encoding {
            Some(_) => base_depth.map_or(ColorBitDepths::BPC_8, |d| ColorBitDepths::BPC_8.with(d)),
            None => rgb444,
        };
        ycbcr422_depths_within(bound)
    } else {
        ColorBitDepths::NONE
    };

    // YCbCr 4:2:0: the deep color depths, and 8 bpc where there is any.
    let ycbcr420 = if dc_420.is_empty() {
        ColorBitDepths::NONE
    } else {
        dc_420.with(ColorBitDepth::Depth8)
    };

    ColorCapabilities {
        rgb444,
        ycbcr444,
        ycbcr422,
        ycbcr420,
    }
}

/// The 4:2:2 depths under a `bound`: 8, and 10 and 12 where the bound goes at least that deep.
fn ycbcr422_depths_within(bound: ColorBitDepths) -> ColorBitDepths {
    use ColorBitDepth::{Depth10, Depth12, Depth14, Depth16};
    let reaches = |any: &[ColorBitDepth]| any.iter().any(|&depth| bound.supports(depth));
    let mut depths = ColorBitDepths::BPC_8;
    if reaches(&[Depth10, Depth12, Depth14, Depth16]) {
        depths = depths.with(Depth10);
    }
    if reaches(&[Depth12, Depth14, Depth16]) {
        depths = depths.with(Depth12);
    }
    depths
}

/// DCM polynomial coefficients for a single primary colour, decoded from a `0xF9` descriptor.
///
/// The `a3` and `a2` values are the second- and third-order coefficients of the colour
/// management polynomial defined in the VESA DCM Standard v1 (January 2003).
/// Both values are unsigned 16-bit little-endian quantities.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcmChannel {
    /// Third-order polynomial coefficient (`a3`).
    pub a3: u16,
    /// Second-order polynomial coefficient (`a2`).
    pub a2: u16,
}

/// Color Management Data decoded from a `0xF9` descriptor.
///
/// Contains DCM polynomial coefficients for the red, green, and blue primaries.
/// Only present when the EDID includes a Color Management Data descriptor with version
/// byte `0x03`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorManagementData {
    /// DCM coefficients for the red primary.
    pub red: DcmChannel,
    /// DCM coefficients for the green primary.
    pub green: DcmChannel,
    /// DCM coefficients for the blue primary.
    pub blue: DcmChannel,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cea861::{Cea861Flags, HdmiForumFrl, HdmiForumSinkCap, HdmiVsdb, HdmiVsdbFlags};

    #[test]
    fn new_color_capabilities_have_no_format() {
        const NONE: ColorCapabilities = ColorCapabilities::new();
        assert_eq!(NONE, ColorCapabilities::default());
        for format in [
            ColorFormat::Rgb444,
            ColorFormat::YCbCr444,
            ColorFormat::YCbCr422,
            ColorFormat::YCbCr420,
        ] {
            assert!(NONE.for_format(format).is_empty(), "{format:?}");
        }
    }

    /// Minimal VSDB with only the deep color flags set.
    fn vsdb(flags: HdmiVsdbFlags) -> HdmiVsdb {
        HdmiVsdb::new(0, flags, None, None, None, None, None)
    }

    /// Minimal HF-SCDB with only the YCbCr 4:2:0 deep color flags set.
    fn hf_forum(dc_30: bool, dc_36: bool, dc_48: bool) -> HdmiForumSinkCap {
        HdmiForumSinkCap::new(
            1,
            0,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            HdmiForumFrl::NotSupported,
            false,
            dc_48,
            dc_36,
            dc_30,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            None,
            None,
            None,
        )
    }

    fn caps(
        encoding: Option<DigitalColorEncoding>,
        base_depth: Option<ColorBitDepth>,
        vsdb: Option<&HdmiVsdb>,
        forum: Option<&HdmiForumSinkCap>,
    ) -> ColorCapabilities {
        let dc_420 = forum.map_or(ColorBitDepths::NONE, HdmiForumSinkCap::dc_420);
        color_capabilities_from_edid(encoding, base_depth, None, vsdb, dc_420)
    }

    fn cta_caps(
        encoding: Option<DigitalColorEncoding>,
        flags: Cea861Flags,
        vsdb: Option<&HdmiVsdb>,
    ) -> ColorCapabilities {
        color_capabilities_from_edid(encoding, None, Some(flags), vsdb, ColorBitDepths::NONE)
    }

    #[test]
    fn cta_flags_alone_declare_ycbcr444_and_422() {
        let c = cta_caps(None, Cea861Flags::from_bits_retain(0x30), None);
        assert_eq!(c.ycbcr444, ColorBitDepths::BPC_8);
        assert_eq!(c.ycbcr422, ColorBitDepths::BPC_8);
    }

    #[test]
    fn each_cta_flag_declares_its_own_encoding() {
        let c = cta_caps(None, Cea861Flags::from_bits_retain(0x20), None);
        assert_eq!(c.ycbcr444, ColorBitDepths::BPC_8);
        assert_eq!(c.ycbcr422, ColorBitDepths::NONE);
        let c = cta_caps(None, Cea861Flags::from_bits_retain(0x10), None);
        assert_eq!(c.ycbcr444, ColorBitDepths::NONE);
        assert_eq!(c.ycbcr422, ColorBitDepths::BPC_8);
    }

    #[test]
    fn cta_flags_add_to_the_base_block() {
        let c = cta_caps(
            Some(DigitalColorEncoding::Rgb444YCbCr444),
            Cea861Flags::from_bits_retain(0x10),
            None,
        );
        assert_eq!(c.ycbcr444, ColorBitDepths::BPC_8);
        assert_eq!(c.ycbcr422, ColorBitDepths::BPC_8);
    }

    #[test]
    fn cta_ycbcr444_takes_the_vsdb_depths() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT | HdmiVsdbFlags::DC_Y444);
        let c = cta_caps(None, Cea861Flags::from_bits_retain(0x20), Some(&v));
        assert_eq!(
            c.ycbcr444,
            ColorBitDepths::BPC_8.with(ColorBitDepth::Depth10)
        );
    }

    // --- RGB 4:4:4 ---

    #[test]
    fn rgb_no_vsdb_no_base_depth_gives_8bpc() {
        let c = caps(None, None, None, None);
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8);
    }

    #[test]
    fn rgb_no_vsdb_base_depth_added() {
        let c = caps(None, Some(ColorBitDepth::Depth12), None, None);
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8.with(ColorBitDepth::Depth12));
    }

    #[test]
    fn rgb_vsdb_no_dc_flags_gives_8bpc() {
        let v = vsdb(HdmiVsdbFlags::empty());
        let c = caps(None, Some(ColorBitDepth::Depth12), Some(&v), None);
        // VSDB present → base_depth ignored; no DC flags → 8 bpc only.
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8);
    }

    #[test]
    fn rgb_vsdb_dc_30bit() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT);
        let c = caps(None, None, Some(&v), None);
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8.with(ColorBitDepth::Depth10));
    }

    #[test]
    fn rgb_vsdb_dc_36bit() {
        let v = vsdb(HdmiVsdbFlags::DC_36BIT);
        let c = caps(None, None, Some(&v), None);
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8.with(ColorBitDepth::Depth12));
    }

    #[test]
    fn rgb_vsdb_dc_48bit() {
        let v = vsdb(HdmiVsdbFlags::DC_48BIT);
        let c = caps(None, None, Some(&v), None);
        assert_eq!(c.rgb444, ColorBitDepths::BPC_8.with(ColorBitDepth::Depth16));
    }

    #[test]
    fn rgb_vsdb_multiple_dc_flags() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT | HdmiVsdbFlags::DC_36BIT);
        let c = caps(None, None, Some(&v), None);
        assert_eq!(
            c.rgb444,
            ColorBitDepths::BPC_8
                .with(ColorBitDepth::Depth10)
                .with(ColorBitDepth::Depth12)
        );
    }

    // --- YCbCr 4:4:4 ---

    #[test]
    fn ycbcr444_not_declared_gives_none() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT | HdmiVsdbFlags::DC_Y444);
        let c = caps(Some(DigitalColorEncoding::Rgb444), None, Some(&v), None);
        assert_eq!(c.ycbcr444, ColorBitDepths::NONE);
    }

    #[test]
    fn ycbcr444_declared_without_dc_y444_gives_8bpc() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT); // DC_Y444 not set
        let c = caps(
            Some(DigitalColorEncoding::Rgb444YCbCr444),
            None,
            Some(&v),
            None,
        );
        assert_eq!(c.ycbcr444, ColorBitDepths::BPC_8);
    }

    #[test]
    fn ycbcr444_declared_with_dc_y444_mirrors_rgb() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT | HdmiVsdbFlags::DC_36BIT | HdmiVsdbFlags::DC_Y444);
        let c = caps(
            Some(DigitalColorEncoding::Rgb444YCbCr444),
            None,
            Some(&v),
            None,
        );
        // DC_Y444 set → YCbCr 4:4:4 gets the same depths as RGB.
        assert_eq!(c.ycbcr444, c.rgb444);
        assert!(c.ycbcr444.supports(ColorBitDepth::Depth10));
        assert!(c.ycbcr444.supports(ColorBitDepth::Depth12));
    }

    #[test]
    fn ycbcr444_declared_no_vsdb_gives_8bpc() {
        // No VSDB at all → DC_Y444 cannot be set → 8 bpc only.
        let c = caps(Some(DigitalColorEncoding::Rgb444YCbCr444), None, None, None);
        assert_eq!(c.ycbcr444, ColorBitDepths::BPC_8);
    }

    // --- YCbCr 4:2:2 ---

    #[test]
    fn ycbcr422_not_declared_gives_none() {
        let c = caps(Some(DigitalColorEncoding::Rgb444YCbCr444), None, None, None);
        assert_eq!(c.ycbcr422, ColorBitDepths::NONE);
    }

    fn depths(list: &[ColorBitDepth]) -> ColorBitDepths {
        list.iter()
            .fold(ColorBitDepths::NONE, |set, &d| set.with(d))
    }

    #[test]
    fn ycbcr422_on_edid_1_4_is_bounded_by_the_base_depth() {
        use ColorBitDepth::{Depth6, Depth8, Depth10, Depth12, Depth14, Depth16};
        let encoding = Some(DigitalColorEncoding::Rgb444YCbCr422);
        for (base_depth, expected) in [
            (None, depths(&[Depth8])),
            (Some(Depth6), depths(&[Depth8])),
            (Some(Depth8), depths(&[Depth8])),
            (Some(Depth10), depths(&[Depth8, Depth10])),
            (Some(Depth12), depths(&[Depth8, Depth10, Depth12])),
            (Some(Depth14), depths(&[Depth8, Depth10, Depth12])),
            (Some(Depth16), depths(&[Depth8, Depth10, Depth12])),
        ] {
            let c = caps(encoding, base_depth, None, None);
            assert_eq!(c.ycbcr422, expected, "{base_depth:?}");
        }
    }

    #[test]
    fn ycbcr422_on_edid_1_4_ignores_the_vsdb_depths() {
        let v = vsdb(HdmiVsdbFlags::DC_30BIT | HdmiVsdbFlags::DC_36BIT);
        let c = caps(
            Some(DigitalColorEncoding::Rgb444YCbCr422),
            Some(ColorBitDepth::Depth8),
            Some(&v),
            None,
        );
        assert_eq!(c.ycbcr422, ColorBitDepths::BPC_8);
    }

    #[test]
    fn ycbcr422_without_an_edid_1_4_base_block_goes_as_deep_as_rgb() {
        use ColorBitDepth::{Depth8, Depth10, Depth12};
        let flags = Cea861Flags::from_bits_retain(0x10);
        for (dc, expected) in [
            (HdmiVsdbFlags::empty(), depths(&[Depth8])),
            (HdmiVsdbFlags::DC_30BIT, depths(&[Depth8, Depth10])),
            (HdmiVsdbFlags::DC_36BIT, depths(&[Depth8, Depth10, Depth12])),
            (HdmiVsdbFlags::DC_48BIT, depths(&[Depth8, Depth10, Depth12])),
        ] {
            let v = vsdb(dc);
            let c = cta_caps(None, flags, Some(&v));
            assert_eq!(c.ycbcr422, expected, "{dc:?}");
        }
        // Without a VSDB, RGB takes the base block's depth, and 4:2:2 follows.
        let none = ColorBitDepths::NONE;
        let c = color_capabilities_from_edid(None, Some(Depth10), Some(flags), None, none);
        assert_eq!(c.ycbcr422, depths(&[Depth8, Depth10]));
    }

    #[test]
    fn the_420_depths_of_two_blocks_combine() {
        use ColorBitDepth::{Depth8, Depth10, Depth12};
        let first = hf_forum(true, false, false);
        let second = hf_forum(false, true, false);
        let dc_420 = first.dc_420().union(second.dc_420());
        assert_eq!(dc_420, depths(&[Depth10, Depth12]));
        let c = color_capabilities_from_edid(None, None, None, None, dc_420);
        assert_eq!(c.ycbcr420, depths(&[Depth8, Depth10, Depth12]));
        // A depth both sets have stays.
        assert_eq!(dc_420.union(second.dc_420()), dc_420);
    }

    #[test]
    fn ycbcr420_no_hf_scdb_gives_none() {
        let c = caps(None, None, None, None);
        assert_eq!(c.ycbcr420, ColorBitDepths::NONE);
    }

    #[test]
    fn ycbcr420_hf_scdb_no_dc_flags_gives_none() {
        let f = hf_forum(false, false, false);
        let c = caps(None, None, None, Some(&f));
        assert_eq!(c.ycbcr420, ColorBitDepths::NONE);
    }

    #[test]
    fn ycbcr420_dc_30bit_gives_8_and_10bpc() {
        let f = hf_forum(true, false, false);
        let c = caps(None, None, None, Some(&f));
        assert_eq!(
            c.ycbcr420,
            ColorBitDepths::BPC_8.with(ColorBitDepth::Depth10)
        );
    }

    #[test]
    fn ycbcr420_dc_36bit_gives_8_and_12bpc() {
        let f = hf_forum(false, true, false);
        let c = caps(None, None, None, Some(&f));
        assert_eq!(
            c.ycbcr420,
            ColorBitDepths::BPC_8.with(ColorBitDepth::Depth12)
        );
    }

    #[test]
    fn ycbcr420_dc_48bit_gives_8_and_16bpc() {
        let f = hf_forum(false, false, true);
        let c = caps(None, None, None, Some(&f));
        assert_eq!(
            c.ycbcr420,
            ColorBitDepths::BPC_8.with(ColorBitDepth::Depth16)
        );
    }

    #[test]
    fn ycbcr420_all_dc_flags() {
        let f = hf_forum(true, true, true);
        let c = caps(None, None, None, Some(&f));
        assert_eq!(
            c.ycbcr420,
            ColorBitDepths::BPC_8
                .with(ColorBitDepth::Depth10)
                .with(ColorBitDepth::Depth12)
                .with(ColorBitDepth::Depth16)
        );
    }
}
