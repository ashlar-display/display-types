//! The mode-to-VIC lookup's engine, built in stages.
//!
//! Private until every setting is honoured: nothing here is exported, so no caller can get a
//! half-implemented rule. Done so far: the geometry comparison against one VIC's table row.

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the lookup that calls these is built in later steps"
    )
)]

use crate::{Scan, TimingFields, VideoMode};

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
}
