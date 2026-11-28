# Architecture

## Role

display-types is the vocabulary the Ashlar crates share. A display data parser
(piaf) produces its types; a negotiation engine (concordance) consumes them; the layers
below (InfoFrames, SCDC, link training, the hardware traits) use the same mode, color and
link types. Because every crate speaks these types, a parser, a negotiation engine or a
driver can be replaced without converting between private models.

The crate holds data and the small pure computations that belong to the data: the CTA-861
VIC and VESA DMT tables, the CVT reduced-blanking timing formulas, pixel clock estimation,
and color capability derivation. It parses nothing and decides nothing.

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
| `capabilities` | `DisplayCapabilities`, `VideoMode` and its signal fields, `Scan` and `FieldRule` (progressive or interlaced, and how an interlaced frame's fields share its blanking), the interlace readings a decoder records, `ModeSource` (which descriptor or table a mode came from), `RefreshRate` (an exact fraction), `ParseWarning`, `ExtensionData` |
| `cea861` | Types of the CTA-861 extension blocks (audio, colorimetry, HDR, HDMI and HDMI Forum VSDBs, speaker allocation, video capability, VESA blocks, video timing blocks), the VIC and DMT tables (`vic_to_mode`, `dmt_to_mode`), well-known OUIs |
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
| neither | The types that hold no lists (enums, flags and plain structs such as `VideoMode`, `RefreshRate` and `ResolvedDisplayConfig`), `DisplayCapabilities` without its list fields, the tables and the formulas |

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
  engine.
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

## Versioning

Several crates re-export display-types' types in their own public APIs. A breaking release
of display-types is therefore a breaking release of each crate that re-exports the
changed types, and is released together with them.

[`DisplayCapabilities`]: https://docs.rs/display-types/latest/display_types/capabilities/struct.DisplayCapabilities.html
[`ResolvedDisplayConfig`]: https://docs.rs/display-types/latest/display_types/resolved/struct.ResolvedDisplayConfig.html
