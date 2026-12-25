bitflags::bitflags! {
    /// Deep color and audio capability flags from byte 6 of the HDMI VSDB (bytes counted as in
    /// [`HdmiVsdb`]).
    ///
    /// | Bit | Mask   | Meaning                                  |
    /// |-----|--------|------------------------------------------|
    /// | 7   | `0x80` | Supports ACP / ISRC packets (`SUPPORTS_AI`) |
    /// | 6   | `0x40` | 48-bit deep color                        |
    /// | 5   | `0x20` | 36-bit deep color                        |
    /// | 4   | `0x10` | 30-bit deep color                        |
    /// | 3   | `0x08` | YCbCr 4:4:4 in deep color modes          |
    /// | 0   | `0x01` | DVI dual-link                            |
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct HdmiVsdbFlags: u8 {
        /// Sink supports ACP, ISRC1, and ISRC2 packets.
        const SUPPORTS_AI = 0x80;
        /// Sink supports 48-bit (16 bpc) deep color.
        const DC_48BIT    = 0x40;
        /// Sink supports 36-bit (12 bpc) deep color.
        const DC_36BIT    = 0x20;
        /// Sink supports 30-bit (10 bpc) deep color.
        const DC_30BIT    = 0x10;
        /// Sink supports YCbCr 4:4:4 in deep color modes.
        const DC_Y444     = 0x08;
        /// Sink supports DVI dual-link.
        const DVI_DUAL    = 0x01;
    }
}

bitflags::bitflags! {
    /// The content types a sink declares support for in its HDMI VSDB.
    ///
    /// The bits are those of the block's capability byte (byte 8, see [`HdmiVsdb`]), so a
    /// parser takes them with [`from_bits_truncate`][Self::from_bits_truncate], which drops the
    /// byte's other flags.
    ///
    /// | Bit | Mask   | Meaning  |
    /// |-----|--------|----------|
    /// | 3   | `0x08` | Game     |
    /// | 2   | `0x04` | Cinema   |
    /// | 1   | `0x02` | Photo    |
    /// | 0   | `0x01` | Graphics |
    ///
    /// As edid-decode (v4l-utils `d2e89246cefc` `utils/edid-decode/parse-cta-block.cpp:1052`–
    /// `:1062`), libdisplay-info (`548330bca9bd` `cta.c:184`–`:187`) and Amlogic's driver
    /// (CoreELEC common_drivers `44c281f03228`
    /// `drivers/media/vout/hdmitx_common/hdmitx_edid_parse.c:1538`–`:1541`, the names in
    /// `include/linux/amlogic/media/vout/hdmitx_common/hdmitx_edid.h:144`–`:147`) read them.
    ///
    /// Bit *n* declares the type an AVI InfoFrame signals with code *n* (Linux `4dce97c6c265`
    /// `include/linux/hdmi.h:179`–`:182`; edid-decode `utils/edid-decode/parse-if.cpp:517`–
    /// `:523`). In the frame, code 0 means graphics only when the IT content bit is set: Linux
    /// writes code 0 for "no data" too, and then leaves that bit clear
    /// (`drivers/gpu/drm/display/drm_hdmi_helper.c:200`–`:205`).
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct ContentTypes: u8 {
        /// Graphics.
        const GRAPHICS = 0x01;
        /// Still photos.
        const PHOTO    = 0x02;
        /// Cinema material.
        const CINEMA   = 0x04;
        /// Games.
        const GAME     = 0x08;
    }
}

/// Decoded HDMI 1.x Vendor-Specific Data Block (OUI `0x000C03`).
///
/// Stored in the `Cea861Capabilities::hdmi_vsdb` field when the CEA extension block
/// contains an HDMI VSDB.
///
/// Bytes are counted from the data block's header, which is byte 0; the OUI is bytes 1 to 3. The
/// block's length, which does not count the header, decides which fields it holds:
///
/// | Byte | Fields |
/// |------|--------|
/// | 4–5  | `source_physical_address`; every valid block has it |
/// | 6    | `flags` |
/// | 7    | `max_tmds_clock_mhz` |
/// | 8    | the capability byte: `hdmi_video_present`, `content_types`, and whether latencies follow |
/// | from 9 | the latencies, where the capability byte says so |
///
/// [`new`][Self::new] takes the fields up to the latencies. The others start as `None` and are
/// set with the `with_*` methods.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdmiVsdb {
    /// Source physical address encoded as four 4-bit nibbles (A.B.C.D) in a `u16`.
    ///
    /// Nibble layout: `AABBCCDD` where AA = bits 15–12, BB = 11–8, CC = 7–4, DD = 3–0.
    pub source_physical_address: u16,
    /// Deep color and audio capability flags (byte 6).
    ///
    /// `HdmiVsdbFlags::empty()` when the byte is absent (short VSDB).
    pub flags: HdmiVsdbFlags,
    /// Maximum TMDS clock supported by the sink in MHz.
    ///
    /// Decoded as raw byte × 5. `None` when the byte is absent.
    pub max_tmds_clock_mhz: Option<u16>,
    /// Progressive video latency in milliseconds, or `None` if absent or unknown.
    pub video_latency_ms: Option<u16>,
    /// Progressive audio latency in milliseconds, or `None` if absent or unknown.
    pub audio_latency_ms: Option<u16>,
    /// Interlaced video latency in milliseconds, or `None` if absent or unknown.
    pub interlaced_video_latency_ms: Option<u16>,
    /// Interlaced audio latency in milliseconds, or `None` if absent or unknown.
    pub interlaced_audio_latency_ms: Option<u16>,
    /// `HDMI_Video_present`: the sink says that the block describes HDMI video formats (3D, the
    /// HDMI_VIC list).
    ///
    /// `None` when the block is too short to have the capability byte, or when whoever built
    /// this value did not read it. Linux also takes the flag as a sign that the sink understands
    /// the HDMI 1.4 vendor-specific InfoFrame (`4dce97c6c265`
    /// `drivers/gpu/drm/drm_edid.c:6481`–`:6488`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub hdmi_video_present: Option<bool>,
    /// The content types the sink declares; empty when it declares none.
    ///
    /// `None` when the block is too short to have the capability byte, or when whoever built
    /// this value did not read it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub content_types: Option<ContentTypes>,
}

impl HdmiVsdb {
    /// Constructs an `HdmiVsdb`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source_physical_address: u16,
        flags: HdmiVsdbFlags,
        max_tmds_clock_mhz: Option<u16>,
        video_latency_ms: Option<u16>,
        audio_latency_ms: Option<u16>,
        interlaced_video_latency_ms: Option<u16>,
        interlaced_audio_latency_ms: Option<u16>,
    ) -> Self {
        Self {
            source_physical_address,
            flags,
            max_tmds_clock_mhz,
            video_latency_ms,
            audio_latency_ms,
            interlaced_video_latency_ms,
            interlaced_audio_latency_ms,
            hdmi_video_present: None,
            content_types: None,
        }
    }

    /// Sets [`hdmi_video_present`][Self::hdmi_video_present] to `Some`.
    ///
    /// A parser calls it only for a block that has the capability byte. For a shorter one the
    /// field stays `None`: `false` would say that the sink declares no HDMI video formats.
    #[must_use]
    pub const fn with_hdmi_video_present(mut self, hdmi_video_present: bool) -> Self {
        self.hdmi_video_present = Some(hdmi_video_present);
        self
    }

    /// Sets [`content_types`][Self::content_types] to `Some`.
    ///
    /// A parser calls it only for a block that has the capability byte. For a shorter one the
    /// field stays `None`: an empty set would say that the sink declares no content types.
    #[must_use]
    pub const fn with_content_types(mut self, content_types: ContentTypes) -> Self {
        self.content_types = Some(content_types);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field that `new` takes set to a value of its own.
    fn full() -> HdmiVsdb {
        HdmiVsdb::new(
            0x1234,
            HdmiVsdbFlags::DC_36BIT,
            Some(300),
            Some(10),
            Some(20),
            Some(30),
            Some(40),
        )
    }

    #[test]
    fn new_keeps_each_argument_in_its_field() {
        let vsdb = full();
        assert_eq!(vsdb.source_physical_address, 0x1234);
        assert_eq!(vsdb.flags, HdmiVsdbFlags::DC_36BIT);
        assert_eq!(vsdb.max_tmds_clock_mhz, Some(300));
        assert_eq!(vsdb.video_latency_ms, Some(10));
        assert_eq!(vsdb.audio_latency_ms, Some(20));
        assert_eq!(vsdb.interlaced_video_latency_ms, Some(30));
        assert_eq!(vsdb.interlaced_audio_latency_ms, Some(40));
    }

    #[test]
    fn new_does_not_state_what_it_was_not_given() {
        let vsdb = full();
        assert_eq!(vsdb.hdmi_video_present, None);
        assert_eq!(vsdb.content_types, None);
    }

    #[test]
    fn setters_change_only_their_field() {
        let mut expected = full();
        expected.hdmi_video_present = Some(true);
        assert_eq!(full().with_hdmi_video_present(true), expected);

        expected.content_types = Some(ContentTypes::GAME);
        let types_last = full()
            .with_hdmi_video_present(true)
            .with_content_types(ContentTypes::GAME);
        let video_last = full()
            .with_content_types(ContentTypes::GAME)
            .with_hdmi_video_present(true);
        assert_eq!(types_last, expected);
        assert_eq!(video_last, expected);
    }

    #[test]
    fn declaring_nothing_is_not_the_same_as_not_read() {
        let vsdb = full()
            .with_hdmi_video_present(false)
            .with_content_types(ContentTypes::empty());
        assert_eq!(vsdb.hdmi_video_present, Some(false));
        assert_eq!(vsdb.content_types, Some(ContentTypes::empty()));
        assert_ne!(vsdb, full());
    }

    #[test]
    fn content_types_are_the_low_four_bits_in_the_order_of_the_avi_codes() {
        assert_eq!(
            ContentTypes::from_bits_truncate(0x01),
            ContentTypes::GRAPHICS
        );
        assert_eq!(ContentTypes::from_bits_truncate(0x02), ContentTypes::PHOTO);
        assert_eq!(ContentTypes::from_bits_truncate(0x04), ContentTypes::CINEMA);
        assert_eq!(ContentTypes::from_bits_truncate(0x08), ContentTypes::GAME);
        // The latency and video flags and the reserved bit are not content types.
        assert_eq!(
            ContentTypes::from_bits_truncate(0xF0),
            ContentTypes::empty()
        );
        assert_eq!(ContentTypes::from_bits_truncate(0xFF), ContentTypes::all());
    }

    #[cfg(all(feature = "serde", feature = "std"))]
    #[test]
    fn serde_round_trip_and_a_json_dump_without_the_fields() {
        let vsdb = full()
            .with_hdmi_video_present(true)
            .with_content_types(ContentTypes::CINEMA | ContentTypes::GAME);
        let mut json = serde_json::to_value(&vsdb).unwrap();
        assert_eq!(
            serde_json::from_value::<HdmiVsdb>(json.clone()).unwrap(),
            vsdb
        );

        let fields = json.as_object_mut().unwrap();
        assert!(fields.remove("hdmi_video_present").is_some());
        assert!(fields.remove("content_types").is_some());
        assert_eq!(serde_json::from_value::<HdmiVsdb>(json).unwrap(), full());
    }
}
