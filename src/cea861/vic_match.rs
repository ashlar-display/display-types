//! The mode-to-VIC lookup's engine, built in stages.
//!
//! Private until every setting is honoured: nothing here is exported, so no caller can get a
//! half-implemented rule. Done so far: the geometry comparison against one VIC's table row,
//! and the rate (the VIC's two clocks, the clock window, the rate alone, `RateDisagrees`).

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the lookup that calls these is built in later steps"
    )
)]

use crate::cea861::vic_tolerance::ClockTolerance;
use crate::{RefreshRate, Scan, TimingFields, VideoMode};

/// Whether `mode` carries the detailed timing a comparison needs: its horizontal blanking is
/// known and both sync widths are non-zero.
///
/// `VideoMode` reads 0 for a field it did not decode, and a signal has no zero-width sync
/// pulse, so a zero sync width marks a mode built without its timing; one built with the
/// horizontal half only, or the vertical half only, is not detailed. A `v_blank` of `None`
/// is not "not detailed": the frame total is then unchecked.
pub(crate) fn has_detailed_timing(mode: &VideoMode) -> bool {
    mode.h_blank.is_some() && mode.h_sync_width != 0 && mode.v_sync_width != 0
}

/// The result of comparing a mode's geometry with a VIC's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    /// The compared fields in which the mode differs: width, height, scan (progressive or
    /// interlaced), the horizontal front porch and sync width, the horizontal blanking with
    /// borders counted in (`H_BLANK`), the vertical front porch and sync width, and the
    /// vertical blanking with borders counted in (`V_BLANK`, the frame total less the
    /// height).
    pub differs: TimingFields,
    /// The frame total could not be compared (the mode has no `v_blank`, or an interlaced
    /// field rule that is unknown).
    pub total_unchecked: bool,
}

/// Compares the geometry of `mode` with `vic`, a mode of the VIC table.
///
/// The width and height are compared without borders and the blanking with them, so a mode's
/// borders count as blanking: the horizontal blanking is `h_blank + 2 × h_border` and the
/// vertical blanking is [`frame_total_lines`][VideoMode::frame_total_lines] less the height.
/// Taking the blanking and not the totals keeps the size and the blanking apart: a mode that
/// differs in width alone differs in `WIDTH` alone. A match needs every field equal, which is
/// the totals being equal too. The frame total carries the field rule, so VIC 20 (1125
/// lines) and VIC 39 (1250 lines) stay apart. The rate and the pixel clock are not compared
/// here.
///
/// A `mode` without `h_blank` differs in `H_BLANK`: the caller checks
/// [`has_detailed_timing`] first.
pub(crate) fn compare_geometry(mode: &VideoMode, vic: &VideoMode) -> Geometry {
    let mut differs = TimingFields::empty();
    differs.set(TimingFields::WIDTH, mode.width != vic.width);
    differs.set(TimingFields::HEIGHT, mode.height != vic.height);
    differs.set(
        TimingFields::SCAN,
        matches!(mode.scan, Scan::Progressive) != matches!(vic.scan, Scan::Progressive),
    );
    differs.set(
        TimingFields::H_FRONT_PORCH,
        mode.h_front_porch != vic.h_front_porch,
    );
    differs.set(
        TimingFields::H_SYNC_WIDTH,
        mode.h_sync_width != vic.h_sync_width,
    );
    differs.set(
        TimingFields::H_BLANK,
        horizontal_blanking(mode) != horizontal_blanking(vic),
    );
    differs.set(
        TimingFields::V_FRONT_PORCH,
        mode.v_front_porch != vic.v_front_porch,
    );
    differs.set(
        TimingFields::V_SYNC_WIDTH,
        mode.v_sync_width != vic.v_sync_width,
    );
    let total_unchecked = mode.frame_total_lines().is_none();
    if !total_unchecked {
        differs.set(
            TimingFields::V_BLANK,
            vertical_blanking(mode) != vertical_blanking(vic),
        );
    }
    Geometry {
        differs,
        total_unchecked,
    }
}

/// The horizontal blanking with both borders counted in, or `None` when it is not known.
fn horizontal_blanking(mode: &VideoMode) -> Option<u32> {
    let blank = u32::from(mode.h_blank?);
    Some(blank + 2 * u32::from(mode.h_border))
}

/// The vertical blanking with the borders counted in: the frame total less the height, or
/// `None` when the frame total is not known.
fn vertical_blanking(mode: &VideoMode) -> Option<u32> {
    Some(mode.frame_total_lines()? - u32::from(mode.height))
}

/// How far a stated `refresh_rate` may be from the rate a clock matched before the match
/// carries `RateDisagrees`: 0.5%, in parts per million. Its own constant, not the
/// `clock_tolerance`, so a caller who asks for an exact clock is not warned about a rounded
/// rate (60 stated for a 59.94 Hz clock). Chosen: the figure the two tolerance-based
/// implementations share.
pub(crate) const RATE_DISAGREES_PPM: u32 = 5_000;

/// A VIC's two clocks and rates.
///
/// Every VIC has an integral rate, the one it names (60 for VIC 1), and when that rate is a
/// multiple of 6 a ×1000/1001 rate (60000/1001), each with its clock. The table holds the
/// 59.94 Hz clock for the 240- and 480-line VICs and the 60 Hz clock for the others, and the
/// other is the table's ×1001/1000 or ×1000/1001, rounded to the nearest kHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VicRates {
    /// The integral rate in hertz (the rate the VIC names).
    pub integral_hz: u32,
    /// The clock of the integral rate, in kHz.
    pub integral_khz: u32,
    /// The clock of the ×1000/1001 rate, in kHz; `None` for a VIC whose rate is not a
    /// multiple of 6.
    pub fractional_khz: Option<u32>,
}

impl VicRates {
    /// The rates of a mode of the VIC table, or `None` for a mode with no pixel clock or no
    /// whole-hertz rate (a table mode always has both).
    pub(crate) fn of(vic: &VideoMode) -> Option<Self> {
        let clock = vic.pixel_clock_khz?;
        let rate = vic.refresh_rate?;
        if rate.denom() != 1 {
            return None;
        }
        let integral_hz = rate.numer();
        if integral_hz % 6 != 0 {
            return Some(Self {
                integral_hz,
                integral_khz: clock,
                fractional_khz: None,
            });
        }
        let scaled = |numer: u64, denom: u64| {
            // Rounded to the nearest kHz, halves up.
            u32::try_from((u64::from(clock) * numer + denom / 2) / denom).ok()
        };
        let (integral_khz, fractional_khz) = if vic.height == 240 || vic.height == 480 {
            (scaled(1001, 1000)?, clock)
        } else {
            (clock, scaled(1000, 1001)?)
        };
        Some(Self {
            integral_hz,
            integral_khz,
            fractional_khz: Some(fractional_khz),
        })
    }

    /// Whether the VIC has a ×1000/1001 rate.
    pub(crate) const fn has_fractional(&self) -> bool {
        self.fractional_khz.is_some()
    }

    /// The integral rate.
    pub(crate) fn integral_rate(&self) -> RefreshRate {
        RefreshRate::integral(self.integral_hz)
    }

    /// The ×1000/1001 rate, for a VIC that has one.
    pub(crate) fn fractional_rate(&self) -> Option<RefreshRate> {
        self.has_fractional()
            .then(|| RefreshRate::fractional(self.integral_hz * 1000, 1001))
    }
}

/// Whether `mode_khz` is inside `tolerance` of the VIC clock `vic_khz`, bounds included.
///
/// `RoundedRate` compares no clock and is not decided here.
fn clock_within(mode_khz: u32, vic_khz: u32, tolerance: ClockTolerance) -> bool {
    let apart = u64::from(mode_khz.abs_diff(vic_khz));
    let relative = |ppm: u32| apart * 1_000_000 <= u64::from(vic_khz) * u64::from(ppm);
    match tolerance {
        ClockTolerance::RelativePpm(ppm) => relative(ppm.get()),
        ClockTolerance::AbsoluteKhz(khz) => apart <= u64::from(khz.get()),
        ClockTolerance::Either { khz, ppm } => apart <= u64::from(khz.get()) || relative(ppm.get()),
        // Linux's match: the periods in whole picoseconds are equal.
        ClockTolerance::ExactPeriod => picoseconds(mode_khz) == picoseconds(vic_khz),
        ClockTolerance::RoundedRate => false,
    }
}

/// The period of a clock in whole picoseconds, `1 000 000 000 / kHz`; a clock of 0 has none.
fn picoseconds(khz: u32) -> Option<u32> {
    1_000_000_000u32.checked_div(khz)
}

/// Which of the VIC's rates a mode's pixel clock matches: `Some(false)` the integral,
/// `Some(true)` the ×1000/1001, `None` neither.
///
/// The clock must be within the tolerance of either clock, bounds included. The windows are
/// 0.1% apart, so under the default tolerance they overlap: the nearer clock decides, the
/// integral one when they are equally near. A clock of 0 is no clock and matches nothing.
pub(crate) fn match_clock(
    mode_khz: u32,
    rates: &VicRates,
    tolerance: ClockTolerance,
) -> Option<bool> {
    if mode_khz == 0 {
        return None;
    }
    let integral = clock_within(mode_khz, rates.integral_khz, tolerance);
    let fractional = rates
        .fractional_khz
        .filter(|&khz| clock_within(mode_khz, khz, tolerance));
    match (integral, fractional) {
        (false, None) => None,
        (true, None) => Some(false),
        (false, Some(_)) => Some(true),
        (true, Some(fractional_khz)) => {
            let to_integral = mode_khz.abs_diff(rates.integral_khz);
            let to_fractional = mode_khz.abs_diff(fractional_khz);
            Some(to_fractional < to_integral)
        }
    }
}

/// Whether two rates are equal as fractions.
fn same_rate(a: RefreshRate, b: RefreshRate) -> bool {
    u64::from(a.numer()) * u64::from(b.denom()) == u64::from(b.numer()) * u64::from(a.denom())
}

/// Which of the VIC's rates a mode's stated rate equals exactly, for a mode without a clock:
/// `Some(false)` the integral, `Some(true)` the ×1000/1001, `None` neither. Every VIC is
/// compared at its nominal rates, whichever clock the table holds.
pub(crate) fn match_rate(stated: RefreshRate, rates: &VicRates) -> Option<bool> {
    if same_rate(stated, rates.integral_rate()) {
        Some(false)
    } else if rates
        .fractional_rate()
        .is_some_and(|r| same_rate(stated, r))
    {
        Some(true)
    } else {
        None
    }
}

/// `ClockTolerance::RoundedRate`: the stated rate rounded to whole hertz must equal the VIC's
/// integral rate; no clock is read. Returns which rate is nearer, as the clock rule does:
/// `Some(true)` for the ×1000/1001 rate (the integral one when equally near).
pub(crate) fn match_rounded_rate(stated: RefreshRate, rates: &VicRates) -> Option<bool> {
    if stated.rounded_hz() != rates.integral_hz {
        return None;
    }
    let Some(fractional) = rates.fractional_rate() else {
        return Some(false);
    };
    // Compare |stated − integral| with |stated − fractional| as fractions over one
    // denominator, in u128.
    let (sn, sd) = (u128::from(stated.numer()), u128::from(stated.denom()));
    let (fn_, fd) = (
        u128::from(fractional.numer()),
        u128::from(fractional.denom()),
    );
    let integral = u128::from(rates.integral_hz);
    // |sn/sd − integral| · sd · fd  and  |sn/sd − fn/fd| · sd · fd
    let to_integral = (sn * fd).abs_diff(integral * sd * fd);
    let to_fractional = (sn * fd).abs_diff(fn_ * sd);
    Some(to_fractional < to_integral)
}

/// Whether a stated rate is more than [`RATE_DISAGREES_PPM`] from the rate a clock matched.
pub(crate) fn rate_disagrees(stated: RefreshRate, matched: RefreshRate) -> bool {
    // |s − m| / m > ppm / 10^6, with s = sn/sd and m = mn/md.
    let (sn, sd) = (u128::from(stated.numer()), u128::from(stated.denom()));
    let (mn, md) = (u128::from(matched.numer()), u128::from(matched.denom()));
    let apart = (sn * md).abs_diff(mn * sd);
    apart * 1_000_000 > u128::from(RATE_DISAGREES_PPM) * mn * sd
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldRule;
    use crate::cea861::vic_to_mode;

    fn vic(n: u8) -> VideoMode {
        vic_to_mode(n).unwrap()
    }

    #[test]
    fn a_table_mode_has_no_difference_from_itself_and_a_detailed_timing() {
        for n in (0..=u8::MAX).filter(|&n| vic_to_mode(n).is_some()) {
            let mode = vic(n);
            assert!(has_detailed_timing(&mode), "VIC {n}");
            let geometry = compare_geometry(&mode, &mode);
            assert_eq!(geometry.differs, TimingFields::empty(), "VIC {n}");
            assert!(!geometry.total_unchecked, "VIC {n}");
        }
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn each_field_moved_is_reported_alone() {
        let table = vic(16);
        let cases: [(&str, fn(&mut VideoMode), TimingFields); 8] = [
            ("width", |m| m.width += 1, TimingFields::WIDTH),
            ("height", |m| m.height += 1, TimingFields::HEIGHT),
            (
                "h front porch",
                |m| m.h_front_porch += 1,
                TimingFields::H_FRONT_PORCH,
            ),
            (
                "h sync width",
                |m| m.h_sync_width += 1,
                TimingFields::H_SYNC_WIDTH,
            ),
            (
                "line total",
                |m| m.h_blank = Some(281),
                TimingFields::H_BLANK,
            ),
            (
                "v front porch",
                |m| m.v_front_porch += 1,
                TimingFields::V_FRONT_PORCH,
            ),
            (
                "v sync width",
                |m| m.v_sync_width += 1,
                TimingFields::V_SYNC_WIDTH,
            ),
            (
                "frame total",
                |m| m.v_blank = Some(46),
                TimingFields::V_BLANK,
            ),
        ];
        for (name, change, flag) in cases {
            let mut mode = table.clone();
            change(&mut mode);
            assert_eq!(compare_geometry(&mode, &table).differs, flag, "{name}");
        }
    }

    #[test]
    fn interlaced_against_progressive_is_the_scan_flag() {
        // VIC 5 is 1920×1080i60; VIC 16 is 1080p60.
        let geometry = compare_geometry(&vic(5), &vic(16));
        assert!(geometry.differs.contains(TimingFields::SCAN));
    }

    #[test]
    fn the_field_rule_is_compared_through_the_frame_total() {
        // VIC 20 is 1080i50 with 1125 lines (the second field longer); the same blanking
        // with equal fields makes 1124 lines, which is not VIC 20's.
        let table = vic(20);
        let mut equal_fields = table.clone();
        equal_fields.scan = Scan::Interlaced(FieldRule::FieldsEqual);
        let geometry = compare_geometry(&equal_fields, &table);
        assert_eq!(geometry.differs, TimingFields::V_BLANK);
        assert!(!geometry.total_unchecked);
    }

    #[test]
    fn an_unknown_frame_total_is_unchecked_and_not_a_difference() {
        let table = vic(16);
        let mut no_total = table.clone();
        no_total.v_blank = None;
        let geometry = compare_geometry(&no_total, &table);
        assert_eq!(geometry.differs, TimingFields::empty());
        assert!(geometry.total_unchecked);

        let mut unknown_rule = vic(5);
        unknown_rule.scan = Scan::Interlaced(FieldRule::Unknown);
        let geometry = compare_geometry(&unknown_rule, &vic(5));
        assert_eq!(geometry.differs, TimingFields::empty());
        assert!(geometry.total_unchecked);
    }

    #[test]
    fn borders_count_as_blanking_in_the_totals_and_not_in_the_size() {
        // VIC 16's totals with 8 columns and 4 lines of border per side taken out of the
        // blanking: the size and the totals are unchanged, so nothing differs.
        let table = vic(16);
        let mut bordered = table.clone();
        bordered.h_border = 8;
        bordered.h_blank = Some(280 - 16);
        bordered.v_border = 4;
        bordered.v_blank = Some(45 - 8);
        assert_eq!(
            compare_geometry(&bordered, &table).differs,
            TimingFields::empty()
        );

        // The same borders added on top of the blanking make both totals larger.
        let mut grown = bordered.clone();
        grown.h_blank = Some(280);
        grown.v_blank = Some(45);
        assert_eq!(
            compare_geometry(&grown, &table).differs,
            TimingFields::H_BLANK | TimingFields::V_BLANK
        );
    }

    #[test]
    fn a_mode_without_its_timing_is_not_detailed() {
        let bare = VideoMode::new(1920, 1080, 60_u16, false);
        assert!(!has_detailed_timing(&bare));
        let mut horizontal_only = vic(16);
        horizontal_only.v_sync_width = 0;
        assert!(!has_detailed_timing(&horizontal_only));
        let mut vertical_only = vic(16);
        vertical_only.h_sync_width = 0;
        assert!(!has_detailed_timing(&vertical_only));
        let mut no_h_blank = vic(16);
        no_h_blank.h_blank = None;
        assert!(!has_detailed_timing(&no_h_blank));
        // No v_blank is still detailed: the frame total is unchecked, not the timing absent.
        let mut no_v_blank = vic(16);
        no_v_blank.v_blank = None;
        assert!(has_detailed_timing(&no_v_blank));
    }

    use crate::cea861::vic_tolerance::{ToleranceKhz, TolerancePpm};

    fn rates(n: u8) -> VicRates {
        VicRates::of(&vic(n)).unwrap()
    }

    fn rate(numer: u32, denom: u32) -> RefreshRate {
        RefreshRate::fractional(numer, denom)
    }

    #[test]
    fn a_vic_has_the_clocks_of_its_integral_and_its_fractional_rate() {
        // (VIC, integral hertz, integral clock, fractional clock), by hand: the 480- and
        // 240-line VICs are stored at 59.94 Hz, the others at 60 Hz.
        let table: [(u8, u32, u32, Option<u32>); 7] = [
            (1, 60, 25_200, Some(25_175)),
            (2, 60, 27_027, Some(27_000)),
            (4, 60, 74_250, Some(74_176)),
            (8, 60, 27_027, Some(27_000)),
            (16, 60, 148_500, Some(148_352)),
            (98, 24, 297_000, Some(296_703)),
            // 50 Hz is not a multiple of 6, so VIC 23 (288 lines) has one rate and one clock.
            (23, 50, 27_000, None),
        ];
        for (n, hz, integral, fractional) in table {
            let r = rates(n);
            assert_eq!(
                (r.integral_hz, r.integral_khz, r.fractional_khz),
                (hz, integral, fractional),
                "VIC {n}"
            );
            assert_eq!(r.has_fractional(), fractional.is_some());
        }
        assert_eq!(rates(16).fractional_rate(), Some(rate(60_000, 1001)));
        assert_eq!(rates(23).fractional_rate(), None);
    }

    #[test]
    fn the_default_window_takes_either_clock_and_the_nearer_decides() {
        let tolerance = ClockTolerance::default();
        let r = rates(16);
        assert_eq!(match_clock(148_500, &r, tolerance), Some(false));
        assert_eq!(match_clock(148_352, &r, tolerance), Some(true));
        // 148 400 is nearer the fractional clock; the midpoint is a tie, and the integral wins.
        assert_eq!(match_clock(148_400, &r, tolerance), Some(true));
        assert_eq!(match_clock(148_426, &r, tolerance), Some(false));
        // ±0.5% of 148 500 is 742.5 kHz, bounds included.
        assert_eq!(match_clock(149_242, &r, tolerance), Some(false));
        assert_eq!(match_clock(149_243, &r, tolerance), None);
        assert_eq!(match_clock(150_000, &r, tolerance), None);
        // A clock of 0 is no clock.
        assert_eq!(match_clock(0, &r, tolerance), None);
        // A VIC without a fractional rate has the one window.
        assert_eq!(match_clock(27_000, &rates(23), tolerance), Some(false));
        assert_eq!(match_clock(27_027, &rates(23), tolerance), Some(false));
    }

    #[test]
    fn the_other_tolerances_read_the_clock_their_own_way() {
        let r = rates(16);
        let khz = ClockTolerance::AbsoluteKhz(ToleranceKhz::new(5).unwrap());
        assert_eq!(match_clock(148_505, &r, khz), Some(false));
        assert_eq!(match_clock(148_506, &r, khz), None);
        assert_eq!(match_clock(148_357, &r, khz), Some(true));
        assert_eq!(match_clock(148_358, &r, khz), None);

        let either = ClockTolerance::Either {
            khz: ToleranceKhz::new(5).unwrap(),
            ppm: TolerancePpm::new(1_000).unwrap(),
        };
        // 1000 ppm of 148 500 is 148.5 kHz; 5 kHz is narrower, so the ppm decides.
        assert_eq!(match_clock(148_648, &r, either), Some(false));
        assert_eq!(match_clock(148_649, &r, either), None);
        // 25 175 at 1000 ppm is 25.2 kHz; the absolute 5 is narrower again.
        assert_eq!(match_clock(25_200, &rates(1), either), Some(false));

        // Linux: equal periods in whole picoseconds, so 148 499 kHz (6734 ps) is VIC 16's.
        let exact = ClockTolerance::ExactPeriod;
        assert_eq!(match_clock(148_500, &r, exact), Some(false));
        assert_eq!(match_clock(148_499, &r, exact), Some(false));
        assert_eq!(match_clock(148_501, &r, exact), None);

        // NVIDIA compares no clock.
        assert_eq!(match_clock(148_500, &r, ClockTolerance::RoundedRate), None);
    }

    #[test]
    fn a_mode_without_a_clock_matches_a_nominal_rate_exactly() {
        for n in [1_u8, 16, 98, 8] {
            let r = rates(n);
            let hz = r.integral_hz;
            assert_eq!(match_rate(rate(hz, 1), &r), Some(false), "VIC {n}");
            assert_eq!(match_rate(rate(hz * 1000, 1001), &r), Some(true), "VIC {n}");
            assert_eq!(match_rate(rate(hz * 1000 + 1, 1000), &r), None, "VIC {n}");
        }
        // The same fraction in other terms is the same rate.
        assert_eq!(match_rate(rate(120_000, 2002), &rates(16)), Some(true));
        // VIC 23 is 50 Hz and has no fractional rate.
        assert_eq!(match_rate(rate(50, 1), &rates(23)), Some(false));
        assert_eq!(match_rate(rate(50_000, 1001), &rates(23)), None);
    }

    #[test]
    fn rounded_rate_matches_the_whole_hertz_and_picks_the_nearer_rate() {
        let r16 = rates(16);
        assert_eq!(match_rounded_rate(rate(60, 1), &r16), Some(false));
        assert_eq!(match_rounded_rate(rate(60_000, 1001), &r16), Some(true));
        assert_eq!(match_rounded_rate(rate(59, 1), &r16), None);
        assert_eq!(match_rounded_rate(rate(61, 1), &r16), None);
        // VIC 8: 60.054 Hz (262 lines at 27 MHz) and 59.826 Hz (263 lines) both round to 60.
        let r8 = rates(8);
        assert_eq!(match_rounded_rate(rate(60_054, 1000), &r8), Some(false));
        assert_eq!(match_rounded_rate(rate(59_826, 1000), &r8), Some(true));
        assert_eq!(match_rounded_rate(rate(50, 1), &rates(23)), Some(false));
    }

    #[test]
    fn a_stated_rate_disagrees_when_more_than_half_a_percent_from_the_matched_one() {
        let sixty = rate(60, 1);
        let ntsc = rate(60_000, 1001);
        assert!(rate_disagrees(rate(50, 1), sixty));
        assert!(
            !rate_disagrees(sixty, ntsc),
            "60 stated for a 59.94 Hz clock"
        );
        assert!(!rate_disagrees(ntsc, sixty));
        // 0.5% of 60 is 0.3: exactly on the bound is not more than it.
        assert!(!rate_disagrees(rate(5_970, 100), sixty));
        assert!(rate_disagrees(rate(5_969, 100), sixty));
        // VIC 8's stated 60.054 and 59.826 do not disagree; VIC 23's 49.761 (0.478%) does not.
        assert!(!rate_disagrees(rate(60_054, 1000), sixty));
        assert!(!rate_disagrees(rate(59_826, 1000), sixty));
        assert!(!rate_disagrees(rate(49_761, 1000), rate(50, 1)));
        assert!(rate_disagrees(rate(49_700, 1000), rate(50, 1)));
    }

    #[test]
    fn the_window_arithmetic_cannot_overflow() {
        let widest = ClockTolerance::Either {
            khz: ToleranceKhz::new(crate::cea861::vic_tolerance::MAX_TOLERANCE_KHZ).unwrap(),
            ppm: TolerancePpm::new(crate::cea861::vic_tolerance::MAX_TOLERANCE_PPM).unwrap(),
        };
        let ppm_only = ClockTolerance::RelativePpm(
            TolerancePpm::new(crate::cea861::vic_tolerance::MAX_TOLERANCE_PPM).unwrap(),
        );
        // The largest clock against the largest ppm, for the smallest and the largest VIC
        // clock: in u64 it neither overflows nor panics, and a window just under the whole
        // clock does not reach a clock far above it.
        for n in [1_u8, 217] {
            let r = rates(n);
            assert_eq!(match_clock(u32::MAX, &r, ppm_only), None, "VIC {n}");
            assert_eq!(match_clock(u32::MAX, &r, widest), None, "VIC {n}");
        }
        // 999 999 ppm of 148 352 is 148 351.85: a clock of 1 kHz is just inside the
        // fractional window (the widest window the type allows), and nearer it than the other.
        assert_eq!(match_clock(1, &rates(16), ppm_only), Some(true));
    }
}
