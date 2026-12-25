bitflags::bitflags! {
    /// Capability flags from byte 5 of the HDMI VSDB payload (byte 8 of the CEA block,
    /// after the 3-byte header and 3-byte OUI).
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
        /// Source supports DVI dual-link.
        const DVI_DUAL    = 0x01;
    }
}

bitflags::bitflags! {
    /// The content types a sink declares support for in its HDMI VSDB.
    ///
    /// The bits are those of the block's capability byte (byte 8, counting the data block's
    /// header as byte 0), so a parser takes them with
    /// [`from_bits_truncate`][Self::from_bits_truncate], which drops the byte's other flags.
    /// Bit *n* declares the content type an AVI InfoFrame signals as *n*.
    ///
    /// | Bit | Mask   | Meaning  |
    /// |-----|--------|----------|
    /// | 3   | `0x08` | Game     |
    /// | 2   | `0x04` | Cinema   |
    /// | 1   | `0x02` | Photo    |
    /// | 0   | `0x01` | Graphics |
    ///
    /// As edid-decode (`parse-cta-block.cpp:1052`), libdisplay-info (`cta.c:184`) and Amlogic's
    /// driver (`hdmitx_edid.h:144`) read them; the stack repository's
    /// `reviews/hdmi-vsdb-refsurvey-2026-12` has the commits and excerpts.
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
/// Field presence depends on the block length:
/// - `source_physical_address` is always present (minimum valid VSDB is 5 bytes after OUI).
/// - `flags` and `max_tmds_clock_mhz` require at least 2 and 3 payload bytes respectively.
/// - Latency fields require the corresponding presence bits in the misc byte.
///
/// [`new`][Self::new] takes the fields up to the latencies; the others start as "not declared"
/// and are set with the `with_*` methods.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdmiVsdb {
    /// Source physical address encoded as four 4-bit nibbles (A.B.C.D) in a `u16`.
    ///
    /// Nibble layout: `AABBCCDD` where AA = bits 15–12, BB = 11–8, CC = 7–4, DD = 3–0.
    pub source_physical_address: u16,
    /// Deep color and audio capability flags (byte 5 of the VSDB payload).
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
    /// `false` when the sink does not set it or the block is too short to hold it. Linux also
    /// takes it as a sign that the sink understands the HDMI 1.4 vendor-specific InfoFrame.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hdmi_video_present: bool,
    /// The content types the sink declares.
    ///
    /// Empty when it declares none or the block is too short to hold them.
    #[cfg_attr(feature = "serde", serde(default))]
    pub content_types: ContentTypes,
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
            hdmi_video_present: false,
            content_types: ContentTypes::empty(),
        }
    }

    /// Sets [`hdmi_video_present`][Self::hdmi_video_present].
    #[must_use]
    pub const fn with_hdmi_video_present(mut self, hdmi_video_present: bool) -> Self {
        self.hdmi_video_present = hdmi_video_present;
        self
    }

    /// Sets [`content_types`][Self::content_types].
    #[must_use]
    pub const fn with_content_types(mut self, content_types: ContentTypes) -> Self {
        self.content_types = content_types;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> HdmiVsdb {
        HdmiVsdb::new(0x1000, HdmiVsdbFlags::empty(), None, None, None, None, None)
    }

    #[test]
    fn new_declares_no_video_and_no_content_types() {
        let vsdb = minimal();
        assert!(!vsdb.hdmi_video_present);
        assert_eq!(vsdb.content_types, ContentTypes::empty());
    }

    #[test]
    fn setters_change_only_their_field() {
        let video = minimal().with_hdmi_video_present(true);
        assert!(video.hdmi_video_present);
        assert_eq!(video.with_hdmi_video_present(false), minimal());

        let game = minimal().with_content_types(ContentTypes::GAME);
        assert_eq!(game.content_types, ContentTypes::GAME);
        assert_eq!(game.with_content_types(ContentTypes::empty()), minimal());
    }

    #[test]
    fn content_types_are_the_low_four_bits_in_the_order_of_the_avi_codes() {
        let in_order = [
            ContentTypes::GRAPHICS,
            ContentTypes::PHOTO,
            ContentTypes::CINEMA,
            ContentTypes::GAME,
        ];
        for (code, content_type) in in_order.into_iter().enumerate() {
            assert_eq!(content_type.bits(), 1 << code);
        }
        // The latency and video flags and the reserved bit are not content types.
        assert_eq!(
            ContentTypes::from_bits_truncate(0xF0),
            ContentTypes::empty()
        );
        assert_eq!(ContentTypes::from_bits_truncate(0xFF), ContentTypes::all());
    }

    #[cfg(all(feature = "serde", feature = "std"))]
    #[test]
    fn serde_round_trip_and_a_dump_from_before_the_fields() {
        let vsdb = minimal()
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
        assert_eq!(serde_json::from_value::<HdmiVsdb>(json).unwrap(), minimal());
    }
}
