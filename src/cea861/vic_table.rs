use crate::mode_source::{HdmiVic, TimingCode, Vic};
use crate::{FieldRule, ModeSource, PictureAspect, Scan, StereoMode, SyncDefinition, VideoMode};

/// The picture aspect of each VIC in the table, `None` for a VIC the table does not hold.
///
/// Linux's CEA mode table, libdisplay-info's table (generated from the standard) and NVIDIA's
/// table state the same aspect for every one of the 154 VICs; two VICs that share a pixel grid
/// (2 and 3: 720×480) differ only here.
fn vic_picture_aspect(vic: u8) -> Option<PictureAspect> {
    Some(match vic {
        1 | 2 | 6 | 8 | 10 | 12 | 14 | 17 | 21 | 23 | 25 | 27 | 29 | 35 | 37 | 42 | 44 | 48
        | 50 | 52 | 54 | 56 | 58 => PictureAspect::R4_3,
        3..=5
        | 7
        | 9
        | 11
        | 13
        | 15
        | 16
        | 18..=20
        | 22
        | 24
        | 26
        | 28
        | 30..=34
        | 36
        | 38..=41
        | 43
        | 45..=47
        | 49
        | 51
        | 53
        | 55
        | 57
        | 59..=64
        | 93..=97
        | 108
        | 111
        | 114
        | 117
        | 118
        | 194..=201 => PictureAspect::R16_9,
        65..=92 | 103..=107 | 109 | 110 | 112 | 113 | 116 | 119..=127 | 193 | 202..=217 => {
            PictureAspect::R64_27
        }
        98..=102 | 115 | 218 | 219 => PictureAspect::R256_135,
        _ => return None,
    })
}

/// The VIC whose timing an HDMI Video Identification Code (HDMI_VIC) stands for, or `None`
/// for a code outside 1 to 4.
///
/// HDMI_VIC 1 to 4 are four 4K timings, each the timing of a CTA VIC: edid-decode maps them
/// to VICs 95, 94, 93 and 98 (`parse-cta-block.cpp:269`), Linux's table repeats those VICs'
/// timings (`drm_edid.c:1624`), and NVIDIA's has the same totals (`nvt_edidext_861.c:426`).
///
/// - 1: 3840×2160 at 30 Hz, VIC 95
/// - 2: 3840×2160 at 25 Hz, VIC 94
/// - 3: 3840×2160 at 24 Hz, VIC 93
/// - 4: 4096×2160 at 24 Hz, VIC 98
pub const fn hdmi_vic_to_vic(hdmi_vic: u8) -> Option<u8> {
    match hdmi_vic {
        1 => Some(95),
        2 => Some(94),
        3 => Some(93),
        4 => Some(98),
        _ => None,
    }
}

/// Returns the [`VideoMode`] for an HDMI Video Identification Code (HDMI_VIC), or `None` for
/// a code outside 1 to 4.
///
/// The full timing (pixel clock, porches, sync, blanking) and the picture aspect are those of
/// the VIC the code stands for ([`hdmi_vic_to_vic`]), at the integral rate. The mode's
/// `source` is the HDMI_VIC, `Table(HdmiVic(n))`, not the VIC it borrows the timing from: a
/// mode taken from a sink's HDMI_VIC list keeps that origin, as [`vic_to_mode`]'s modes keep
/// theirs.
pub fn hdmi_vic_to_mode(hdmi_vic: u8) -> Option<VideoMode> {
    let mode = vic_to_mode(hdmi_vic_to_vic(hdmi_vic)?)?;
    Some(
        mode.with_source(ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(
            u16::from(hdmi_vic),
        )))),
    )
}

/// Returns the [`VideoMode`] for the given CTA-861 Video Identification Code (VIC),
/// or `None` if the VIC is not in the table (VICs 1–127 and 193–219; 0 and 128–192 are not
/// defined).
///
/// The timings are the standard's VIC table, and `picture_aspect` is each VIC's own (4:3 for
/// VIC 2, 16:9 for VIC 3). The horizontal blanking
/// (`h_front + h_sync + h_back`) is from libdisplay-info's `cta-vic-table.c`, which is
/// generated from the standard, and agrees with the Linux kernel's `drm_edid.c` CTA mode
/// table for every VIC (the kernel stores pixel-repeated modes at half width and clock).
///
/// The vertical blanking (`v_front + v_sync + v_back`) is from libdisplay-info's
/// `cta-vic-table.c` too; for an interlaced mode it is the first field's, and agrees with the
/// kernel's frame table (`vtotal` odd: `(vtotal - 1) / 2 - vdisplay / 2`; VIC 39, with 1250
/// lines: `1250 / 2 - 540`). Interlaced modes follow the convention documented on
/// [`VideoMode`]:
///
/// - `height` is the frame's active lines (1080 for VIC 5), and `refresh_rate` is the field
///   rate (60);
/// - `v_front_porch`, `v_sync_width` and `v_blank` are the first field's;
/// - `scan` is `Scan::Interlaced(FieldRule::SecondFieldLonger)` (the frame has
///   2 × `v_blank` + 1 blanking lines, 1125 in all for VIC 5), except VIC 39 (1080i50 with
///   1250 lines), which is `Scan::Interlaced(FieldRule::FieldsEqual)`.
pub fn vic_to_mode(vic: u8) -> Option<VideoMode> {
    // Columns: (width, height, refresh_hz, interlaced,
    //           h_front_porch, h_sync_width, h_blank,
    //           v_front_porch, v_sync_width, v_blank,
    //           v_sync_positive, h_sync_positive,
    //           pixel_clock_khz)
    #[allow(clippy::type_complexity)]
    let (w, h, r, interlaced, hfp, hsw, hblank, vfp, vsw, vblank, vpos, hpos, pixel_clock_khz): (
        u16,
        u16,
        u16,
        bool,
        u16,
        u16,
        u16,
        u16,
        u16,
        u16,
        bool,
        bool,
        u32,
    ) = match vic {
        // --- NTSC-derived 60 Hz family ---
        1 => (
            640, 480, 60, false, 16, 96, 160, 10, 2, 45, false, false, 25175,
        ),
        2 => (
            720, 480, 60, false, 16, 62, 138, 9, 6, 45, false, false, 27000,
        ),
        3 => (
            720, 480, 60, false, 16, 62, 138, 9, 6, 45, false, false, 27000,
        ),
        4 => (
            1280, 720, 60, false, 110, 40, 370, 5, 5, 30, true, true, 74250,
        ),
        5 => (
            1920, 1080, 60, true, 88, 44, 280, 2, 5, 22, true, true, 74250,
        ),
        6 => (
            1440, 480, 60, true, 38, 124, 276, 4, 3, 22, false, false, 27000,
        ),
        7 => (
            1440, 480, 60, true, 38, 124, 276, 4, 3, 22, false, false, 27000,
        ),
        8 => (
            1440, 240, 60, false, 38, 124, 276, 4, 3, 22, false, false, 27000,
        ),
        9 => (
            1440, 240, 60, false, 38, 124, 276, 4, 3, 22, false, false, 27000,
        ),
        10 => (
            2880, 480, 60, true, 76, 248, 552, 4, 3, 22, false, false, 54000,
        ),
        11 => (
            2880, 480, 60, true, 76, 248, 552, 4, 3, 22, false, false, 54000,
        ),
        12 => (
            2880, 240, 60, false, 76, 248, 552, 4, 3, 22, false, false, 54000,
        ),
        13 => (
            2880, 240, 60, false, 76, 248, 552, 4, 3, 22, false, false, 54000,
        ),
        14 => (
            1440, 480, 60, false, 32, 124, 276, 9, 6, 45, false, false, 54000,
        ),
        15 => (
            1440, 480, 60, false, 32, 124, 276, 9, 6, 45, false, false, 54000,
        ),
        16 => (
            1920, 1080, 60, false, 88, 44, 280, 4, 5, 45, true, true, 148500,
        ),
        // --- PAL-derived 50 Hz family ---
        17 => (
            720, 576, 50, false, 12, 64, 144, 5, 5, 49, false, false, 27000,
        ),
        18 => (
            720, 576, 50, false, 12, 64, 144, 5, 5, 49, false, false, 27000,
        ),
        19 => (
            1280, 720, 50, false, 440, 40, 700, 5, 5, 30, true, true, 74250,
        ),
        20 => (
            1920, 1080, 50, true, 528, 44, 720, 2, 5, 22, true, true, 74250,
        ),
        21 => (
            1440, 576, 50, true, 24, 126, 288, 2, 3, 24, false, false, 27000,
        ),
        22 => (
            1440, 576, 50, true, 24, 126, 288, 2, 3, 24, false, false, 27000,
        ),
        23 => (
            1440, 288, 50, false, 24, 126, 288, 2, 3, 24, false, false, 27000,
        ),
        24 => (
            1440, 288, 50, false, 24, 126, 288, 2, 3, 24, false, false, 27000,
        ),
        25 => (
            2880, 576, 50, true, 48, 252, 576, 2, 3, 24, false, false, 54000,
        ),
        26 => (
            2880, 576, 50, true, 48, 252, 576, 2, 3, 24, false, false, 54000,
        ),
        27 => (
            2880, 288, 50, false, 48, 252, 576, 2, 3, 24, false, false, 54000,
        ),
        28 => (
            2880, 288, 50, false, 48, 252, 576, 2, 3, 24, false, false, 54000,
        ),
        29 => (
            1440, 576, 50, false, 24, 128, 288, 5, 5, 49, false, false, 54000,
        ),
        30 => (
            1440, 576, 50, false, 24, 128, 288, 5, 5, 49, false, false, 54000,
        ),
        31 => (
            1920, 1080, 50, false, 528, 44, 720, 4, 5, 45, true, true, 148500,
        ),
        // --- 1080p low-rate variants ---
        32 => (
            1920, 1080, 24, false, 638, 44, 830, 4, 5, 45, true, true, 74250,
        ),
        33 => (
            1920, 1080, 25, false, 528, 44, 720, 4, 5, 45, true, true, 74250,
        ),
        34 => (
            1920, 1080, 30, false, 88, 44, 280, 4, 5, 45, true, true, 74250,
        ),
        // --- 2880-wide pixel-quadrupled formats ---
        35 => (
            2880, 480, 60, false, 64, 248, 552, 9, 6, 45, false, false, 108000,
        ),
        36 => (
            2880, 480, 60, false, 64, 248, 552, 9, 6, 45, false, false, 108000,
        ),
        37 => (
            2880, 576, 50, false, 48, 256, 576, 5, 5, 49, false, false, 108000,
        ),
        38 => (
            2880, 576, 50, false, 48, 256, 576, 5, 5, 49, false, false, 108000,
        ),
        // --- SMPTE 295M 1080i50 (1250-line system) ---
        39 => (
            1920, 1080, 50, true, 32, 168, 384, 23, 5, 85, false, true, 72000,
        ),
        // --- 100 Hz family ---
        40 => (
            1920, 1080, 100, true, 528, 44, 720, 2, 5, 22, true, true, 148500,
        ),
        41 => (
            1280, 720, 100, false, 440, 40, 700, 5, 5, 30, true, true, 148500,
        ),
        42 => (
            720, 576, 100, false, 12, 64, 144, 5, 5, 49, false, false, 54000,
        ),
        43 => (
            720, 576, 100, false, 12, 64, 144, 5, 5, 49, false, false, 54000,
        ),
        44 => (
            1440, 576, 100, true, 24, 126, 288, 2, 3, 24, false, false, 54000,
        ),
        45 => (
            1440, 576, 100, true, 24, 126, 288, 2, 3, 24, false, false, 54000,
        ),
        // --- 120 Hz family ---
        46 => (
            1920, 1080, 120, true, 88, 44, 280, 2, 5, 22, true, true, 148500,
        ),
        47 => (
            1280, 720, 120, false, 110, 40, 370, 5, 5, 30, true, true, 148500,
        ),
        48 => (
            720, 480, 120, false, 16, 62, 138, 9, 6, 45, false, false, 54000,
        ),
        49 => (
            720, 480, 120, false, 16, 62, 138, 9, 6, 45, false, false, 54000,
        ),
        50 => (
            1440, 480, 120, true, 38, 124, 276, 4, 3, 22, false, false, 54000,
        ),
        51 => (
            1440, 480, 120, true, 38, 124, 276, 4, 3, 22, false, false, 54000,
        ),
        // --- 200 Hz family ---
        52 => (
            720, 576, 200, false, 12, 64, 144, 5, 5, 49, false, false, 108000,
        ),
        53 => (
            720, 576, 200, false, 12, 64, 144, 5, 5, 49, false, false, 108000,
        ),
        54 => (
            1440, 576, 200, true, 24, 126, 288, 2, 3, 24, false, false, 108000,
        ),
        55 => (
            1440, 576, 200, true, 24, 126, 288, 2, 3, 24, false, false, 108000,
        ),
        // --- 240 Hz family ---
        56 => (
            720, 480, 240, false, 16, 62, 138, 9, 6, 45, false, false, 108000,
        ),
        57 => (
            720, 480, 240, false, 16, 62, 138, 9, 6, 45, false, false, 108000,
        ),
        58 => (
            1440, 480, 240, true, 38, 124, 276, 4, 3, 22, false, false, 108000,
        ),
        59 => (
            1440, 480, 240, true, 38, 124, 276, 4, 3, 22, false, false, 108000,
        ),
        // --- 720p low-rate variants ---
        // Htotal=3300 for 24/30 Hz; Htotal=3960 for 25 Hz (same blanking, different pixel clock)
        60 => (
            1280, 720, 24, false, 1760, 40, 2020, 5, 5, 30, true, true, 59400,
        ),
        61 => (
            1280, 720, 25, false, 2420, 40, 2680, 5, 5, 30, true, true, 74250,
        ),
        62 => (
            1280, 720, 30, false, 1760, 40, 2020, 5, 5, 30, true, true, 74250,
        ),
        // --- 1080p high-rate ---
        63 => (
            1920, 1080, 120, false, 88, 44, 280, 4, 5, 45, true, true, 297000,
        ),
        64 => (
            1920, 1080, 100, false, 528, 44, 720, 4, 5, 45, true, true, 297000,
        ),

        // --- VICs 65–127, 193–219 ---

        // 720p aliases (same timings as earlier VICs)
        65 => (
            1280, 720, 24, false, 1760, 40, 2020, 5, 5, 30, true, true, 59400,
        ), // = VIC 60
        66 => (
            1280, 720, 25, false, 2420, 40, 2680, 5, 5, 30, true, true, 74250,
        ), // = VIC 61
        67 => (
            1280, 720, 30, false, 1760, 40, 2020, 5, 5, 30, true, true, 74250,
        ), // = VIC 62
        68 => (
            1280, 720, 50, false, 440, 40, 700, 5, 5, 30, true, true, 74250,
        ), // = VIC 19
        69 => (
            1280, 720, 60, false, 110, 40, 370, 5, 5, 30, true, true, 74250,
        ), // = VIC 4
        70 => (
            1280, 720, 100, false, 440, 40, 700, 5, 5, 30, true, true, 148500,
        ), // = VIC 41
        71 => (
            1280, 720, 120, false, 110, 40, 370, 5, 5, 30, true, true, 148500,
        ), // = VIC 47

        // 1080p aliases
        72 => (
            1920, 1080, 24, false, 638, 44, 830, 4, 5, 45, true, true, 74250,
        ), // = VIC 32
        73 => (
            1920, 1080, 25, false, 528, 44, 720, 4, 5, 45, true, true, 74250,
        ), // = VIC 33
        74 => (
            1920, 1080, 30, false, 88, 44, 280, 4, 5, 45, true, true, 74250,
        ), // = VIC 34
        75 => (
            1920, 1080, 50, false, 528, 44, 720, 4, 5, 45, true, true, 148500,
        ), // = VIC 31
        76 => (
            1920, 1080, 60, false, 88, 44, 280, 4, 5, 45, true, true, 148500,
        ), // = VIC 16
        77 => (
            1920, 1080, 100, false, 528, 44, 720, 4, 5, 45, true, true, 297000,
        ), // = VIC 64
        78 => (
            1920, 1080, 120, false, 88, 44, 280, 4, 5, 45, true, true, 297000,
        ), // = VIC 63

        // 1680×720p
        79 => (
            1680, 720, 24, false, 1360, 40, 1620, 5, 5, 30, true, true, 59400,
        ),
        80 => (
            1680, 720, 25, false, 1228, 40, 1488, 5, 5, 30, true, true, 59400,
        ),
        81 => (
            1680, 720, 30, false, 700, 40, 960, 5, 5, 30, true, true, 59400,
        ),
        82 => (
            1680, 720, 50, false, 260, 40, 520, 5, 5, 30, true, true, 82500,
        ),
        83 => (
            1680, 720, 60, false, 260, 40, 520, 5, 5, 30, true, true, 99000,
        ),
        84 => (
            1680, 720, 100, false, 60, 40, 320, 5, 5, 105, true, true, 165000,
        ),
        85 => (
            1680, 720, 120, false, 60, 40, 320, 5, 5, 105, true, true, 198000,
        ),

        // 2560×1080p
        86 => (
            2560, 1080, 24, false, 998, 44, 1190, 4, 5, 20, true, true, 99000,
        ),
        87 => (
            2560, 1080, 25, false, 448, 44, 640, 4, 5, 45, true, true, 90000,
        ),
        88 => (
            2560, 1080, 30, false, 768, 44, 960, 4, 5, 45, true, true, 118800,
        ),
        89 => (
            2560, 1080, 50, false, 548, 44, 740, 4, 5, 45, true, true, 185625,
        ),
        90 => (
            2560, 1080, 60, false, 248, 44, 440, 4, 5, 20, true, true, 198000,
        ),
        91 => (
            2560, 1080, 100, false, 218, 44, 410, 4, 5, 170, true, true, 371250,
        ),
        92 => (
            2560, 1080, 120, false, 548, 44, 740, 4, 5, 170, true, true, 495000,
        ),

        // 3840×2160p (4K UHD)
        93 | 103 => (
            3840, 2160, 24, false, 1276, 88, 1660, 8, 10, 90, true, true, 297000,
        ),
        94 | 104 => (
            3840, 2160, 25, false, 1056, 88, 1440, 8, 10, 90, true, true, 297000,
        ),
        95 | 105 => (
            3840, 2160, 30, false, 176, 88, 560, 8, 10, 90, true, true, 297000,
        ),
        96 | 106 => (
            3840, 2160, 50, false, 1056, 88, 1440, 8, 10, 90, true, true, 594000,
        ),
        97 | 107 => (
            3840, 2160, 60, false, 176, 88, 560, 8, 10, 90, true, true, 594000,
        ),

        // 4096×2160p (DCI 4K)
        98 => (
            4096, 2160, 24, false, 1020, 88, 1404, 8, 10, 90, true, true, 297000,
        ),
        99 => (
            4096, 2160, 25, false, 968, 88, 1184, 8, 10, 90, true, true, 297000,
        ),
        100 => (
            4096, 2160, 30, false, 88, 88, 304, 8, 10, 90, true, true, 297000,
        ),
        101 => (
            4096, 2160, 50, false, 968, 88, 1184, 8, 10, 90, true, true, 594000,
        ),
        102 => (
            4096, 2160, 60, false, 88, 88, 304, 8, 10, 90, true, true, 594000,
        ),

        // 48 Hz additions
        108 | 109 => (
            1280, 720, 48, false, 960, 40, 1220, 5, 5, 30, true, true, 90000,
        ),
        110 => (
            1680, 720, 48, false, 810, 40, 1070, 5, 5, 30, true, true, 99000,
        ),
        111 | 112 => (
            1920, 1080, 48, false, 638, 44, 830, 4, 5, 45, true, true, 148500,
        ),
        113 => (
            2560, 1080, 48, false, 998, 44, 1190, 4, 5, 20, true, true, 198000,
        ),
        114 | 116 => (
            3840, 2160, 48, false, 1276, 88, 1660, 8, 10, 90, true, true, 594000,
        ),
        115 => (
            4096, 2160, 48, false, 1020, 88, 1404, 8, 10, 90, true, true, 594000,
        ),

        // 3840×2160p 100/120 Hz
        117 | 119 => (
            3840, 2160, 100, false, 1056, 88, 1440, 8, 10, 90, true, true, 1188000,
        ),
        118 | 120 => (
            3840, 2160, 120, false, 176, 88, 560, 8, 10, 90, true, true, 1188000,
        ),

        // 5120×2160p
        121 => (
            5120, 2160, 24, false, 1996, 88, 2380, 8, 10, 40, true, true, 396000,
        ),
        122 => (
            5120, 2160, 25, false, 1696, 88, 2080, 8, 10, 40, true, true, 396000,
        ),
        123 => (
            5120, 2160, 30, false, 664, 88, 880, 8, 10, 40, true, true, 396000,
        ),
        124 => (
            5120, 2160, 48, false, 746, 88, 1130, 8, 10, 315, true, true, 742500,
        ),
        125 => (
            5120, 2160, 50, false, 1096, 88, 1480, 8, 10, 90, true, true, 742500,
        ),
        126 => (
            5120, 2160, 60, false, 164, 88, 380, 8, 10, 90, true, true, 742500,
        ),
        127 => (
            5120, 2160, 100, false, 1096, 88, 1480, 8, 10, 90, true, true, 1485000,
        ),
        193 => (
            5120, 2160, 120, false, 164, 88, 380, 8, 10, 90, true, true, 1485000,
        ),

        // 7680×4320p (8K UHD)
        194 | 202 => (
            7680, 4320, 24, false, 2552, 176, 3320, 16, 20, 180, true, true, 1188000,
        ),
        195 | 203 => (
            7680, 4320, 25, false, 2352, 176, 3120, 16, 20, 80, true, true, 1188000,
        ),
        196 | 204 => (
            7680, 4320, 30, false, 552, 176, 1320, 16, 20, 80, true, true, 1188000,
        ),
        197 | 205 => (
            7680, 4320, 48, false, 2552, 176, 3320, 16, 20, 180, true, true, 2376000,
        ),
        198 | 206 => (
            7680, 4320, 50, false, 2352, 176, 3120, 16, 20, 80, true, true, 2376000,
        ),
        199 | 207 => (
            7680, 4320, 60, false, 552, 176, 1320, 16, 20, 80, true, true, 2376000,
        ),
        200 | 208 => (
            7680, 4320, 100, false, 2112, 176, 2880, 16, 20, 180, true, true, 4752000,
        ),
        201 | 209 => (
            7680, 4320, 120, false, 352, 176, 1120, 16, 20, 180, true, true, 4752000,
        ),

        // 10240×4320p
        210 => (
            10240, 4320, 24, false, 1492, 176, 2260, 16, 20, 630, true, true, 1485000,
        ),
        211 => (
            10240, 4320, 25, false, 2492, 176, 3260, 16, 20, 80, true, true, 1485000,
        ),
        212 => (
            10240, 4320, 30, false, 288, 176, 760, 16, 20, 180, true, true, 1485000,
        ),
        213 => (
            10240, 4320, 48, false, 1492, 176, 2260, 16, 20, 630, true, true, 2970000,
        ),
        214 => (
            10240, 4320, 50, false, 2492, 176, 3260, 16, 20, 80, true, true, 2970000,
        ),
        215 => (
            10240, 4320, 60, false, 288, 176, 760, 16, 20, 180, true, true, 2970000,
        ),
        216 => (
            10240, 4320, 100, false, 2192, 176, 2960, 16, 20, 180, true, true, 5940000,
        ),
        217 => (
            10240, 4320, 120, false, 288, 176, 760, 16, 20, 180, true, true, 5940000,
        ),

        // 4096×2160p 100/120 Hz
        218 => (
            4096, 2160, 100, false, 800, 88, 1184, 8, 10, 90, true, true, 1188000,
        ),
        219 => (
            4096, 2160, 120, false, 88, 88, 304, 8, 10, 90, true, true, 1188000,
        ),

        _ => return None,
    };

    let scan = match (interlaced, vic) {
        (false, _) => Scan::Progressive,
        (true, 39) => Scan::Interlaced(FieldRule::FieldsEqual),
        (true, _) => Scan::Interlaced(FieldRule::SecondFieldLonger),
    };

    Some(
        VideoMode::new(w, h, r, false)
            .with_scan(scan)
            .with_detailed_timing(
                pixel_clock_khz,
                hfp,
                hsw,
                vfp,
                vsw,
                0,
                0,
                StereoMode::None,
                Some(SyncDefinition::DigitalSeparate {
                    v_sync_positive: vpos,
                    h_sync_positive: hpos,
                }),
            )
            .with_h_blank(hblank)
            .with_v_blank(vblank)
            .with_source(ModeSource::Table(TimingCode::Vic(Vic::new(u16::from(vic)))))
            .with_picture_aspect(vic_picture_aspect(vic)?),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RefreshRate;

    /// The picture aspect of every VIC, written out by hand from Linux's CEA mode table
    /// (`drm_edid.c`, each entry's `.picture_aspect_ratio`), which libdisplay-info's and
    /// NVIDIA's tables agree with; not read from the code under test.
    const ASPECTS: [(u8, PictureAspect); 154] = [
        (1, PictureAspect::R4_3),
        (2, PictureAspect::R4_3),
        (3, PictureAspect::R16_9),
        (4, PictureAspect::R16_9),
        (5, PictureAspect::R16_9),
        (6, PictureAspect::R4_3),
        (7, PictureAspect::R16_9),
        (8, PictureAspect::R4_3),
        (9, PictureAspect::R16_9),
        (10, PictureAspect::R4_3),
        (11, PictureAspect::R16_9),
        (12, PictureAspect::R4_3),
        (13, PictureAspect::R16_9),
        (14, PictureAspect::R4_3),
        (15, PictureAspect::R16_9),
        (16, PictureAspect::R16_9),
        (17, PictureAspect::R4_3),
        (18, PictureAspect::R16_9),
        (19, PictureAspect::R16_9),
        (20, PictureAspect::R16_9),
        (21, PictureAspect::R4_3),
        (22, PictureAspect::R16_9),
        (23, PictureAspect::R4_3),
        (24, PictureAspect::R16_9),
        (25, PictureAspect::R4_3),
        (26, PictureAspect::R16_9),
        (27, PictureAspect::R4_3),
        (28, PictureAspect::R16_9),
        (29, PictureAspect::R4_3),
        (30, PictureAspect::R16_9),
        (31, PictureAspect::R16_9),
        (32, PictureAspect::R16_9),
        (33, PictureAspect::R16_9),
        (34, PictureAspect::R16_9),
        (35, PictureAspect::R4_3),
        (36, PictureAspect::R16_9),
        (37, PictureAspect::R4_3),
        (38, PictureAspect::R16_9),
        (39, PictureAspect::R16_9),
        (40, PictureAspect::R16_9),
        (41, PictureAspect::R16_9),
        (42, PictureAspect::R4_3),
        (43, PictureAspect::R16_9),
        (44, PictureAspect::R4_3),
        (45, PictureAspect::R16_9),
        (46, PictureAspect::R16_9),
        (47, PictureAspect::R16_9),
        (48, PictureAspect::R4_3),
        (49, PictureAspect::R16_9),
        (50, PictureAspect::R4_3),
        (51, PictureAspect::R16_9),
        (52, PictureAspect::R4_3),
        (53, PictureAspect::R16_9),
        (54, PictureAspect::R4_3),
        (55, PictureAspect::R16_9),
        (56, PictureAspect::R4_3),
        (57, PictureAspect::R16_9),
        (58, PictureAspect::R4_3),
        (59, PictureAspect::R16_9),
        (60, PictureAspect::R16_9),
        (61, PictureAspect::R16_9),
        (62, PictureAspect::R16_9),
        (63, PictureAspect::R16_9),
        (64, PictureAspect::R16_9),
        (65, PictureAspect::R64_27),
        (66, PictureAspect::R64_27),
        (67, PictureAspect::R64_27),
        (68, PictureAspect::R64_27),
        (69, PictureAspect::R64_27),
        (70, PictureAspect::R64_27),
        (71, PictureAspect::R64_27),
        (72, PictureAspect::R64_27),
        (73, PictureAspect::R64_27),
        (74, PictureAspect::R64_27),
        (75, PictureAspect::R64_27),
        (76, PictureAspect::R64_27),
        (77, PictureAspect::R64_27),
        (78, PictureAspect::R64_27),
        (79, PictureAspect::R64_27),
        (80, PictureAspect::R64_27),
        (81, PictureAspect::R64_27),
        (82, PictureAspect::R64_27),
        (83, PictureAspect::R64_27),
        (84, PictureAspect::R64_27),
        (85, PictureAspect::R64_27),
        (86, PictureAspect::R64_27),
        (87, PictureAspect::R64_27),
        (88, PictureAspect::R64_27),
        (89, PictureAspect::R64_27),
        (90, PictureAspect::R64_27),
        (91, PictureAspect::R64_27),
        (92, PictureAspect::R64_27),
        (93, PictureAspect::R16_9),
        (94, PictureAspect::R16_9),
        (95, PictureAspect::R16_9),
        (96, PictureAspect::R16_9),
        (97, PictureAspect::R16_9),
        (98, PictureAspect::R256_135),
        (99, PictureAspect::R256_135),
        (100, PictureAspect::R256_135),
        (101, PictureAspect::R256_135),
        (102, PictureAspect::R256_135),
        (103, PictureAspect::R64_27),
        (104, PictureAspect::R64_27),
        (105, PictureAspect::R64_27),
        (106, PictureAspect::R64_27),
        (107, PictureAspect::R64_27),
        (108, PictureAspect::R16_9),
        (109, PictureAspect::R64_27),
        (110, PictureAspect::R64_27),
        (111, PictureAspect::R16_9),
        (112, PictureAspect::R64_27),
        (113, PictureAspect::R64_27),
        (114, PictureAspect::R16_9),
        (115, PictureAspect::R256_135),
        (116, PictureAspect::R64_27),
        (117, PictureAspect::R16_9),
        (118, PictureAspect::R16_9),
        (119, PictureAspect::R64_27),
        (120, PictureAspect::R64_27),
        (121, PictureAspect::R64_27),
        (122, PictureAspect::R64_27),
        (123, PictureAspect::R64_27),
        (124, PictureAspect::R64_27),
        (125, PictureAspect::R64_27),
        (126, PictureAspect::R64_27),
        (127, PictureAspect::R64_27),
        (193, PictureAspect::R64_27),
        (194, PictureAspect::R16_9),
        (195, PictureAspect::R16_9),
        (196, PictureAspect::R16_9),
        (197, PictureAspect::R16_9),
        (198, PictureAspect::R16_9),
        (199, PictureAspect::R16_9),
        (200, PictureAspect::R16_9),
        (201, PictureAspect::R16_9),
        (202, PictureAspect::R64_27),
        (203, PictureAspect::R64_27),
        (204, PictureAspect::R64_27),
        (205, PictureAspect::R64_27),
        (206, PictureAspect::R64_27),
        (207, PictureAspect::R64_27),
        (208, PictureAspect::R64_27),
        (209, PictureAspect::R64_27),
        (210, PictureAspect::R64_27),
        (211, PictureAspect::R64_27),
        (212, PictureAspect::R64_27),
        (213, PictureAspect::R64_27),
        (214, PictureAspect::R64_27),
        (215, PictureAspect::R64_27),
        (216, PictureAspect::R64_27),
        (217, PictureAspect::R64_27),
        (218, PictureAspect::R256_135),
        (219, PictureAspect::R256_135),
    ];

    #[test]
    fn every_vic_has_the_aspect_the_public_tables_state() {
        for (vic, aspect) in ASPECTS {
            let mode = vic_to_mode(vic).unwrap_or_else(|| panic!("VIC {vic} is not in the table"));
            assert_eq!(mode.picture_aspect, Some(aspect), "VIC {vic}");
        }
    }

    #[test]
    fn the_aspect_list_covers_exactly_the_tables_vics() {
        let held = (0..=u8::MAX).filter(|&v| vic_to_mode(v).is_some());
        assert!(
            ASPECTS.iter().map(|&(vic, _)| vic).eq(held),
            "the list and the table hold different VICs"
        );
    }

    #[test]
    fn two_vics_on_one_pixel_grid_differ_in_aspect_alone() {
        let (four_three, wide) = (vic_to_mode(2).unwrap(), vic_to_mode(3).unwrap());
        assert_eq!(
            (four_three.width, four_three.height),
            (wide.width, wide.height)
        );
        assert_eq!(four_three.picture_aspect, Some(PictureAspect::R4_3));
        assert_eq!(wide.picture_aspect, Some(PictureAspect::R16_9));
    }

    #[test]
    fn hdmi_vic_1_to_4_are_the_4k_timings_of_vics_95_94_93_and_98() {
        // (HDMI_VIC, VIC, width, height, whole hertz, aspect)
        let table = [
            (
                1_u8,
                95_u8,
                3840_u16,
                2160_u16,
                30_u16,
                PictureAspect::R16_9,
            ),
            (2, 94, 3840, 2160, 25, PictureAspect::R16_9),
            (3, 93, 3840, 2160, 24, PictureAspect::R16_9),
            (4, 98, 4096, 2160, 24, PictureAspect::R256_135),
        ];
        for (hdmi_vic, vic, width, height, hertz, aspect) in table {
            assert_eq!(hdmi_vic_to_vic(hdmi_vic), Some(vic));
            let mode = hdmi_vic_to_mode(hdmi_vic).unwrap();
            assert_eq!(
                (mode.width, mode.height),
                (width, height),
                "HDMI_VIC {hdmi_vic}"
            );
            assert_eq!(
                mode.refresh_rate,
                Some(RefreshRate::from(hertz)),
                "HDMI_VIC {hdmi_vic}"
            );
            assert_eq!(mode.picture_aspect, Some(aspect), "HDMI_VIC {hdmi_vic}");
            assert_eq!(
                mode.source,
                Some(ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(
                    u16::from(hdmi_vic)
                )))),
            );
            // The VIC's mode in every field but the origin.
            let mut vic_mode = vic_to_mode(vic).unwrap();
            vic_mode.source = mode.source;
            assert_eq!(mode, vic_mode, "HDMI_VIC {hdmi_vic}");
        }
    }

    #[test]
    fn hdmi_vic_outside_1_to_4_is_none() {
        for code in [0_u8, 5, 6, 95, 255] {
            assert_eq!(hdmi_vic_to_vic(code), None, "{code}");
            assert!(hdmi_vic_to_mode(code).is_none(), "{code}");
        }
    }

    #[test]
    fn every_vic_lookup_names_its_vic_as_its_source() {
        let mut known = 0;
        for vic in 0..=u8::MAX {
            let Some(mode) = vic_to_mode(vic) else {
                continue;
            };
            let code = Vic::new(u16::from(vic));
            assert_eq!(
                mode.source,
                Some(ModeSource::Table(TimingCode::Vic(code))),
                "VIC {vic}"
            );
            assert_eq!(mode.source.and_then(|s| s.vic()), Some(code), "VIC {vic}");
            known += 1;
        }
        // The table holds VICs 1 to 127 and 193 to 219; a change to it shows here.
        assert_eq!(known, 127 + 27);
    }

    #[test]
    fn test_vic1_640x480p60() {
        let mode = vic_to_mode(1).unwrap();
        assert_eq!(mode.width, 640);
        assert_eq!(mode.height, 480);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(60)));
        assert!(!mode.is_interlaced());
        assert_eq!(mode.h_front_porch, 16);
        assert_eq!(mode.h_sync_width, 96);
        assert_eq!(mode.v_front_porch, 10);
        assert_eq!(mode.v_sync_width, 2);
        assert_eq!(mode.pixel_clock_khz, Some(25175));
        assert_eq!(
            mode.source,
            Some(ModeSource::Table(TimingCode::Vic(Vic::new(1))))
        );
    }

    #[test]
    fn test_vic16_1080p60() {
        let mode = vic_to_mode(16).unwrap();
        assert_eq!(mode.width, 1920);
        assert_eq!(mode.height, 1080);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(60)));
        assert!(!mode.is_interlaced());
        assert!(matches!(
            mode.sync,
            Some(SyncDefinition::DigitalSeparate {
                v_sync_positive: true,
                h_sync_positive: true
            })
        ));
        assert_eq!(mode.pixel_clock_khz, Some(148500));
    }

    #[test]
    fn test_vic5_1080i60_interlaced() {
        let mode = vic_to_mode(5).unwrap();
        assert_eq!(mode.width, 1920);
        assert_eq!(mode.height, 1080);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(60)));
        assert!(mode.is_interlaced());
        assert_eq!(mode.pixel_clock_khz, Some(74250));
    }

    #[test]
    fn test_vic5_field_rule_and_frame_total() {
        let mode = vic_to_mode(5).unwrap();
        assert_eq!(mode.scan, Scan::Interlaced(FieldRule::SecondFieldLonger));
        assert_eq!(mode.v_blank, Some(22));
        assert_eq!(mode.frame_total_lines(), Some(1125));
    }

    #[test]
    fn test_vic39_1080i50_fields_equal() {
        let mode = vic_to_mode(39).unwrap();
        assert_eq!(mode.scan, Scan::Interlaced(FieldRule::FieldsEqual));
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(50)));
        assert_eq!(mode.v_blank, Some(85));
        assert_eq!(mode.frame_total_lines(), Some(1250));
    }

    #[test]
    fn test_vic16_progressive_v_blank() {
        let mode = vic_to_mode(16).unwrap();
        assert_eq!(mode.scan, Scan::Progressive);
        assert_eq!(mode.v_blank, Some(45));
        assert_eq!(mode.frame_total_lines(), Some(1125));
    }

    #[test]
    fn every_vic_has_a_vertical_blanking_and_a_consistent_scan() {
        for vic in 0..=255u8 {
            let Some(mode) = vic_to_mode(vic) else {
                continue;
            };
            let v_blank = mode
                .v_blank
                .unwrap_or_else(|| panic!("VIC {vic} has no v_blank"));
            assert!(
                v_blank >= mode.v_front_porch + mode.v_sync_width,
                "VIC {vic}: blanking cannot hold the front porch and sync"
            );
            assert!(mode.frame_total_lines().is_some(), "VIC {vic}");
            if let Scan::Interlaced(rule) = mode.scan {
                assert_ne!(rule, FieldRule::Unknown, "VIC {vic}");
                assert_eq!(rule == FieldRule::FieldsEqual, vic == 39, "VIC {vic}");
            }
        }
    }

    #[test]
    fn test_vic63_1080p120() {
        let mode = vic_to_mode(63).unwrap();
        assert_eq!(mode.width, 1920);
        assert_eq!(mode.height, 1080);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(120)));
        assert!(!mode.is_interlaced());
        assert_eq!(mode.pixel_clock_khz, Some(297000));
    }

    #[test]
    fn test_vic0_is_none() {
        assert!(vic_to_mode(0).is_none());
    }

    #[test]
    fn test_vic220_is_none() {
        assert!(vic_to_mode(220).is_none());
    }

    #[test]
    fn test_extended_vics_are_some() {
        // VICs 65–127, a continuous range
        for vic in 65..=127 {
            assert!(vic_to_mode(vic).is_some(), "VIC {vic} returned None");
        }
        // VIC 193 (5120×2160p120)
        assert!(vic_to_mode(193).is_some());
        // VICs 194–219
        for vic in 194..=219 {
            assert!(vic_to_mode(vic).is_some(), "VIC {vic} returned None");
        }
    }

    #[test]
    fn test_vic93_4k_uhd_24() {
        let mode = vic_to_mode(93).unwrap();
        assert_eq!(mode.width, 3840);
        assert_eq!(mode.height, 2160);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(24)));
        assert!(!mode.is_interlaced());
        assert_eq!(mode.pixel_clock_khz, Some(297000));
    }

    #[test]
    fn test_vic97_4k_uhd_60() {
        let mode = vic_to_mode(97).unwrap();
        assert_eq!(mode.width, 3840);
        assert_eq!(mode.height, 2160);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(60)));
        assert!(!mode.is_interlaced());
        assert_eq!(mode.pixel_clock_khz, Some(594000));
    }

    #[test]
    fn test_vic103_aliases_93() {
        // VIC 103 is an alias for VIC 93 (same timing parameters, different VIC number).
        // The two modes are identical in every field except `source`.
        let m93 = vic_to_mode(93).unwrap();
        let m103 = vic_to_mode(103).unwrap();
        assert_eq!(m93.width, m103.width);
        assert_eq!(m93.height, m103.height);
        assert_eq!(m93.refresh_rate, m103.refresh_rate);
        assert_eq!(m93.pixel_clock_khz, m103.pixel_clock_khz);
        assert_eq!(
            m93.source,
            Some(ModeSource::Table(TimingCode::Vic(Vic::new(93))))
        );
        assert_eq!(
            m103.source,
            Some(ModeSource::Table(TimingCode::Vic(Vic::new(103))))
        );
    }

    #[test]
    fn test_vic217_10k_120() {
        let mode = vic_to_mode(217).unwrap();
        assert_eq!(mode.width, 10240);
        assert_eq!(mode.height, 4320);
        assert_eq!(mode.refresh_rate, Some(RefreshRate::integral(120)));
        assert_eq!(mode.pixel_clock_khz, Some(5940000));
    }

    #[test]
    fn test_h_blank_from_cta_861() {
        // h_front + h_sync + h_back, as libdisplay-info's `cta-vic-table.c` has them.
        assert_eq!(vic_to_mode(97).unwrap().h_blank, Some(560)); // 3840×2160 @ 60, h_total 4400
        assert_eq!(vic_to_mode(93).unwrap().h_blank, Some(1660)); // 3840×2160 @ 24, h_total 5500
        assert_eq!(vic_to_mode(16).unwrap().h_blank, Some(280)); // 1920×1080 @ 60, h_total 2200
        // Pixel-repeated 480i: transmitted at 1440 wide, h_total 1716.
        assert_eq!(vic_to_mode(6).unwrap().h_blank, Some(276));
        assert_eq!(vic_to_mode(219).unwrap().h_blank, Some(304)); // 4096×2160 @ 120
    }

    #[test]
    fn test_every_vic_has_h_blank() {
        for vic in (1..=127).chain(193..=219) {
            let mode = vic_to_mode(vic).unwrap_or_else(|| panic!("VIC {vic} missing"));
            let h_blank = mode
                .h_blank
                .unwrap_or_else(|| panic!("VIC {vic} has no h_blank"));
            // The front porch and sync are part of the blanking.
            assert!(
                h_blank > mode.h_front_porch + mode.h_sync_width,
                "VIC {vic}: h_blank {h_blank} does not exceed front porch + sync"
            );
        }
        assert!(vic_to_mode(0).is_none());
        assert!((128..=192).all(|vic| vic_to_mode(vic).is_none()));
    }
}
