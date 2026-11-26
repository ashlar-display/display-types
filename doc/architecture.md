# Architecture

## Role

display-types is the vocabulary the Ashlar crates share. A display data parser
(piaf) produces its types; a negotiation engine (concordance) consumes them; the layers
below (InfoFrames, SCDC, link training, the hardware traits) use the same mode, color and
link types. Because every crate speaks these types, a parser, a negotiation engine or a
driver can be replaced without converting between private models.

The crate holds data and the small pure computations that belong to the data: the CTA-861
VIC and VESA DMT tables, the CVT reduced-blanking timing formulas, pixel clock estimation,
and color capability derivation. It parses nothing and decides nothing, except where the
stack's provenance rule puts a behaviour's settings in the crate that implements it: the
mode → VIC lookup's defaults.

## The two models

- **[`DisplayCapabilities`]** — what a sink can do, as decoded from its EDID and
  DisplayID data: identity (manufacturer, product, serial, dates), the video input and
  feature flags, color characteristics, screen size, the preferred timing and supported
  modes, and the decoded CTA-861 and DisplayID blocks. A parser fills it; it is the input
  of negotiation.
- **[`ResolvedDisplayConfig`]** — one configuration chosen to drive the sink: the video
  mode, color encoding and bit depth, the FRL rate (or TMDS), and whether DSC and VRR
  apply. A negotiation engine produces it; drivers and InfoFrame encoders consume it.

Each model lives here rather than in the crate that produces it, so a consumer does not
depend on the producer: negotiation does not depend on the parser, and a driver does not
depend on negotiation.

## Module map

| Module | Contents |
|---|---|
| `capabilities` | `DisplayCapabilities`, `VideoMode` and its signal fields, `PictureAspect`, `Scan` and `FieldRule` (progressive or interlaced, and how an interlaced frame's fields share its blanking), the interlace readings a decoder records, `ModeSource` (which descriptor or table a mode came from), `RefreshRate` (an exact fraction), `ParseWarning`, `ExtensionData` |
| `cea861` | Types of the CTA-861 extension blocks (audio, colorimetry, HDR, HDMI and HDMI Forum VSDBs, speaker allocation, video capability, VESA blocks, video timing blocks), the VIC and DMT tables (`vic_to_mode`, `dmt_to_mode`), the reverse lookup (`mode_to_vic`, `mode_to_vic_with`, `VicMatch`, `NoVic`, `VicCaveat`, `VicMatchOptions` and its setting enums), the HDMI_VIC table (`hdmi_vic_to_vic`, `hdmi_vic_to_mode`), well-known OUIs |
| `displayid` | Types of the DisplayID 1.x and 2.x data blocks, the block tags and product types |
| `color` | Chromaticity, gamma, color formats and bit depths, and `color_capabilities_from_edid` |
| `timing` | The CVT reduced-blanking formulas, v1 and v2 (`compute_type_ix_timing`), `pixel_clock_khz`, and the GTF and CVT parameters a display declares |
| `panel`, `screen`, `input`, `features`, `manufacture`, `transfer` | Panel characteristics, size and aspect ratio, input interface, feature flags, identity, luminance transfer curves |
| `resolved` | `ResolvedDisplayConfig` |
| `prelude` | `Vec`, `String`, `Box` and `Arc` from `alloc` or `std`, whichever the build has |

## Interlaced modes

One convention covers the vertical fields of an interlaced `VideoMode`, whichever producer
built it (a descriptor decoder, `vic_to_mode`, `dmt_to_mode` or a caller):

1. `height` is the frame's active lines (1080 for 1080i). It may be odd; DisplayID allows
   it, and a field then holds half lines.
2. `refresh_rate` is the field rate (60 for 1080i60). A mode decoded from a descriptor with
   a pixel clock and totals has it computed exactly from the clock and the frame total,
   half line included. A mode from a table has the table's nominal rate. A mode with a stated
   rate and no clock has the stated rate.
3. `scan` is `Scan::Progressive` or `Scan::Interlaced(FieldRule)`. The rule says how the
   fields share the frame's vertical blanking:
   - `SecondFieldLonger`: the second field has one more blank line than the first, so the
     frame's blanking is 2 × `v_blank` + 1. Every interlaced format but VIC 39.
   - `FieldsEqual`: both fields have the same blanking, so the frame's blanking is
     2 × `v_blank` (VIC 39, 1080i50 with 1250 lines).
   - `Unknown`: the mode is interlaced but its vertical timing is not known, and `v_blank`
     is `None`: a mode known only by its size and rate.
4. `v_front_porch`, `v_sync_width` and `v_blank` are the first field's, the field without
   the extra line. `v_blank` is front porch, sync and back porch of that field, borders
   excluded, as `h_blank` excludes them. For a progressive mode `v_blank` is the frame's
   vertical blanking.
5. The extra line of `SecondFieldLonger` is on the second field's back porch. A timing
   generator that needs both fields' porches takes it from there.
6. `v_border` counts lines per field, as a Detailed Timing Descriptor stores it. An
   interlaced frame's active lines including borders are `height + 4 × v_border`.
7. The frame total is `height + 2 × v_border + v_blank` for a progressive mode and
   `height + 4 × v_border + 2 × v_blank` for an interlaced one, plus 1 for
   `SecondFieldLonger`. `VideoMode::frame_total_lines` computes it, and returns `None`
   when `v_blank` is `None` or the rule is `Unknown`.

A producer emits `Progressive` with `v_blank` `Some` or `None`; `SecondFieldLonger` or
`FieldsEqual` with `v_blank` `Some`; `Unknown` with `v_blank` `None`. The tests check every
interlaced table entry against this.

Converting such a mode to a DRM-style mode line, for a 2D mode without pixel repetition, is
arithmetic: `vdisplay = height`, `vsync_start = height + 2 × v_front_porch`,
`vsync_end = vsync_start + 2 × v_sync_width`, `vtotal = frame_total_lines()`. Pixel
repetition and 3D frame packing are the caller's.

`pixel_clock_khz` estimates an interlaced mode without a clock from its field:
`(width + 160) × (height / 2 + 8) × refresh_rate`.

`interlace_reading` records how a decoder settled a descriptor whose vertical values can be
read in more than one way: `Chosen` by the decoder's caller, `Assumed` where the readings
give different modes, or `Agreed` where they give the same mode, each with the
`InterlaceDecoding` applied (`DtdInterlaceReading`, `DisplayIdInterlaceReading` or
`TypeIiiRate`). It is `None` for progressive modes, table modes and modes a caller builds.

`RefreshRate::rounded_hz` rounds a rate to the nearest hertz, halves up, for consumers that
compare or merge rates at whole hertz.

### Sources

- `vic_to_mode`'s vertical blanking is `v_front + v_sync + v_back` in libdisplay-info's
  `cta-vic-table.c` (commit 548330bca9bd3c6518cf4c6b38c954cfaabe782d), cross-checked against
  the Linux kernel's `edid_cea_modes_1` and `edid_cea_modes_193` in
  `drivers/gpu/drm/drm_edid.c` (commit 4dce97c6c265544342e716e62fd24bbb232590c5, lines 815
  and 1483): progressive `vtotal - vdisplay`; interlaced with an odd total
  `(vtotal - 1) / 2 - vdisplay / 2`; VIC 39, with 1250 lines, `1250 / 2 - 540 = 85`. The two
  agree for all 154 VICs.
- `dmt_to_mode`'s vertical blanking is the kernel's `vtotal - vdisplay` from `drm_dmt_modes`
  (`drm_edid.c` at the same commit, line 321), cross-checked against libdisplay-info's
  `dmt-table.c` as `vert_blank + 2 × vert_border` (DMT's borders are folded into the porches
  here, as the kernel folds them). The two agree for the 86 IDs both have; 0x57 and 0x58 are
  the kernel's alone. DMT 0x0F is 1024 × 768 at the nominal 87 Hz of VESA E-EDID A.2,
  Table 3.18, with 817 lines in the frame.

## Builds

| Features | What is available |
|---|---|
| `std` (default) | Everything |
| `alloc` | Everything; heap types come from `alloc` |
| neither | The types that hold no lists (enums, flags and plain structs such as `VideoMode`, `RefreshRate` and `ResolvedDisplayConfig`), `DisplayCapabilities` without its list fields, the tables, the mode → VIC lookup and the formulas |

Without `alloc`, `DisplayCapabilities` has no supported modes, warnings, extension data or
DisplayID transfer characteristic, and the block types that hold lists do not exist. A
parser without `alloc` keeps those in fixed-capacity storage of its own. `serde` derives
`Serialize` and `Deserialize` on the public types. It takes serde with its default
features, so today it needs `std`; making it build without `std` is on the roadmap.

## Design rules

- **The standard, complete.** Every field the relevant standard defines is decoded and
  exposed; none is left out because it looks obscure. What is useful is the consumer's
  decision.
- **Nothing invented.** A field is `Option` where the data may be absent or undecodable,
  and `None` means exactly that; the types never carry a default in place of data the
  display did not give.
- **No judgement.** The types describe what the display declares. Choosing among modes,
  correcting quirks and resolving contradictions belong to the parser or the negotiation
  engine. The mode → VIC lookup's defaults are the exception the provenance rule makes:
  they are the sources' majority or a recorded choice, and every other value is a setting.
- **Stable for consumers.** Structs that may gain fields are `#[non_exhaustive]`, so a
  field can be added without a breaking release; small values that are complete by
  definition (a chromaticity point, a refresh rate, a manufacturer ID) are not. Crates
  outside this one (parsers, tests) build the non-exhaustive structs with a constructor,
  or from `Default` and the public fields.
- **Features are additive.** Enabling `alloc` or `std` should only add types and methods,
  never change a type that exists without it, because Cargo enables a feature for every
  crate in a build that one of them asks for. `DisplayCapabilities` does not meet this yet:
  its supported modes, warnings, extension data and DisplayID transfer characteristic are
  public fields that exist only with `alloc`. Moving them behind accessors is on the
  roadmap.
- **Extensible without forking.** A parser's custom handler stores its own typed data in
  `DisplayCapabilities::extension_data`, keyed by extension tag, and reports its own
  warning types as `ParseWarning` (any `core::error::Error`); consumers recover them by
  downcasting.

## Mode → VIC lookup

`vic_to_mode` turns a VIC into its mode; `mode_to_vic` goes the other way, for code that
builds InfoFrames from a `ResolvedDisplayConfig`: which VIC, and which HDMI 1.4 HDMI_VIC,
carry a given mode. How a mode is taken to be a VIC is behaviour of HDMI sources, so the
rules come from public source implementations, read at the commits under
[Sources](#sources). Where all agree the behaviour is fixed; where a majority agrees it is the
default of a setting and the others are its values; where none does, the default is chosen
and recorded as chosen. The evidence, with verbatim excerpts, is the reference survey in the
stack repository (`reviews/vic-lookup-refsurvey-2026-11/`).

**What it answers, and what it leaves.** The lookup says which VIC and HDMI_VIC carry the
mode's timing, and how sure it is. Which one to send (the AVI VIC or the HDMI_VIC, under the
sink's capabilities, 3D or an HF-VSIF), which member of an aspect pair, and the pixel
repetition a VIC requires are the InfoFrame builder's.

**The mode.** Two `VideoMode` fields serve the lookup, and `vic_to_mode` and
`hdmi_vic_to_mode` fill both:
- `v_blank: Option<u16>`, the vertical blanking (front porch, sync and back porch, borders
  excluded), as `h_blank` is horizontally;
- `picture_aspect: Option<PictureAspect>`, the picture aspect of the video format
  (`PictureAspect`: 4:3, 16:9, 64:27, 256:135; `#[non_exhaustive]`). It is not the shape of the
  pixel grid: VICs 2 and 3 share 720×480 and differ only here. `None` when the producer does
  not know it, as for a DTD.

Callers pass pixel-repeated modes at full width and full clock (VIC 6 is 1440 wide at
27 MHz), the convention of `vic_to_mode`, not KMS's 720 wide with a doubled clock. The height
of an interlaced mode is not yet one convention across producers (piaf decodes a DTD's field
lines; `vic_to_mode` gives frame lines with per-field vertical porches, sync and blanking); the
lookup compares in `vic_to_mode`'s convention, and making every producer follow one is its own
change.

`ModeSource` has an `HdmiVic(u8)` variant: `hdmi_vic_to_mode(n)` returns the mode with
`source: Some(ModeSource::HdmiVic(n))`, at the integral rate, so a mode taken from a sink's
HDMI_VIC list keeps that origin.

**Shape.** `mode_to_vic(&VideoMode)` uses `VicMatchOptions::new()`, the defaults;
`mode_to_vic_with(&VideoMode, &VicMatchOptions)` takes the settings. Both return
`Result<VicMatch, NoVic>` and are available in every build.

| `VicMatch` | Meaning |
|---|---|
| `vic` | The VIC carrying the timing |
| `pair` | The other member of `vic`'s aspect pair (4:3/16:9 or 16:9/64:27), whatever the mode says; `None` when `vic` has none |
| `aspect_known` | `true` when the mode determines the member (a `picture_aspect`, or a `ModeSource::Vic`/`HdmiVic`); `false` when `vic` is the lower member by default |
| `fractional` | `true` when the mode matched the VIC's ×1000/1001 (or ×1001/1000) variant |
| `hdmi_vic` | `vic`'s HDMI_VIC, if any; it belongs to `vic` alone, never to `pair` (VIC 105, the 64:27 member of 95, has none) |
| `caveats()` | What the match could not check or found to differ, a fixed-size set of `VicCaveat`: `PolarityDiffers`, `VerticalTotalUnchecked`, `TimingUnchecked` |

| `NoVic` | Meaning |
|---|---|
| `NotACtaTiming` | The timing is no VIC's |
| `Undetermined { missing }` | The mode lacks what a match needs (no detailed timing and no source VIC; blanking without porches; no clock and no rate) |
| `SourceVicMismatch { vic }` | The mode says it is VIC `vic` (or that VIC's HDMI_VIC) but its timing is not |

`VicMatch`, `NoVic`, `VicCaveat` and every options enum are `#[non_exhaustive]`.
`hdmi_vic_to_vic` gives an HDMI_VIC's VIC.

**How a mode matches a VIC.**
- **A mode that carries its VIC** (`ModeSource::Vic(n)`, or `HdmiVic(k)` for `k`'s VIC) is
  that VIC [2], with `aspect_known`, when its timing matches it by the rules below; otherwise
  `SourceVicMismatch`. A mode with no detailed timing is checked on width, height, interlace
  and rate only, and the match carries `TimingUnchecked`. The source identifies the VIC, not
  the sink's list: a parser may have dropped the other member of a pair as a duplicate, so the
  InfoFrame builder checks the sink's list.
- **Detailed timing** means the porches were decoded (`h_blank` with a non-zero horizontal
  front porch and sync width). A mode with blanking but no porches is `Undetermined`; without
  detailed timing and without a source VIC, too.
- **Timing.** Width, height, horizontal front porch, sync width and blanking, vertical front
  porch and sync width, and the vertical total are compared exactly; the lowest VIC that
  matches is returned [1][2][3][4]. Without `v_blank` the vertical total is not checked and
  the match carries `VerticalTotalUnchecked`. No VIC has borders: a mode with a border is
  `NotACtaTiming` [1][2]. VICs 8, 9, 12 and 13 also match with one more line of vertical front
  porch (and blanking), and 23, 24, 27 and 28 with one or two [1][8] (a setting: only the
  table's [2]).
- **Interlace** is compared [1][2][4]; not comparing it [3] is a setting.
- **Sync polarities**: a difference does not reject the match, and is reported as
  `PolarityDiffers` (chosen: the sources split, Linux and Tegra compare [1][4], NVIDIA and
  Qualcomm do not [2][3]); rejecting, and ignoring silently, are settings.
- **Picture aspect.** A `picture_aspect` selects the member of a pair [1][2][4][7]; without
  one (and without a source VIC) the lower member is `vic` [1][2][3][4] and `aspect_known`
  is `false`.
- **Rate.** Every VIC has its table clock; the VICs whose rate is a multiple of 6 also have a
  ×1000/1001 variant, which for the 240- and 480-line VICs, stored at 59.94 Hz, is ×1001/1000
  of the table clock [1][2][5][6]; any VIC having one is a setting. The mode's
  `pixel_clock_khz` must be within the tolerance of either, bounds included. The tolerance is
  ±0.5% of the VIC's clock by default (chosen: the only figure two sources share [3][4];
  Linux's match is exact to the picosecond [1], with a ±5 kHz correction of a DTD's clock
  while parsing the EDID [1]; NVIDIA compares the rate rounded to whole hertz [2]). Without a
  clock, `refresh_rate` must equal the VIC's rate or its variant.
- **640×480p60 is VIC 1** [1][2][8].

**HDMI_VIC.** HDMI_VIC 1, 2, 3, 4 carry the timings of VIC 95, 94, 93 and 98 [1][2][5][6][9].
HDMI_VIC 1 and 3 also cover their ×1000/1001 rate; HDMI_VIC 2 is 25 Hz and has none. HDMI_VIC
4 covers 23.976 Hz too by default [1][4][5]; with 24 Hz only [2], a 4096×2160 timing at
23.976 Hz is VIC 98 with no HDMI_VIC.

**`VicMatchOptions`** is `Copy`, `Clone`, `Debug`, `PartialEq` and `Eq`; `const fn new()` gives
the defaults (`Default` returns the same), and `const fn with_*` methods change one setting,
so a caller without `alloc` can keep its settings in a `static`.

| Setting | Default | Other values |
|---|---|---|
| `clock_tolerance: ClockTolerance` | `RelativePpm(5000)`, ±0.5% [3][4] | `AbsoluteKhz(khz)`, e.g. 5 for Linux's DTD correction [1]; `Either { khz, ppm }`, within either range; `ExactPeriod`, Linux's match [1]; `RoundedRate`, NVIDIA [2] |
| `fractional_variants: FractionalVariants` | `MultiplesOfSix` [1][2][5][6] | `Any` |
| `vertical_variants: VerticalVariants` | `LongerFrontPorch` [1][8] | `TableOnly` [2] |
| `interlace: InterlaceRule` | `Compare` [1][2][4] | `Ignore` [3] |
| `polarity: PolarityRule` | `Report` (chosen) | `Reject` [1][4]; `Ignore` [2][3] |
| `hdmi_vic_4: HdmiVic4Rates` | `BothRates` [1][4][5] | `IntegerOnly` [2] |

**Changing a default** changes which VIC the same mode gives, and so the frames a sink
receives: it is a breaking change of this crate, released as one.

## Versioning

Several crates re-export display-types' types in their own public APIs. A breaking release
of display-types is therefore a breaking release of each crate that re-exports the
changed types, and is released together with them.

## Sources

Source read at these commits; line numbers refer to them.

- Linux, github.com/torvalds/linux `4dce97c6c265` (2026-11-24)
- NVIDIA, github.com/NVIDIA/open-gpu-kernel-modules `a4b95f6a2db0` (2026-11-18)
- Qualcomm, github.com/LineageOS/android_kernel_qcom_msm8998 `d152ec623891` (2026-08-14)
- NVIDIA Tegra, github.com/OE4T/linux-tegra-4.9 `ea4853708c52` (2024-06-29)
- Amlogic, github.com/CoreELEC/common_drivers `44c281f03228` (2026-11-24)
- edid-decode, git.linuxtv.org/v4l-utils.git `d2e89246cefc` (2026-10-30)
- HiSilicon, gitee.com/openharmony/device_soc_hisilicon `1ee91262fff0` (2025-07-07)
- Xilinx embeddedsw, github.com/Xilinx/embeddedsw `5aebf0defbcc` (2026-11-18)

|     | Source | Location |
|-----|--------|----------|
| [1] | Linux | `drivers/gpu/drm/drm_edid.c:4320–4338` (the variant clock: ×1001/1000 for the 240- and 480-line VICs, ×1000/1001 otherwise, multiples of 6 only), `4341–4372` (one or two more lines of vertical front porch), `4417–4449` (first VIC whose clock, timings and flags match; `4426` the aspect when stated), `4472–4480` (the same for HDMI_VICs), `1624–1652` (HDMI_VIC timings), `5411–5423` (±5 kHz correction of a DTD's clock); `drivers/gpu/drm/drm_modes.c:1491–1504` (timings, totals included), `1519–1524` (flags: polarities, interlace) |
| [2] | NVIDIA | `src/common/modeset/timing/nvt_edidext_861.c:2214–2278` (first match; `2226–2229` a stored VIC is returned; `2245–2266` the pair member by aspect), `54–270` (VIC rates: ×1000/1001 for multiples of 6), `64–84` (one vertical variant each), `428–431` (HDMI_VIC timings; HDMI_VIC 4 at 24.000 Hz), `155` (VIC 98 at 23.976/24 Hz), `2348–2355` (VIC 1 for 640×480p60); `nvt_util.c:417–438` (borders compared, polarities not); `nvt_edid.c:607` (rate rounded) |
| [3] | Qualcomm | `drivers/video/fbdev/msm/mdss_hdmi_util.c:713–763` (first match; `725` polarities and interlace not compared; `732` ±0.5% of clock and rate) |
| [4] | NVIDIA Tegra | `nvidia/drivers/video/tegra/dc/hdmi2.0.c:1919–1967` (CEA lookup: first match, the member by aspect), `2238–2264` (HDMI_VIC lookup; `2246` ×1000/1001 removed first); `drivers/video/fbdev/core/modedb.c:2266–2293` (porches, sync widths, `sync` and `vmode` exact, clock within tolerance); `include/linux/fb.h:757–759` (±0.5%); `nvidia/drivers/video/tegra/dc/mode.c:782–785` (polarities kept) |
| [5] | Amlogic | `drivers/media/vout/hdmitx_common/hdmitx_mode.c:599–609` (×1000/1001 for multiples of 6); `hdmitx_edid_parse.c:359–371` (HDMI_VIC → VIC); `hdmitx_packet.c:30` (HDMI_VIC 4 for VIC 98 at either rate) |
| [6] | edid-decode | `utils/edid-decode/parse-cta-block.cpp:269` (HDMI_VIC → VIC); `edid-decode.cpp:563–573` (reduced rate for multiples of 6, HDMI_VICs included) |
| [7] | HiSilicon | `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/mkp/drv_hdmi_common.c:191–216` (VIC by timing and aspect) |
| [8] | Xilinx | `XilinxProcessorIPLib/drivers/v_hdmi_common/src/xv_hdmic.c:50–90` (VIC 1; the lower VIC first; the vertical variants of VICs 8, 9, 12, 13, 23, 24, 27, 28); `video_common/src/xvidc_timings_table.c:330–344` (their vertical totals) |
| [9] | Linux, amdgpu DC | `drivers/gpu/drm/amd/display/dc/core/dc_resource.c:5188–5203` (HDMI_VIC → VIC) |

[`DisplayCapabilities`]: https://docs.rs/display-types/latest/display_types/capabilities/struct.DisplayCapabilities.html
[`ResolvedDisplayConfig`]: https://docs.rs/display-types/latest/display_types/resolved/struct.ResolvedDisplayConfig.html
