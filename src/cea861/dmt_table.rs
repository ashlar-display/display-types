use crate::{FieldRule, ModeSource, RefreshRate, Scan, StereoMode, SyncDefinition, VideoMode};

/// Look up a VESA DMT ID and return the corresponding `VideoMode`, or `None`
/// if the ID is not in the standard table.
///
/// Source: VESA DMT v1.13, Table 2-1 (cross-referenced against Linux kernel
/// `drivers/gpu/drm/drm_edid.c`). The horizontal blanking is the kernel's
/// `htotal - hdisplay`, cross-checked against libdisplay-info's `dmt-table.c` (generated
/// from the DMT 1.13 PDF). For 0x04 and 0x05 (640×480 @ 60/72 Hz) DMT has an 8-pixel and
/// 8-line border on each side; this table, like the kernel's, folds one border into each
/// porch (0x04: front porch 8 + 8, back porch 40 + 8; vertically likewise), so their
/// blanking is 16 more than DMT's. 0x57/0x58 (CVT-RB v2) are not in libdisplay-info's
/// table. Porches were checked against libdisplay-info, the kernel and edid-decode's DMT
/// table (`utils/edid-decode/parse-base-block.cpp`, v4l-utils); sync polarities against
/// the kernel and edid-decode (libdisplay-info has none), and 0x0F's also against DMT 1.10.
/// For 0x52 (1920×1080 @ 60 Hz) the kernel has negative sync; edid-decode and CTA-861's
/// 1080p60 have positive, which this table keeps.
///
/// When two DMT IDs share the same resolution and refresh rate (one Reduced
/// Blanking variant, one standard), both map to distinct `VideoMode` values with
/// different timing parameters. The interlaced 1024×768 entry (0x0F) is included, at its
/// nominal 87 Hz field rate (VESA E-EDID A.2, Table 3.18, names it "1024×768 @ 87 Hz
/// interlaced"); it follows the convention documented on [`VideoMode`]:
/// `height` 768 is the frame's active lines, `scan` is
/// `Scan::Interlaced(FieldRule::SecondFieldLonger)`, and `v_blank` 24 and the porches are
/// the first field's (the frame has 817 lines). 0x58 (4096×2160 @ 59.94 Hz) is stored as
/// 60000/1001 Hz.
///
/// `v_blank` is the kernel's `vtotal - vdisplay` from `drm_dmt_modes`; for 0x0F, the
/// kernel's interlaced rule `(vtotal - 1) / 2 - vdisplay / 2`. It equals libdisplay-info's
/// `vert_blank + 2 × vert_border` where that table has the ID.
pub fn dmt_to_mode(id: u16) -> Option<VideoMode> {
    // Columns: width, height, refresh_rate, interlaced,
    //          h_front_porch, h_sync_width, h_blank, v_front_porch, v_sync_width, v_blank,
    //          h_sync_positive, v_sync_positive, pixel_clock_khz
    macro_rules! e {
        ($w:expr, $h:expr, $rr:expr, $i:expr,
         $hfp:expr, $hsw:expr, $hb:expr, $vfp:expr, $vsw:expr, $vb:expr,
         $hp:expr, $vp:expr, $pc:expr) => {
            VideoMode::new($w, $h, $rr as u32, false)
                .with_scan(if $i {
                    Scan::Interlaced(FieldRule::SecondFieldLonger)
                } else {
                    Scan::Progressive
                })
                .with_detailed_timing(
                    $pc,
                    $hfp,
                    $hsw,
                    $vfp,
                    $vsw,
                    0,
                    0,
                    StereoMode::None,
                    Some(SyncDefinition::DigitalSeparate {
                        h_sync_positive: $hp,
                        v_sync_positive: $vp,
                    }),
                )
                .with_h_blank($hb)
                .with_v_blank($vb)
        };
    }

    let mode = match id {
        // 640×350
        0x01 => e!(
            640, 350, 85, false, 32, 64, 192, 32, 3, 95, true, false, 31500
        ),
        // 640×400
        0x02 => e!(
            640, 400, 85, false, 32, 64, 192, 1, 3, 45, false, true, 31500
        ),
        // 720×400
        0x03 => e!(
            720, 400, 85, false, 36, 72, 216, 1, 3, 46, false, true, 35500
        ),
        // 640×480
        0x04 => e!(
            640, 480, 60, false, 16, 96, 160, 10, 2, 45, false, false, 25175
        ),
        0x05 => e!(
            640, 480, 72, false, 24, 40, 192, 9, 3, 40, false, false, 31500
        ),
        0x06 => e!(
            640, 480, 75, false, 16, 64, 200, 1, 3, 20, false, false, 31500
        ),
        0x07 => e!(
            640, 480, 85, false, 56, 56, 192, 1, 3, 29, false, false, 36000
        ),
        // 800×600
        0x08 => e!(
            800, 600, 56, false, 24, 72, 224, 1, 2, 25, true, true, 36000
        ),
        0x09 => e!(
            800, 600, 60, false, 40, 128, 256, 1, 4, 28, true, true, 40000
        ),
        0x0A => e!(
            800, 600, 72, false, 56, 120, 240, 37, 6, 66, true, true, 50000
        ),
        0x0B => e!(
            800, 600, 75, false, 16, 80, 256, 1, 3, 25, true, true, 49500
        ),
        0x0C => e!(
            800, 600, 85, false, 32, 64, 248, 1, 3, 31, true, true, 56250
        ),
        0x0D => e!(
            800, 600, 120, false, 48, 32, 160, 3, 4, 36, true, false, 73250
        ), // RB
        // 848×480
        0x0E => e!(
            848, 480, 60, false, 16, 112, 240, 6, 8, 37, true, true, 33750
        ),
        // 1024×768i (interlaced)
        0x0F => e!(
            1024, 768, 87, true, 8, 176, 240, 0, 4, 24, true, true, 44900
        ),
        // 1024×768
        0x10 => e!(
            1024, 768, 60, false, 24, 136, 320, 3, 6, 38, false, false, 65000
        ),
        0x11 => e!(
            1024, 768, 70, false, 24, 136, 304, 3, 6, 38, false, false, 75000
        ),
        0x12 => e!(
            1024, 768, 75, false, 16, 96, 288, 1, 3, 32, true, true, 78750
        ),
        0x13 => e!(
            1024, 768, 85, false, 48, 96, 352, 1, 3, 40, true, true, 94500
        ),
        0x14 => e!(
            1024, 768, 120, false, 48, 32, 160, 3, 4, 45, true, false, 115500
        ), // RB
        // 1152×864
        0x15 => e!(
            1152, 864, 75, false, 64, 128, 448, 1, 3, 36, true, true, 108000
        ),
        // 1280×768
        0x16 => e!(
            1280, 768, 60, false, 48, 32, 160, 3, 7, 22, true, false, 68250
        ), // RB
        0x17 => e!(
            1280, 768, 60, false, 64, 128, 384, 3, 7, 30, false, true, 79500
        ),
        0x18 => e!(
            1280, 768, 75, false, 80, 128, 416, 3, 7, 37, false, true, 102250
        ),
        0x19 => e!(
            1280, 768, 85, false, 80, 136, 432, 3, 7, 41, false, true, 117500
        ),
        0x1A => e!(
            1280, 768, 120, false, 48, 32, 160, 3, 7, 45, true, false, 140250
        ), // RB
        // 1280×800
        0x1B => e!(
            1280, 800, 60, false, 48, 32, 160, 3, 6, 23, true, false, 71000
        ), // RB
        0x1C => e!(
            1280, 800, 60, false, 72, 128, 400, 3, 6, 31, false, true, 83500
        ),
        0x1D => e!(
            1280, 800, 75, false, 80, 128, 416, 3, 6, 38, false, true, 106500
        ),
        0x1E => e!(
            1280, 800, 85, false, 80, 136, 432, 3, 6, 43, false, true, 122500
        ),
        0x1F => e!(
            1280, 800, 120, false, 48, 32, 160, 3, 6, 47, true, false, 146250
        ), // RB
        // 1280×960
        0x20 => e!(
            1280, 960, 60, false, 96, 112, 520, 1, 3, 40, true, true, 108000
        ),
        0x21 => e!(
            1280, 960, 85, false, 64, 160, 448, 1, 3, 51, true, true, 148500
        ),
        0x22 => e!(
            1280, 960, 120, false, 48, 32, 160, 3, 4, 57, true, false, 175500
        ), // RB
        // 1280×1024
        0x23 => e!(
            1280, 1024, 60, false, 48, 112, 408, 1, 3, 42, true, true, 108000
        ),
        0x24 => e!(
            1280, 1024, 75, false, 16, 144, 408, 1, 3, 42, true, true, 135000
        ),
        0x25 => e!(
            1280, 1024, 85, false, 64, 160, 448, 1, 3, 48, true, true, 157500
        ),
        0x26 => e!(
            1280, 1024, 120, false, 48, 32, 160, 3, 7, 60, true, false, 187250
        ), // RB
        // 1360×768
        0x27 => e!(
            1360, 768, 60, false, 64, 112, 432, 3, 6, 27, true, true, 85500
        ),
        0x28 => e!(
            1360, 768, 120, false, 48, 32, 160, 3, 5, 45, true, false, 148250
        ), // RB
        // 1400×1050
        0x29 => e!(
            1400, 1050, 60, false, 48, 32, 160, 3, 4, 30, true, false, 101000
        ), // RB
        0x2A => e!(
            1400, 1050, 60, false, 88, 144, 464, 3, 4, 39, false, true, 121750
        ),
        0x2B => e!(
            1400, 1050, 75, false, 104, 144, 496, 3, 4, 49, false, true, 156000
        ),
        0x2C => e!(
            1400, 1050, 85, false, 104, 152, 512, 3, 4, 55, false, true, 179500
        ),
        0x2D => e!(
            1400, 1050, 120, false, 48, 32, 160, 3, 4, 62, true, false, 208000
        ), // RB
        // 1440×900
        0x2E => e!(
            1440, 900, 60, false, 48, 32, 160, 3, 6, 26, true, false, 88750
        ), // RB
        0x2F => e!(
            1440, 900, 60, false, 80, 152, 464, 3, 6, 34, false, true, 106500
        ),
        0x30 => e!(
            1440, 900, 75, false, 96, 152, 496, 3, 6, 42, false, true, 136750
        ),
        0x31 => e!(
            1440, 900, 85, false, 104, 152, 512, 3, 6, 48, false, true, 157000
        ),
        0x32 => e!(
            1440, 900, 120, false, 48, 32, 160, 3, 6, 53, true, false, 182750
        ), // RB
        // 1600×1200
        0x33 => e!(
            1600, 1200, 60, false, 64, 192, 560, 1, 3, 50, true, true, 162000
        ),
        0x34 => e!(
            1600, 1200, 65, false, 64, 192, 560, 1, 3, 50, true, true, 175500
        ),
        0x35 => e!(
            1600, 1200, 70, false, 64, 192, 560, 1, 3, 50, true, true, 189000
        ),
        0x36 => e!(
            1600, 1200, 75, false, 64, 192, 560, 1, 3, 50, true, true, 202500
        ),
        0x37 => e!(
            1600, 1200, 85, false, 64, 192, 560, 1, 3, 50, true, true, 229500
        ),
        0x38 => e!(
            1600, 1200, 120, false, 48, 32, 160, 3, 4, 71, true, false, 268250
        ), // RB
        // 1680×1050
        0x39 => e!(
            1680, 1050, 60, false, 48, 32, 160, 3, 6, 30, true, false, 119000
        ), // RB
        0x3A => e!(
            1680, 1050, 60, false, 104, 176, 560, 3, 6, 39, false, true, 146250
        ),
        0x3B => e!(
            1680, 1050, 75, false, 120, 176, 592, 3, 6, 49, false, true, 187000
        ),
        0x3C => e!(
            1680, 1050, 85, false, 128, 176, 608, 3, 6, 55, false, true, 214750
        ),
        0x3D => e!(
            1680, 1050, 120, false, 48, 32, 160, 3, 6, 62, true, false, 245500
        ), // RB
        // 1792×1344
        0x3E => e!(
            1792, 1344, 60, false, 128, 200, 656, 1, 3, 50, false, true, 204750
        ),
        0x3F => e!(
            1792, 1344, 75, false, 96, 216, 664, 1, 3, 73, false, true, 261000
        ),
        0x40 => e!(
            1792, 1344, 120, false, 48, 32, 160, 3, 4, 79, true, false, 333250
        ), // RB
        // 1856×1392
        0x41 => e!(
            1856, 1392, 60, false, 96, 224, 672, 1, 3, 47, false, true, 218250
        ),
        0x42 => e!(
            1856, 1392, 75, false, 128, 224, 704, 1, 3, 108, false, true, 288000
        ),
        0x43 => e!(
            1856, 1392, 120, false, 48, 32, 160, 3, 4, 82, true, false, 356500
        ), // RB
        // 1920×1200
        0x44 => e!(
            1920, 1200, 60, false, 48, 32, 160, 3, 6, 35, true, false, 154000
        ), // RB
        0x45 => e!(
            1920, 1200, 60, false, 136, 200, 672, 3, 6, 45, false, true, 193250
        ),
        0x46 => e!(
            1920, 1200, 75, false, 136, 208, 688, 3, 6, 55, false, true, 245250
        ),
        0x47 => e!(
            1920, 1200, 85, false, 144, 208, 704, 3, 6, 62, false, true, 281250
        ),
        0x48 => e!(
            1920, 1200, 120, false, 48, 32, 160, 3, 6, 71, true, false, 317000
        ), // RB
        // 1920×1440
        0x49 => e!(
            1920, 1440, 60, false, 128, 208, 680, 1, 3, 60, false, true, 234000
        ),
        0x4A => e!(
            1920, 1440, 75, false, 144, 224, 720, 1, 3, 60, false, true, 297000
        ),
        0x4B => e!(
            1920, 1440, 120, false, 48, 32, 160, 3, 4, 85, true, false, 380500
        ), // RB
        // 2560×1600
        0x4C => e!(
            2560, 1600, 60, false, 48, 32, 160, 3, 6, 46, true, false, 268500
        ), // RB
        0x4D => e!(
            2560, 1600, 60, false, 192, 280, 944, 3, 6, 58, false, true, 348500
        ),
        0x4E => e!(
            2560, 1600, 75, false, 208, 280, 976, 3, 6, 72, false, true, 443250
        ),
        0x4F => e!(
            2560, 1600, 85, false, 208, 280, 976, 3, 6, 82, false, true, 505250
        ),
        0x50 => e!(
            2560, 1600, 120, false, 48, 32, 160, 3, 6, 94, true, false, 552750
        ), // RB
        // Additional VESA DMT 1.13 entries (codes 0x51–0x58)
        0x51 => e!(
            1366, 768, 60, false, 70, 143, 426, 3, 3, 30, true, true, 85500
        ),
        0x52 => e!(
            1920, 1080, 60, false, 88, 44, 280, 4, 5, 45, true, true, 148500
        ),
        0x53 => e!(
            1600, 900, 60, false, 24, 80, 200, 1, 3, 100, true, true, 108000
        ), // RB
        0x54 => e!(
            2048, 1152, 60, false, 26, 80, 202, 1, 3, 48, true, true, 162000
        ), // RB
        0x55 => e!(
            1280, 720, 60, false, 110, 40, 370, 5, 5, 30, true, true, 74250
        ),
        0x56 => e!(
            1366, 768, 60, false, 14, 56, 134, 1, 3, 32, true, true, 72000
        ),
        0x57 => e!(
            4096, 2160, 60, false, 8, 32, 80, 48, 8, 62, true, false, 556744
        ),
        // 0x58 is the only fractional-rate DMT entry (59.94 Hz); the `e!` macro casts
        // its rate token via `as u32`, which can't accept a non-integer expression,
        // so this entry is expanded inline.
        0x58 => VideoMode::new(4096, 2160, RefreshRate::fractional(60000, 1001), false)
            .with_detailed_timing(
                556188,
                8,
                32,
                48,
                8,
                0,
                0,
                StereoMode::None,
                Some(SyncDefinition::DigitalSeparate {
                    h_sync_positive: true,
                    v_sync_positive: false,
                }),
            )
            .with_h_blank(80)
            .with_v_blank(62),
        _ => return None,
    };
    Some(mode.with_source(ModeSource::DmtId(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmt_id_is_preserved_in_source() {
        let mode = dmt_to_mode(0x52).unwrap(); // 1920×1080 @ 60 Hz
        assert_eq!(mode.width, 1920);
        assert_eq!(mode.height, 1080);
        assert_eq!(mode.source, Some(ModeSource::DmtId(0x52)));
    }

    #[test]
    fn unknown_dmt_id_returns_none() {
        assert!(dmt_to_mode(0x00).is_none());
        assert!(dmt_to_mode(0x59).is_none());
    }

    #[test]
    fn dmt_0x58_uses_fractional_ntsc_rate() {
        let mode = dmt_to_mode(0x58).unwrap();
        assert_eq!(mode.width, 4096);
        assert_eq!(mode.height, 2160);
        assert_eq!(
            mode.refresh_rate,
            Some(RefreshRate::fractional(60000, 1001))
        );
        assert_eq!(mode.pixel_clock_khz, Some(556_188));
        assert_eq!(mode.source, Some(ModeSource::DmtId(0x58)));
    }

    #[test]
    fn dmt_h_blank() {
        assert_eq!(dmt_to_mode(0x52).unwrap().h_blank, Some(280)); // 1920×1080 @ 60
        // 640×480 @ 60: DMT's 8-pixel borders are folded into the porches here.
        assert_eq!(dmt_to_mode(0x04).unwrap().h_blank, Some(160));
        // 4096×2160 @ 59.94 (CVT-RB v2, expanded inline).
        assert_eq!(dmt_to_mode(0x58).unwrap().h_blank, Some(80));
    }

    #[test]
    fn dmt_v_blank() {
        // 1024×768 @ 87 Hz interlaced: first field's blanking, 817 lines in the frame.
        let m = dmt_to_mode(0x0F).unwrap();
        assert_eq!(m.height, 768);
        assert_eq!(m.refresh_rate, Some(RefreshRate::integral(87)));
        assert_eq!(m.scan, Scan::Interlaced(FieldRule::SecondFieldLonger));
        assert_eq!(m.v_blank, Some(24));
        assert_eq!(m.frame_total_lines(), Some(817));
        // 640×480 @ 60: DMT's 8-line borders are folded into the porches, 29 + 16.
        let m = dmt_to_mode(0x04).unwrap();
        assert_eq!(m.scan, Scan::Progressive);
        assert_eq!(m.v_blank, Some(45));
        assert_eq!(m.frame_total_lines(), Some(525));
        // 1024×768 @ 60.
        let m = dmt_to_mode(0x10).unwrap();
        assert_eq!(m.scan, Scan::Progressive);
        assert_eq!(m.v_blank, Some(38));
        assert_eq!(m.frame_total_lines(), Some(806));
    }

    #[test]
    fn every_dmt_entry_has_v_blank_and_only_0x0f_is_interlaced() {
        for id in 0x01..=0x58 {
            if let Some(mode) = dmt_to_mode(id) {
                let v_blank = mode
                    .v_blank
                    .unwrap_or_else(|| panic!("DMT {id:#04x} has no v_blank"));
                assert!(
                    v_blank >= mode.v_front_porch + mode.v_sync_width,
                    "DMT {id:#04x}: v_blank {v_blank} below front porch + sync"
                );
                assert_eq!(mode.is_interlaced(), id == 0x0F, "DMT {id:#04x}");
                assert!(mode.frame_total_lines().is_some(), "DMT {id:#04x}");
            }
        }
    }

    #[test]
    fn every_dmt_entry_has_h_blank() {
        for id in 0x01..=0x58 {
            if let Some(mode) = dmt_to_mode(id) {
                let h_blank = mode
                    .h_blank
                    .unwrap_or_else(|| panic!("DMT {id:#04x} has no h_blank"));
                assert!(
                    h_blank >= mode.h_front_porch + mode.h_sync_width,
                    "DMT {id:#04x}: h_blank {h_blank} below front porch + sync"
                );
            }
        }
    }

    /// The timing of `mode`: (h_front_porch, h_sync_width, v_front_porch, v_sync_width,
    /// h_sync_positive, v_sync_positive).
    fn timing(mode: &VideoMode) -> (u16, u16, u16, u16, bool, bool) {
        let Some(SyncDefinition::DigitalSeparate {
            h_sync_positive,
            v_sync_positive,
        }) = mode.sync
        else {
            panic!("expected digital separate sync");
        };
        (
            mode.h_front_porch,
            mode.h_sync_width,
            mode.v_front_porch,
            mode.v_sync_width,
            h_sync_positive,
            v_sync_positive,
        )
    }

    #[test]
    fn dmt_rows_corrected_against_dmt() {
        // 1600×900 and 2048×1152 @ 60 Hz held CVT-RB porches; DMT 1.13 has its own.
        let m = dmt_to_mode(0x53).unwrap();
        assert_eq!(timing(&m), (24, 80, 1, 3, true, true));
        assert_eq!(m.h_blank, Some(200));
        let m = dmt_to_mode(0x54).unwrap();
        assert_eq!(timing(&m), (26, 80, 1, 3, true, true));
        assert_eq!(m.h_blank, Some(202));
        // 1024×768i @ 43 Hz: positive sync (DMT 1.10).
        assert_eq!(
            timing(&dmt_to_mode(0x0F).unwrap()),
            (8, 176, 0, 4, true, true)
        );
        // 4096×2160 @ 60 and 59.94 Hz (CVT-RB v2): negative vertical sync.
        assert_eq!(
            timing(&dmt_to_mode(0x57).unwrap()),
            (8, 32, 48, 8, true, false)
        );
        assert_eq!(
            timing(&dmt_to_mode(0x58).unwrap()),
            (8, 32, 48, 8, true, false)
        );
    }
}
