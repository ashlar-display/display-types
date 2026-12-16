# Architecture

## Role

display-types is the vocabulary the Ashlar crates share. A display data parser
(piaf) produces its types; a negotiation engine (concordance) consumes them; the layers
below (InfoFrames, SCDC, link training, the hardware traits) use the same mode, color and
link types. Because every crate speaks these types, a parser, a negotiation engine or a
driver can be replaced without converting between private models.

Beside the types the crate holds the standards' fixed data (timing tables, bit layouts, code
mappings) and pure functions over it: the CTA-861 VIC and VESA DMT tables, the codes and
named timings a mode can be declared by, the CVT reduced-blanking formulas, pixel clock
estimation, and color capability derivation. A function looks a code up, computes a
formula, or decodes one field's value from that field's bytes (`EstablishedTimings::from_bytes`,
`DisplayGamma::from_edid_byte`); none of them makes a judgement.

Reading an EDID is the parser's: walking its blocks, locating and validating each field,
applying the caller's decode options and warning about what is wrong. Choosing among a
display's declarations of its modes is the caller's: this crate provides the orders, the
match rules and the grouping to apply a choice, with presets, and no list is ordered or
grouped unless the caller asks.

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
| `capabilities` | `DisplayCapabilities`, `VideoMode` and its signal fields, `Scan` and `FieldRule` (progressive or interlaced, and how an interlaced frame's fields share its blanking), the interlace readings a decoder records, `RefreshRate` (an exact fraction), `ParseWarning`, `ExtensionData` |
| `mode_source` | `ModeSource` (where a mode was declared, or the table it was taken from) and its parts; the codes `Vic`, `HdmiVic` and `DmtId`; the established timings I, II and III and the CVT rates, each as an enum of named timings and a flags type mirroring its bytes |
| `mode_list` | Ordering a list of modes (`ModeOrder`, its presets, `sort_modes`), deciding which declarations are one mode (`ModeMatch`, `ExactTiming`), grouping (`group_modes`), and the kinds that name the policy used |
| `dmt` | VESA DMT's table: `dmt_to_mode` (a `DmtId` to its `VideoMode`), and the standard timing and CVT 3-byte code of each ID (`dmt_std_code`, `dmt_cvt_code`, `dmt_id_from_std_code`) |
| `cea861` | Types of the CTA-861 extension blocks (audio, colorimetry, HDR, HDMI and HDMI Forum VSDBs, speaker allocation, video capability, VESA blocks, video timing blocks), the VIC table (`vic_to_mode`), well-known OUIs |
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

## Mode sources and mode lists

A display can declare one mode several times: a detailed timing and an established timing,
an SVD and a DTD, a VIC in two blocks. A parser lists every declaration as a `VideoMode` of
its own, with the `ModeSource` that says where it was declared, and merges nothing. Which
declaration comes first and which are one mode is decided afterwards, by whoever uses the
list.

### Where a mode was declared

`ModeSource` has one variant per kind of declaration, each with its place:

| Variant | Declared by | Place |
|---|---|---|
| `Established` | Established timings I and II | the named timing, which gives its byte and bit |
| `EstablishedIii` | An established timings III descriptor | its descriptor slot and the named timing |
| `Standard` | A standard timing | the base block's list, an FAh descriptor or a VTB-EXT block, the index, and the DMT ID it names when DMT lists it |
| `Cvt3Byte` | A CVT 3-byte code | the descriptor or VTB-EXT block it sits in, the index and the rate |
| `Dtd` | A detailed timing descriptor | the block, the area (the block's 18-byte descriptors, or a VTB-EXT's detailed timing blocks) and the index among its timings |
| `Svd`, `Y420Vdb` | A CTA-861 short video descriptor or 4:2:0 video data block entry | the block, the index and the VIC |
| `DisplayId` | A DisplayID timing | the block, the container (a DisplayID section, or a CTA-861 data block carrying a DisplayID timing), the timing type, the index, and the VIC, HDMI VIC or DMT ID it names |
| `Extension` | A declaration an extension handler records | the block, the handler's tag and the index |
| `Table` | Not a display: a mode taken from a table | the code (`vic_to_mode`, `dmt_to_mode`) |

A property of the mode (4:2:0 support, a preferred or native flag) is not part of its source.
The codes have types of their own, `Vic`, `HdmiVic` and `DmtId`, and any source that names
one gives it through `vic()`, `hdmi_vic()` and `dmt_id()`; `block()` gives the EDID block.
`Display` prints a source in edid-decode's terms ("block 1, SVD 4 (VIC 16)", "block 0,
established timing 23h bit 5 (DMT 0x04)"), counting from 1; `serde` names each variant and
field.

The established timings and CVT rates come twice: as enums of the named timings
(`EstablishedTiming`, `EstablishedIiiTiming`, `CvtRate`), each knowing its byte and bit and
its DMT ID, and as flags types mirroring the bytes (`EstablishedTimings`,
`EstablishedIiiTimings`, `CvtRates`) with every bit named and `from_bytes` to decode them.

### Ordering

A `ModeOrder` ranks two modes. It ranks and does not sort: modes it ranks equal keep the
order the list gives them, which for a parser's list is address order (blocks by number,
each in byte order, as edid-decode prints them). The presets assume a list in that order:

- `ListOrder` ranks every pair equal, so nothing moves. It is the default.
- `EEdidOrder` follows E-EDID A.2, Table 5.1: base-block DTDs, extension DTDs, CVT 3-byte
  codes, standard timings, established timings, then the kinds the table does not place.
- `DetailOrder` puts the declaration that says most about the timing first: a DTD, then a
  declaration with a pixel clock, then one with a source.

A source alone cannot restore address order (a DTD's index counts timing descriptors only,
not the display descriptors between them), so another order is derived from a parser's
list by sorting a copy: `sort_modes` sorts stably, without allocating, and does not panic
on an order that is not consistent. Closures `Fn(&VideoMode, &VideoMode) -> Ordering` are
orders.

### Matching and grouping

A `ModeMatch` says whether two declarations are one mode, and if not, why: its one required
method, `differences`, returns `None` for one mode and otherwise the reasons, in a type the
rule chooses. `same`, in `ModeMatchExt`, is derived from it and cannot be overridden, so a
rule's explanation never disagrees with its decision, and a consumer can ask any rule why.
Closures returning an `Option` are rules.

`ExactTiming`, the default, is chosen as the least judgement. Two declarations with a timing
(a pixel clock) are one mode when every field that describes the signal and that both carry
is equal, so a 60 Hz VIC and a 59.94 Hz DTD stay apart. A declaration without a timing
matches by size, scan and the rate to the hertz. Where or how a declaration was read
(`source`, the readings, `cvt_algorithm`, `ntsc_fractional_refresh`, `y420`) is not
compared, so VIC 2 and VIC 3 are one mode. Its reasons are `TimingFields`, every compared
field that differs.

`group_modes` groups a list by a rule in one pass: each declaration joins the first group
all of whose members it matches, and leads a new one when there is none. A rule need not be
transitive; each declaration is in exactly one group and every two members of a group
match, so a declaration without a timing does not bring two differing timings together.
A later group's leader differs from a member of every earlier group, and the rule's
differences against it say why they are apart. The groups follow the list's order. The caller owns the
storage, one `GroupSlot` per declaration (an array, a `Vec` or a slice); a list longer than
it is grouped up to the storage's length and the rest counted by `ungrouped()`, which is the
grouping of the whole list restricted to that prefix. A group's `representative(&order)`
is the member the order ranks first.

`OrderKind` and `MatchKind` name the order or rule a result was made with, for a trace or a
dump to record: the presets name themselves, a caller's own type can give a `PolicyName`,
and a closure is `Custom(None)`.

Ordering and grouping run once per hotplug over a few dozen declarations, so they favour
plain code: grouping makes O(n²) comparisons and walks the list again for each group.

## Builds

| Features | What is available |
|---|---|
| `std` (default) | Everything |
| `alloc` | Everything; heap types come from `alloc` |
| neither | The types that hold no lists (enums, flags and plain structs such as `VideoMode`, `RefreshRate` and `ResolvedDisplayConfig`), `DisplayCapabilities` without its list fields, the tables and the formulas, mode sources and their decoding, and ordering and grouping a list of modes (into storage the caller provides) |

Without `alloc`, `DisplayCapabilities` has no supported modes, warnings, extension data or
DisplayID transfer characteristic, and the block types that hold lists do not exist. A
parser without `alloc` keeps those in fixed-capacity storage of its own. `serde` derives
`Serialize` and `Deserialize` on the public types, in every build: serde is taken without
its default features, and `alloc` turns on serde's `alloc`. CI builds it for a bare target
with and without `alloc`.

## Design rules

- **The standard, complete.** Every field the relevant standard defines is decoded and
  exposed; none is left out because it looks obscure. What is useful is the consumer's
  decision.
- **Nothing invented.** A field is `Option` where the data may be absent or undecodable,
  and `None` means exactly that; the types never carry a default in place of data the
  display did not give.
- **No judgement.** The types describe what the display declares. Choosing among modes,
  correcting quirks and resolving contradictions belong to the parser or the negotiation
  engine. Where a consumer needs a policy applied to a list of modes (an order, a rule for
  which declarations are one mode), the policy is a trait the caller supplies; the crate
  offers presets, and each default says that it is chosen, not taken from a standard.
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
