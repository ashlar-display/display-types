//! The mode → VIC lookup through its public API: round trips, rates, and one recipe for every
//! caveat and every failure. The expected values are written here by hand, not read from the
//! tables under test. A downstream crate that must build a `VicMatch` or a `NoVic` in its own
//! tests runs the lookup on the mode a recipe here gives.

use display_types::cea861::{
    BorderRule, ClockTolerance, InterlaceRule, NearMiss, NoVic, SourceVicRule, Vic1Fallback,
    VicCaveat, VicCaveats, VicMatchOptions, VicMissing, VicQuery, hdmi_vic_to_mode, mode_to_vic,
    mode_to_vic_with, vic_to_mode,
};
use display_types::{
    FieldRule, ModeSource, PictureAspect, RefreshRate, Scan, StereoMode, SyncDefinition,
    TimingCode, TimingFields, Vic, VideoMode,
};

fn vic(n: u8) -> VideoMode {
    vic_to_mode(n).unwrap()
}

fn bare(n: u8) -> VideoMode {
    let mut mode = vic(n);
    mode.source = None;
    mode
}

fn lookup(mode: &VideoMode) -> display_types::cea861::VicMatch {
    mode_to_vic(mode).unwrap()
}

#[test]
fn every_vic_round_trips_with_itself_carried() {
    let mut held = 0;
    for n in (1..=u8::MAX).filter(|&n| vic_to_mode(n).is_some()) {
        let found = lookup(&vic(n));
        assert_eq!(found.vic, n, "VIC {n}");
        assert!(found.aspect_known, "VIC {n}");
        held += 1;
    }
    assert_eq!(held, 154, "the table holds 154 VICs");
}

#[test]
fn a_bare_timing_is_the_lowest_vic_of_its_group() {
    for n in (1..=u8::MAX).filter(|&n| vic_to_mode(n).is_some()) {
        let mut mode = bare(n);
        mode.picture_aspect = None;
        let found = lookup(&mode);
        assert!(found.vic <= n, "VIC {n} gave {}", found.vic);
        assert!(n == found.vic || Some(n) == found.pair, "VIC {n}");
        assert!(!found.aspect_known, "VIC {n}");
    }
}

#[test]
fn every_hdmi_vic_gives_its_vic() {
    for (k, n) in [(1_u16, 95_u8), (2, 94), (3, 93), (4, 98)] {
        let mode = hdmi_vic_to_mode(u8::try_from(k).unwrap()).unwrap();
        let found = lookup(&mode);
        assert_eq!(
            (found.vic, found.hdmi_vic),
            (n, Some(u8::try_from(k).unwrap()))
        );
        // The HDMI_VIC belongs to the VIC alone: VIC 105 shares 95's timing and has none.
        assert!(found.hdmi_vic.is_some());
    }
    let sixty_four = lookup(&vic(105));
    assert_eq!((sixty_four.vic, sixty_four.hdmi_vic), (105, None));
    assert_eq!(lookup(&vic(16)).hdmi_vic, None);
}

fn at_clock(n: u8, khz: u32) -> VideoMode {
    let mut mode = bare(n);
    mode.pixel_clock_khz = Some(khz);
    mode.refresh_rate = None;
    mode
}

fn at_rate(n: u8, rate: RefreshRate) -> VideoMode {
    let mut mode = bare(n);
    mode.pixel_clock_khz = None;
    mode.refresh_rate = Some(rate);
    mode
}

#[test]
fn both_rates_of_a_vic_by_the_clock_and_by_the_rate() {
    // (VIC, integral clock, fractional clock, integral rate, fractional rate)
    let cases: [(u8, u32, u32, RefreshRate, RefreshRate); 4] = [
        (
            1,
            25_200,
            25_175,
            RefreshRate::integral(60),
            RefreshRate::fractional(60_000, 1001),
        ),
        (
            2,
            27_027,
            27_000,
            RefreshRate::integral(60),
            RefreshRate::fractional(60_000, 1001),
        ),
        (
            16,
            148_500,
            148_352,
            RefreshRate::integral(60),
            RefreshRate::fractional(60_000, 1001),
        ),
        (
            98,
            297_000,
            296_703,
            RefreshRate::integral(24),
            RefreshRate::fractional(24_000, 1001),
        ),
    ];
    for (n, whole_khz, slow_khz, whole, slow) in cases {
        let exact = VicMatchOptions::new().with_clock_tolerance(ClockTolerance::ExactPeriod);
        let query = |mode: &VideoMode| mode_to_vic_with(&VicQuery::new(mode), &exact).unwrap();
        let (a, b) = (
            query(&at_clock(n, whole_khz)),
            query(&at_clock(n, slow_khz)),
        );
        assert_eq!(
            (a.vic, a.fractional),
            (n, Some(false)),
            "VIC {n} integral clock"
        );
        assert_eq!(
            (b.vic, b.fractional),
            (n, Some(true)),
            "VIC {n} fractional clock"
        );
        let (c, d) = (lookup(&at_rate(n, whole)), lookup(&at_rate(n, slow)));
        assert_eq!(
            (c.vic, c.fractional),
            (n, Some(false)),
            "VIC {n} integral rate"
        );
        assert_eq!(
            (d.vic, d.fractional),
            (n, Some(true)),
            "VIC {n} fractional rate"
        );
    }
}

#[test]
fn hdmi_vic_4_and_2_cover_their_slowed_rates_by_setting() {
    let slow4 = at_clock(98, 296_703);
    assert_eq!(lookup(&slow4).hdmi_vic, Some(4), "both rates by default");
    let integer =
        VicMatchOptions::new().with_hdmi_vic_4(display_types::cea861::HdmiVic4Rates::IntegerOnly);
    let found = mode_to_vic_with(&VicQuery::new(&slow4), &integer).unwrap();
    assert_eq!((found.vic, found.hdmi_vic), (98, None));
    // 24 Hz is covered either way.
    let whole = mode_to_vic_with(&VicQuery::new(&at_clock(98, 297_000)), &integer).unwrap();
    assert_eq!(whole.hdmi_vic, Some(4));
    // HDMI_VIC 2 (VIC 94, 25 Hz) covers 24.975 Hz only on request.
    let slow2 = at_clock(94, 296_703);
    assert_eq!(lookup(&slow2).hdmi_vic, None);
    let both =
        VicMatchOptions::new().with_hdmi_vic_2(display_types::cea861::HdmiVic2Rates::BothRates);
    let found = mode_to_vic_with(&VicQuery::new(&slow2), &both).unwrap();
    assert_eq!((found.vic, found.hdmi_vic), (94, Some(2)));
    assert_eq!(lookup(&at_clock(94, 297_000)).hdmi_vic, Some(2));
}

#[test]
fn a_chosen_aspect_picks_the_member() {
    let mode = vic(2);
    let query = VicQuery::new(&mode).with_aspect(PictureAspect::R16_9);
    let found = mode_to_vic_with(&query, &VicMatchOptions::new()).unwrap();
    assert_eq!((found.vic, found.pair), (3, Some(2)));
    assert!(found.caveats().has(VicCaveat::SourceVicDiffers));
}

fn carrying(mut mode: VideoMode, n: u16) -> VideoMode {
    mode.source = Some(ModeSource::Table(TimingCode::Vic(Vic::new(n))));
    mode
}

/// Each caveat and the mode and settings that raise it: the downstream recipes.
fn caveat_recipes() -> Vec<(VicCaveat, VideoMode, VicMatchOptions)> {
    let options = VicMatchOptions::new();
    let mut flipped = vic(16);
    flipped.sync = Some(SyncDefinition::DigitalSeparate {
        v_sync_positive: false,
        h_sync_positive: false,
    });
    let mut no_sync = vic(16);
    no_sync.sync = None;
    let mut interlaced = bare(16);
    interlaced.scan = Scan::Interlaced(FieldRule::SecondFieldLonger);
    // An interlaced mode counts its blanking per field: 22 lines a field is VIC 16's 45.
    interlaced.v_blank = Some(22);
    let mut bordered = vic(16);
    bordered.h_border = 8;
    bordered.h_blank = Some(280 - 16);
    let mut variant = bare(8);
    (variant.v_front_porch, variant.v_blank) = (5, Some(23));
    let mut aspect = bare(2);
    aspect.picture_aspect = Some(PictureAspect::R16_10);
    let mut odd_vic_1 = bare(1);
    odd_vic_1.h_front_porch = 8;
    let mut stereo = vic(16);
    stereo.stereo = StereoMode::FieldSequentialRightFirst;
    let mut disagrees = vic(16);
    disagrees.refresh_rate = Some(RefreshRate::integral(50));
    let mut repeated = bare(6);
    (
        repeated.width,
        repeated.h_front_porch,
        repeated.h_sync_width,
    ) = (720, 19, 62);
    (repeated.h_blank, repeated.pixel_clock_khz) = (Some(138), Some(13_500));
    let mut no_total = vic(16);
    no_total.v_blank = None;
    let mut unchecked = vic(16);
    unchecked.h_front_porch += 1;
    vec![
        (VicCaveat::PolarityDiffers, flipped, options),
        (VicCaveat::PolarityUnchecked, no_sync, options),
        (
            VicCaveat::InterlaceDiffers,
            interlaced,
            options.with_interlace(InterlaceRule::Report),
        ),
        (VicCaveat::BordersAsBlanking, bordered, options),
        (VicCaveat::VerticalVariant, variant, options),
        (VicCaveat::SourceVicDiffers, carrying(vic(16), 4), options),
        (VicCaveat::AspectDiffers, aspect, options),
        (
            VicCaveat::Vic1Fallback,
            odd_vic_1,
            options.with_vic_1_fallback(Vic1Fallback::AnyRoundedRate60),
        ),
        (VicCaveat::StereoIgnored, stereo, options),
        (VicCaveat::RateDisagrees, disagrees, options),
        (VicCaveat::PixelRepetitionImplied, repeated, options),
        (VicCaveat::VerticalTotalUnchecked, no_total, options),
        (
            VicCaveat::TimingUnchecked,
            unchecked,
            options.with_source_vic(SourceVicRule::Trust),
        ),
    ]
}

#[test]
fn every_caveat_is_raised_by_its_recipe() {
    let mut raised = VicCaveats::empty();
    for (caveat, mode, options) in caveat_recipes() {
        let found = mode_to_vic_with(&VicQuery::new(&mode), &options)
            .unwrap_or_else(|err| panic!("{caveat}: {err}"));
        assert!(
            found.caveats().has(caveat),
            "{caveat}: {:?}",
            found.caveats()
        );
        raised |= VicCaveats::from(caveat);
        assert!(!caveat.to_string().is_empty());
    }
    // No caveat the crate defines is without a recipe.
    assert_eq!(raised, VicCaveats::all());
}

#[test]
fn every_failure_is_reached_and_read() {
    let options = VicMatchOptions::new();
    // NotACtaTiming, with the nearest.
    let mut off = bare(16);
    off.h_front_porch += 1;
    let err = mode_to_vic(&off).unwrap_err();
    let NoVic::NotACtaTiming { nearest, .. } = err else {
        panic!("{err:?}");
    };
    assert_eq!(nearest, NearMiss::new(16, TimingFields::H_FRONT_PORCH));
    // Undetermined, with what is missing.
    let mut sparse = bare(16);
    sparse.h_blank = None;
    sparse.h_sync_width = 0;
    assert!(matches!(
        mode_to_vic(&sparse).unwrap_err(),
        NoVic::Undetermined {
            missing: VicMissing::DetailedTiming | VicMissing::Porches,
            ..
        }
    ));
    // SourceVicMismatch: a carried VIC whose timing is nobody's.
    let mut mismatch = carrying(vic(16), 16);
    mismatch.h_front_porch += 1;
    assert!(matches!(
        mode_to_vic(&mismatch).unwrap_err(),
        NoVic::SourceVicMismatch { vic: 16, .. }
    ));
    // AspectMismatch: strict, and an aspect that is neither member's.
    let mut aspect = bare(2);
    aspect.picture_aspect = Some(PictureAspect::R16_10);
    let strict = options.with_aspect_rule(display_types::cea861::AspectRule::Strict);
    assert!(matches!(
        mode_to_vic_with(&VicQuery::new(&aspect), &strict).unwrap_err(),
        NoVic::AspectMismatch { vic: 2, .. }
    ));
    // Rejections the settings make: borders under `Reject`.
    let mut bordered = bare(16);
    bordered.h_border = 8;
    bordered.h_blank = Some(280 - 16);
    let reject = options.with_borders(BorderRule::Reject);
    assert_eq!(
        mode_to_vic_with(&VicQuery::new(&bordered), &reject).unwrap_err(),
        NoVic::BordersRejected
    );
    // The same mode carrying VIC 16 is rejected for its borders, not reported as a VIC 16
    // that differs in no field.
    let bordered = carrying(bordered, 16);
    assert_eq!(
        mode_to_vic_with(&VicQuery::new(&bordered), &reject).unwrap_err(),
        NoVic::BordersRejected
    );
    // Every failure reads.
    for err in [
        mode_to_vic(&off).unwrap_err(),
        mode_to_vic(&mismatch).unwrap_err(),
        mode_to_vic_with(&VicQuery::new(&aspect), &strict).unwrap_err(),
    ] {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn a_trusted_carried_vic_compares_no_rate_so_it_states_none() {
    let mode = carrying(bare(16), 16);
    let trust = VicMatchOptions::new().with_source_vic(SourceVicRule::Trust);
    let found = mode_to_vic_with(&VicQuery::new(&mode), &trust).unwrap();
    assert_eq!(found.vic, 16);
    assert!(found.caveats().has(VicCaveat::TimingUnchecked));
    assert_eq!(found.fractional, None);
    // Checked, the same mode states the rate it matched.
    let checked = mode_to_vic(&mode).unwrap();
    assert_eq!(checked.fractional, Some(false));
}

#[test]
fn leaving_the_scan_flag_out_does_not_make_the_blanking_agree() {
    // VIC 5 (1080i) with its flag changed to progressive: its vertical blanking is still the
    // field's, which is not a progressive frame's.
    let mut mode = bare(5);
    mode.scan = Scan::Progressive;
    for rule in [InterlaceRule::Report, InterlaceRule::Ignore] {
        let options = VicMatchOptions::new().with_interlace(rule);
        let miss = mode_to_vic_with(&VicQuery::new(&mode), &options).unwrap_err();
        let NoVic::NotACtaTiming { nearest, .. } = miss else {
            panic!("{rule:?}: {miss:?}");
        };
        assert_eq!(
            (nearest.vic, nearest.differs),
            (5, TimingFields::V_BLANK),
            "{rule:?}"
        );
    }
}
