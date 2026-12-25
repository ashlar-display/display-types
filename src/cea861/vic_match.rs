//! The mode-to-VIC lookup's engine.
//!
//! Private: the public entry points are `mode_to_vic` and `mode_to_vic_with` (in
//! `vic_lookup`), which call [`lookup`]. The engine holds the geometry comparison against one
//! VIC's table row, the rate (the VIC's two clocks, the clock window, the rate alone,
//! `RateDisagrees`), the timing search (the lowest VIC whose geometry and rate match, under
//! the interlace, border and polarity settings, with the vertical variants, pixel repetition
//! and VIC 1's fallback), the near-miss pass, the carried-VIC rules, the pair and aspect
//! member, and the assembly of the `VicMatch`.

use crate::cea861::vic_lookup::{
    NearMiss, NoVic, VicCaveat, VicCaveats, VicMatch, VicMissing, VicQuery,
};
use crate::cea861::vic_options::{
    AspectRule, BorderRule, HdmiVic2Rates, HdmiVic4Rates, InterlaceRule, PolarityRule,
    RepetitionRule, SourceVicRule, VerticalVariants, Vic1Fallback, VicMatchOptions,
};
use crate::cea861::vic_tolerance::ClockTolerance;
use crate::cea861::{hdmi_vic_to_vic, vic_to_mode};
use crate::{
    ExactTiming, InterlaceReading, ModeMatchExt, PictureAspect, RefreshRate, Scan, StereoMode,
    SyncDefinition, TimingFields, TypeIxStereoMode, VideoMode,
};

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

/// A rate that is a multiple of this many hertz has a ×1000/1001 rate in the table: 24, 30,
/// 60, 120 and 240 do, 25, 50 and 100 do not.
const FRACTIONAL_RATE_STEP_HZ: u32 = 6;

/// The heights of the table's two 480i/576i-era 59.94 Hz families (240 and 480 lines) whose
/// stored clock is the ×1000/1001 one, where every other VIC stores the integral one.
const FRACTIONAL_CLOCK_HEIGHTS: [u16; 2] = [240, 480];

/// The widths at which the table holds a pixel-repeated format: the 720-wide format twice
/// and four times.
const REPEATED_WIDTHS: [u16; 2] = [1440, 2880];

/// The HDMI_VIC codes of 4096 × 2160 at 24 Hz and 3840 × 2160 at 25 Hz: the two whose rate
/// the settings `hdmi_vic_4` and `hdmi_vic_2` decide.
const HDMI_VIC_4: u8 = 4;
const HDMI_VIC_2: u8 = 2;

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
        if integral_hz % FRACTIONAL_RATE_STEP_HZ != 0 {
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
        let (integral_khz, fractional_khz) = if FRACTIONAL_CLOCK_HEIGHTS.contains(&vic.height) {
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

/// Why the timing search found no VIC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimingMiss {
    /// The mode lacks what a match needs.
    Undetermined(VicMissing),
    /// No VIC has this timing.
    NoMatch,
    /// The mode has borders and the setting rejects them: nothing was compared.
    BordersRejected,
}

/// The VIC a mode's timing matched, and what the match could not check or found to differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TimingHit {
    /// The lowest VIC with the mode's timing (a pair shares its timing: the lower member).
    pub vic: u8,
    /// Whether the mode matched the VIC's ×1000/1001 rate.
    pub fractional: bool,
    /// The caveats the search raised.
    pub caveats: VicCaveats,
}

/// Whether the mode is a stereo timing: `stereo` set, or `type_ix_stereo` `Stereo`.
/// `MonoOrStereoByUser` can be used as mono, and `Mono` and `Reserved` are not stereo.
fn is_stereo(mode: &VideoMode) -> bool {
    mode.stereo != StereoMode::None || mode.type_ix_stereo == Some(TypeIxStereoMode::Stereo)
}

/// What the mode has of a timing, for the `Undetermined` reason when it is not detailed:
/// `Porches` when it has any blanking or sync, `DetailedTiming` when it has none.
fn missing_timing(mode: &VideoMode) -> VicMissing {
    let any = mode.h_blank.is_some()
        || mode.v_blank.is_some()
        || mode.h_sync_width != 0
        || mode.v_sync_width != 0
        || mode.sync.is_some();
    if any {
        VicMissing::Porches
    } else {
        VicMissing::DetailedTiming
    }
}

/// Which of the VIC's rates the mode matches and whether the clock decided it:
/// `Some((fractional, by_clock))`, or `None` for no match. The mode has a rate or a clock.
fn match_rates(
    mode: &VideoMode,
    clock: Option<u32>,
    rates: &VicRates,
    tolerance: ClockTolerance,
) -> Option<(bool, bool)> {
    match (tolerance, clock, mode.refresh_rate) {
        (ClockTolerance::RoundedRate, _, Some(stated)) => {
            match_rounded_rate(stated, rates).map(|f| (f, false))
        }
        (ClockTolerance::RoundedRate, _, None) => None,
        (_, Some(khz), _) => match_clock(khz, rates, tolerance).map(|f| (f, true)),
        (_, None, Some(stated)) => match_rate(stated, rates).map(|f| (f, false)),
        (_, None, None) => None,
    }
}

/// The sync polarity of a mode and of a VIC compared: `Some(true)` when they differ,
/// `Some(false)` when they agree, `None` when the mode's cannot be compared (no `sync`, or
/// composite or analog sync, which has no vertical polarity).
fn polarity_differs(mode: &VideoMode, vic: &VideoMode) -> Option<bool> {
    let theirs = |m: &VideoMode| match m.sync {
        Some(SyncDefinition::DigitalSeparate {
            v_sync_positive,
            h_sync_positive,
        }) => Some((v_sync_positive, h_sync_positive)),
        _ => None,
    };
    Some(theirs(mode)? != theirs(vic)?)
}

/// The vertical rows (front porch, vertical blanking) VIC `n` accepts under `rule`, or `None`
/// for a VIC with one vertical timing (the table's).
///
/// Eight VICs have more than one: 8, 9, 12 and 13 (240 lines) and 23, 24, 27 and 28 (288
/// lines). The table holds the shortest row, front porch 4 and 262 lines for the first four
/// and front porch 2 and 312 lines for the others, as Linux's, libdisplay-info's and
/// edid-decode's tables do. A variant adds lines to the front porch (Linux moves the sync
/// start and the total, not the back porch): front porch 5 and 263 lines for the first
/// four; 3 and 313, and 4 and 314, for the others (Linux `4dce97c6c265`,
/// `drivers/gpu/drm/drm_edid.c` `cea_mode_alternate_timings`; Xilinx lists the same).
/// - `AnyFrontPorch`: the table's row and every variant (Linux).
/// - `LongestFrontPorch`: the longest only, 5/263 and 4/314 (the Tegra kernel
///   `ea4853708c52`, `drivers/video/fbdev/core/modedb.c`, compared exactly).
/// - `NvidiaRows`: NVIDIA's own rows, which keep one variant of each (open-gpu-kernel-modules
///   `a4b95f6a2db0`, `src/common/modeset/timing/nvt_edidext_861.c:64`–`:84`): VICs 8 and 9 at
///   front porch 4 and 263 lines (the extra line in the back porch, a row no other source
///   has), 12 and 13 at 5 and 263, and 23, 24, 27 and 28 at 2 and 312.
fn vertical_rows(n: u8, rule: VerticalVariants) -> Option<&'static [(u16, u16)]> {
    match (n, rule) {
        (8 | 9 | 12 | 13, VerticalVariants::AnyFrontPorch) => Some(&[(4, 22), (5, 23)]),
        (8 | 9 | 12 | 13, VerticalVariants::LongestFrontPorch) => Some(&[(5, 23)]),
        (8 | 9, VerticalVariants::NvidiaRows) => Some(&[(4, 23)]),
        (12 | 13, VerticalVariants::NvidiaRows) => Some(&[(5, 23)]),
        (23 | 24 | 27 | 28, VerticalVariants::AnyFrontPorch) => Some(&[(2, 24), (3, 25), (4, 26)]),
        (23 | 24 | 27 | 28, VerticalVariants::LongestFrontPorch) => Some(&[(4, 26)]),
        (23 | 24 | 27 | 28, VerticalVariants::NvidiaRows) => Some(&[(2, 24)]),
        _ => None,
    }
}

/// The width of the unrepeated form of a pixel-repeated VIC: every one of them repeats the
/// 720-wide standard-definition format, the table's 1440 wide twice and its 2880 wide four
/// times (Linux's table holds them at 720 wide with a double-clock flag, `drm_edid.c:842`).
const UNREPEATED_WIDTH: u16 = 720;

/// The unrepeated form of a pixel-repeated VIC, if `width` is the unrepeated width, or `None`.
///
/// A VIC the table holds at 1440 or 2880 wide is a pixel-repeated format: the same picture
/// with each pixel sent two or four times. Its unrepeated form is the VIC's timing with the
/// width and every horizontal quantity (front porch, sync width, blanking) and the pixel
/// clock divided by a whole factor `f`, 2 or 4 (VIC 6's 720 at 13.5 MHz), the vertical
/// timing, scan and rate unchanged. `None` when `width` is not 720, the VIC is not repeated,
/// or a horizontal quantity does not divide. A form at another width (a 2880-wide VIC halved
/// to 1440) is not an unrepeated form: it would equal a 1440-wide VIC's own timing.
fn unrepeated_form(vic: &VideoMode, width: u16) -> Option<VideoMode> {
    if !REPEATED_WIDTHS.contains(&vic.width) || width != UNREPEATED_WIDTH {
        return None;
    }
    let factor = vic.width / width;
    let (front, sync, blank) = (vic.h_front_porch, vic.h_sync_width, vic.h_blank?);
    if front % factor != 0 || sync % factor != 0 || blank % factor != 0 {
        return None;
    }
    let clock = vic.pixel_clock_khz?;
    let factor32 = u32::from(factor);
    let mut form = vic.clone();
    form.width = width;
    form.h_front_porch = front / factor;
    form.h_sync_width = sync / factor;
    form.h_blank = Some(blank / factor);
    // Rounded to the nearest kHz, halves up.
    form.pixel_clock_khz = Some((clock + factor32 / 2) / factor32);
    Some(form)
}

/// `Vic1Fallback::AnyRoundedRate60`, NVIDIA's behaviour: any 640×480 progressive timing whose
/// rate rounds to 60 Hz is VIC 1, whatever its porches (open-gpu-kernel-modules
/// `a4b95f6a2db0`, `src/common/modeset/timing/nvt_edidext_861.c:2348`–`:2355`). The match
/// carries `Vic1Fallback`.
fn vic_1_fallback(mode: &VideoMode) -> Option<TimingHit> {
    if mode.width != 640 || mode.height != 480 || mode.scan != Scan::Progressive {
        return None;
    }
    let stated = mode.refresh_rate?;
    let rates = VicRates::of(&vic_to_mode(1)?)?;
    // The rate rounds to 60; which of VIC 1's two rates it is nearer says `fractional`.
    let fractional = match_rounded_rate(stated, &rates)?;
    Some(TimingHit {
        vic: 1,
        fractional,
        caveats: VicCaveat::Vic1Fallback.flag(),
    })
}

/// The compared fields in which `mode` differs from `vic`: the geometry, the rate, and the
/// sync polarity under `PolarityRule::Reject`.
///
/// A field the settings do not compare is not counted: the interlace under `Report` and
/// `Ignore` (a difference there is not a reason for a miss), the frame total when unknown,
/// borders (they count as blanking), and a polarity that cannot be compared. The rate is
/// `rate_flag`, `PIXEL_CLOCK` when the clock is compared and `REFRESH_RATE` otherwise.
fn differing_fields(
    mode: &VideoMode,
    vic: &VideoMode,
    options: &VicMatchOptions,
    clock: Option<u32>,
    rate_flag: TimingFields,
) -> TimingFields {
    let mut differs = compare_geometry(mode, vic).differs;
    if options.interlace != InterlaceRule::Compare {
        differs.remove(TimingFields::SCAN);
    }
    if let Some(rates) = VicRates::of(vic) {
        if match_rates(mode, clock, &rates, options.clock_tolerance).is_none() {
            differs.insert(rate_flag);
        }
    }
    if options.polarity == PolarityRule::Reject && polarity_differs(mode, vic) == Some(true) {
        differs.insert(TimingFields::SYNC);
    }
    differs
}

/// What the rate counts as in a miss: the clock when one is compared, `PIXEL_CLOCK`, and the
/// refresh rate otherwise.
fn rate_flag(mode: &VideoMode, options: &VicMatchOptions) -> TimingFields {
    let clock = mode.pixel_clock_khz.filter(|&khz| khz != 0);
    if clock.is_some() && options.clock_tolerance != ClockTolerance::RoundedRate {
        TimingFields::PIXEL_CLOCK
    } else {
        TimingFields::REFRESH_RATE
    }
}

/// The fields in which `mode` differs from VIC `n`, in the closest of the rows the options
/// accept for it (the table's on a tie), or `None` for a VIC the table does not hold.
fn closest_differences(mode: &VideoMode, options: &VicMatchOptions, n: u8) -> Option<TimingFields> {
    let vic = vic_to_mode(n)?;
    let clock = mode.pixel_clock_khz.filter(|&khz| khz != 0);
    let flag = rate_flag(mode, options);
    let mut best: Option<TimingFields> = None;
    let mut consider = |candidate: &VideoMode| {
        let differs = differing_fields(mode, candidate, options, clock, flag);
        if best.is_none_or(|b| differs.bits().count_ones() < b.bits().count_ones()) {
            best = Some(differs);
        }
    };
    match vertical_rows(n, options.vertical_variants) {
        Some(rows) => {
            for &(front, blank) in rows {
                let mut row = vic.clone();
                (row.v_front_porch, row.v_blank) = (front, Some(blank));
                consider(&row);
            }
        }
        None => consider(&vic),
    }
    best
}

/// The VIC `mode` came nearest to: the one that differs in the fewest compared fields, the
/// lowest VIC on a tie (a pair shares its timing, so the lower member). A VIC with vertical
/// variants counts its closest accepted row, the table's on a tie.
///
/// Meant for a mode that matched no VIC, and runs only then: the second pass over the table
/// is a once-per-hotplug cost. The table is never empty, so some VIC always beats the
/// starting point (VIC 1 differing in every field).
pub(crate) fn nearest(mode: &VideoMode, options: &VicMatchOptions) -> NearMiss {
    let mut best = NearMiss::new(1, TimingFields::all());
    for n in 1..=u8::MAX {
        if let Some(differs) = closest_differences(mode, options, n) {
            if differs.bits().count_ones() < best.differs.bits().count_ones() {
                best = NearMiss::new(n, differs);
            }
        }
    }
    best
}

/// What the lookup settled before the pair and the aspect: the VIC, the rate and the caveats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Resolved {
    /// The VIC carrying the timing: the one the mode's source names when its timing is that
    /// VIC's, otherwise the timing's lowest VIC.
    pub vic: u8,
    /// Whether the mode matched the VIC's ×1000/1001 rate; `None` when no rate was compared
    /// (`SourceVicRule::Trust`).
    pub fractional: Option<bool>,
    /// The caveats raised so far.
    pub caveats: VicCaveats,
    /// Whether the mode's source names this VIC (so the member of a pair is known).
    pub carried: bool,
}

/// The VIC the mode's source names, if it names one the table holds: a VIC (an SVD or Y420
/// VDB entry, a DisplayID or table code), or the VIC of an HDMI_VIC.
///
/// A VIC the table does not hold (0, 128 to 192, above 219, or a code that does not fit a
/// byte) is not one this lookup knows: the mode is looked up by its timing as if it carried
/// none.
fn carried_vic(mode: &VideoMode) -> Option<u8> {
    let source = mode.source.as_ref()?;
    let code = match (source.vic(), source.hdmi_vic()) {
        (Some(vic), _) => u8::try_from(vic.get()).ok()?,
        (None, Some(hdmi_vic)) => hdmi_vic_to_vic(u8::try_from(hdmi_vic.get()).ok()?)?,
        (None, None) => return None,
    };
    vic_to_mode(code).map(|_| code)
}

/// The reduced check of a mode that carries VIC `n` and has no detailed timing: its width,
/// height, scan and stated `refresh_rate` are compared with the VIC's, and never its pixel
/// clock. The rate is the exact rule of a mode without a clock (the rounded one under
/// `RoundedRate`).
fn reduced_check(mode: &VideoMode, options: &VicMatchOptions, n: u8) -> Result<Resolved, NoVic> {
    let Some(stated) = mode.refresh_rate else {
        return Err(NoVic::Undetermined {
            missing: VicMissing::RefreshRate,
        });
    };
    // Neither lookup can fail: `n` is a VIC the table holds (`carried_vic`), and a table mode
    // always has a clock and a whole-hertz rate. The errors are the least wrong answer.
    let vic = vic_to_mode(n).ok_or(NoVic::Undetermined {
        missing: VicMissing::DetailedTiming,
    })?;
    let rates = VicRates::of(&vic).ok_or(NoVic::Undetermined {
        missing: VicMissing::RefreshRate,
    })?;
    let rate = if options.clock_tolerance == ClockTolerance::RoundedRate {
        match_rounded_rate(stated, &rates)
    } else {
        match_rate(stated, &rates)
    };
    let mut differs = TimingFields::empty();
    differs.set(TimingFields::WIDTH, mode.width != vic.width);
    differs.set(TimingFields::HEIGHT, mode.height != vic.height);
    differs.set(TimingFields::REFRESH_RATE, rate.is_none());
    let mut caveats = VicCaveat::TimingUnchecked.flag();
    if matches!(mode.scan, Scan::Progressive) != matches!(vic.scan, Scan::Progressive) {
        match options.interlace {
            InterlaceRule::Compare => differs.insert(TimingFields::SCAN),
            InterlaceRule::Report => caveats |= VicCaveat::InterlaceDiffers.flag(),
            InterlaceRule::Ignore => {}
        }
    }
    if !differs.is_empty() {
        return Err(NoVic::SourceVicMismatch { vic: n, differs });
    }
    if is_stereo(mode) {
        caveats |= VicCaveat::StereoIgnored.flag();
    }
    Ok(Resolved {
        vic: n,
        fractional: rate,
        caveats,
        carried: true,
    })
}

/// Settles which VIC carries the mode's timing, in this order (`doc/architecture.md`,
/// "Order"); the first step that decides returns:
/// 1. `SourceVicRule::Trust` and a carried VIC: that VIC, `TimingUnchecked`, nothing read;
/// 2. an interlace reading the decoder assumed: `Undetermined`;
/// 3. no detailed timing: a mode that carries a VIC takes the reduced check, one that does
///    not is `Undetermined`;
/// 4. the timing search, the carried VIC first;
/// 5. the carried VIC against the timing's: a timing that is another VIC's gives that VIC
///    with `SourceVicDiffers`, and one that is no VIC's gives `SourceVicMismatch`.
///
/// A miss with no carried VIC is `NotACtaTiming` with the VIC it came nearest to.
pub(crate) fn resolve(mode: &VideoMode, options: &VicMatchOptions) -> Result<Resolved, NoVic> {
    let carried = carried_vic(mode);
    if let (Some(n), SourceVicRule::Trust) = (carried, options.source_vic) {
        return Ok(Resolved {
            vic: n,
            fractional: None,
            caveats: VicCaveat::TimingUnchecked.flag(),
            carried: true,
        });
    }
    if matches!(mode.interlace_reading, Some(InterlaceReading::Assumed(_))) {
        return Err(NoVic::Undetermined {
            missing: VicMissing::InterlaceReading,
        });
    }
    if !has_detailed_timing(mode) {
        return match carried {
            Some(n) => reduced_check(mode, options, n),
            None => Err(NoVic::Undetermined {
                missing: missing_timing(mode),
            }),
        };
    }
    match find_timing_with(mode, options, carried) {
        Ok(hit) => {
            let mut caveats = hit.caveats;
            if carried.is_some_and(|n| n != hit.vic) {
                caveats |= VicCaveat::SourceVicDiffers.flag();
            }
            Ok(Resolved {
                vic: hit.vic,
                fractional: Some(hit.fractional),
                caveats,
                carried: carried == Some(hit.vic),
            })
        }
        Err(TimingMiss::Undetermined(missing)) => Err(NoVic::Undetermined { missing }),
        Err(TimingMiss::BordersRejected) => Err(NoVic::BordersRejected),
        Err(TimingMiss::NoMatch) => Err(match carried {
            Some(vic) => NoVic::SourceVicMismatch {
                vic,
                differs: closest_differences(mode, options, vic).unwrap_or(TimingFields::all()),
            },
            None => NoVic::NotACtaTiming {
                nearest: nearest(mode, options),
            },
        }),
    }
}

/// The width and height of an aspect, widened for the arithmetic below.
fn aspect_ratio(aspect: PictureAspect) -> (u64, u64) {
    let (width, height) = aspect.ratio();
    (u64::from(width), u64::from(height))
}

/// The aspect VIC `n` has in the table.
fn own_aspect(n: u8) -> Option<PictureAspect> {
    vic_to_mode(n)?.picture_aspect
}

/// The other member of VIC `n`'s aspect pair: the VIC the table holds with the same timing
/// (under `ExactTiming`, which ignores the aspect) and a different number, or `None` for a VIC
/// with no pair. Every timing the table repeats is held exactly twice.
pub(crate) fn pair_of(n: u8) -> Option<u8> {
    let vic = vic_to_mode(n)?;
    (1..=u8::MAX)
        .find(|&m| m != n && vic_to_mode(m).is_some_and(|other| ExactTiming.same(&vic, &other)))
}

/// `a * b / c` rounded half up: NVIDIA's `axb_div_c`
/// (open-gpu-kernel-modules `a4b95f6a2db0`, `src/common/modeset/timing/nvt_util.c:110`–`:147`).
const fn axb_div_c(a: u64, b: u64, c: u64) -> u64 {
    let low = a * b;
    low / c + (low % c + c / 2) / c
}

/// Whether the second member of a pair is the one `NvidiaPair` takes for the stated aspect:
/// for each member, the width its aspect height gives at the stated aspect, against the
/// member's aspect width, and the second only when its difference is smaller (`nvt_edidext_861.c`
/// `:2245`–`:2266`).
fn nvidia_takes_second(stated: PictureAspect, first: PictureAspect, second: PictureAspect) -> bool {
    let (x, y) = aspect_ratio(stated);
    let diff = |member: PictureAspect| {
        let (width, height) = aspect_ratio(member);
        axb_div_c(x, height, y).abs_diff(width)
    };
    diff(second) < diff(first)
}

/// Whether the second member of a pair is nearer the stated aspect in ratio than the first
/// (`NearestMember`; the first, the lower VIC, on a tie).
fn nearer_takes_second(stated: PictureAspect, first: PictureAspect, second: PictureAspect) -> bool {
    // |x/y - w/h| compared across members by a common denominator: the stated height cancels.
    let (x, y) = aspect_ratio(stated);
    let distance = |member: PictureAspect| {
        let (width, height) = aspect_ratio(member);
        // |x*h - w*y| / (y*h), kept as a fraction with the member's height in the denominator.
        ((x * height).abs_diff(width * y), height)
    };
    let ((n1, h1), (n2, h2)) = (distance(first), distance(second));
    n2 * h1 < n1 * h2
}

/// Where the pair and aspect step leaves the match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    /// The member of the pair, or the VIC itself when it has none.
    pub vic: u8,
    /// Whether the mode or the caller determined the member.
    pub aspect_known: bool,
    /// The caveats this step raised: `AspectDiffers`, `SourceVicDiffers`.
    pub caveats: VicCaveats,
}

/// Chooses the member of `resolved.vic`'s aspect pair (step 6 of the order in
/// `doc/architecture.md`).
///
/// The aspect that decides is `chosen` (a decision made above the lookup, which replaces the
/// carried member and the mode's own aspect) or else the mode's `picture_aspect`. A mode
/// whose own VIC was carried and matched keeps it, whatever its `picture_aspect` says, with
/// `AspectDiffers` when that contradicts the VIC. Otherwise the member whose aspect is the
/// stated one is taken; with no such member `options.aspect_rule` decides; with no stated
/// aspect the lower member is the VIC and the aspect is not known.
pub(crate) fn place(
    mode: &VideoMode,
    resolved: &Resolved,
    chosen: Option<PictureAspect>,
    options: &VicMatchOptions,
) -> Result<Placed, NoVic> {
    let n = resolved.vic;
    let pair = pair_of(n);
    let (first, second) = match pair {
        Some(p) if p < n => (p, Some(n)),
        Some(p) => (n, Some(p)),
        None => (n, None),
    };
    let stated = chosen.or(mode.picture_aspect);
    let mut caveats = VicCaveats::empty();
    if chosen.is_none() && resolved.carried {
        if stated.is_some_and(|a| Some(a) != own_aspect(n)) {
            caveats |= VicCaveat::AspectDiffers.flag();
        }
        return Ok(Placed {
            vic: n,
            aspect_known: true,
            caveats,
        });
    }
    let Some(stated) = stated else {
        return Ok(Placed {
            vic: first,
            aspect_known: false,
            caveats,
        });
    };
    let members = [Some(first), second];
    let vic = match members
        .into_iter()
        .flatten()
        .find(|&m| own_aspect(m) == Some(stated))
    {
        Some(member) => member,
        None => {
            caveats |= VicCaveat::AspectDiffers.flag();
            let second_member = match (second, options.aspect_rule) {
                (_, AspectRule::Strict) => return Err(NoVic::AspectMismatch { vic: n }),
                (None, _) | (_, AspectRule::FirstMatch) => None,
                (Some(m), AspectRule::NearestMember) => own_aspect(first)
                    .zip(own_aspect(m))
                    .filter(|&(a, b)| nearer_takes_second(stated, a, b))
                    .map(|_| m),
                (Some(m), AspectRule::NvidiaPair) => own_aspect(first)
                    .zip(own_aspect(m))
                    .filter(|&(a, b)| nvidia_takes_second(stated, a, b))
                    .map(|_| m),
            };
            second_member.unwrap_or(first)
        }
    };
    if chosen.is_some() && resolved.carried && vic != n {
        caveats |= VicCaveat::SourceVicDiffers.flag();
    }
    Ok(Placed {
        vic,
        aspect_known: true,
        caveats,
    })
}

/// The HDMI_VIC (1 to 4) whose timing is VIC `n`'s, if any.
fn hdmi_vic_of(n: u8) -> Option<u8> {
    (1..=4).find(|&k| hdmi_vic_to_vic(k) == Some(n))
}

/// Whether the mode is at the VIC's ×1000/1001 rate, for a VIC whose table has no such pair
/// (HDMI_VIC 2's VIC 94, at 25 Hz): the nearer of the table's clock and that clock ×1000/1001
/// decides, or without a clock the nearer of the VIC's rate and that rate ×1000/1001.
fn at_slowed_rate(mode: &VideoMode, vic: &VideoMode) -> bool {
    if let (Some(khz), Some(table)) = (
        mode.pixel_clock_khz.filter(|&k| k != 0),
        vic.pixel_clock_khz,
    ) {
        let slowed = (u64::from(table) * 1000 + 500) / 1001;
        return u64::from(khz).abs_diff(slowed) < u64::from(khz).abs_diff(u64::from(table));
    }
    let (Some(stated), Some(rate)) = (mode.refresh_rate, vic.refresh_rate) else {
        return false;
    };
    // stated = a/b, the VIC's rate t (whole hertz); the slowed rate is t*1000/1001.
    let (a, b) = (i128::from(stated.numer()), i128::from(stated.denom()));
    let t = i128::from(rate.numer());
    let to_integral = (a - t * b).abs() * 1001;
    let to_slowed = (a * 1001 - t * 1000 * b).abs();
    to_slowed < to_integral
}

/// The VIC's HDMI_VIC when the matched rate is one it covers: HDMI_VIC 1 and 3 cover both
/// rates, HDMI_VIC 4 and 2 each its other rate only under their settings.
fn covered_hdmi_vic(
    mode: &VideoMode,
    vic: u8,
    fractional: bool,
    options: &VicMatchOptions,
) -> Option<u8> {
    let k = hdmi_vic_of(vic)?;
    let slowed = match k {
        HDMI_VIC_4 | HDMI_VIC_2 => {
            let table = vic_to_mode(vic)?;
            if VicRates::of(&table).is_some_and(|rates| rates.has_fractional()) {
                fractional
            } else {
                at_slowed_rate(mode, &table)
            }
        }
        _ => false,
    };
    let covered = match k {
        HDMI_VIC_4 => !slowed || options.hdmi_vic_4 == HdmiVic4Rates::BothRates,
        HDMI_VIC_2 => !slowed || options.hdmi_vic_2 == HdmiVic2Rates::BothRates,
        _ => true,
    };
    covered.then_some(k)
}

/// The lookup: the VIC that carries the mode's timing, with its pair, the HDMI_VIC it
/// covers and the caveats, or why there is none. `mode_to_vic_with` is this.
pub(crate) fn lookup(query: &VicQuery<'_>, options: &VicMatchOptions) -> Result<VicMatch, NoVic> {
    let mode = query.mode;
    let resolved = resolve(mode, options)?;
    let placed = place(mode, &resolved, query.aspect, options)?;
    Ok(VicMatch::new(
        placed.vic,
        pair_of(placed.vic),
        placed.aspect_known,
        resolved.fractional,
        // No rate compared reads as the integral rate, as it always has.
        covered_hdmi_vic(
            mode,
            placed.vic,
            resolved.fractional.unwrap_or(false),
            options,
        ),
        resolved.caveats | placed.caveats,
    ))
}

/// What the search holds while it tries each VIC.
struct Search<'a> {
    mode: &'a VideoMode,
    options: &'a VicMatchOptions,
    /// The mode's pixel clock, `None` when it has none (`Some(0)` is none).
    clock: Option<u32>,
    /// Whether the mode has borders.
    bordered: bool,
}

impl Search<'_> {
    /// Whether the mode is VIC `n`'s timing at the table's width: the hit, or `None` for a
    /// VIC the table does not hold.
    fn try_full_width(&self, n: u8) -> Option<TimingHit> {
        self.try_rows(n, &vic_to_mode(n)?)
    }

    /// Whether the mode is the unrepeated form of VIC `n` (under `RepetitionRule::Implied`),
    /// with `PixelRepetitionImplied`.
    fn try_unrepeated(&self, n: u8) -> Option<TimingHit> {
        if self.options.repetition != RepetitionRule::Implied {
            return None;
        }
        let unrepeated = unrepeated_form(&vic_to_mode(n)?, self.mode.width)?;
        let mut hit = self.try_rows(n, &unrepeated)?;
        hit.caveats |= VicCaveat::PixelRepetitionImplied.flag();
        Some(hit)
    }

    /// Whether the mode is VIC `n`'s timing in any vertical row the options accept for it:
    /// the hit, with `VerticalVariant` when the row is not the table's.
    fn try_rows(&self, n: u8, vic: &VideoMode) -> Option<TimingHit> {
        let Some(rows) = vertical_rows(n, self.options.vertical_variants) else {
            return self.try_vic(n, vic);
        };
        let table_row = (vic.v_front_porch, vic.v_blank);
        rows.iter().find_map(|&(front, blank)| {
            let mut candidate = vic.clone();
            (candidate.v_front_porch, candidate.v_blank) = (front, Some(blank));
            let mut hit = self.try_vic(n, &candidate)?;
            if (front, Some(blank)) != table_row {
                hit.caveats |= VicCaveat::VerticalVariant.flag();
            }
            Some(hit)
        })
    }

    /// Whether the mode is VIC `n`'s timing as `vic` states it (the table's row, or a
    /// variant of it): the hit, or `None`.
    fn try_vic(&self, n: u8, vic: &VideoMode) -> Option<TimingHit> {
        let Self {
            mode,
            options,
            clock,
            bordered,
        } = *self;
        let tolerance = options.clock_tolerance;
        let geometry = compare_geometry(mode, vic);
        let mut differs = geometry.differs;
        let mut caveats = VicCaveats::empty();
        if differs.contains(TimingFields::SCAN) {
            match options.interlace {
                InterlaceRule::Compare => return None,
                InterlaceRule::Report => caveats |= VicCaveat::InterlaceDiffers.flag(),
                InterlaceRule::Ignore => {}
            }
            differs.remove(TimingFields::SCAN);
        }
        if !differs.is_empty() {
            return None;
        }
        let rates = VicRates::of(vic)?;
        let (fractional, by_clock) = match_rates(mode, clock, &rates, tolerance)?;
        match (options.polarity, polarity_differs(mode, vic)) {
            (PolarityRule::Ignore, _) => {}
            (_, None) => caveats |= VicCaveat::PolarityUnchecked.flag(),
            (PolarityRule::Reject, Some(true)) => return None,
            (PolarityRule::Report, Some(true)) => caveats |= VicCaveat::PolarityDiffers.flag(),
            (_, Some(false)) => {}
        }
        if geometry.total_unchecked {
            caveats |= VicCaveat::VerticalTotalUnchecked.flag();
        }
        if bordered {
            caveats |= VicCaveat::BordersAsBlanking.flag();
        }
        if is_stereo(mode) {
            caveats |= VicCaveat::StereoIgnored.flag();
        }
        if by_clock {
            let matched = if fractional {
                rates.fractional_rate()
            } else {
                Some(rates.integral_rate())
            };
            if let (Some(stated), Some(matched)) = (mode.refresh_rate, matched) {
                if rate_disagrees(stated, matched) {
                    caveats |= VicCaveat::RateDisagrees.flag();
                }
            }
        }
        Some(TimingHit {
            vic: n,
            fractional,
            caveats,
        })
    }
}

/// Looks for the lowest VIC whose timing is the mode's, under the options.
///
/// The steps, in order, and the first that decides returns:
/// 1. an interlace reading the decoder assumed is `Undetermined(InterlaceReading)`;
/// 2. a mode without a detailed timing is `Undetermined(Porches or DetailedTiming)`;
/// 3. the rate is compared by the clock when the mode has a non-zero `pixel_clock_khz`
///    (not under `RoundedRate`), otherwise by `refresh_rate`; with neither,
///    `Undetermined(ClockAndRate)`, and `RoundedRate` without a rate `Undetermined(RefreshRate)`;
/// 4. the lowest VIC with the mode's geometry and rate is the timing's VIC, or `NoMatch`.
///
/// A carried VIC is not read here.
#[cfg(test)]
pub(crate) fn find_timing(
    mode: &VideoMode,
    options: &VicMatchOptions,
) -> Result<TimingHit, TimingMiss> {
    find_timing_with(mode, options, None)
}

/// `find_timing`, trying VIC `carried` (the one the mode's source names) first, so that a
/// timing shared by a pair gives the member the source names and not the lower one.
fn find_timing_with(
    mode: &VideoMode,
    options: &VicMatchOptions,
    carried: Option<u8>,
) -> Result<TimingHit, TimingMiss> {
    if matches!(mode.interlace_reading, Some(InterlaceReading::Assumed(_))) {
        return Err(TimingMiss::Undetermined(VicMissing::InterlaceReading));
    }
    if !has_detailed_timing(mode) {
        return Err(TimingMiss::Undetermined(missing_timing(mode)));
    }
    let clock = mode.pixel_clock_khz.filter(|&khz| khz != 0);
    let tolerance = options.clock_tolerance;
    if tolerance == ClockTolerance::RoundedRate {
        if mode.refresh_rate.is_none() {
            return Err(TimingMiss::Undetermined(VicMissing::RefreshRate));
        }
    } else if clock.is_none() && mode.refresh_rate.is_none() {
        return Err(TimingMiss::Undetermined(VicMissing::ClockAndRate));
    }
    let bordered = mode.h_border != 0 || mode.v_border != 0;
    if bordered && options.borders == BorderRule::Reject {
        return Err(TimingMiss::BordersRejected);
    }

    let ctx = Search {
        mode,
        options,
        clock,
        bordered,
    };
    if let Some(n) = carried {
        if let Some(hit) = ctx.try_full_width(n).or_else(|| ctx.try_unrepeated(n)) {
            return Ok(hit);
        }
    }
    for n in 1..=u8::MAX {
        if let Some(hit) = ctx.try_full_width(n) {
            return Ok(hit);
        }
    }
    // No VIC has the timing at full width: the unrepeated form of a pixel-repeated VIC.
    for n in 1..=u8::MAX {
        if let Some(hit) = ctx.try_unrepeated(n) {
            return Ok(hit);
        }
    }
    if options.vic_1_fallback == Vic1Fallback::AnyRoundedRate60 {
        if let Some(hit) = vic_1_fallback(mode) {
            return Ok(hit);
        }
    }
    Err(TimingMiss::NoMatch)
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
    fn the_rate_bound_is_exactly_five_thousand_ppm() {
        // 0.5% of 60 Hz is 59.7: a hair either side separates 5000 ppm from 4999 and 5001.
        let sixty = rate(60, 1);
        assert!(
            !rate_disagrees(rate(5_970_003, 100_000), sixty),
            "above the bound"
        );
        assert!(
            rate_disagrees(rate(5_969_999, 100_000), sixty),
            "below the bound"
        );
        assert!(
            !rate_disagrees(rate(5_970_000, 100_000), sixty),
            "on the bound"
        );
    }

    #[test]
    fn a_relative_window_includes_its_bound_and_nothing_beyond() {
        // 1000 ppm of 100 000 kHz is exactly 100 kHz.
        let tolerance = ClockTolerance::RelativePpm(TolerancePpm::new(1_000).unwrap());
        assert!(
            clock_within(100_100, 100_000, tolerance),
            "on the bound, above"
        );
        assert!(
            clock_within(99_900, 100_000, tolerance),
            "on the bound, below"
        );
        assert!(
            !clock_within(100_101, 100_000, tolerance),
            "one past, above"
        );
        assert!(!clock_within(99_899, 100_000, tolerance), "one past, below");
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
    fn max_tolerance_khz_is_one_below_the_smallest_clock_the_lookup_compares() {
        // The clocks a window is put around: each VIC's two (`VicRates`), and the same two
        // for the unrepeated form of each pixel-repeated VIC.
        let mut smallest = (u32::MAX, 0_u8, false);
        for n in 0..=u8::MAX {
            let Some(vic) = vic_to_mode(n) else { continue };
            let form = unrepeated_form(&vic, UNREPEATED_WIDTH);
            for (mode, repeated) in core::iter::once((Some(vic), false)).chain([(form, true)]) {
                let Some(rates) = mode.as_ref().and_then(VicRates::of) else {
                    continue;
                };
                for khz in [Some(rates.integral_khz), rates.fractional_khz]
                    .into_iter()
                    .flatten()
                {
                    if khz < smallest.0 {
                        smallest = (khz, n, repeated);
                    }
                }
            }
        }
        // Written by hand: VIC 6 (1440 x 480i, 27 000 kHz) halved to its 720-wide form.
        assert_eq!(smallest.0, 13_500, "{smallest:?}");
        assert_eq!(crate::cea861::MAX_TOLERANCE_KHZ, smallest.0 - 1);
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

    use crate::cea861::vic_options::{BorderRule, InterlaceRule, PolarityRule, VicMatchOptions};
    use crate::{ExactTiming, ModeMatchExt, StereoMode};

    fn found(mode: &VideoMode) -> TimingHit {
        find_timing(mode, &VicMatchOptions::new()).unwrap()
    }

    #[test]
    fn every_table_mode_finds_the_lowest_vic_with_its_timing() {
        for n in (1..=u8::MAX).filter(|&n| vic_to_mode(n).is_some()) {
            let hit = found(&vic(n));
            // The lowest VIC the table holds with this exact timing (a pair shares it).
            let lowest = (1..=n)
                .filter(|&k| vic_to_mode(k).is_some())
                .find(|&k| ExactTiming.same(&vic(k), &vic(n)))
                .unwrap();
            assert_eq!(hit.vic, lowest, "VIC {n}");
            assert!(hit.caveats.is_empty(), "VIC {n}: {:?}", hit.caveats);
        }
    }

    #[test]
    fn the_nearer_clock_says_which_rate_the_mode_has() {
        let mut ntsc = vic(16);
        ntsc.pixel_clock_khz = Some(148_352);
        let hit = found(&ntsc);
        assert_eq!((hit.vic, hit.fractional), (16, true));
        assert!(!found(&vic(16)).fractional);
        // VIC 2's table clock is its 59.94 Hz one.
        assert!(found(&vic(2)).fractional);
        let mut sixty = vic(2);
        sixty.pixel_clock_khz = Some(27_027);
        assert!(!found(&sixty).fractional);
    }

    #[test]
    fn a_mode_without_a_clock_is_matched_by_its_rate() {
        let mut mode = vic(16);
        mode.pixel_clock_khz = None;
        let hit = found(&mode);
        assert_eq!((hit.vic, hit.fractional), (16, false));
        mode.refresh_rate = Some(RefreshRate::fractional(60_000, 1001));
        assert!(found(&mode).fractional);
        mode.refresh_rate = Some(RefreshRate::integral(59));
        assert_eq!(
            find_timing(&mode, &VicMatchOptions::new()),
            Err(TimingMiss::NoMatch)
        );
        // A clock of Some(0) is no clock.
        let mut zero = vic(16);
        zero.pixel_clock_khz = Some(0);
        assert_eq!(found(&zero).vic, 16);
    }

    #[test]
    fn a_stated_rate_far_from_the_clock_raises_rate_disagrees_and_the_clock_decides() {
        let mut mode = vic(16);
        mode.refresh_rate = Some(RefreshRate::integral(50));
        let hit = found(&mode);
        assert_eq!(hit.vic, 16);
        assert!(hit.caveats.has(VicCaveat::RateDisagrees));
        // 60 stated for a 59.94 Hz clock is not a disagreement.
        let mut ntsc = vic(16);
        ntsc.pixel_clock_khz = Some(148_352);
        ntsc.refresh_rate = Some(RefreshRate::integral(60));
        assert!(found(&ntsc).caveats.is_empty());
    }

    #[test]
    fn a_mode_that_cannot_be_looked_up_says_what_it_lacks() {
        let options = VicMatchOptions::new();
        let miss = |mode: &VideoMode| find_timing(mode, &options).unwrap_err();
        // Nothing of a timing.
        let bare = VideoMode::new(1920, 1080, 60_u16, false);
        assert_eq!(
            miss(&bare),
            TimingMiss::Undetermined(VicMissing::DetailedTiming)
        );
        // Blanking without the sync widths.
        let mut partial = vic(16);
        partial.h_sync_width = 0;
        assert_eq!(
            miss(&partial),
            TimingMiss::Undetermined(VicMissing::Porches)
        );
        // Neither a clock nor a rate.
        let mut neither = vic(16);
        neither.pixel_clock_khz = None;
        neither.refresh_rate = None;
        assert_eq!(
            miss(&neither),
            TimingMiss::Undetermined(VicMissing::ClockAndRate)
        );
        // A decoder's assumed interlace reading.
        let mut assumed = vic(5);
        assumed.interlace_reading = Some(InterlaceReading::Assumed(crate::InterlaceDecoding::Dtd(
            crate::DtdInterlaceReading::FieldLines,
        )));
        assert_eq!(
            miss(&assumed),
            TimingMiss::Undetermined(VicMissing::InterlaceReading)
        );
        // RoundedRate reads the rate, and a mode with a clock only lacks it.
        let rounded = VicMatchOptions::new().with_clock_tolerance(ClockTolerance::RoundedRate);
        let mut clock_only = vic(16);
        clock_only.refresh_rate = None;
        assert_eq!(
            find_timing(&clock_only, &rounded),
            Err(TimingMiss::Undetermined(VicMissing::RefreshRate))
        );
        // A timing that is nobody's.
        let mut odd = vic(16);
        odd.h_front_porch += 1;
        assert_eq!(find_timing(&odd, &options), Err(TimingMiss::NoMatch));
    }

    #[test]
    fn the_interlace_setting_decides_what_a_difference_does() {
        // VIC 16's timing with an interlaced scan and the blanking that keeps its totals.
        let mut mode = vic(16);
        mode.scan = Scan::Interlaced(crate::FieldRule::SecondFieldLonger);
        mode.v_blank = Some(22);
        let with = |rule| VicMatchOptions::new().with_interlace(rule);
        assert_eq!(
            find_timing(&mode, &with(InterlaceRule::Compare)),
            Err(TimingMiss::NoMatch)
        );
        let reported = find_timing(&mode, &with(InterlaceRule::Report)).unwrap();
        assert_eq!(reported.vic, 16);
        assert!(reported.caveats.has(VicCaveat::InterlaceDiffers));
        let ignored = find_timing(&mode, &with(InterlaceRule::Ignore)).unwrap();
        assert_eq!(ignored.vic, 16);
        assert!(ignored.caveats.is_empty());
    }

    #[test]
    fn the_polarity_setting_decides_what_a_difference_does() {
        let mut flipped = vic(16);
        flipped.sync = Some(SyncDefinition::DigitalSeparate {
            v_sync_positive: false,
            h_sync_positive: true,
        });
        let with = |rule| VicMatchOptions::new().with_polarity(rule);
        let reported = find_timing(&flipped, &with(PolarityRule::Report)).unwrap();
        assert!(reported.caveats.has(VicCaveat::PolarityDiffers));
        assert_eq!(
            find_timing(&flipped, &with(PolarityRule::Reject)),
            Err(TimingMiss::NoMatch)
        );
        let ignored = find_timing(&flipped, &with(PolarityRule::Ignore)).unwrap();
        assert!(ignored.caveats.is_empty());
        // No sync definition (or composite sync): nothing to compare; Reject does not reject.
        let mut none = vic(16);
        none.sync = None;
        for rule in [PolarityRule::Report, PolarityRule::Reject] {
            let hit = find_timing(&none, &with(rule)).unwrap();
            assert!(hit.caveats.has(VicCaveat::PolarityUnchecked), "{rule:?}");
            assert!(!hit.caveats.has(VicCaveat::PolarityDiffers), "{rule:?}");
        }
        assert!(
            find_timing(&none, &with(PolarityRule::Ignore))
                .unwrap()
                .caveats
                .is_empty()
        );
    }

    #[test]
    fn borders_stereo_and_an_unknown_total_are_caveats() {
        let mut bordered = vic(16);
        bordered.h_border = 8;
        bordered.h_blank = Some(280 - 16);
        let hit = found(&bordered);
        assert_eq!(hit.vic, 16);
        assert!(hit.caveats.has(VicCaveat::BordersAsBlanking));
        let reject = VicMatchOptions::new().with_borders(BorderRule::Reject);
        assert_eq!(
            find_timing(&bordered, &reject),
            Err(TimingMiss::BordersRejected)
        );

        let mut stereo = vic(16);
        stereo.stereo = StereoMode::FieldSequentialRightFirst;
        assert!(found(&stereo).caveats.has(VicCaveat::StereoIgnored));
        let mut ix = vic(16);
        ix.type_ix_stereo = Some(TypeIxStereoMode::Stereo);
        assert!(found(&ix).caveats.has(VicCaveat::StereoIgnored));
        let mut by_user = vic(16);
        by_user.type_ix_stereo = Some(TypeIxStereoMode::MonoOrStereoByUser);
        assert!(!found(&by_user).caveats.has(VicCaveat::StereoIgnored));

        let mut no_total = vic(16);
        no_total.v_blank = None;
        let hit = found(&no_total);
        assert_eq!(hit.vic, 16);
        assert!(hit.caveats.has(VicCaveat::VerticalTotalUnchecked));
    }

    #[test]
    fn rounded_rate_matches_by_the_rate_alone_and_never_by_the_clock() {
        let rounded = VicMatchOptions::new().with_clock_tolerance(ClockTolerance::RoundedRate);
        // A clock far from VIC 16's still matches, because no clock is read.
        let mut mode = vic(16);
        mode.pixel_clock_khz = Some(200_000);
        let hit = find_timing(&mode, &rounded).unwrap();
        assert_eq!(hit.vic, 16);
        assert!(!hit.caveats.has(VicCaveat::RateDisagrees));
        mode.refresh_rate = Some(RefreshRate::integral(59));
        assert_eq!(find_timing(&mode, &rounded), Err(TimingMiss::NoMatch));
    }

    use crate::cea861::vic_options::VerticalVariants;

    /// VIC `n`'s mode with its vertical front porch and blanking replaced.
    fn row(n: u8, front: u16, blank: u16) -> VideoMode {
        let mut mode = vic(n);
        mode.v_front_porch = front;
        mode.v_blank = Some(blank);
        mode
    }

    fn with_variants(rule: VerticalVariants) -> VicMatchOptions {
        VicMatchOptions::new().with_vertical_variants(rule)
    }

    /// What `find_timing` says of `mode` under `rule`: the VIC and whether the match is
    /// through a variant row, or `None` for no match.
    fn via(mode: &VideoMode, rule: VerticalVariants) -> Option<(u8, bool)> {
        let hit = find_timing(mode, &with_variants(rule)).ok()?;
        Some((hit.vic, hit.caveats.has(VicCaveat::VerticalVariant)))
    }

    #[test]
    fn the_240_line_vics_accept_the_rows_each_rule_names() {
        use VerticalVariants::{AnyFrontPorch, LongestFrontPorch, NvidiaRows};
        // Front porch / total lines: 4/262 is the table's, 5/263 a variant (Linux, Xilinx,
        // fbdev, Amlogic), 4/263 NVIDIA's row for VICs 8 and 9 alone.
        let (table, variant, nvidia) = (row(8, 4, 22), row(8, 5, 23), row(8, 4, 23));
        assert_eq!(via(&table, AnyFrontPorch), Some((8, false)));
        assert_eq!(via(&variant, AnyFrontPorch), Some((8, true)));
        assert_eq!(via(&nvidia, AnyFrontPorch), None, "NVIDIA's row is its own");
        assert_eq!(via(&table, LongestFrontPorch), None);
        assert_eq!(via(&variant, LongestFrontPorch), Some((8, true)));
        assert_eq!(via(&table, NvidiaRows), None);
        assert_eq!(via(&nvidia, NvidiaRows), Some((8, true)));
        assert_eq!(via(&variant, NvidiaRows), None);
        // VICs 12 and 13 (2880 wide) are NVIDIA's 5/263, the variant row.
        let wide = row(12, 5, 23);
        assert_eq!(via(&wide, NvidiaRows), Some((12, true)));
        assert_eq!(via(&row(12, 4, 23), NvidiaRows), None);
        assert_eq!(via(&row(13, 4, 22), AnyFrontPorch), Some((12, false)));
        // A longer front porch with the back porch cut short is no variant of any source.
        assert_eq!(via(&row(8, 5, 22), AnyFrontPorch), None);
    }

    #[test]
    fn the_288_line_vics_accept_the_rows_each_rule_names() {
        use VerticalVariants::{AnyFrontPorch, LongestFrontPorch, NvidiaRows};
        // 2/312 is the table's, 3/313 and 4/314 are variants (Linux, Xilinx; fbdev's is 4/314).
        let (table, middle, longest) = (row(23, 2, 24), row(23, 3, 25), row(23, 4, 26));
        assert_eq!(via(&table, AnyFrontPorch), Some((23, false)));
        assert_eq!(via(&middle, AnyFrontPorch), Some((23, true)));
        assert_eq!(via(&longest, AnyFrontPorch), Some((23, true)));
        assert_eq!(via(&table, LongestFrontPorch), None);
        assert_eq!(via(&middle, LongestFrontPorch), None);
        assert_eq!(via(&longest, LongestFrontPorch), Some((23, true)));
        // NVIDIA keeps the table's row for these VICs.
        assert_eq!(via(&table, NvidiaRows), Some((23, false)));
        assert_eq!(via(&middle, NvidiaRows), None);
        assert_eq!(via(&longest, NvidiaRows), None);
        // The 2880-wide VICs 27 and 28 follow the same rows, and the pair gives the lower VIC.
        assert_eq!(via(&row(28, 4, 26), AnyFrontPorch), Some((27, true)));
        assert_eq!(via(&row(24, 3, 25), AnyFrontPorch), Some((23, true)));
        // 5/315 is no row.
        assert_eq!(via(&row(23, 5, 27), AnyFrontPorch), None);
    }

    #[test]
    fn a_vic_with_one_vertical_timing_has_no_variants() {
        for rule in [
            VerticalVariants::AnyFrontPorch,
            VerticalVariants::LongestFrontPorch,
            VerticalVariants::NvidiaRows,
        ] {
            assert_eq!(via(&vic(16), rule), Some((16, false)), "{rule:?}");
            assert_eq!(via(&row(16, 5, 46), rule), None, "{rule:?}");
        }
    }

    use crate::cea861::vic_options::{RepetitionRule, Vic1Fallback};

    /// `base`'s horizontal timing replaced: width, front porch, sync width, blanking, clock.
    fn horizontal(base: u8, width: u16, front: u16, sync: u16, blank: u16, khz: u32) -> VideoMode {
        let mut mode = vic(base);
        mode.width = width;
        mode.h_front_porch = front;
        mode.h_sync_width = sync;
        mode.h_blank = Some(blank);
        mode.pixel_clock_khz = Some(khz);
        mode
    }

    #[test]
    fn the_unrepeated_form_of_a_repeated_vic_matches_it_with_a_caveat() {
        // VIC 6 is 1440×480i with front porch 38, sync 124, blanking 276 at 27 MHz; halved:
        // 720 wide, 19, 62, 138 at 13.5 MHz.
        let form = horizontal(6, 720, 19, 62, 138, 13_500);
        let hit = found(&form);
        assert_eq!(hit.vic, 6);
        assert!(hit.caveats.has(VicCaveat::PixelRepetitionImplied));
        // VIC 21 (1440×576i: 24, 126, 288 at 27 MHz) halved: 12, 63, 144 at 13.5 MHz.
        let pal = horizontal(21, 720, 12, 63, 144, 13_500);
        let hit = found(&pal);
        assert_eq!(hit.vic, 21);
        assert!(hit.caveats.has(VicCaveat::PixelRepetitionImplied));
        // VIC 10 (2880 wide) quartered is the same form as VIC 6's: the lower VIC.
        let quartered = horizontal(10, 720, 19, 62, 138, 13_500);
        assert_eq!(found(&quartered).vic, 6);
        // VIC 35 (2880×480p: 64, 248, 552 at 108 MHz) quartered is VIC 2's own timing at
        // full width: found there, with no caveat.
        let progressive = horizontal(35, 720, 16, 62, 138, 27_000);
        let hit = found(&progressive);
        assert_eq!(hit.vic, 2);
        assert!(hit.caveats.is_empty());
    }

    #[test]
    fn the_unrepeated_form_needs_every_quantity_to_divide_and_the_clock_to_match() {
        // The width divides but the clock does not.
        assert_eq!(
            find_timing(
                &horizontal(6, 720, 19, 62, 138, 20_000),
                &VicMatchOptions::new()
            ),
            Err(TimingMiss::NoMatch)
        );
        // The width and clock divide but a porch is not half of the VIC's.
        assert_eq!(
            find_timing(
                &horizontal(6, 720, 20, 62, 138, 13_500),
                &VicMatchOptions::new()
            ),
            Err(TimingMiss::NoMatch)
        );
        // A VIC that is not repeated has no unrepeated form; nor has a width other than 720:
        // a quarter of 1440, a width that divides it, or a 2880-wide VIC halved (which is a
        // 1440-wide VIC's own timing).
        assert!(unrepeated_form(&vic(16), 720).is_none());
        assert!(unrepeated_form(&vic(6), 360).is_none());
        assert!(unrepeated_form(&vic(6), 480).is_none());
        assert!(unrepeated_form(&vic(6), 0).is_none());
        assert!(unrepeated_form(&vic(6), 1440).is_none());
        assert!(unrepeated_form(&vic(10), 1440).is_none());
        // 720 is the form, for a VIC whose horizontal quantities all divide.
        assert!(unrepeated_form(&vic(6), 720).is_some());
        assert!(unrepeated_form(&vic(10), 720).is_some());
    }

    #[test]
    fn rejecting_repetition_matches_at_full_width_only() {
        let reject = VicMatchOptions::new().with_repetition(RepetitionRule::Reject);
        let form = horizontal(6, 720, 19, 62, 138, 13_500);
        assert_eq!(find_timing(&form, &reject), Err(TimingMiss::NoMatch));
        let full = find_timing(&vic(6), &reject).unwrap();
        assert_eq!(full.vic, 6);
        assert!(full.caveats.is_empty());
    }

    #[test]
    fn the_vic_1_fallback_takes_any_640x480_progressive_timing_at_a_rounded_60() {
        let mut odd = vic(1);
        odd.h_front_porch = 8;
        odd.pixel_clock_khz = Some(25_200);
        // The timing is nobody's by default.
        assert_eq!(
            find_timing(&odd, &VicMatchOptions::new()),
            Err(TimingMiss::NoMatch)
        );
        let any = VicMatchOptions::new().with_vic_1_fallback(Vic1Fallback::AnyRoundedRate60);
        let hit = find_timing(&odd, &any).unwrap();
        assert_eq!(hit.vic, 1);
        assert!(hit.caveats.has(VicCaveat::Vic1Fallback));
        assert!(!hit.fractional);
        // 59.94 Hz rounds to 60 and is nearer VIC 1's fractional rate.
        odd.refresh_rate = Some(RefreshRate::fractional(60_000, 1001));
        assert!(find_timing(&odd, &any).unwrap().fractional);
        // 59 Hz, interlaced and another height are not VIC 1.
        let mut slow = odd.clone();
        slow.refresh_rate = Some(RefreshRate::integral(59));
        assert_eq!(find_timing(&slow, &any), Err(TimingMiss::NoMatch));
        let mut interlaced = odd.clone();
        interlaced.scan = Scan::Interlaced(crate::FieldRule::SecondFieldLonger);
        assert_eq!(find_timing(&interlaced, &any), Err(TimingMiss::NoMatch));
        let mut tall = odd.clone();
        tall.height = 481;
        assert_eq!(find_timing(&tall, &any), Err(TimingMiss::NoMatch));
        // VIC 1's own timing is a match with no caveat under either setting.
        let own = find_timing(&vic(1), &any).unwrap();
        assert_eq!(own.vic, 1);
        assert!(own.caveats.is_empty());
    }

    fn nearest_of(mode: &VideoMode) -> NearMiss {
        nearest(mode, &VicMatchOptions::new())
    }

    #[test]
    fn a_vertical_front_porch_moved_names_the_vic_and_the_field() {
        // VIC 16 with its front porch one line longer and the total unchanged (the back
        // porch one line shorter).
        let miss = nearest_of(&row(16, 5, 45));
        assert_eq!(miss, NearMiss::new(16, TimingFields::V_FRONT_PORCH));
        // The total moved too.
        let miss = nearest_of(&row(16, 5, 46));
        assert_eq!(
            miss,
            NearMiss::new(16, TimingFields::V_FRONT_PORCH | TimingFields::V_BLANK)
        );
    }

    #[test]
    fn a_cvt_1080p_mode_is_near_vic_16_in_several_fields() {
        // CVT reduced blanking, 1920×1080 at 60 Hz: front porch 48, sync 32, blanking 160
        // (total 2080); front porch 3, sync 5, blanking 31 (total 1111); 138.5 MHz.
        let mut cvt = vic(16);
        cvt.h_front_porch = 48;
        cvt.h_sync_width = 32;
        cvt.h_blank = Some(160);
        cvt.v_front_porch = 3;
        cvt.v_blank = Some(31);
        cvt.pixel_clock_khz = Some(138_500);
        let miss = nearest_of(&cvt);
        assert_eq!(
            miss.vic, 16,
            "the lowest of the 1920×1080 VICs that differ least"
        );
        assert_eq!(
            miss.differs,
            TimingFields::H_FRONT_PORCH
                | TimingFields::H_SYNC_WIDTH
                | TimingFields::H_BLANK
                | TimingFields::V_FRONT_PORCH
                | TimingFields::V_BLANK
                | TimingFields::PIXEL_CLOCK
        );
    }

    #[test]
    fn the_rate_is_the_clock_with_a_clock_and_the_refresh_rate_without() {
        let mut no_clock = vic(16);
        no_clock.pixel_clock_khz = None;
        no_clock.refresh_rate = Some(RefreshRate::integral(59));
        assert_eq!(
            nearest_of(&no_clock),
            NearMiss::new(16, TimingFields::REFRESH_RATE)
        );
        let mut slow = vic(16);
        slow.pixel_clock_khz = Some(100_000);
        assert_eq!(
            nearest_of(&slow),
            NearMiss::new(16, TimingFields::PIXEL_CLOCK)
        );
        // Under RoundedRate the clock is not compared even when the mode has one.
        let rounded = VicMatchOptions::new().with_clock_tolerance(ClockTolerance::RoundedRate);
        let mut wrong_rate = vic(16);
        wrong_rate.refresh_rate = Some(RefreshRate::integral(59));
        assert_eq!(
            nearest(&wrong_rate, &rounded),
            NearMiss::new(16, TimingFields::REFRESH_RATE)
        );
    }

    #[test]
    fn a_setting_that_does_not_reject_does_not_count() {
        // Polarity counts only under Reject.
        let mut flipped = vic(16);
        flipped.sync = Some(SyncDefinition::DigitalSeparate {
            v_sync_positive: false,
            h_sync_positive: false,
        });
        flipped.h_front_porch += 1;
        let report = nearest_of(&flipped);
        assert_eq!(report, NearMiss::new(16, TimingFields::H_FRONT_PORCH));
        let reject = VicMatchOptions::new().with_polarity(PolarityRule::Reject);
        assert_eq!(
            nearest(&flipped, &reject),
            NearMiss::new(16, TimingFields::H_FRONT_PORCH | TimingFields::SYNC)
        );
        // The interlace counts only under Compare.
        let mut interlaced = vic(16);
        interlaced.scan = Scan::Interlaced(crate::FieldRule::SecondFieldLonger);
        interlaced.v_blank = Some(22);
        assert_eq!(
            nearest_of(&interlaced),
            NearMiss::new(16, TimingFields::SCAN)
        );
        let ignore = VicMatchOptions::new().with_interlace(InterlaceRule::Ignore);
        assert_eq!(
            nearest(&interlaced, &ignore),
            NearMiss::new(16, TimingFields::empty())
        );
    }

    #[test]
    fn a_vic_with_variants_counts_its_closest_row() {
        // 5/262 is one line from 4/262 (front porch) and one from 5/263 (total): the table's
        // row first on the tie.
        let miss = nearest_of(&row(8, 5, 22));
        assert_eq!(miss, NearMiss::new(8, TimingFields::V_FRONT_PORCH));
        // 5/263 is a variant row and matches; the same front porch with a total one line
        // longer is one field from it.
        assert_eq!(
            nearest_of(&row(8, 5, 24)),
            NearMiss::new(8, TimingFields::V_BLANK)
        );
    }

    #[test]
    fn a_miss_between_two_equally_near_vics_names_the_lower() {
        // VIC 6's unrepeated form, with repetition rejected, is five fields from VIC 2 and
        // from VIC 6 alike.
        let form = horizontal(6, 720, 19, 62, 138, 13_500);
        let reject = VicMatchOptions::new().with_repetition(RepetitionRule::Reject);
        let miss = nearest(&form, &reject);
        // Counted by hand against VIC 2 (720×480p: 16, 62, 138; 9, 6, 45; 27 MHz): the scan,
        // both front porches, the vertical sync width and the clock. Against VIC 6 (1440
        // wide: 38, 124, 276; 4, 3, 22; 27 MHz): the width, the front porch, the sync width,
        // the blanking and the clock. Five each: the lower VIC.
        assert_eq!(miss.vic, 2);
        assert_eq!(
            miss.differs,
            TimingFields::SCAN
                | TimingFields::H_FRONT_PORCH
                | TimingFields::V_FRONT_PORCH
                | TimingFields::V_SYNC_WIDTH
                | TimingFields::PIXEL_CLOCK
        );
    }

    use crate::cea861::vic_options::SourceVicRule;
    use crate::mode_source::{HdmiVic, ModeSource, TimingCode, Vic};

    fn carrying(mut mode: VideoMode, vic: u16) -> VideoMode {
        mode.source = Some(ModeSource::Table(TimingCode::Vic(Vic::new(vic))));
        mode
    }

    fn without_source(mut mode: VideoMode) -> VideoMode {
        mode.source = None;
        mode
    }

    fn settle(mode: &VideoMode) -> Result<Resolved, NoVic> {
        resolve(mode, &VicMatchOptions::new())
    }

    #[test]
    fn a_carried_vic_that_is_a_pair_member_stays_the_member_named() {
        // VICs 2 and 3 share a timing; the lowest is 2, but a mode that names 3 is 3.
        let named = settle(&vic(3)).unwrap();
        assert_eq!((named.vic, named.carried), (3, true));
        assert!(named.caveats.is_empty());
        // Without a source the timing's lowest VIC is the answer, and nothing is carried.
        let bare = settle(&without_source(vic(3))).unwrap();
        assert_eq!((bare.vic, bare.carried), (2, false));
    }

    #[test]
    fn a_carried_vic_whose_timing_is_another_vics_is_reported() {
        let mode = carrying(vic(16), 4);
        let resolved = settle(&mode).unwrap();
        assert_eq!(resolved.vic, 16);
        assert!(resolved.caveats.has(VicCaveat::SourceVicDiffers));
        assert!(!resolved.carried);
    }

    #[test]
    fn a_carried_vic_whose_timing_is_nobodys_is_a_mismatch() {
        let mut mode = carrying(vic(16), 16);
        mode.h_front_porch += 1;
        let err = settle(&mode).unwrap_err();
        assert_eq!(
            err,
            NoVic::SourceVicMismatch {
                vic: 16,
                differs: TimingFields::H_FRONT_PORCH
            }
        );
    }

    #[test]
    fn trusting_the_source_returns_the_carried_vic_unread() {
        let trust = VicMatchOptions::new().with_source_vic(SourceVicRule::Trust);
        let mut mode = carrying(vic(16), 4);
        mode.h_front_porch += 1;
        let resolved = resolve(&mode, &trust).unwrap();
        assert_eq!(resolved.vic, 4);
        assert!(resolved.caveats.has(VicCaveat::TimingUnchecked));
        // With no carried VIC the timing decides, trusting or not.
        assert_eq!(resolve(&without_source(vic(16)), &trust).unwrap().vic, 16);
    }

    #[test]
    fn a_carried_hdmi_vic_maps_to_its_vic() {
        let mut mode = vic(95);
        mode.source = Some(ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(1))));
        let resolved = settle(&mode).unwrap();
        assert_eq!((resolved.vic, resolved.carried), (95, true));
        // An HDMI_VIC the table does not hold names nothing: the timing decides.
        mode.source = Some(ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(9))));
        let resolved = settle(&mode).unwrap();
        assert_eq!((resolved.vic, resolved.carried), (95, false));
        // So does a VIC the table does not hold.
        let odd = carrying(vic(16), 150);
        let resolved = settle(&odd).unwrap();
        assert_eq!((resolved.vic, resolved.carried), (16, false));
        assert!(!resolved.caveats.has(VicCaveat::SourceVicDiffers));
    }

    fn sparse(n: u16, rate: Option<RefreshRate>) -> VideoMode {
        let mut mode = carrying(vic(16), n);
        mode.h_blank = None;
        mode.h_front_porch = 0;
        mode.h_sync_width = 0;
        mode.pixel_clock_khz = None;
        mode.refresh_rate = rate;
        mode
    }

    #[test]
    fn a_carried_vic_without_a_detailed_timing_takes_the_reduced_check() {
        let ok = settle(&sparse(16, Some(RefreshRate::integral(60)))).unwrap();
        assert_eq!((ok.vic, ok.carried), (16, true));
        assert!(ok.caveats.has(VicCaveat::TimingUnchecked));
        // The fractional rate is VIC 16's other one.
        let frac = settle(&sparse(16, Some(RefreshRate::fractional(60_000, 1001)))).unwrap();
        assert_eq!(frac.fractional, Some(true));
        // No stated rate is undetermined; a wrong rate or size is a mismatch.
        assert_eq!(
            settle(&sparse(16, None)).unwrap_err(),
            NoVic::Undetermined {
                missing: VicMissing::RefreshRate
            }
        );
        assert_eq!(
            settle(&sparse(16, Some(RefreshRate::integral(50)))).unwrap_err(),
            NoVic::SourceVicMismatch {
                vic: 16,
                differs: TimingFields::REFRESH_RATE
            }
        );
        let mut wide = sparse(16, Some(RefreshRate::integral(60)));
        wide.width = 1280;
        assert_eq!(
            settle(&wide).unwrap_err(),
            NoVic::SourceVicMismatch {
                vic: 16,
                differs: TimingFields::WIDTH
            }
        );
        // Without a carried VIC the missing timing is what is reported.
        let bare = without_source(sparse(16, Some(RefreshRate::integral(60))));
        assert!(matches!(
            settle(&bare).unwrap_err(),
            NoVic::Undetermined { .. }
        ));
    }

    #[test]
    fn a_miss_with_no_carried_vic_names_the_nearest() {
        let mut mode = without_source(vic(16));
        mode.h_front_porch += 1;
        assert_eq!(
            settle(&mode).unwrap_err(),
            NoVic::NotACtaTiming {
                nearest: NearMiss::new(16, TimingFields::H_FRONT_PORCH)
            }
        );
    }

    use crate::PictureAspect::{R1_1, R4_3, R5_4, R15_9, R16_9, R16_10, R64_27, R256_135};
    use crate::cea861::vic_options::AspectRule;

    fn placed(
        mode: &VideoMode,
        chosen: Option<PictureAspect>,
        options: &VicMatchOptions,
    ) -> Result<Placed, NoVic> {
        let resolved = resolve(mode, options)?;
        place(mode, &resolved, chosen, options)
    }

    fn stating(n: u8, aspect: PictureAspect) -> VideoMode {
        without_source(vic(n)).with_picture_aspect(aspect)
    }

    /// Every timing the table repeats, by its two VICs, written out by hand (NVIDIA's list
    /// holds the first 41; the others are the VICs it predates).
    const PAIRS: [(u8, u8); 54] = [
        (2, 3),
        (4, 69),
        (6, 7),
        (8, 9),
        (10, 11),
        (12, 13),
        (14, 15),
        (16, 76),
        (17, 18),
        (19, 68),
        (21, 22),
        (23, 24),
        (25, 26),
        (27, 28),
        (29, 30),
        (31, 75),
        (32, 72),
        (33, 73),
        (34, 74),
        (35, 36),
        (37, 38),
        (41, 70),
        (42, 43),
        (44, 45),
        (47, 71),
        (48, 49),
        (50, 51),
        (52, 53),
        (54, 55),
        (56, 57),
        (58, 59),
        (60, 65),
        (61, 66),
        (62, 67),
        (63, 78),
        (64, 77),
        (93, 103),
        (94, 104),
        (95, 105),
        (96, 106),
        (97, 107),
        (108, 109),
        (111, 112),
        (114, 116),
        (117, 119),
        (118, 120),
        (194, 202),
        (195, 203),
        (196, 204),
        (197, 205),
        (198, 206),
        (199, 207),
        (200, 208),
        (201, 209),
    ];

    #[test]
    fn the_pairs_are_the_tables_repeated_timings() {
        let mut paired = 0;
        for n in (1..=u8::MAX).filter(|&n| vic_to_mode(n).is_some()) {
            let expected = PAIRS
                .iter()
                .find_map(|&(a, b)| (n == a).then_some(b).or((n == b).then_some(a)));
            assert_eq!(pair_of(n), expected, "VIC {n}");
            paired += usize::from(expected.is_some());
        }
        assert_eq!(paired, 2 * PAIRS.len());
        assert_eq!(pair_of(0), None);
    }

    #[test]
    fn with_no_stated_aspect_the_lower_member_is_the_vic_and_the_aspect_unknown() {
        let unstated = |n| {
            let mut mode = without_source(vic(n));
            mode.picture_aspect = None;
            mode
        };
        let bare = placed(&unstated(3), None, &VicMatchOptions::new()).unwrap();
        assert_eq!((bare.vic, bare.aspect_known), (2, false));
        assert!(bare.caveats.is_empty());
        let single = placed(&unstated(1), None, &VicMatchOptions::new()).unwrap();
        assert_eq!((single.vic, single.aspect_known), (1, false));
    }

    #[test]
    fn a_stated_aspect_that_is_a_members_selects_it() {
        let options = VicMatchOptions::new();
        for (aspect, vic_number) in [(R4_3, 2), (R16_9, 3)] {
            let got = placed(&stating(2, aspect), None, &options).unwrap();
            assert_eq!((got.vic, got.aspect_known), (vic_number, true));
            assert!(got.caveats.is_empty());
        }
        // The 16:9 / 64:27 pair: VICs 4 and 69.
        assert_eq!(placed(&stating(4, R64_27), None, &options).unwrap().vic, 69);
        assert_eq!(placed(&stating(4, R16_9), None, &options).unwrap().vic, 4);
        // A VIC with no pair keeps itself when the aspect is its own.
        assert_eq!(placed(&stating(1, R4_3), None, &options).unwrap().vic, 1);
    }

    /// The member each rule gives for each aspect, worked out apart from the lookup from each
    /// rule's definition and written out (NVIDIA's list pairs VICs 2 and 3, and VICs 4 and 69).
    #[test]
    fn the_rules_choose_the_members_worked_out_apart() {
        let nearest = VicMatchOptions::new();
        let nvidia = VicMatchOptions::new().with_aspect_rule(AspectRule::NvidiaPair);
        let first = VicMatchOptions::new().with_aspect_rule(AspectRule::FirstMatch);
        // (stated, 4:3/16:9 pair: nearest, NVIDIA; 16:9/64:27 pair: nearest, NVIDIA)
        let vectors = [
            (R1_1, 2, 2, 4, 4),
            (R5_4, 2, 2, 4, 4),
            (R4_3, 2, 2, 4, 4),
            (R16_10, 3, 2, 4, 4),
            (R15_9, 3, 2, 4, 4),
            (R16_9, 3, 3, 4, 4),
            (R64_27, 3, 2, 69, 69),
            (R256_135, 3, 3, 4, 4),
        ];
        for (aspect, near_43, nv_43, near_64, nv_64) in vectors {
            let ours =
                |n, options: &VicMatchOptions| placed(&stating(n, aspect), None, options).unwrap();
            assert_eq!(
                ours(2, &nearest).vic,
                near_43,
                "{aspect:?} nearest 4:3/16:9"
            );
            assert_eq!(ours(2, &nvidia).vic, nv_43, "{aspect:?} NVIDIA 4:3/16:9");
            assert_eq!(
                ours(4, &nearest).vic,
                near_64,
                "{aspect:?} nearest 16:9/64:27"
            );
            assert_eq!(ours(4, &nvidia).vic, nv_64, "{aspect:?} NVIDIA 16:9/64:27");
            // FirstMatch is the lower VIC unless a member's own aspect is the stated one.
            let lower = ours(2, &first);
            let is_member = aspect == R4_3 || aspect == R16_9;
            assert_eq!(lower.vic, if aspect == R16_9 { 3 } else { 2 });
            assert_eq!(lower.caveats.has(VicCaveat::AspectDiffers), !is_member);
        }
        // A stated aspect no member has is reported, a member's is not.
        let off = placed(&stating(2, R16_10), None, &nearest).unwrap();
        assert!(off.caveats.has(VicCaveat::AspectDiffers));
        assert!(
            placed(&stating(2, R16_9), None, &nearest)
                .unwrap()
                .caveats
                .is_empty()
        );
    }

    #[test]
    fn a_vic_with_no_pair_reports_a_different_stated_aspect_under_every_rule_but_strict() {
        for rule in [
            AspectRule::NearestMember,
            AspectRule::NvidiaPair,
            AspectRule::FirstMatch,
        ] {
            let options = VicMatchOptions::new().with_aspect_rule(rule);
            let got = placed(&stating(1, R16_9), None, &options).unwrap();
            assert_eq!(got.vic, 1, "{rule:?}");
            assert!(got.caveats.has(VicCaveat::AspectDiffers), "{rule:?}");
        }
        let strict = VicMatchOptions::new().with_aspect_rule(AspectRule::Strict);
        assert_eq!(
            placed(&stating(1, R16_9), None, &strict),
            Err(NoVic::AspectMismatch { vic: 1 })
        );
        // Strict still takes a member's own aspect, and a pair's neither is an error.
        assert_eq!(placed(&stating(2, R16_9), None, &strict).unwrap().vic, 3);
        assert_eq!(
            placed(&stating(2, R16_10), None, &strict),
            Err(NoVic::AspectMismatch { vic: 2 })
        );
    }

    #[test]
    fn a_carried_vic_is_kept_against_the_modes_aspect_with_a_caveat() {
        // VIC 3 is 16:9; the mode says 4:3.
        let mode = vic(3).with_picture_aspect(R4_3);
        let got = placed(&mode, None, &VicMatchOptions::new()).unwrap();
        assert_eq!((got.vic, got.aspect_known), (3, true));
        assert!(got.caveats.has(VicCaveat::AspectDiffers));
        // Its own aspect is no difference.
        let agreeing = placed(&vic(3), None, &VicMatchOptions::new()).unwrap();
        assert_eq!((agreeing.vic, agreeing.aspect_known), (3, true));
        assert!(agreeing.caveats.is_empty());
    }

    #[test]
    fn a_chosen_aspect_decides_the_member_whatever_the_mode_carries() {
        let options = VicMatchOptions::new();
        // VIC 2 carried, 16:9 chosen: VIC 3, with SourceVicDiffers.
        let got = placed(&vic(2), Some(R16_9), &options).unwrap();
        assert_eq!((got.vic, got.aspect_known), (3, true));
        assert!(got.caveats.has(VicCaveat::SourceVicDiffers));
        // VIC 3 carried, 4:3 chosen: VIC 2.
        assert_eq!(placed(&vic(3), Some(R4_3), &options).unwrap().vic, 2);
        // The carried member chosen: no caveat.
        let same = placed(&vic(3), Some(R16_9), &options).unwrap();
        assert_eq!(same.vic, 3);
        assert!(same.caveats.is_empty());
        // The 64:27 pair resolves the same way.
        assert_eq!(placed(&vic(4), Some(R64_27), &options).unwrap().vic, 69);
        // A chosen aspect for a VIC with no pair follows the rule.
        let odd = placed(&vic(1), Some(R16_9), &options).unwrap();
        assert_eq!(odd.vic, 1);
        assert!(odd.caveats.has(VicCaveat::AspectDiffers));
        // The chosen aspect replaces the mode's own.
        let mode = vic(2).with_picture_aspect(R4_3);
        assert_eq!(placed(&mode, Some(R16_9), &options).unwrap().vic, 3);
    }
}
