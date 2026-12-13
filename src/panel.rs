/// Display technology type, decoded from Display Device Data Block (0x0C) byte 0 bits 7:4.
///
/// Identifies the physical display technology used by an embedded panel.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTechnology {
    /// Thin-film transistor LCD, unspecified sub-type (`0`).
    Tft,
    /// DSTN or STN (dual-scan or super-twisted nematic LCD) (`1`).
    DstnStn,
    /// TFT-IPS or super-TFT (in-plane switching) (`2`).
    TftIps,
    /// TFT-MVA or TFT-PVA (multi-domain / patterned vertical alignment) (`3`).
    TftMva,
    /// CRT (cathode ray tube) (`4`).
    Crt,
    /// PDP (plasma display panel) (`5`).
    Pdp,
    /// OLED or ELED (organic light emitting) (`6`).
    Oled,
    /// EL (electroluminescent) (`7`).
    El,
    /// FED or SED (field emission / surface-conduction electron emission) (`8`).
    FedSed,
    /// LCoS (liquid crystal on silicon) (`9`).
    Lcos,
    /// Reserved or undefined value (`10`–`15`).
    Unknown(u8),
}

impl DisplayTechnology {
    /// Decodes the display technology from a 4-bit nibble (bits 7:4 of byte 0).
    pub fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0 => Self::Tft,
            1 => Self::DstnStn,
            2 => Self::TftIps,
            3 => Self::TftMva,
            4 => Self::Crt,
            5 => Self::Pdp,
            6 => Self::Oled,
            7 => Self::El,
            8 => Self::FedSed,
            9 => Self::Lcos,
            v => Self::Unknown(v),
        }
    }
}

/// Panel operating mode, decoded from Display Device Data Block (0x0C) byte 1 bits 3:0.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingMode {
    /// Continuous (free-running) refresh (`0`).
    Continuous,
    /// Non-continuous (event-driven or line-at-a-time) refresh (`1`).
    NonContinuous,
    /// Reserved or undefined value (`2`–`15`).
    Unknown(u8),
}

impl OperatingMode {
    /// Decodes the operating mode from the lower 4 bits of byte 1.
    pub fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0 => Self::Continuous,
            1 => Self::NonContinuous,
            v => Self::Unknown(v),
        }
    }
}

/// Backlight type, decoded from Display Device Data Block (0x0C) byte 1 bits 5:4.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BacklightType {
    /// No backlight, or not applicable (`0`).
    None,
    /// AC fluorescent (CCFL) backlight (`1`).
    AcFluorescent,
    /// DC-powered backlight (LED or other) (`2`).
    Dc,
    /// Reserved value (`3`).
    Unknown(u8),
}

impl BacklightType {
    /// Decodes the backlight type from a 2-bit value (bits 5:4 of byte 1).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::None,
            1 => Self::AcFluorescent,
            2 => Self::Dc,
            v => Self::Unknown(v),
        }
    }
}

/// Physical mounting orientation of the panel, decoded from Display Device Data Block (0x0C)
/// byte 7 bits 1:0.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalOrientation {
    /// Landscape — wider than tall (`0`).
    Landscape,
    /// Portrait — taller than wide (`1`).
    Portrait,
    /// Orientation not defined; may be freely rotated (`2`).
    NotDefined,
    /// Undefined / reserved encoding (`3`).
    Undefined,
}

impl PhysicalOrientation {
    /// Decodes the physical orientation from a 2-bit value (bits 1:0 of byte 7).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::Landscape,
            1 => Self::Portrait,
            2 => Self::NotDefined,
            _ => Self::Undefined,
        }
    }
}

/// Rotation capability, decoded from Display Device Data Block (0x0C) byte 7 bits 3:2.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationCapability {
    /// No display rotation supported (`0`).
    None,
    /// 90° clockwise rotation supported (`1`).
    Cw90,
    /// 180° rotation supported (`2`).
    Deg180,
    /// 270° clockwise (90° counter-clockwise) rotation supported (`3`).
    Cw270,
}

impl RotationCapability {
    /// Decodes the rotation capability from a 2-bit value (bits 3:2 of byte 7).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::None,
            1 => Self::Cw90,
            2 => Self::Deg180,
            _ => Self::Cw270,
        }
    }
}

/// Location of the zero pixel (the upper-left pixel in the framebuffer), decoded from
/// Display Device Data Block (0x0C) byte 7 bits 5:4.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroPixelLocation {
    /// Zero pixel is at the upper-left corner (`0`).
    UpperLeft,
    /// Zero pixel is at the upper-right corner (`1`).
    UpperRight,
    /// Zero pixel is at the lower-left corner (`2`).
    LowerLeft,
    /// Zero pixel is at the lower-right corner (`3`).
    LowerRight,
}

impl ZeroPixelLocation {
    /// Decodes the zero pixel location from a 2-bit value (bits 5:4 of byte 7).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::UpperLeft,
            1 => Self::UpperRight,
            2 => Self::LowerLeft,
            _ => Self::LowerRight,
        }
    }
}

/// Scan direction of the fast (horizontal) scan relative to H-sync, decoded from
/// Display Device Data Block (0x0C) byte 7 bits 7:6.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanDirection {
    /// Scan direction not defined (`0`).
    NotDefined,
    /// Fast scan follows the H-sync direction; slow scan follows V-sync direction (`1`).
    Normal,
    /// Fast scan direction is opposite to H-sync; slow scan opposite to V-sync (`2`).
    Reversed,
    /// Reserved value (`3`).
    Reserved,
}

impl ScanDirection {
    /// Decodes the scan direction from a 2-bit value (bits 7:6 of byte 7).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::NotDefined,
            1 => Self::Normal,
            2 => Self::Reversed,
            _ => Self::Reserved,
        }
    }
}

/// Sub-pixel layout, decoded from Display Device Data Block (0x0C) byte 8.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubpixelLayout {
    /// Sub-pixel arrangement not defined (`0x00`).
    NotDefined,
    /// RGB vertical stripes (`0x01`).
    RgbVertical,
    /// BGR vertical stripes (`0x02`).
    BgrVertical,
    /// RGB horizontal stripes (`0x03`).
    RgbHorizontal,
    /// BGR horizontal stripes (`0x04`).
    BgrHorizontal,
    /// Quad arrangement: RGBG (`0x05`).
    QuadRgbg,
    /// Quad arrangement: BGRG (`0x06`).
    QuadBgrg,
    /// Delta (triangular) RGB arrangement (`0x07`).
    DeltaRgb,
    /// Delta (triangular) BGR arrangement (`0x08`).
    DeltaBgr,
    /// Reserved or proprietary layout (`0x09`–`0xFF`).
    Unknown(u8),
}

impl SubpixelLayout {
    /// Decodes the sub-pixel layout from the raw byte 8 value.
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0x00 => Self::NotDefined,
            0x01 => Self::RgbVertical,
            0x02 => Self::BgrVertical,
            0x03 => Self::RgbHorizontal,
            0x04 => Self::BgrHorizontal,
            0x05 => Self::QuadRgbg,
            0x06 => Self::QuadBgrg,
            0x07 => Self::DeltaRgb,
            0x08 => Self::DeltaBgr,
            v => Self::Unknown(v),
        }
    }
}

/// The interface type of a Display Interface Data Block (DisplayID 1.3 §4.12.1, Table 4-53):
/// bits 7:4 of the payload's first byte.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayInterfaceType {
    /// Analog (`0h`); the low nibble is then an [`AnalogInterfaceSubtype`].
    Analog,
    /// LVDS, generic (`1h`).
    Lvds,
    /// TMDS, generic (`2h`).
    Tmds,
    /// RSDS, generic (`3h`).
    Rsds,
    /// DVI-D (`4h`).
    DviD,
    /// DVI-I, analog section (`5h`).
    DviIAnalog,
    /// DVI-I, digital section (`6h`).
    DviIDigital,
    /// HDMI-A (`7h`).
    HdmiA,
    /// HDMI-B (`8h`).
    HdmiB,
    /// MDDI (`9h`).
    Mddi,
    /// DisplayPort (`Ah`).
    DisplayPort,
    /// Proprietary Digital Interface (`Bh`).
    ProprietaryDigital,
    /// A reserved code (`Ch`–`Fh`).
    Reserved(u8),
}

impl DisplayInterfaceType {
    /// Decodes a 4-bit interface type code (higher bits ignored).
    pub fn from_code(code: u8) -> Self {
        match code & 0x0F {
            0x0 => Self::Analog,
            0x1 => Self::Lvds,
            0x2 => Self::Tmds,
            0x3 => Self::Rsds,
            0x4 => Self::DviD,
            0x5 => Self::DviIAnalog,
            0x6 => Self::DviIDigital,
            0x7 => Self::HdmiA,
            0x8 => Self::HdmiB,
            0x9 => Self::Mddi,
            0xA => Self::DisplayPort,
            0xB => Self::ProprietaryDigital,
            v => Self::Reserved(v),
        }
    }
}

/// The analog interface subtype (DisplayID 1.3 §4.12.1, Table 4-54): the low nibble of the
/// payload's first byte when the interface type is [`DisplayInterfaceType::Analog`].
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogInterfaceSubtype {
    /// 15HD/VGA (`0h`).
    Vga15Hd,
    /// VESA NAVI-V (15HD) (`1h`).
    NaviV,
    /// VESA NAVI-D (`2h`).
    NaviD,
    /// A reserved code (`3h`–`Fh`).
    Reserved(u8),
}

impl AnalogInterfaceSubtype {
    /// Decodes a 4-bit subtype code (higher bits ignored).
    pub fn from_code(code: u8) -> Self {
        match code & 0x0F {
            0x0 => Self::Vga15Hd,
            0x1 => Self::NaviV,
            0x2 => Self::NaviD,
            v => Self::Reserved(v),
        }
    }
}

/// The colour depths an interface supports for one encoding (DisplayID 1.3 §4.12.3, Table
/// 4-56), one bit per depth: bit 0 is 6 bits per primary, bit 1 8 bits, and so on to bit 5,
/// 16 bits. The RGB and YCbCr 4:4:4 bytes are laid out so; the YCbCr 4:2:2 byte starts at 8
/// bits, and [`from_ycbcr422_byte`][Self::from_ycbcr422_byte] moves it into this layout.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InterfaceColorDepths(u8);

impl InterfaceColorDepths {
    /// The depths, in bits per primary, in bit order.
    pub const DEPTHS: [u8; 6] = [6, 8, 10, 12, 14, 16];

    /// The RGB or YCbCr 4:4:4 byte: bits 5:0 are 16 to 6 bits; bits 7:6 reserved.
    pub fn from_rgb_or_ycbcr444_byte(byte: u8) -> Self {
        Self(byte & 0x3F)
    }

    /// The YCbCr 4:2:2 byte: bits 4:0 are 16 to 8 bits; bits 7:5 reserved.
    pub fn from_ycbcr422_byte(byte: u8) -> Self {
        Self((byte & 0x1F) << 1)
    }

    /// Whether `bits_per_primary` is supported; `false` for a depth the block cannot name.
    pub fn supports(&self, bits_per_primary: u8) -> bool {
        Self::DEPTHS
            .iter()
            .position(|&d| d == bits_per_primary)
            .is_some_and(|bit| self.0 & (1 << bit) != 0)
    }

    /// The supported depths, in bits per primary, smallest first.
    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        Self::DEPTHS
            .iter()
            .enumerate()
            .filter(|&(bit, _)| self.0 & (1 << bit) != 0)
            .map(|(_, &d)| d)
    }
}

/// The content protection method of a Display Interface Data Block (DisplayID 1.3 §4.12.4,
/// Table 4-57): bits 2:0 of its byte.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceContentProtection {
    /// No content protection (`0`).
    None,
    /// HDCP (`1`).
    Hdcp,
    /// DTCP (`2`).
    Dtcp,
    /// DPCP (`3`).
    Dpcp,
    /// A reserved code (`4`–`7`).
    Reserved(u8),
}

impl InterfaceContentProtection {
    /// Decodes bits 2:0 of the content protection byte (higher bits ignored).
    pub fn from_byte(byte: u8) -> Self {
        match byte & 0x07 {
            0 => Self::None,
            1 => Self::Hdcp,
            2 => Self::Dtcp,
            3 => Self::Dpcp,
            v => Self::Reserved(v),
        }
    }
}

/// The type of spread spectrum an interface supports (DisplayID 1.3 §4.12.6, Table 4-59):
/// bits 7:6 of the spread spectrum byte.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadSpectrumType {
    /// No spread (`00b`).
    None,
    /// Down spread (`01b`).
    Down,
    /// Center spread (`10b`).
    Center,
    /// Reserved (`11b`).
    Reserved,
}

/// How a panel takes Data Enable and latches data (DisplayID 1.3 §4.12.7, Tables 4-61 and
/// 4-62): bits 2:0 of an LVDS interface's second attribute byte or a proprietary digital
/// interface's first.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataEnableSettings {
    /// Fixed mode (bit 2 set: DE held at a fixed level, the panel timed by its syncs) rather
    /// than DE mode.
    pub fixed_mode: bool,
    /// Bit 1: in DE mode, DE is active low; in fixed mode, DE is held low.
    pub low: bool,
    /// Bit 0: data is latched on the shift clock's rising edge (else its falling edge).
    pub strobe_rising_edge: bool,
}

impl DataEnableSettings {
    /// Reads bits 2:0 of `byte`.
    pub fn from_byte(byte: u8) -> Self {
        Self {
            fixed_mode: byte & 0x04 != 0,
            low: byte & 0x02 != 0,
            strobe_rising_edge: byte & 0x01 != 0,
        }
    }
}

/// An LVDS interface's attributes (DisplayID 1.3 §4.12.7, Tables 4-60 and 4-61).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LvdsAttributes {
    /// Bit 4 of the first attribute: 6-bit compatible colour mapping (least significant bits
    /// on the 4th and 5th data pairs) rather than normal (most significant bits).
    pub six_bit_compatible: bool,
    /// Bit 3: 2.8 V supported.
    pub supports_2_8v: bool,
    /// Bit 2: 12 V supported.
    pub supports_12v: bool,
    /// Bit 1: 5 V supported.
    pub supports_5v: bool,
    /// Bit 0: 3.3 V supported.
    pub supports_3_3v: bool,
    /// The second attribute's Data Enable settings.
    pub data_enable: DataEnableSettings,
}

/// A Display Interface Data Block (DisplayID 1.3 §4.12, tag `0Fh`), decoded from its 10-byte
/// payload by [`from_bytes`][Self::from_bytes].
///
#[cfg_attr(
    feature = "alloc",
    doc = " Stored in [`DisplayCapabilities::display_id_interface`][crate::DisplayCapabilities::display_id_interface]."
)]
#[cfg_attr(
    not(feature = "alloc"),
    doc = " Stored in `DisplayCapabilities::display_id_interface`."
)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayIdInterface {
    /// The interface type (byte 0, bits 7:4).
    pub interface_type: DisplayInterfaceType,
    /// Byte 0, bits 3:0: the number of links or channels, or for an analog interface its
    /// subtype ([`analog_subtype`][Self::analog_subtype]).
    pub links: u8,
    /// The interface standard's version (byte 1, bits 7:4).
    pub interface_version: u8,
    /// The interface standard's revision (byte 1, bits 3:0).
    pub interface_revision: u8,
    /// The colour depths supported for RGB (byte 2).
    pub rgb_depths: InterfaceColorDepths,
    /// The colour depths supported for YCbCr 4:4:4 (byte 3).
    pub ycbcr444_depths: InterfaceColorDepths,
    /// The colour depths supported for YCbCr 4:2:2 (byte 4).
    pub ycbcr422_depths: InterfaceColorDepths,
    /// The content protection byte (byte 5) as read, reserved bits included; see
    /// [`content_protection`][Self::content_protection].
    pub content_protection_byte: u8,
    /// The content protection standard's version (byte 6, bits 7:4).
    pub content_protection_version: u8,
    /// The content protection standard's revision (byte 6, bits 3:0).
    pub content_protection_revision: u8,
    /// The spread spectrum type (byte 7, bits 7:6).
    pub spread_spectrum: SpreadSpectrumType,
    /// The spread, in 0.1 % (byte 7, bits 3:0: 0–1.5 %).
    pub spread_tenths_percent: u8,
    /// The first interface type dependent attribute (byte 8) as read; see
    /// [`lvds_attributes`][Self::lvds_attributes] and
    /// [`proprietary_data_enable`][Self::proprietary_data_enable].
    pub attribute_1: u8,
    /// The second interface type dependent attribute (byte 9) as read.
    pub attribute_2: u8,
}

impl DisplayIdInterface {
    /// The block's payload length (DisplayID 1.3 §4.12: fixed, 10 bytes).
    pub const PAYLOAD_LEN: usize = 10;

    /// Decodes the block's 10-byte payload (after the tag, revision and length bytes).
    pub fn from_bytes(payload: &[u8; Self::PAYLOAD_LEN]) -> Self {
        let high = |b: u8| b >> 4;
        let low = |b: u8| b & 0x0F;
        Self {
            interface_type: DisplayInterfaceType::from_code(high(payload[0])),
            links: low(payload[0]),
            interface_version: high(payload[1]),
            interface_revision: low(payload[1]),
            rgb_depths: InterfaceColorDepths::from_rgb_or_ycbcr444_byte(payload[2]),
            ycbcr444_depths: InterfaceColorDepths::from_rgb_or_ycbcr444_byte(payload[3]),
            ycbcr422_depths: InterfaceColorDepths::from_ycbcr422_byte(payload[4]),
            content_protection_byte: payload[5],
            content_protection_version: high(payload[6]),
            content_protection_revision: low(payload[6]),
            spread_spectrum: match payload[7] >> 6 {
                0 => SpreadSpectrumType::None,
                1 => SpreadSpectrumType::Down,
                2 => SpreadSpectrumType::Center,
                _ => SpreadSpectrumType::Reserved,
            },
            spread_tenths_percent: low(payload[7]),
            attribute_1: payload[8],
            attribute_2: payload[9],
        }
    }

    /// The content protection method, from bits 2:0 of its byte (DisplayID 1.3 §4.12.4), as
    /// NVIDIA's open-gpu-kernel-modules reads it (`a4b95f6`,
    /// `src/common/modeset/timing/displayid.h:574`). edid-decode reads bits 3:0, so a byte with
    /// reserved bit 3 set is "Reserved" there (v4l-utils `d2e8924`,
    /// `utils/edid-decode/parse-displayid-block.cpp:856`); [`content_protection_byte`][Self::content_protection_byte]
    /// keeps the bit for that reading.
    pub fn content_protection(&self) -> InterfaceContentProtection {
        InterfaceContentProtection::from_byte(self.content_protection_byte)
    }

    /// The analog subtype, for an analog interface.
    pub fn analog_subtype(&self) -> Option<AnalogInterfaceSubtype> {
        (self.interface_type == DisplayInterfaceType::Analog)
            .then(|| AnalogInterfaceSubtype::from_code(self.links))
    }

    /// An LVDS interface's attributes (Tables 4-60 and 4-61), for an LVDS interface.
    pub fn lvds_attributes(&self) -> Option<LvdsAttributes> {
        (self.interface_type == DisplayInterfaceType::Lvds).then(|| LvdsAttributes {
            six_bit_compatible: self.attribute_1 & 0x10 != 0,
            supports_2_8v: self.attribute_1 & 0x08 != 0,
            supports_12v: self.attribute_1 & 0x04 != 0,
            supports_5v: self.attribute_1 & 0x02 != 0,
            supports_3_3v: self.attribute_1 & 0x01 != 0,
            data_enable: DataEnableSettings::from_byte(self.attribute_2),
        })
    }

    /// A proprietary digital interface's Data Enable settings (Table 4-62), for that
    /// interface type.
    pub fn proprietary_data_enable(&self) -> Option<DataEnableSettings> {
        (self.interface_type == DisplayInterfaceType::ProprietaryDigital)
            .then(|| DataEnableSettings::from_byte(self.attribute_1))
    }
}

/// Behavior when one or more tiles are missing from a tiled display, decoded from Tiled
/// Display Topology Data Block (0x12) byte 0 bits 5:4.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileTopologyBehavior {
    /// Behavior is undefined (`0`).
    Undefined,
    /// No image is shown until all tiles are present and operational (`1`).
    RequireAllTiles,
    /// The image is scaled to fit whatever tiles are currently present (`2`).
    ScaleWhenMissing,
    /// Reserved or unrecognized value (`3`).
    Reserved(u8),
}

impl TileTopologyBehavior {
    /// Decodes the topology behavior from a 2-bit value (bits 5:4 of byte 0).
    pub fn from_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::Undefined,
            1 => Self::RequireAllTiles,
            2 => Self::ScaleWhenMissing,
            v => Self::Reserved(v),
        }
    }
}

/// Bezel sizes around a single tile, decoded from the optional bezel bytes of the Tiled
/// Display Topology Data Block (0x12) when the `has_bezel_info` flag is set.
///
/// Each field is the bezel width or height in pixels at the tile's native resolution.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileBezelInfo {
    /// Top bezel height in pixels.
    pub top_px: u8,
    /// Bottom bezel height in pixels.
    pub bottom_px: u8,
    /// Right bezel width in pixels.
    pub right_px: u8,
    /// Left bezel width in pixels.
    pub left_px: u8,
}

impl TileBezelInfo {
    /// Constructs a [`TileBezelInfo`] from its decoded fields.
    pub fn new(top_px: u8, bottom_px: u8, right_px: u8, left_px: u8) -> Self {
        Self {
            top_px,
            bottom_px,
            right_px,
            left_px,
        }
    }
}

/// Tiled display topology, decoded from the Tiled Display Topology Data Block
/// (DisplayID 1.x `0x12`).
///
/// A tiled display is composed of multiple physical panels (tiles) arranged in a
/// rectangular grid. Each tile reports its own position and dimensions; the host
/// assembles the full image across all tiles.
///
#[cfg_attr(
    feature = "alloc",
    doc = " Stored in [`DisplayCapabilities::tiled_topology`][crate::DisplayCapabilities::tiled_topology]."
)]
#[cfg_attr(
    not(feature = "alloc"),
    doc = " Stored in `DisplayCapabilities::tiled_topology`."
)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayIdTiledTopology {
    /// All tiles are housed in a single physical enclosure.
    pub single_enclosure: bool,
    /// How the display behaves when one or more tiles are missing.
    pub topology_behavior: TileTopologyBehavior,
    /// Total number of horizontal tiles in the grid (1–16).
    pub h_tile_count: u8,
    /// Total number of vertical tiles in the grid (1–16).
    pub v_tile_count: u8,
    /// Zero-based column index of this tile within the grid.
    pub h_tile_location: u8,
    /// Zero-based row index of this tile within the grid.
    pub v_tile_location: u8,
    /// Native pixel width of this tile.
    pub tile_width_px: u16,
    /// Native pixel height of this tile.
    pub tile_height_px: u16,
    /// Per-edge bezel sizes, present when the block's `has_bezel_info` flag is set.
    pub bezel: Option<TileBezelInfo>,
}

impl DisplayIdTiledTopology {
    /// Constructs a [`DisplayIdTiledTopology`] from its decoded fields.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        single_enclosure: bool,
        topology_behavior: TileTopologyBehavior,
        h_tile_count: u8,
        v_tile_count: u8,
        h_tile_location: u8,
        v_tile_location: u8,
        tile_width_px: u16,
        tile_height_px: u16,
        bezel: Option<TileBezelInfo>,
    ) -> Self {
        Self {
            single_enclosure,
            topology_behavior,
            h_tile_count,
            v_tile_count,
            h_tile_location,
            v_tile_location,
            tile_width_px,
            tile_height_px,
            bezel,
        }
    }
}

/// Stereo content format, decoded from Stereo Display Interface Data Block (0x10) byte 0
/// bits 3:0.
///
/// Describes how left-eye and right-eye images are encoded in the video signal.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoViewingMode {
    /// Field sequential — left and right frames alternate at double frame rate (`0`).
    ///
    /// Requires an external sync signal to the glasses. The polarity of that signal
    /// is encoded in [`DisplayIdStereoInterface::sync_polarity_positive`].
    FieldSequential,
    /// Side-by-side — left and right images packed horizontally at half width each (`1`).
    SideBySide,
    /// Top-and-bottom — left and right images packed vertically at half height each (`2`).
    TopAndBottom,
    /// Row interleaved — odd display rows carry the left eye, even rows the right eye (`3`).
    RowInterleaved,
    /// Column interleaved — odd display columns carry the left eye, even columns the right (`4`).
    ColumnInterleaved,
    /// Pixel interleaved / checkerboard — left and right pixels alternate in a
    /// checkerboard pattern (`5`).
    PixelInterleaved,
    /// Reserved or unrecognized value (`6`–`15`).
    Reserved(u8),
}

impl StereoViewingMode {
    /// Decodes the stereo viewing mode from the lower 4 bits of byte 0.
    pub fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0 => Self::FieldSequential,
            1 => Self::SideBySide,
            2 => Self::TopAndBottom,
            3 => Self::RowInterleaved,
            4 => Self::ColumnInterleaved,
            5 => Self::PixelInterleaved,
            v => Self::Reserved(v),
        }
    }
}

/// Physical interface used to deliver stereo synchronization to the glasses, decoded from
/// Stereo Display Interface Data Block (0x10) byte 1.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoSyncInterface {
    /// Sync delivered via the display's own video connector — no dedicated stereo port (`0`).
    DisplayConnector,
    /// VESA 3-pin DIN stereo connector (`1`).
    VesaDin,
    /// Infrared (IR) wireless sync (`2`).
    Infrared,
    /// Radio frequency (RF) wireless sync (`3`).
    RadioFrequency,
    /// Reserved or unrecognized value (`4`–`255`).
    Reserved(u8),
}

impl StereoSyncInterface {
    /// Decodes the stereo sync interface from the raw byte 1 value.
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::DisplayConnector,
            1 => Self::VesaDin,
            2 => Self::Infrared,
            3 => Self::RadioFrequency,
            v => Self::Reserved(v),
        }
    }
}

/// Stereo display interface parameters, decoded from the Stereo Display Interface Data Block
/// (DisplayID 1.x `0x10`).
///
/// Describes how stereoscopic 3D content is encoded and how synchronization is delivered
/// to active-shutter glasses.
///
#[cfg_attr(
    feature = "alloc",
    doc = " Stored in [`DisplayCapabilities::stereo_interface`][crate::DisplayCapabilities::stereo_interface]."
)]
#[cfg_attr(
    not(feature = "alloc"),
    doc = " Stored in `DisplayCapabilities::stereo_interface`."
)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayIdStereoInterface {
    /// How left-eye and right-eye images are encoded in the video signal.
    pub viewing_mode: StereoViewingMode,
    /// Polarity of the 3D sync signal sent to the glasses.
    ///
    /// `true` = positive (glasses open left eye on high); `false` = negative.
    /// Only meaningful for [`StereoViewingMode::FieldSequential`].
    pub sync_polarity_positive: bool,
    /// Physical channel used to deliver the sync signal to the glasses.
    pub sync_interface: StereoSyncInterface,
}

impl DisplayIdStereoInterface {
    /// Constructs a [`DisplayIdStereoInterface`] from its decoded fields.
    pub fn new(
        viewing_mode: StereoViewingMode,
        sync_polarity_positive: bool,
        sync_interface: StereoSyncInterface,
    ) -> Self {
        Self {
            viewing_mode,
            sync_polarity_positive,
            sync_interface,
        }
    }
}

/// The power sequence delays T1–T6 of an Interface Power Sequencing Data Block (DisplayID 1.3
/// §4.10, tag `0Dh`; the delays as Figure 4-11 there draws them).
///
/// Each field is the count the block stores, reserved bits cleared; its unit differs by field,
/// and each has a method giving it in microseconds. T1 has a range (a minimum and a maximum),
/// T2 and T3 a maximum (their minimum is 0), T4–T6 a minimum.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PowerSequencing {
    /// T1's minimum, in 0.1 ms (0–15: 0–1.5 ms).
    pub t1_min: u8,
    /// T1's maximum, in 2 ms (0–15: 0–30 ms).
    pub t1_max: u8,
    /// T2's maximum, in 2 ms (0–63: 0–126 ms).
    pub t2_max: u8,
    /// T3's maximum, in 2 ms (0–63: 0–126 ms).
    pub t3_max: u8,
    /// T4's minimum, in 10 ms (0–127: 0–1270 ms).
    pub t4_min: u8,
    /// T5's minimum, in 10 ms (0–63: 0–630 ms).
    pub t5_min: u8,
    /// T6's minimum, in 10 ms (0–63: 0–630 ms).
    pub t6_min: u8,
}

impl PowerSequencing {
    /// The block's payload length (DisplayID 1.3 §4.10: fixed, 6 bytes).
    pub const PAYLOAD_LEN: usize = 6;

    /// T1's minimum's unit, in µs (0.1 ms).
    pub const T1_MIN_UNIT_US: u32 = 100;
    /// The unit of T1's, T2's and T3's maximums, in µs (2 ms).
    pub const MAX_UNIT_US: u32 = 2_000;
    /// The unit of T4's, T5's and T6's minimums, in µs (10 ms).
    pub const MIN_UNIT_US: u32 = 10_000;

    /// Payload byte 0, bits 7:4: T1's minimum.
    const T1_MIN_SHIFT: u32 = 4;
    /// Payload byte 0, bits 3:0: T1's maximum.
    const T1_MAX_MASK: u8 = 0x0F;
    /// Payload bytes 1, 2, 4 and 5, bits 5:0: T2's and T3's maximums, T5's and T6's minimums.
    const SIX_BIT_MASK: u8 = 0x3F;
    /// Payload byte 3, bits 6:0: T4's minimum.
    const SEVEN_BIT_MASK: u8 = 0x7F;

    /// Decodes the block's 6-byte payload (after the tag, revision and length bytes),
    /// clearing the reserved bits.
    pub fn from_bytes(payload: &[u8; Self::PAYLOAD_LEN]) -> Self {
        Self {
            t1_min: payload[0] >> Self::T1_MIN_SHIFT,
            t1_max: payload[0] & Self::T1_MAX_MASK,
            t2_max: payload[1] & Self::SIX_BIT_MASK,
            t3_max: payload[2] & Self::SIX_BIT_MASK,
            t4_min: payload[3] & Self::SEVEN_BIT_MASK,
            t5_min: payload[4] & Self::SIX_BIT_MASK,
            t6_min: payload[5] & Self::SIX_BIT_MASK,
        }
    }

    /// T1's minimum, in µs.
    pub fn t1_min_us(&self) -> u32 {
        u32::from(self.t1_min) * Self::T1_MIN_UNIT_US
    }

    /// T1's maximum, in µs.
    pub fn t1_max_us(&self) -> u32 {
        u32::from(self.t1_max) * Self::MAX_UNIT_US
    }

    /// T2's maximum, in µs.
    pub fn t2_max_us(&self) -> u32 {
        u32::from(self.t2_max) * Self::MAX_UNIT_US
    }

    /// T3's maximum, in µs.
    pub fn t3_max_us(&self) -> u32 {
        u32::from(self.t3_max) * Self::MAX_UNIT_US
    }

    /// T4's minimum, in µs.
    pub fn t4_min_us(&self) -> u32 {
        u32::from(self.t4_min) * Self::MIN_UNIT_US
    }

    /// T5's minimum, in µs.
    pub fn t5_min_us(&self) -> u32 {
        u32::from(self.t5_min) * Self::MIN_UNIT_US
    }

    /// T6's minimum, in µs.
    pub fn t6_min_us(&self) -> u32 {
        u32::from(self.t6_min) * Self::MIN_UNIT_US
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each field is read from its own bits; a set reserved bit changes nothing. The bytes are
    /// written here from DisplayID 1.3 §4.10, not from the type's constants.
    #[test]
    fn power_sequencing_reads_each_field_from_its_bits() {
        // T1 min 0.5 ms, max 10 ms; T2 max 20 ms; T3 max 126 ms; T4 min 1270 ms; T5 min 50 ms;
        // T6 min 630 ms. Every reserved bit set.
        let p = PowerSequencing::from_bytes(&[
            0x55,
            0xC0 | 10,
            0xC0 | 63,
            0x80 | 127,
            0xC0 | 5,
            0xC0 | 63,
        ]);
        assert_eq!((p.t1_min, p.t1_max), (5, 5));
        assert_eq!((p.t2_max, p.t3_max), (10, 63));
        assert_eq!((p.t4_min, p.t5_min, p.t6_min), (127, 5, 63));
        assert_eq!((p.t1_min_us(), p.t1_max_us()), (500, 10_000));
        assert_eq!((p.t2_max_us(), p.t3_max_us()), (20_000, 126_000));
        assert_eq!(
            (p.t4_min_us(), p.t5_min_us(), p.t6_min_us()),
            (1_270_000, 50_000, 630_000)
        );
    }

    /// Each field of a Display Interface payload, written from DisplayID 1.3 §4.12: LVDS, 2
    /// links, version 1.2; RGB 6 and 8 bits, 4:4:4 10 bits, 4:2:2 8 and 16 bits (each with its
    /// reserved bits set); HDCP 1.4; down spread 0.5 %; 6-bit compatible, 3.3 V; fixed mode,
    /// held low, rising edge.
    #[test]
    fn display_interface_reads_each_field() {
        let i = DisplayIdInterface::from_bytes(&[
            0x12, 0x12, 0xC3, 0xC4, 0xF1, 0x01, 0x14, 0x45, 0x11, 0x07,
        ]);
        assert_eq!(i.interface_type, DisplayInterfaceType::Lvds);
        assert_eq!((i.links, i.analog_subtype()), (2, None));
        assert_eq!((i.interface_version, i.interface_revision), (1, 2));
        assert!(i.rgb_depths.iter().eq([6, 8]));
        assert!(i.ycbcr444_depths.iter().eq([10]));
        assert!(i.ycbcr422_depths.iter().eq([8, 16]));
        assert!(!i.ycbcr422_depths.supports(6) && !i.rgb_depths.supports(7));
        assert_eq!(i.content_protection(), InterfaceContentProtection::Hdcp);
        assert_eq!(
            (i.content_protection_version, i.content_protection_revision),
            (1, 4)
        );
        assert_eq!(
            (i.spread_spectrum, i.spread_tenths_percent),
            (SpreadSpectrumType::Down, 5)
        );
        let lvds = i.lvds_attributes().expect("an LVDS interface");
        assert!(lvds.six_bit_compatible && lvds.supports_3_3v);
        assert!(!lvds.supports_2_8v && !lvds.supports_12v && !lvds.supports_5v);
        let de = lvds.data_enable;
        assert!(de.fixed_mode && de.low && de.strobe_rising_edge);
        assert_eq!(i.proprietary_data_enable(), None);
    }

    /// An analog interface's low nibble is its subtype; a proprietary digital interface's
    /// first attribute holds its Data Enable settings.
    #[test]
    fn display_interface_analog_subtype_and_proprietary_attributes() {
        let analog = DisplayIdInterface::from_bytes(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(analog.interface_type, DisplayInterfaceType::Analog);
        assert_eq!(analog.analog_subtype(), Some(AnalogInterfaceSubtype::NaviD));
        assert_eq!(analog.lvds_attributes(), None);

        let pdi = DisplayIdInterface::from_bytes(&[0xB1, 0, 0, 0, 0, 0, 0, 0xC0, 0x02, 0]);
        assert_eq!(pdi.interface_type, DisplayInterfaceType::ProprietaryDigital);
        assert_eq!(pdi.spread_spectrum, SpreadSpectrumType::Reserved);
        let de = pdi
            .proprietary_data_enable()
            .expect("a proprietary interface");
        assert!(!de.fixed_mode && de.low && !de.strobe_rising_edge);
    }

    /// Content protection is read from bits 2:0; a set reserved bit 3 stays in the byte.
    #[test]
    fn display_interface_content_protection_ignores_reserved_bit_3() {
        let i = DisplayIdInterface::from_bytes(&[0xA1, 0, 0, 0, 0, 0x0B, 0, 0, 0, 0]);
        assert_eq!(i.content_protection(), InterfaceContentProtection::Dpcp);
        assert_eq!(i.content_protection_byte & 0x08, 0x08);
        assert_eq!(
            InterfaceContentProtection::from_byte(0x05),
            InterfaceContentProtection::Reserved(5)
        );
    }

    #[test]
    fn power_sequencing_all_zero_is_zero_delays() {
        assert_eq!(
            PowerSequencing::from_bytes(&[0; 6]),
            PowerSequencing::default()
        );
    }
}
