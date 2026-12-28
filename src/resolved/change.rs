//! What differs between two resolved configurations.

use super::ResolvedDisplayConfig;
use crate::signal::vic_of_sent_timing;
use crate::{
    CvtAlgorithm, LinkMode, RefreshRate, Scan, StereoMode, SyncDefinition, VideoMode, Vrr, VrrRange,
};

/// What differs between two [`ResolvedDisplayConfig`]s, as
/// [`change_kind`][ResolvedDisplayConfig::change_kind] finds it.
///
/// The kinds are ordered from [`Nothing`][Self::Nothing] to [`Link`][Self::Link], so the largest
/// of several changes is the one that reaches furthest. A kind does not say that nothing of a
/// lower one differs: at [`Pipeline`][Self::Pipeline] and [`Link`][Self::Link], take what the
/// packets say to have changed too.
///
/// A kind says what differs, not what a source has to do about it. In particular none says that
/// a link may stay up while the source changes over: Linux's i915 and amdgpu take the link down
/// for a new timing, depth, encoding or picture aspect (torvalds/linux `4dce97c6c265`
/// `drivers/gpu/drm/i915/display/intel_display.c:5450`–`:5451`, `:5469`, `:5544`–`:5545`,
/// `:5563`; `drivers/gpu/drm/amd/display/dc/core/dc_resource.c:3884`–`:3898`, over the timing
/// of `dc/dc_hw_types.h:1050`–`:1052`; `amdgpu_dm/amdgpu_dm.c:5740`–`:5746`,
/// `amdgpu_dm/amdgpu_dm_connector.c:974`), though several of those are only
/// [`Pipeline`][Self::Pipeline] or [`Packets`][Self::Packets] changes here.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChangeKind {
    /// Nothing that is sent differs: the two differ at most in how a mode was declared or read,
    /// or in one stating the pixel repetition that applies to the other unstated.
    Nothing,
    /// Only what the packets beside the video say differs: the picture aspect, the VIC or
    /// HDMI VIC that carries the mode ([`mode_to_vic`][crate::cea861::mode_to_vic], an assumed
    /// interlace reading taken as it is), the transfer function, ALLM, or whether and between
    /// which rates a variable refresh rate is permitted and not enabled. That last one is
    /// counted because a source may tell the sink part of it: amdgpu's FreeSync packet then
    /// still marks the feature supported, and its version 3 carries the range, where versions 1
    /// and 2 carry the maximum rate as both ends. What it sends a sink with HDMI VRR alone, a
    /// VTEM, says nothing of a range that is not enabled (torvalds/linux `4dce97c6c265`
    /// `drivers/gpu/drm/amd/display/amdgpu_dm/amdgpu_dm_freesync.c:158`, `:280`–`:285`;
    /// `modules/freesync/freesync.c:599`–`:601`, `:621`–`:631`, `:682`–`:691`;
    /// `modules/info_packet/info_packet.c:672`–`:677`, `:715`–`:718`).
    Packets,
    /// The link is set up as before, and the video on it differs: the mode's timing, the range,
    /// the colorimetry, or whether and between which rates the refresh rate varies. On FRL, the
    /// encoding, depth and pixel repetition are here too.
    Pipeline,
    /// The link is set up differently: TMDS against FRL, the FRL rate or compression. On TMDS,
    /// also the pixel clock, encoding, depth or pixel repetition: a PHY is set up from the four,
    /// and the character rate follows from the first three. And any change of timing where
    /// either mode states no pixel clock, since its rate is not known.
    Link,
}

impl ResolvedDisplayConfig {
    /// What differs between this configuration and `new`.
    ///
    /// It compares what the two state. Values that may come out the same on the link, such as
    /// [`SignalColorimetry::Standard`][crate::SignalColorimetry::Standard] and the colorimetry
    /// it stands for, still differ. The pixel repetition compared is
    /// [`effective_pixel_repetition`][Self::effective_pixel_repetition].
    #[must_use]
    pub fn change_kind(&self, new: &Self) -> ChangeKind {
        // Every field is named, so that one added to the configuration has to be placed here.
        let Self {
            mode,
            color_encoding,
            bit_depth,
            link,
            range,
            colorimetry,
            transfer,
            allm,
            vrr,
            // Compared as the number that applies.
            pixel_repetition: _,
        } = self;
        let retimed = Timing::from(mode) != Timing::from(&new.mode);
        let recoded = *color_encoding != new.color_encoding
            || *bit_depth != new.bit_depth
            || self.effective_pixel_repetition() != new.effective_pixel_repetition();
        let unclocked = clock(mode).is_none() || clock(&new.mode).is_none();

        if *link != new.link
            || (retimed && unclocked)
            || (*link == LinkMode::Tmds && (recoded || clock(mode) != clock(&new.mode)))
        {
            ChangeKind::Link
        } else if retimed
            || recoded
            || *range != new.range
            || *colorimetry != new.colorimetry
            || enabled(*vrr) != enabled(new.vrr)
        {
            ChangeKind::Pipeline
        } else if mode.picture_aspect != new.mode.picture_aspect
            || sent_codes(mode) != sent_codes(&new.mode)
            || *transfer != new.transfer
            || *allm != new.allm
            // What is enabled is compared above; this is what is permitted.
            || *vrr != new.vrr
        {
            ChangeKind::Packets
        } else {
            ChangeKind::Nothing
        }
    }
}

/// The pixel clock `mode` states; a clock of 0 states none, as for the VIC lookup.
fn clock(mode: &VideoMode) -> Option<u32> {
    mode.pixel_clock_khz.filter(|&khz| khz != 0)
}

/// The VIC and HDMI_VIC that carry `mode` as it is sent, which packets name. A mode's source can
/// say which, where the timing alone does not.
fn sent_codes(mode: &VideoMode) -> Option<(u8, Option<u8>)> {
    vic_of_sent_timing(mode)
        .ok()
        .map(|found| (found.vic, found.hdmi_vic))
}

/// The range of rates the refresh rate varies between, where it does.
fn enabled(vrr: Vrr) -> Option<VrrRange> {
    match vrr {
        Vrr::Enabled(range) => Some(range),
        Vrr::No | Vrr::Permitted(_) => None,
    }
}

/// What a mode puts on the link, without how it was declared or read.
#[derive(PartialEq)]
struct Timing {
    width: u16,
    height: u16,
    scan: Scan,
    horizontal: (u16, u16, Option<u16>, u8),
    vertical: (u16, u16, Option<u16>, u8),
    stereo: StereoMode,
    sync: Option<SyncDefinition>,
    pixel_clock_khz: Option<u32>,
    /// What the timing follows from where it is not stated in full.
    unstated: Option<(Option<RefreshRate>, Option<CvtAlgorithm>)>,
}

impl From<&VideoMode> for Timing {
    fn from(mode: &VideoMode) -> Self {
        // Every field is named, so that one added to a mode has to be placed here.
        let VideoMode {
            width,
            height,
            refresh_rate,
            scan,
            h_front_porch,
            h_sync_width,
            h_blank,
            v_front_porch,
            v_sync_width,
            h_border,
            v_border,
            v_blank,
            // The timing fields already follow the two readings.
            dtd_border_reading: _,
            interlace_reading: _,
            stereo,
            sync,
            pixel_clock_khz: _,
            source: _,
            cvt_algorithm,
            // What a declaration says the timing can also be sent as.
            y420: _,
            ntsc_fractional_refresh: _,
            type_ix_stereo: _,
            // Stated in a packet, not part of the timing.
            picture_aspect: _,
        } = *mode;
        let pixel_clock_khz = clock(mode);
        let in_full = pixel_clock_khz.is_some() && h_blank.is_some() && v_blank.is_some();
        Self {
            width,
            height,
            scan,
            horizontal: (h_front_porch, h_sync_width, h_blank, h_border),
            vertical: (v_front_porch, v_sync_width, v_blank, v_border),
            stereo,
            sync,
            pixel_clock_khz,
            unstated: (!in_full).then_some((refresh_rate, cvt_algorithm)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cea861::vic_to_mode;
    use crate::{
        ColorBitDepth, ColorFormat, DscConfig, DtdBorderReading, Eotf, FieldRule, FrlRate,
        InterlaceDecoding, InterlaceReading, PictureAspect, PixelRepetition, SignalColorimetry,
        SignalRange, TypeIxStereoMode,
    };

    /// VIC 16, 1920x1080 at 60 Hz, 148.5 MHz, on `link`.
    fn on(link: LinkMode) -> ResolvedDisplayConfig {
        ResolvedDisplayConfig::new(
            vic_to_mode(16).unwrap(),
            ColorFormat::Rgb444,
            ColorBitDepth::Depth8,
            link,
            SignalRange::Full,
        )
    }

    fn tmds() -> ResolvedDisplayConfig {
        on(LinkMode::Tmds)
    }

    const FRL: LinkMode = LinkMode::Frl {
        rate: FrlRate::Rate6Gbps4Lanes,
        dsc: None,
    };

    fn frl() -> ResolvedDisplayConfig {
        on(FRL)
    }

    /// `config` with its mode changed by `change`.
    fn with(config: &ResolvedDisplayConfig, change: fn(&mut VideoMode)) -> ResolvedDisplayConfig {
        let mut mode = config.mode().clone();
        change(&mut mode);
        let mut changed = config.clone();
        changed.mode = mode;
        changed
    }

    /// The kind of the change from `old` to `new`, which is also that of the change back.
    fn kind(old: &ResolvedDisplayConfig, new: &ResolvedDisplayConfig) -> ChangeKind {
        let found = old.change_kind(new);
        assert_eq!(new.change_kind(old), found, "{old:?} {new:?}");
        found
    }

    #[test]
    fn a_configuration_does_not_differ_from_itself() {
        assert_eq!(kind(&tmds(), &tmds()), ChangeKind::Nothing);
        assert_eq!(kind(&frl(), &frl()), ChangeKind::Nothing);
    }

    #[test]
    fn another_link_is_a_link_change() {
        let other_rate = on(LinkMode::Frl {
            rate: FrlRate::Rate8Gbps4Lanes,
            dsc: None,
        });
        let compressed = on(LinkMode::Frl {
            rate: FrlRate::Rate6Gbps4Lanes,
            dsc: Some(DscConfig::new()),
        });
        assert_eq!(kind(&tmds(), &frl()), ChangeKind::Link);
        assert_eq!(kind(&frl(), &other_rate), ChangeKind::Link);
        assert_eq!(kind(&frl(), &compressed), ChangeKind::Link);
    }

    #[test]
    fn what_a_tmds_phy_is_set_up_from_is_a_link_change_on_tmds_only() {
        let one = PixelRepetition::new(1).unwrap();
        type Change = fn(ResolvedDisplayConfig) -> ResolvedDisplayConfig;
        let encoding: Change = |mut config| {
            config.color_encoding = ColorFormat::YCbCr444;
            config
        };
        let depth: Change = |mut config| {
            config.bit_depth = ColorBitDepth::Depth10;
            config
        };
        for change in [encoding, depth] {
            assert_eq!(kind(&tmds(), &change(tmds())), ChangeKind::Link);
            assert_eq!(kind(&frl(), &change(frl())), ChangeKind::Pipeline);
        }
        assert_eq!(
            kind(&tmds(), &tmds().with_pixel_repetition(one)),
            ChangeKind::Link
        );
        assert_eq!(
            kind(&frl(), &frl().with_pixel_repetition(one)),
            ChangeKind::Pipeline
        );
        let clock: fn(&mut VideoMode) = |mode| mode.pixel_clock_khz = Some(148_352);
        assert_eq!(kind(&tmds(), &with(&tmds(), clock)), ChangeKind::Link);
        assert_eq!(kind(&frl(), &with(&frl(), clock)), ChangeKind::Pipeline);
    }

    #[test]
    fn stating_the_repetition_that_applies_changes_nothing() {
        let none = PixelRepetition::new(0).unwrap();
        assert_eq!(
            kind(&tmds(), &tmds().with_pixel_repetition(none)),
            ChangeKind::Nothing
        );
    }

    #[test]
    fn another_timing_on_the_same_clock_is_a_pipeline_change() {
        // VIC 31, 1080p50, has VIC 16's clock.
        let slower = tmds().with_mode(vic_to_mode(31).unwrap());
        assert_eq!(kind(&tmds(), &slower), ChangeKind::Pipeline);
    }

    #[test]
    fn every_part_of_the_timing_is_compared() {
        let changes: [fn(&mut VideoMode); 13] = [
            |mode| mode.width += 1,
            |mode| mode.height += 1,
            |mode| mode.scan = Scan::Interlaced(FieldRule::SecondFieldLonger),
            |mode| mode.h_front_porch += 1,
            |mode| mode.h_sync_width += 1,
            |mode| mode.h_blank = Some(281),
            |mode| mode.h_border = 1,
            |mode| mode.v_front_porch += 1,
            |mode| mode.v_sync_width += 1,
            |mode| mode.v_blank = Some(46),
            |mode| mode.v_border = 1,
            |mode| mode.stereo = StereoMode::FieldSequentialRightFirst,
            |mode| mode.sync = None,
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let changed = with(&tmds(), change);
            assert_eq!(kind(&tmds(), &changed), ChangeKind::Pipeline, "{number}");
        }
    }

    #[test]
    fn how_a_mode_was_declared_or_read_is_no_change() {
        let changes: [fn(&mut VideoMode); 8] = [
            |mode| mode.source = None,
            |mode| mode.y420 = true,
            |mode| mode.ntsc_fractional_refresh = true,
            |mode| mode.type_ix_stereo = Some(TypeIxStereoMode::Stereo),
            |mode| mode.dtd_border_reading = Some(DtdBorderReading::Edid14),
            |mode| {
                mode.interlace_reading = Some(InterlaceReading::Assumed(InterlaceDecoding::Dtd(
                    crate::DtdInterlaceReading::FieldLines,
                )));
            },
            // With the timing stated in full, the rate and formula are not what is sent.
            |mode| mode.refresh_rate = None,
            |mode| mode.cvt_algorithm = Some(CvtAlgorithm::CvtRb),
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let changed = with(&tmds(), change);
            assert_eq!(kind(&tmds(), &changed), ChangeKind::Nothing, "{number}");
        }
    }

    #[test]
    fn a_timing_change_without_a_pixel_clock_is_a_link_change() {
        let unclocked = with(&frl(), |mode| mode.pixel_clock_khz = None);
        assert_eq!(kind(&unclocked, &unclocked.clone()), ChangeKind::Nothing);
        // Gaining or losing the clock.
        assert_eq!(kind(&frl(), &unclocked), ChangeKind::Link);
        // Between two modes without one, by the rate and the formula too.
        for change in [
            (|mode| mode.width += 1) as fn(&mut VideoMode),
            |mode| mode.refresh_rate = None,
            |mode| mode.cvt_algorithm = Some(CvtAlgorithm::CvtRb),
        ] {
            let changed = with(&unclocked, change);
            assert_eq!(kind(&unclocked, &changed), ChangeKind::Link);
        }
    }

    #[test]
    fn a_rate_counts_where_the_blanking_is_not_stated() {
        for unstate in [(|mode| mode.h_blank = None) as fn(&mut VideoMode), |mode| {
            mode.v_blank = None
        }] {
            let partial = with(&tmds(), unstate);
            let changed = with(&partial, |mode| mode.refresh_rate = None);
            assert_eq!(kind(&partial, &changed), ChangeKind::Pipeline);
        }
    }

    #[test]
    fn range_and_colorimetry_are_pipeline_changes() {
        let mut limited = tmds();
        limited.range = SignalRange::Limited;
        assert_eq!(kind(&tmds(), &limited), ChangeKind::Pipeline);
        let wide = tmds().with_colorimetry(SignalColorimetry::Bt2020);
        assert_eq!(kind(&tmds(), &wide), ChangeKind::Pipeline);
    }

    #[test]
    fn a_permitted_refresh_range_changes_the_packets_and_an_enabled_one_the_video() {
        let (narrow, wide) = (VrrRange::new(48, 60), VrrRange::new(40, 60));
        let permitted = tmds().with_vrr(Vrr::Permitted(narrow));
        let enabled = tmds().with_vrr(Vrr::Enabled(narrow));
        assert_eq!(kind(&tmds(), &permitted), ChangeKind::Packets);
        assert_eq!(
            kind(&permitted, &tmds().with_vrr(Vrr::Permitted(wide))),
            ChangeKind::Packets
        );
        assert_eq!(kind(&tmds(), &enabled), ChangeKind::Pipeline);
        assert_eq!(kind(&permitted, &enabled), ChangeKind::Pipeline);
        assert_eq!(
            kind(&enabled, &tmds().with_vrr(Vrr::Enabled(wide))),
            ChangeKind::Pipeline
        );
    }

    #[test]
    fn what_only_the_packets_say_is_a_packet_change() {
        let aspect = with(&tmds(), |mode| {
            mode.picture_aspect = Some(PictureAspect::R4_3)
        });
        assert_eq!(kind(&tmds(), &aspect), ChangeKind::Packets);
        let hdr = tmds().with_transfer(Eotf::Pq);
        assert_eq!(kind(&tmds(), &hdr), ChangeKind::Packets);
        assert_eq!(kind(&tmds(), &tmds().with_allm(true)), ChangeKind::Packets);
    }

    #[test]
    fn another_vic_for_the_same_timing_is_a_packet_change() {
        // VIC 2 and VIC 3 are one timing, at 4:3 and 16:9; neither mode states an aspect.
        let named = |vic| {
            let mut mode = vic_to_mode(vic).unwrap();
            mode.picture_aspect = None;
            tmds().with_mode(mode)
        };
        assert_eq!(kind(&named(2), &named(3)), ChangeKind::Packets);
    }

    #[test]
    fn an_assumed_interlace_reading_is_carried_by_the_same_vic() {
        // VIC 5, 1080i60, as a parser gives it when nothing settles how to read it.
        let stated = tmds().with_mode(vic_to_mode(5).unwrap());
        let assumed = with(&stated, |mode| {
            mode.source = None;
            mode.interlace_reading = Some(InterlaceReading::Assumed(InterlaceDecoding::Dtd(
                crate::DtdInterlaceReading::FieldLines,
            )));
        });
        assert_eq!(kind(&stated, &assumed), ChangeKind::Nothing);
    }

    #[test]
    fn a_part_of_the_timing_is_compared_by_its_value() {
        type Change = fn(&mut VideoMode);
        let pairs: [(Change, Change); 3] = [
            (
                |mode| mode.scan = Scan::Interlaced(FieldRule::SecondFieldLonger),
                |mode| mode.scan = Scan::Interlaced(FieldRule::FieldsEqual),
            ),
            (
                |mode| {
                    mode.sync = Some(SyncDefinition::DigitalSeparate {
                        v_sync_positive: true,
                        h_sync_positive: true,
                    });
                },
                |mode| {
                    mode.sync = Some(SyncDefinition::DigitalSeparate {
                        v_sync_positive: true,
                        h_sync_positive: false,
                    });
                },
            ),
            (
                |mode| mode.stereo = StereoMode::FieldSequentialRightFirst,
                |mode| mode.stereo = StereoMode::FieldSequentialLeftFirst,
            ),
        ];
        for (number, (one, other)) in pairs.into_iter().enumerate() {
            let (one, other) = (with(&tmds(), one), with(&tmds(), other));
            assert_eq!(kind(&one, &other), ChangeKind::Pipeline, "{number}");
        }
    }

    #[test]
    fn both_ends_of_an_enabled_refresh_range_are_compared() {
        let enabled = |min, max| tmds().with_vrr(Vrr::Enabled(VrrRange::new(min, max)));
        for other in [enabled(40, 60), enabled(48, 120)] {
            assert_eq!(kind(&enabled(48, 60), &other), ChangeKind::Pipeline);
        }
    }

    #[test]
    fn the_repetition_compared_is_the_one_that_applies() {
        // VIC 6 is always sent twice.
        let repeated = tmds().with_mode(vic_to_mode(6).unwrap());
        let stated = repeated
            .clone()
            .with_pixel_repetition(PixelRepetition::new(1).unwrap());
        assert_eq!(kind(&repeated, &stated), ChangeKind::Nothing);
    }

    #[test]
    fn a_clock_of_zero_states_none() {
        let zero = with(&frl(), |mode| mode.pixel_clock_khz = Some(0));
        let none = with(&frl(), |mode| mode.pixel_clock_khz = None);
        assert_eq!(kind(&zero, &none), ChangeKind::Nothing);
        let zero = with(&tmds(), |mode| mode.pixel_clock_khz = Some(0));
        let none = with(&tmds(), |mode| mode.pixel_clock_khz = None);
        assert_eq!(kind(&zero, &none), ChangeKind::Nothing);
        for change in [(|mode| mode.width += 1) as fn(&mut VideoMode), |mode| {
            mode.refresh_rate = None
        }] {
            assert_eq!(kind(&zero, &with(&zero, change)), ChangeKind::Link);
        }
    }

    #[test]
    fn of_several_changes_the_furthest_reaching_counts() {
        assert!(ChangeKind::Nothing < ChangeKind::Packets);
        assert!(ChangeKind::Packets < ChangeKind::Pipeline);
        assert!(ChangeKind::Pipeline < ChangeKind::Link);
        let hdr = tmds().with_transfer(Eotf::Pq);
        let hdr_wide = hdr.clone().with_colorimetry(SignalColorimetry::Bt2020);
        assert_eq!(kind(&tmds(), &hdr_wide), ChangeKind::Pipeline);
        let mut deeper = hdr_wide;
        deeper.bit_depth = ColorBitDepth::Depth10;
        assert_eq!(kind(&tmds(), &deeper), ChangeKind::Link);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn the_stored_names_are_pinned() {
        for (kind, stored) in [
            (ChangeKind::Nothing, r#""Nothing""#),
            (ChangeKind::Packets, r#""Packets""#),
            (ChangeKind::Pipeline, r#""Pipeline""#),
            (ChangeKind::Link, r#""Link""#),
        ] {
            assert_eq!(serde_json::to_string(&kind).unwrap(), stored);
            assert_eq!(serde_json::from_str::<ChangeKind>(stored).unwrap(), kind);
        }
    }
}
