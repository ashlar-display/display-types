use crate::color::{ColorBitDepth, ColorBitDepths};

/// Maximum Fixed Rate Link (FRL) bandwidth supported by a HDMI 2.1 sink.
///
/// Variants are assigned the `Max_FRL_Rate` nibble values the SCDS carries (0–6), directly,
/// as the Linux kernel's `drm_edid.c` and edid-decode decode them.
/// The discriminants establish the ordering: higher value = greater bandwidth.
#[non_exhaustive]
#[repr(u8)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdmiForumFrl {
    /// FRL not supported; TMDS only.
    NotSupported = 0,
    /// Up to 3 Gbps/lane on 3 lanes (≈ 9 Gbps total).
    Rate3Gbps3Lanes = 1,
    /// Up to 6 Gbps/lane on 3 lanes (≈ 18 Gbps).
    Rate6Gbps3Lanes = 2,
    /// Up to 6 Gbps/lane on 4 lanes (≈ 24 Gbps).
    Rate6Gbps4Lanes = 3,
    /// Up to 8 Gbps/lane on 4 lanes (≈ 32 Gbps).
    Rate8Gbps4Lanes = 4,
    /// Up to 10 Gbps/lane on 4 lanes (≈ 40 Gbps).
    Rate10Gbps4Lanes = 5,
    /// Up to 12 Gbps/lane on 4 lanes (≈ 48 Gbps).
    Rate12Gbps4Lanes = 6,
}

impl HdmiForumFrl {
    /// Decodes the `Max_FRL_Rate` nibble from the HDMI 2.1 SCDS.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::NotSupported,
            1 => Self::Rate3Gbps3Lanes,
            2 => Self::Rate6Gbps3Lanes,
            3 => Self::Rate6Gbps4Lanes,
            4 => Self::Rate8Gbps4Lanes,
            5 => Self::Rate10Gbps4Lanes,
            6 => Self::Rate12Gbps4Lanes,
            _ => Self::NotSupported, // reserved values
        }
    }

    /// The data lanes a link at this rate carries: three for TMDS
    /// ([`NotSupported`](Self::NotSupported): the three TMDS data channels) and the
    /// 3-lane FRL rates, four for the 4-lane FRL rates.
    ///
    /// Defined for every rate, so a consumer needs no rule of its own, TMDS included: a
    /// future rate gets its lane count here, where it is added. Whether the link is FRL at
    /// all is `self != HdmiForumFrl::NotSupported`.
    pub const fn lanes(self) -> HdmiLanes {
        match self {
            Self::NotSupported | Self::Rate3Gbps3Lanes | Self::Rate6Gbps3Lanes => HdmiLanes::Three,
            Self::Rate6Gbps4Lanes
            | Self::Rate8Gbps4Lanes
            | Self::Rate10Gbps4Lanes
            | Self::Rate12Gbps4Lanes => HdmiLanes::Four,
        }
    }
}

/// The number of data lanes an HDMI link carries: three for TMDS (its three data
/// channels) and 3-lane FRL, four for 4-lane FRL, where the TMDS clock channel becomes
/// lane 3. See [`HdmiForumFrl::lanes`].
///
/// Exhaustive on purpose: every HDMI version that defines FRL uses three or four lanes, so
/// a match on this type needs no wildcard; another count would be a deliberate breaking
/// change. Ordered by lane count (`Three < Four`), like [`HdmiForumFrl`] by bandwidth.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HdmiLanes {
    /// Lanes 0–2 (TMDS data channels 0–2).
    Three,
    /// Lanes 0–3.
    Four,
}

impl HdmiLanes {
    /// The number of lanes, 3 or 4.
    pub const fn count(self) -> usize {
        match self {
            Self::Three => 3,
            Self::Four => 4,
        }
    }
}

impl PartialOrd for HdmiForumFrl {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HdmiForumFrl {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        (*self as u8).cmp(&(*other as u8))
    }
}

/// Maximum number of horizontal DSC slices supported by a HDMI 2.1 sink.
///
/// Decoded from the SCDS's `DSC_MaxSlices` field, as the Linux kernel's `drm_edid.c` and
/// edid-decode read it.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdmiDscMaxSlices {
    /// DSC not supported.
    NotSupported,
    /// Up to 1 slice; ≤ 340 MHz pixel clock per slice.
    Slices1,
    /// Up to 2 slices; ≤ 340 MHz per slice.
    Slices2,
    /// Up to 4 slices; ≤ 340 MHz per slice.
    Slices4,
    /// Up to 8 slices; ≤ 340 MHz per slice.
    Slices8At340Mhz,
    /// Up to 8 slices; ≤ 400 MHz per slice.
    Slices8At400Mhz,
    /// Up to 12 slices; ≤ 400 MHz per slice.
    Slices12,
    /// Up to 16 slices; ≤ 400 MHz per slice.
    Slices16,
}

impl HdmiDscMaxSlices {
    /// Decodes the `DSC_MaxSlices` nibble from the HDMI 2.1 SCDS.
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::NotSupported,
            1 => Self::Slices1,
            2 => Self::Slices2,
            3 => Self::Slices4,
            4 => Self::Slices8At340Mhz,
            5 => Self::Slices8At400Mhz,
            6 => Self::Slices12,
            7 => Self::Slices16,
            _ => Self::NotSupported, // reserved values
        }
    }
}

/// Display Stream Compression (DSC) capabilities from the HF-SCDB.
///
/// Present only when the block carries the optional DSC section (≥ 10 bytes
/// of SCDS payload).
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdmiForumDsc {
    /// Supports VESA DSC 1.2a compressed video transport.
    pub dsc_1p2: bool,
    /// Supports DSC for YCbCr 4:2:0 pixel encoding (`DSC_Native_420`).
    pub native_420: bool,
    /// QMS TFR_max: highest QMS frame rate equals `vrr_max_hz` (otherwise 60 Hz).
    pub qms_tfr_max: bool,
    /// QMS TFR_min: lowest QMS frame rate equals `vrr_min_hz` (otherwise 24/1.001 Hz).
    pub qms_tfr_min: bool,
    /// Supports DSC at any valid 1/16th-bit bits-per-pixel value (`DSC_All_BPC`).
    pub all_bpc: bool,
    /// Supports 16 bpc DSC compressed video transport.
    #[cfg_attr(feature = "serde", serde(default))]
    pub bpc16: bool,
    /// Supports 12 bpc DSC compressed video transport.
    pub bpc12: bool,
    /// Supports 10 bpc DSC compressed video transport.
    pub bpc10: bool,
    /// Maximum FRL rate for DSC transport.
    pub max_frl_rate: HdmiForumFrl,
    /// Maximum number of horizontal DSC slices.
    pub max_slices: HdmiDscMaxSlices,
    /// Maximum total bytes per line of chunks: `1024 × (1 + raw_field)`. `0` = not reported.
    pub max_chunk_bytes: u32,
}

impl HdmiForumDsc {
    /// Constructs an `HdmiForumDsc`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        dsc_1p2: bool,
        native_420: bool,
        qms_tfr_max: bool,
        qms_tfr_min: bool,
        all_bpc: bool,
        bpc16: bool,
        bpc12: bool,
        bpc10: bool,
        max_frl_rate: HdmiForumFrl,
        max_slices: HdmiDscMaxSlices,
        max_chunk_bytes: u32,
    ) -> Self {
        Self {
            dsc_1p2,
            native_420,
            qms_tfr_max,
            qms_tfr_min,
            all_bpc,
            bpc16,
            bpc12,
            bpc10,
            max_frl_rate,
            max_slices,
            max_chunk_bytes,
        }
    }
}

/// Decoded HDMI Forum Sink Capability Data Block (HF-SCDB, extended tag `0x79`).
///
/// The HDMI Forum's vendor-specific block (HF-VSDB) carries the same structure and is decoded
/// into this type too. For a sink that has both, see [`ForumBlocks`].
///
/// Its structure is reconstructed from the Linux kernel's `drm_edid.c` and the edid-decode
/// reference implementation.
///
/// The block contains two reserved bytes after the extended tag, followed by the
/// HDMI Sink Capability Data Structure (SCDS). Optional extended fields (VRR
/// range, DSC capabilities) are present only when the block is long enough.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdmiForumSinkCap {
    /// SCDS version field; expected to be `1`.
    pub version: u8,
    /// Maximum TMDS character rate in MHz (`raw_byte × 5`). `0` means ≤ 340 MHz.
    pub max_tmds_rate_mhz: u16,

    // ---- SCDC and 3D flags (byte 2 of SCDS) ----
    /// Sink contains a Status and Control Data Channel (SCDC).
    pub scdc_present: bool,
    /// SCDC read request capable (`RR_Capable`).
    pub rr_capable: bool,
    /// Supports cable-status indication via SCDC.
    pub cable_status: bool,
    /// Supports Color Content Bits Per Component Indication (`CCBPCI`).
    pub ccbpci: bool,
    /// Supports scrambling at TMDS rates ≤ 340 Mcsc (`LTE_340Mcsc_Scramble`).
    pub lte_340mcsc_scramble: bool,
    /// Supports 3D Independent View signaling (`Independent_View`).
    pub independent_view_3d: bool,
    /// Supports 3D Dual View signaling (`Dual_View`).
    pub dual_view_3d: bool,
    /// Supports 3D OSD Disparity signaling (`OSD_Disparity`).
    pub osd_disparity_3d: bool,

    // ---- FRL and Deep Color flags (byte 3 of SCDS) ----
    /// Maximum Fixed Rate Link bandwidth.
    pub max_frl_rate: HdmiForumFrl,
    /// Supports UHD VIC indication in AVI InfoFrame (`UHD_VIC`).
    pub uhd_vic: bool,
    /// Supports 16 bpc (48-bit) Deep Color in YCbCr 4:2:0 (`DC_48bit_420`).
    pub dc_48bit_420: bool,
    /// Supports 12 bpc (36-bit) Deep Color in YCbCr 4:2:0 (`DC_36bit_420`).
    pub dc_36bit_420: bool,
    /// Supports 10 bpc (30-bit) Deep Color in YCbCr 4:2:0 (`DC_30bit_420`).
    pub dc_30bit_420: bool,

    // ---- Optional extended feature flags (byte 4 of SCDS; false if absent) ----
    /// Supports FAPA end extended to the Vactive upper bound of 360 µs.
    pub fapa_end_extended: bool,
    /// Supports QMS VRR (Quality Media Synchronization Variable Refresh Rate).
    pub qms: bool,
    /// Has a limit on rate-of-change variations in `M_VRR` values (`M_Delta`).
    pub m_delta: bool,
    /// Supports Fast VActive (`FVA`).
    pub fva: bool,
    /// Supports Auto Low-Latency Mode (`ALLM`).
    pub allm: bool,
    /// FAPA starts on first horizontal blank after first active video pixel.
    pub fapa_start_location: bool,
    /// Supports negative `M_VRR` values (`Neg_MVRR`).
    pub neg_mvrr: bool,

    // ---- Optional VRR range (bytes 5–6 of SCDS; None if absent) ----
    /// Minimum VRR frame rate in Hz. `Some(0)` means VRR is not supported.
    /// `None` means this section was not present in the block.
    pub vrr_min_hz: Option<u8>,
    /// Maximum VRR frame rate in Hz (10-bit). `Some(0)` means VRR is not supported.
    /// `None` means this section was not present in the block.
    pub vrr_max_hz: Option<u16>,

    // ---- Optional DSC capabilities (bytes 7–9 of SCDS; None if absent) ----
    /// Display Stream Compression capabilities. `None` if the DSC section is absent.
    pub dsc: Option<HdmiForumDsc>,
}

impl HdmiForumSinkCap {
    /// The depths above 8 bits at which this block's deep color flags say the sink takes YCbCr
    /// 4:2:0.
    ///
    /// Where two blocks count ([`ForumBlocks::select`]), the caller combines them.
    /// [`union`][ColorBitDepths::union] gives the depths of both, a choice of this crate's;
    /// torvalds/linux `4dce97c6c265` takes the later block's (`drivers/gpu/drm/drm_edid.c:6222`–
    /// `:6223`).
    #[must_use]
    pub const fn dc_420(&self) -> ColorBitDepths {
        let mut depths = ColorBitDepths::NONE;
        if self.dc_30bit_420 {
            depths = depths.with(ColorBitDepth::Depth10);
        }
        if self.dc_36bit_420 {
            depths = depths.with(ColorBitDepth::Depth12);
        }
        if self.dc_48bit_420 {
            depths = depths.with(ColorBitDepth::Depth16);
        }
        depths
    }

    /// Constructs an `HdmiForumSinkCap`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        version: u8,
        max_tmds_rate_mhz: u16,
        scdc_present: bool,
        rr_capable: bool,
        cable_status: bool,
        ccbpci: bool,
        lte_340mcsc_scramble: bool,
        independent_view_3d: bool,
        dual_view_3d: bool,
        osd_disparity_3d: bool,
        max_frl_rate: HdmiForumFrl,
        uhd_vic: bool,
        dc_48bit_420: bool,
        dc_36bit_420: bool,
        dc_30bit_420: bool,
        fapa_end_extended: bool,
        qms: bool,
        m_delta: bool,
        fva: bool,
        allm: bool,
        fapa_start_location: bool,
        neg_mvrr: bool,
        vrr_min_hz: Option<u8>,
        vrr_max_hz: Option<u16>,
        dsc: Option<HdmiForumDsc>,
    ) -> Self {
        Self {
            version,
            max_tmds_rate_mhz,
            scdc_present,
            rr_capable,
            cable_status,
            ccbpci,
            lte_340mcsc_scramble,
            independent_view_3d,
            dual_view_3d,
            osd_disparity_3d,
            max_frl_rate,
            uhd_vic,
            dc_48bit_420,
            dc_36bit_420,
            dc_30bit_420,
            fapa_end_extended,
            qms,
            m_delta,
            fva,
            allm,
            fapa_start_location,
            neg_mvrr,
            vrr_min_hz,
            vrr_max_hz,
            dsc,
        }
    }
}

/// How a sink with both HDMI Forum blocks is read: the HF-SCDB and the HF-VSDB, which carry
/// the same structure ([`HdmiForumSinkCap`]).
///
/// The setting only matters when both are present: a block on its own is always used.
/// [`select`][Self::select] applies it, and the crate that reads the blocks combines their
/// values.
///
/// A sink with both is unexpected: edid-decode fails the second as a duplicate (v4l-utils
/// `d2e89246cefc` `utils/edid-decode/parse-cta-block.cpp:2954`–`:2955`, `:3002`–`:3003`).
/// Drivers that read both do not agree, and none of these rules gives one driver's result for
/// every field:
///
/// - **Linux** decodes the blocks in EDID order (`4dce97c6c265`
///   `drivers/gpu/drm/drm_edid.c:6654`–`:6662`). SCDC and scrambling support, once found, stay
///   (`:6337`–`:6341`, `:6362`–`:6368`). The later block wins, as far as it reaches, for 4:2:0
///   deep colour, ALLM and the VRR range (`:6222`–`:6250`), and with a TMDS rate above 340 MHz
///   (`:6358`–`:6360`). The FRL rate and DSC are taken from the later block only if their byte
///   is not zero (`:6371`–`:6375`, `:6381`–`:6382`); otherwise the earlier block's stay.
/// - **Amlogic**'s later block wins, as far as it reaches; a shorter one leaves the earlier
///   block's remaining values (CoreELEC common_drivers `44c281f03228`
///   `drivers/media/vout/hdmitx_common/hdmitx_edid_parse.c:1699`–`:1736`).
/// - **Xilinx**'s later block wins for SCDC, the FRL rate, 4:2:0 deep colour and a TMDS rate that
///   is not zero. The rest it takes, such as `LTE_340Mcsc_scramble`, ALLM and DSC, comes from the
///   HF-SCDB only (embeddedsw `5aebf0defbcc`
///   `XilinxProcessorIPLib/drivers/video_common/src/xvidc_parse_edid.c:1169`–`:1311` for the
///   HF-SCDB, `:1485`–`:1575` for the HF-VSDB).
/// - **NVIDIA** decodes, within one extension, an HF-VSDB of version 1 over the HF-SCDB, as far
///   as it reaches (open-gpu-kernel-modules `a4b95f6a2db0`
///   `src/common/modeset/timing/nvt_edid.c:1053`–`:1054`,
///   `src/common/modeset/timing/nvt_edidext_861.c:3828`–`:3935`), but takes the TMDS clock limit
///   from the HF-SCDB (`nvt_edidext_861.c:1490`–`:1492`). [`PreferVsdb`][Self::PreferVsdb] does
///   not give that limit.
///
/// The rules by order cannot be offered here, because two separate values do not carry the
/// blocks' order in the EDID.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ForumBlocks {
    /// Both blocks count (the default, chosen). The crate that reads them decides how each value
    /// is combined, and documents it.
    ///
    /// Two rules for TMDS scrambling, so that every crate gives the same answer:
    ///
    /// - SCDC from one block and a non-zero TMDS rate from the other give scrambling support
    ///   (chosen; in Linux only when the block with SCDC does not come after the one with the
    ///   rate).
    /// - `LTE_340Mcsc_scramble` counts only from a block that itself has a non-zero TMDS rate, so
    ///   that two blocks which each withhold low-rate scrambling do not add up to it (Linux
    ///   `4dce97c6c265` `drivers/gpu/drm/drm_edid.c:6352`–`:6368`).
    #[default]
    Merge,
    /// The HF-SCDB alone.
    PreferScdb,
    /// The HF-VSDB alone.
    PreferVsdb,
}

impl ForumBlocks {
    /// The blocks that count under this rule, as (HF-SCDB, HF-VSDB).
    ///
    /// With both present, [`Merge`][Self::Merge] gives both, for the caller to combine. One on
    /// its own comes back under every rule.
    ///
    /// ```
    /// use display_types::cea861::{ForumBlocks, HdmiForumSinkCap};
    /// # use display_types::cea861::HdmiForumFrl;
    /// # let without_scdc = HdmiForumSinkCap::new(
    /// #     1, 0, false, false, false, false, false, false, false, false,
    /// #     HdmiForumFrl::NotSupported, false, false, false, false, false, false,
    /// #     false, false, false, false, false, None, None, None,
    /// # );
    /// # let mut with_scdc = without_scdc;
    /// # with_scdc.scdc_present = true;
    ///
    /// fn has_scdc(
    ///     hf_scdb: Option<&HdmiForumSinkCap>,
    ///     hf_vsdb: Option<&HdmiForumSinkCap>,
    ///     rule: ForumBlocks,
    /// ) -> bool {
    ///     let (scdb, vsdb) = rule.select(hf_scdb, hf_vsdb);
    ///     scdb.is_some_and(|b| b.scdc_present) || vsdb.is_some_and(|b| b.scdc_present)
    /// }
    ///
    /// // A sink whose HF-VSDB declares SCDC, and whose HF-SCDB does not.
    /// let (scdb, vsdb) = (Some(&without_scdc), Some(&with_scdc));
    /// assert!(has_scdc(scdb, vsdb, ForumBlocks::Merge));
    /// assert!(!has_scdc(scdb, vsdb, ForumBlocks::PreferScdb));
    /// assert!(has_scdc(scdb, vsdb, ForumBlocks::PreferVsdb));
    /// ```
    #[must_use]
    pub const fn select<'a>(
        self,
        hf_scdb: Option<&'a HdmiForumSinkCap>,
        hf_vsdb: Option<&'a HdmiForumSinkCap>,
    ) -> (Option<&'a HdmiForumSinkCap>, Option<&'a HdmiForumSinkCap>) {
        if hf_scdb.is_none() || hf_vsdb.is_none() {
            return (hf_scdb, hf_vsdb);
        }
        match self {
            Self::Merge => (hf_scdb, hf_vsdb),
            Self::PreferScdb => (hf_scdb, None),
            Self::PreferVsdb => (None, hf_vsdb),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block told from another by its version, with every other field clear.
    fn block(version: u8) -> HdmiForumSinkCap {
        HdmiForumSinkCap::new(
            version,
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
            false,
            false,
            false,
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

    const FORUM_BLOCK_RULES: [ForumBlocks; 3] = [
        ForumBlocks::Merge,
        ForumBlocks::PreferScdb,
        ForumBlocks::PreferVsdb,
    ];

    #[test]
    fn the_forum_block_types_are_copy() {
        const fn copy<T: Copy>() {}
        copy::<HdmiForumSinkCap>();
        copy::<HdmiForumDsc>();
    }

    #[test]
    fn forum_blocks_merge_by_default() {
        assert_eq!(ForumBlocks::default(), ForumBlocks::Merge);
    }

    #[test]
    fn forum_blocks_select_from_two_by_the_rule() {
        let (scdb, vsdb) = (block(1), block(2));
        let select = |rule: ForumBlocks| rule.select(Some(&scdb), Some(&vsdb));
        assert_eq!(select(ForumBlocks::Merge), (Some(&scdb), Some(&vsdb)));
        assert_eq!(select(ForumBlocks::PreferScdb), (Some(&scdb), None));
        assert_eq!(select(ForumBlocks::PreferVsdb), (None, Some(&vsdb)));
    }

    #[test]
    fn a_forum_block_on_its_own_is_selected_under_every_rule() {
        let only = block(1);
        for rule in FORUM_BLOCK_RULES {
            assert_eq!(rule.select(Some(&only), None), (Some(&only), None));
            assert_eq!(rule.select(None, Some(&only)), (None, Some(&only)));
            assert_eq!(rule.select(None, None), (None, None));
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn forum_blocks_serialize_by_name() {
        for (rule, json) in [
            (ForumBlocks::Merge, "\"Merge\""),
            (ForumBlocks::PreferScdb, "\"PreferScdb\""),
            (ForumBlocks::PreferVsdb, "\"PreferVsdb\""),
        ] {
            assert_eq!(serde_json::to_string(&rule).unwrap(), json);
            assert_eq!(serde_json::from_str::<ForumBlocks>(json).unwrap(), rule);
        }
    }

    /// `HdmiForumDsc::new` with only flag `index` (in argument order) set.
    fn dsc_with_flag(index: usize) -> HdmiForumDsc {
        let f = |i| i == index;
        HdmiForumDsc::new(
            f(0),
            f(1),
            f(2),
            f(3),
            f(4),
            f(5),
            f(6),
            f(7),
            HdmiForumFrl::Rate6Gbps4Lanes,
            HdmiDscMaxSlices::Slices4,
            4096,
        )
    }

    #[test]
    fn dsc_new_keeps_each_flag_in_its_field() {
        for index in 0..8 {
            let d = dsc_with_flag(index);
            let flags = [
                d.dsc_1p2,
                d.native_420,
                d.qms_tfr_max,
                d.qms_tfr_min,
                d.all_bpc,
                d.bpc16,
                d.bpc12,
                d.bpc10,
            ];
            for (field, &set) in flags.iter().enumerate() {
                assert_eq!(set, field == index, "argument {index}, field {field}");
            }
            assert_eq!(d.max_frl_rate, HdmiForumFrl::Rate6Gbps4Lanes);
            assert_eq!(d.max_slices, HdmiDscMaxSlices::Slices4);
            assert_eq!(d.max_chunk_bytes, 4096);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn dsc_serialized_without_bpc16_loads_with_it_false() {
        // Argument 5 is `bpc16`.
        let mut json = serde_json::to_value(dsc_with_flag(5)).unwrap();
        assert!(json.as_object_mut().unwrap().remove("bpc16").is_some());
        let loaded: HdmiForumDsc = serde_json::from_value(json).unwrap();
        assert!(!loaded.bpc16);
    }

    #[test]
    fn lanes_of_every_rate() {
        let expected = [
            (HdmiForumFrl::NotSupported, HdmiLanes::Three),
            (HdmiForumFrl::Rate3Gbps3Lanes, HdmiLanes::Three),
            (HdmiForumFrl::Rate6Gbps3Lanes, HdmiLanes::Three),
            (HdmiForumFrl::Rate6Gbps4Lanes, HdmiLanes::Four),
            (HdmiForumFrl::Rate8Gbps4Lanes, HdmiLanes::Four),
            (HdmiForumFrl::Rate10Gbps4Lanes, HdmiLanes::Four),
            (HdmiForumFrl::Rate12Gbps4Lanes, HdmiLanes::Four),
        ];
        for (rate, lanes) in expected {
            assert_eq!(rate.lanes(), lanes, "{rate:?}");
        }
    }

    #[test]
    fn lanes_follow_the_raw_rate() {
        // Every raw `Max_FRL_Rate` nibble: four lanes from 3 to 6, three otherwise — the
        // 3-lane rates, 0 (TMDS) and the reserved values (decoded as `NotSupported`).
        for raw in 0..=15u8 {
            let lanes = HdmiForumFrl::from_raw(raw).lanes();
            let expected = match raw {
                3..=6 => HdmiLanes::Four,
                _ => HdmiLanes::Three,
            };
            assert_eq!(lanes, expected, "raw {raw}");
        }
    }

    #[test]
    fn lane_count_and_order() {
        assert_eq!(HdmiLanes::Three.count(), 3);
        assert_eq!(HdmiLanes::Four.count(), 4);
        assert!(HdmiLanes::Three < HdmiLanes::Four);
    }
}
