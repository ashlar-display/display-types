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
estimation, color capability derivation, and the mode → VIC lookup. A function looks a code
up, computes a formula, decodes one field's value from that field's bytes
(`EstablishedTimings::from_bytes`, `DisplayGamma::from_edid_byte`), or says which encodings a
colorimetry belongs to (`SignalColorimetry::fits`, which refuses nothing); none of them makes a
judgement, with one exception. Where drivers behave differently, the crate that implements the
behaviour has the settings for it and their defaults: here, those of the mode → VIC lookup and
`ForumBlocks`.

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
  mode, color encoding and bit depth, the link (TMDS, or FRL with its rate and DSC), the
  range, colorimetry, transfer function and pixel repetition, and whether ALLM and a variable
  refresh rate are on. A negotiation engine produces it, or a caller builds it; drivers and
  InfoFrame encoders consume it.

Each model lives here rather than in the crate that produces it, so a consumer does not
depend on the producer: negotiation does not depend on the parser, and a driver does not
depend on negotiation.

## Module map

| Module | Contents |
|---|---|
| `capabilities` | `DisplayCapabilities`, `VideoMode` and its signal fields, `PictureAspect`, `Scan` and `FieldRule` (progressive or interlaced, and how an interlaced frame's fields share its blanking), the interlace readings a decoder records, `RefreshRate` (an exact fraction), `ParseWarning`, `ExtensionData` |
| `mode_source` | `ModeSource` (where a mode was declared, or the table it was taken from) and its parts; the codes `Vic`, `HdmiVic` and `DmtId`; the established timings I, II and III and the CVT rates, each as an enum of named timings and a flags type mirroring its bytes |
| `mode_list` | Ordering a list of modes (`ModeOrder`, its presets, `sort_modes`), deciding which declarations are one mode (`ModeMatch`, `ExactTiming`), grouping (`group_modes`), and the kinds that name the policy used |
| `dmt` | VESA DMT's table: `dmt_to_mode` (a `DmtId` to its `VideoMode`), and the standard timing and CVT 3-byte code of each ID (`dmt_std_code`, `dmt_cvt_code`, `dmt_id_from_std_code`) |
| `cea861` | Types of the CTA-861 extension blocks (audio, colorimetry, HDR, HDMI and HDMI Forum VSDBs with the rule for a sink that has both Forum blocks (`ForumBlocks`), speaker allocation, video capability, VESA blocks, video timing blocks), a set of VICs in fixed storage (`VicSet`), the VIC table (`vic_to_mode`, `hdmi_vic_to_mode`, `hdmi_vic_to_vic`), the reverse lookup (`mode_to_vic`, `mode_to_vic_with`, `VicQuery`, `VicMatch`, `NoVic`, `VicCaveat`, `VicMatchOptions` and its setting enums), the HDMI_VIC table (`hdmi_vic_to_vic`, `hdmi_vic_to_mode`), well-known OUIs |
| `displayid` | Types of the DisplayID 1.x and 2.x data blocks, the block tags and product types |
| `color` | Chromaticity, gamma, color formats and bit depths, and `color_capabilities_from_edid` |
| `timing` | The CVT reduced-blanking formulas, v1 and v2 (`compute_type_ix_timing`), `pixel_clock_khz`, and the GTF and CVT parameters a display declares |
| `panel`, `screen`, `input`, `features`, `manufacture`, `transfer` | Panel characteristics, size and aspect ratio, input interface, feature flags, identity, luminance transfer curves |
| `signal` | What a source sends beside the mode and the encoding: the range (`SignalRange`), the colorimetry and which encodings it belongs to (`SignalColorimetry`), the transfer function and its code (`Eotf`), how often each pixel is repeated (`PixelRepetition`), the audio stream as the link carries it (`AudioStream`), whether the refresh rate varies and between which rates (`Vrr`, `VrrRange`), and whether the sink is DVI or HDMI (`SinkInterface`); the default range of a mode and encoding (`format_default_range`); the pixel repetitions a VIC allows (`vic_pixel_repetitions`, `Vic35Repetitions`) and the one used when nobody chose (`vic_pixel_repetition`); a mode in the form the link carries it, pixels repeated (`repeated_form`) |
| `link` | The link a source drives: TMDS or a Fixed Rate Link (`LinkMode`), the rate of the latter (`FrlRate`) and Display Stream Compression on it (`DscConfig`); the TMDS character rate (`tmds_character_rate_khz`) and the rate above which TMDS is scrambled (`TMDS_SCRAMBLING_THRESHOLD_KHZ`) |
| `resolved` | `ResolvedDisplayConfig`, and what differs between two of them (`ChangeKind`) |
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
storage, one `GroupSlot` per declaration (an array, a `Vec`, a slice, or the caller's own `GroupStorage`); a list longer than
it is grouped up to the storage's length and the rest counted by `ungrouped()`, which is the
grouping of the whole list restricted to that prefix. A group's `representative(&order)`
is the member the order ranks first.

`ModeGroups::from_filled` reads a grouping back from storage that `group_modes` filled, so a
caller can group in one call and read the groups in another. It takes the leading run of slots
that are not `EMPTY`, compares nothing, and records the `MatchKind` it is given. Slots that do
not belong to the list give wrong groups and never a panic.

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
| neither | The types that need no heap (enums, flags and plain structs such as `VideoMode`, `RefreshRate` and `ResolvedDisplayConfig`), `DisplayCapabilities` (which keeps no list of supported modes or warnings there), the tables, the mode → VIC lookup and the formulas, mode sources and their decoding, and ordering and grouping a list of modes (into storage the caller provides) |

Without `alloc`, `DisplayCapabilities` keeps no supported modes or warnings, counting those it
is given, and no DisplayID transfer characteristic, saying when it was given one. It has no
methods for extension data there. The block types built on `Vec` do not exist.
`DisplayIdStereoInterface` does: it keeps no timing codes there and counts those it is given. A
parser without `alloc` keeps lists in fixed-capacity storage of its own. `serde` derives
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
  offers presets, and each default says that it is chosen, not taken from a standard. The
  mode → VIC lookup's settings and `ForumBlocks` are the exception described at the top: a
  default is the majority of the drivers' behaviour or a recorded choice, and the other
  behaviours are the setting's other values.
- **Stable for consumers.** Structs that may gain fields are `#[non_exhaustive]`, so a
  field can be added without a breaking release; small values that are complete by
  definition (a chromaticity point, a refresh rate, a manufacturer ID) are not. Crates
  outside this one (parsers, tests) build the non-exhaustive structs with a constructor,
  or from `Default` and the public fields. Of an enum's variants with named fields, one
  that only this crate builds is `#[non_exhaustive]`. One that a parser or a caller builds
  is not, since it has no constructor to build it with, so adding a field to it is a
  breaking release.
- **Features are additive.** Enabling `alloc` or `std` should only add types and methods,
  never change a type that exists without it, because Cargo enables a feature for every
  crate in a build that one of them asks for.
- **Extensible without forking.** A parser's custom handler stores its own typed data in
  `DisplayCapabilities` with `set_extension_data`, keyed by extension tag, and reports its own
  warning types as `ParseWarning` (any `core::error::Error`); consumers recover them by
  downcasting.

## Mode → VIC lookup

`vic_to_mode` turns a VIC into its mode; `mode_to_vic` goes the other way, for code that
builds InfoFrames from a `ResolvedDisplayConfig`: which VIC, and which HDMI_VIC,
carry a given mode. How a mode is taken to be a VIC is behaviour of HDMI sources, so the
rules come from public source implementations, read at the commits under [Lookup
sources](#lookup-sources). Where all agree the behaviour is fixed; where a majority agrees it
is the default of a setting and the others are its values; where none does, the default is
chosen and recorded as chosen.

**What it answers, and what it leaves.** The lookup says which VIC and HDMI_VIC carry the
mode's timing, and how sure it is. Which one to send (the AVI VIC or the HDMI_VIC, under the
sink's capabilities, 3D or an HF-VSIF) and which member of an aspect pair are the InfoFrame
builder's.

**Pixel repetition is a second VIC-indexed table, `vic_pixel_repetitions`.** Which VICs
require repetition and which allow it is VIC data, like the mode tables, but it is a claim
about what a source must send, so it has its own citations, on the function. The lookup does
not use it: `vic_to_mode` gives the full-width, full-clock mode and says nothing about
repetition. `ResolvedDisplayConfig::effective_pixel_repetition` gives the number that applies
to a configuration.

**What the move changes in piaf.** `hdmi_vic_to_mode` moves here and gives
`source: Some(ModeSource::Table(TimingCode::HdmiVic(n)))`. piaf's own function left `source`
`None`; piaf's caller, `decode_code`, sets the mode's source to the DisplayID section's
(which carries the position and the code, from which `ModeSource::hdmi_vic()` reads the
HDMI_VIC), and still does, so the move changes no output of piaf's `source`; only the
`picture_aspect` the table gives each HDMI_VIC differs, and piaf's CHANGELOG says so. The
sink's own HDMI_VIC list, the
origin that source exists for, has no producer yet: piaf's HDMI VSDB decoder does not
read it, and until it does, no EDID gives a mode that origin. A setting that depends on the
list, such as `hdmi_vic_2`'s reading of an HDMI_VIC 2 mode, therefore has no input in a real
EDID until it does.

**The mode.** The lookup reads a `VideoMode` as [Interlaced modes](#interlaced-modes) defines
it: `height` in frame lines, `v_front_porch`, `v_sync_width` and `v_blank` of the first field,
`refresh_rate` the field rate, and the vertical total from `frame_total_lines`. One field
serves the lookup alone:
- `picture_aspect: Option<PictureAspect>`, the picture aspect the source declares for the
  format. It is not the shape of the pixel grid: VICs 2 and 3 share 720×480 and differ only
  here. `PictureAspect` has the eight ratios a DisplayID timing can declare (DisplayID 2.1a,
  Table 4-18): `R1_1`, `R5_4`, `R4_3`, `R15_9`, `R16_9`, `R16_10`, `R64_27`, `R256_135`;
  `#[non_exhaustive]`. The field is `#[serde(default)]`.

`vic_to_mode` and `hdmi_vic_to_mode` fill `picture_aspect` from the table. Each VIC's aspect
is the one libdisplay-info's table (generated from the standard), Linux's CEA table and
NVIDIA's `EIA861B` all state: the three agree on every one of the 154 VICs, so it is fixed,
not a setting [1][2][10]. A test holds the aspect of every VIC as Linux's table states it,
written out by hand and not read from the table under test. The vertical blanking, which
the table has had since 0.6.0, is libdisplay-info's, agreeing with Linux's frame table
[1][10]. A parser fills it
where the data declares one of the eight: DisplayID Type I and Type III timings (DisplayID
1.3, Tables 4-18 and 4-22) and Type VII timings and the CTA T7VTDB (DisplayID 2.1a,
Table 4-18) carry a code whose values 0 to 7 are the eight ratios, decoded alike by
edid-decode and NVIDIA [6][2] (NVIDIA's DisplayID 1.x decoder predates 64:27 and 256:135).
Value 8 is "not defined" in DisplayID 1.3 and "calculated from the active size" in 2.1a, and
9 to 15 are reserved. The two generations differ by block type (Type I and III exist only in
1.x, Type VII and the CTA block only in 2.x), so the type says the rule: 8 on a 1.x type is no
aspect; 8 on a 2.x type is the mode's width:height reduced, when that is one of the eight, and
none when it is not (NVIDIA calculates, edid-decode and libdisplay-info read 8 as undefined
[2][6][10], so a parser offers the other reading as a setting); 9 to 15 are no aspect, with a
warning. `PictureAspect` therefore has two pure functions: one from the 4-bit code, and one
from a width and height; the parser applies them by block type.

A Detailed Timing Descriptor declares an aspect for a DTV timing by an image size of
16 mm × 9 mm (16:9) or 4 mm × 3 mm (4:3) (E-EDID A.2, Table 3.21, note 18.2), and a parser
that reads it fills `picture_aspect` from it. Of the sources below only libdisplay-info
recognises those sizes, and it discards them without exposing the aspect [10]; Linux, NVIDIA
and edid-decode read them as millimetres [1][2][6]. NVIDIA goes further and keeps every DTD's image size as its aspect
(`nvt_edid.c:618`–`:620`), which it uses to choose the member of a pair, so a 720×480p DTD on
a 16:9 panel is VIC 3 [2]. That is a parser's reading of a physical size as a declaration,
not the lookup's: the lookup takes the `picture_aspect` it is given and makes no claim
about where it came from. piaf fills it from the 16 × 9 and 4 × 3 mm sizes only.

A standard timing and a CVT 3-byte code each carry two aspect bits (bits 7:6 and 3:2 of the
second byte), which each of these sources reads to compute the other axis of the mode; none
sets a picture aspect from them, though libdisplay-info keeps the raw field on the timing
[1][2][6][10]. They are declarations of an aspect all the same, so `PictureAspect` decodes
both (`from_standard_timing_bits`, where `00` is 16:10 or, before EDID 1.3, 1:1, and
`from_cvt_code_bits`) and a parser fills `picture_aspect` from them. A standard timing that is
a DMT entry takes the aspect the bits state as EDID 1.3 and later read them, since the mode is
the entry's whatever the version. A DisplayID 1.3 Type VI timing's byte 14 is a ratio in
steps of 3/256 (Table 4-28), which no aspect but 1:1 fills exactly, so
`from_aspect_multiplier` names an aspect for the floor and the ceiling of its value in steps
(the eight are at least five steps apart). The tolerance is chosen: only edid-decode reads
the field, as a ratio for the width of the image's size and not as an aspect, libdisplay-info
lists Type VI as supported and does not parse it, and the standard does not say how a
ratio is rounded. None of this reaches the lookup's pairs: a standard
timing's rate is 60 Hz or more and its height follows from the aspect, and a CVT code's width
does too, so no member of a repeated-timing pair is one.

Callers pass pixel-repeated modes at full width and full clock (VIC 6 is 1440 wide at
27 MHz), the convention of `vic_to_mode`, not KMS's 720 wide with a doubled clock.

The unrepeated form of such a mode (VIC 6 at 720 wide and 13.5 MHz, the form piaf decodes an
interlaced DTD of 720 stored columns to) is the same video format before the repetition, and
the lookup recognizes it: see the Pixel repetition bullet.

`hdmi_vic_to_mode(n)` returns the mode with
`source: Some(ModeSource::Table(TimingCode::HdmiVic(n)))`, at the integral rate, so a mode
taken from a sink's HDMI_VIC list keeps that origin, as `vic_to_mode`'s modes keep theirs
(`Table(TimingCode::Vic(n))`). `ModeSource::vic()` and `ModeSource::hdmi_vic()` read a
declaration's code back; a VIC or HDMI VIC a mode carries is the one they return.

**Fields the lookup reads.** Every field of `VideoMode`, and what the lookup does with it:

| Field | Read |
|---|---|
| `width`, `height`, `scan`, `refresh_rate`, `pixel_clock_khz` | Compared: size and scan exactly, the rate by the clock or by `refresh_rate` (Rate bullet) |
| `h_front_porch`, `h_sync_width`, `h_blank`, `v_front_porch`, `v_sync_width`, `v_blank`, `h_border`, `v_border` | Compared exactly; borders count as blanking (Borders bullet) |
| `sync` | Polarities, under `PolarityRule` (and only for `DigitalSeparate`) |
| `source` | A carried VIC or HDMI_VIC (the first bullet below) |
| `picture_aspect` | The pair's member, under `AspectRule`; a chosen aspect (`VicQuery`) replaces it |
| `interlace_reading`, `dtd_border_reading` | `Assumed` is `Undetermined`; the border reading says how the totals are taken |
| `stereo`, `type_ix_stereo` | Not part of the timing: ignored, with the caveat `StereoIgnored` when the mode is a stereo timing (Stereo bullet) |
| `cvt_algorithm` | Not read. It says how a DisplayID Type V or IX timing derives its blanking; such a mode has no porches, so it is `Undetermined`, and a mode that has them is compared by them |
| `y420` | Not read. It is a colour-format capability of the declaration; a VIC is the same timing in 4:2:0, and which encoding is sent is the builder's |
| `ntsc_fractional_refresh` | Not read. It says the sink also accepts the ×1000/1001 rate; the lookup matches the rate the mode states, and which rate to use is chosen before the lookup (the mode's `refresh_rate`) |

A field added to `VideoMode` later gets its row here in the same change.

**Shape.** `mode_to_vic(&VideoMode)` is the shorthand: the mode alone, with
`VicMatchOptions::new()`, the defaults. `mode_to_vic_with(&VicQuery, &VicMatchOptions)` is the
general function: a `VicQuery` holds what is asked about, and the options hold the settings.
`VicQuery` is `#[non_exhaustive]` and borrows its mode, like concordance's `CandidateConfig`:
`VicQuery::new(&mode)`, then `with_aspect(PictureAspect)` for an aspect the caller has chosen.
A further per-call input (a pixel-repetition choice, say) is one more `with_*`, not another
function. `VicQuery` borrows its mode, so it is an argument and not data: it derives no
serde. Both functions return `Result<VicMatch, NoVic>` and are available in every build.

**A chosen aspect.** A mode's `picture_aspect` is a declaration or a decoder's inference
(`vic_to_mode(2)` fills 4:3 from the table); an aspect given to the query (`VicQuery::with_aspect`) is
a decision, made above the lookup: the content's aspect, or the one concordance chose from
the sink's declarations by `NegotiationPolicy`. It takes the place of the mode's own `picture_aspect` and of the member
a carried VIC names, so a pair is resolved the way the caller decided whichever declaration
the grouping put first: VIC 2 and VIC 3 are one mode under `ExactTiming`, the group's
representative carries one of them, and the chosen aspect picks the member. Everything else
is unchanged: the timing is matched as before, a carried VIC is still checked against it,
`aspect_rule` governs an aspect that is neither member's, and `aspect_known` is `true`. When
the chosen aspect makes the member differ from the carried one, the match carries
`SourceVicDiffers` (the sink listed the other member; the builder checks its list). Tests
hold the flow: a mode carrying VIC 2 with 16:9 chosen gives VIC 3, one carrying VIC 3 with 4:3
chosen gives VIC 2, the carried member chosen gives no caveat, a pair that differs only in
64:27 (VICs 4 and 69) resolves the same way, and a chosen aspect for a VIC with no pair
follows `aspect_rule`.

| `VicMatch` | Meaning |
|---|---|
| `vic` | The VIC carrying the timing |
| `pair` | The other member of `vic`'s aspect pair (4:3/16:9 or 16:9/64:27), whatever the mode says; `None` when `vic` has none |
| `aspect_known` | `true` when the mode or the caller determines the member (a chosen aspect, a `picture_aspect`, or a source whose `vic()` or `hdmi_vic()` is `Some`); `false` when `vic` is the lower member by default |
| `fractional` | `Some(true)` when the mode matched the VIC's ×1000/1001 rate (59.94 Hz for a 60 Hz VIC), `Some(false)` when it matched the integral rate (60 Hz), whichever clock the table holds; `None` when no rate was compared, as under `SourceVicRule::Trust`, which reads nothing; see Rate below |
| `hdmi_vic` | `vic`'s HDMI_VIC, if any; it belongs to `vic` alone, never to `pair` (VIC 105, the 64:27 member of 95, has none) |
| `caveats()` | What the match could not check or found to differ: a `VicCaveats` set (a `bitflags` type like `EstablishedTimings`, `Copy`, no allocation, over a `u32`), whose `iter_caveats()` yields the `VicCaveat`s (`iter` is `bitflags`' own, the set's flags) |

| `VicCaveat` | Raised when |
|---|---|
| `PolarityDiffers` | the mode's sync polarities differ from the VIC's, under `PolarityRule::Report` |
| `PolarityUnchecked` | polarity could not be compared, under `Report` or `Reject`: `sync` is `None`, or composite or analog (no vertical polarity); such a mode is not rejected |
| `InterlaceDiffers` | the mode's interlace differs from the VIC's, under `InterlaceRule::Report` |
| `BordersAsBlanking` | the mode has borders, which were counted as blanking |
| `VerticalVariant` | the mode's vertical timing is a variant other than the table's (shortest) row |
| `SourceVicDiffers` | the VIC the mode carries is not the one returned: the timing is another VIC's, or the caller's chosen aspect picked the carried VIC's pair member |
| `AspectDiffers` | the returned VIC's own aspect is not the one stated (the chosen aspect, else `picture_aspect`), or the carried VIC's aspect contradicts it |
| `Vic1Fallback` | VIC 1 returned by `Vic1Fallback::AnyRoundedRate60` for a timing that is not VIC 1's |
| `StereoIgnored` | the mode is a stereo timing (`stereo` set, or `type_ix_stereo` `Stereo`) and was matched as a 2D timing |
| `RateDisagrees` | the match is by the clock and the mode's stated `refresh_rate` is more than 0.5% from the rate matched; the clock decided |
| `PixelRepetitionImplied` | the mode is the unrepeated form of a pixel-repeated VIC, under `RepetitionRule::Implied` |
| `VerticalTotalUnchecked` | the frame total could not be compared (no `v_blank`, or `FieldRule::Unknown`) |
| `TimingUnchecked` | only width, height, interlace and rate were compared: a carried VIC with no detailed timing, or `SourceVicRule::Trust`, which compares nothing; `PolarityUnchecked` is not raised with it |

| `NoVic` | Meaning |
|---|---|
| `NotACtaTiming { nearest }` | The timing is no VIC's; `nearest` is a `NearMiss`, the VIC that differs in the fewest compared fields and those fields (see below) |
| `Undetermined { missing }` | The mode lacks what a match needs; `missing` is a `VicMissing`: `DetailedTiming` (no blanking and no carried VIC), `Porches` (blanking or sync without all the porches and sync widths, and no carried VIC), `ClockAndRate` (no clock and no rate), `RefreshRate` (a check that reads the rate has none: `RoundedRate`, or the reduced check of a carried VIC), `InterlaceReading` (a reading its decoder assumed) |
| `SourceVicMismatch { vic, differs }` | The mode says it is VIC `vic` (or that VIC's HDMI_VIC), and its timing is no VIC's; without detailed timing, its width, height, scan or rate differ from `vic`'s; `differs` is the `TimingFields` set in which it differs |
| `AspectMismatch { vic }` | The timing is VIC `vic`'s, and the mode's `picture_aspect` is neither its nor its pair's, under `AspectRule::Strict` |
| `BordersRejected` | The mode has borders and `BorderRule::Reject` says such a mode matches no VIC; no field was compared, so this is the setting's refusal and not a miss of the timing (also for a mode that carries a VIC) |

**A miss says how near it came.** `NearMiss` holds a `vic` and `differs`, a `TimingFields` set
(the type `ExactTiming` already uses for the fields in which two declarations differ). On a
miss the lookup makes a second pass over the table and counts, for each VIC, the compared
fields in which the mode differs: `WIDTH`, `HEIGHT`, `SCAN`, `H_FRONT_PORCH`,
`H_SYNC_WIDTH`, `H_BLANK`, `V_FRONT_PORCH`, `V_SYNC_WIDTH`, `V_BLANK` (the vertical blanking, borders counted in, so that a mode differing in height alone differs in `HEIGHT` alone), the
rate (`PIXEL_CLOCK` under a clock tolerance, `REFRESH_RATE` under `RoundedRate` or without a
clock) and `SYNC` under `PolarityRule::Reject`. A field the settings do not compare (the
interlace under `Ignore`, the frame total when unknown, borders, which count as blanking) is
not counted, and a VIC with vertical variants counts its closest accepted row. The nearest
is the VIC with the fewest differing fields, the lowest VIC on a tie (a pair shares its
timing, so the lower member). A 1080p mode with a wrong vertical front porch is then VIC 16
with `V_FRONT_PORCH` (and `V_BLANK` if the total moved), not a bare `NotACtaTiming`: the
InfoFrame builder, a log reader or an integrator comparing with Linux sees how far from a
CTA timing it was. The pass runs only on a miss, which is a once-per-hotplug path.
`TimingFields` gains a `Display` that lists the names, so that `NoVic`'s message can say them.
Tests: VIC 16's timing with its vertical front porch moved gives VIC 16 with `V_FRONT_PORCH`; a CVT
1920×1080 mode gives a near miss that differs in several fields; a carried VIC 16 on a
1280×720 mode gives `SourceVicMismatch` with `WIDTH`, `HEIGHT`.

**Two types for the caveats, kept in step.** `VicCaveat` is the enum that names one caveat
(for `Display`, and for a caller that matches on it); `VicCaveats` is the set a match carries,
which needs no allocation. A `const fn VicCaveat::flag` maps each variant to its one flag by
an exhaustive `match`, so a variant added without a flag does not compile, and a test checks
that every variant round-trips through the set and its `Display`. The set is a `u32`, as
`EstablishedTimings` and `TimingFields` are: thirteen of its 32 bits are in use, and a
wider type later would be a breaking change, so the width is decided now. `VicCaveats::all()`
is every caveat this version knows, and grows with it. A caveat carries no data today (which
row of a vertical variant matched, which VIC a source claimed); making them carry data
would turn the set into a list of values, a breaking release.

`VicMatch`, `NoVic`, `NearMiss`, `VicCaveat`, `VicMissing` and every options enum are
`#[non_exhaustive]`. `NoVic` implements `Display` and
`core::error::Error` in every build, `VicCaveat` implements `Display` (it is a warning), and
`VicMatch`, `NearMiss`, `VicCaveats`, `VicMatchOptions` and its enums are data, deriving `Serialize` and
`Deserialize` with the `serde` feature. `hdmi_vic_to_vic` gives an HDMI_VIC's VIC.

**Order.** `mode_to_vic_with` applies these steps in turn, and the first that decides
returns; the bullets under "How a mode matches a VIC" say how each compares.
1. **`SourceVicRule::Trust` and a carried VIC:** that VIC is returned with `TimingUnchecked`;
   nothing else is read.
2. **An assumed interlace reading:** `Undetermined { missing: InterlaceReading }`.
3. **No detailed timing.** A mode that carries a VIC takes the *reduced check*, even when it
   has blanking without porches: it reads `width`, `height`, the scan (progressive or
   interlaced) and `refresh_rate` (the Rate bullet's exact rule), and never the pixel clock.
   A mode without `refresh_rate` is `Undetermined { missing: RefreshRate }`; agreement
   returns the VIC with `TimingUnchecked`; disagreement returns
   `SourceVicMismatch { vic, differs }`
   (chosen: with no timing there is no other VIC's to find). The check follows the
   other settings: under `RoundedRate` the rate is the rounded rule's, the `interlace` rule
   applies to the scan (`Report` raises `InterlaceDiffers` instead of a difference), and a
   stereo mode carries `StereoIgnored`. A mode that carries no VIC is
   `Undetermined`: `Porches` if it has any blanking or sync, `DetailedTiming` if not.
4. **Detailed timing.** The rate is compared by the clock when the mode has a non-zero
   `pixel_clock_khz` (the `clock_tolerance` setting), otherwise by `refresh_rate`; with
   neither, `Undetermined { missing: ClockAndRate }`. Then the timing is compared and the
   lowest VIC that matches is the timing's VIC, except that the carried VIC, when there is
   one, is tried first, so that a timing a pair shares gives the member the source names
   (the member is chosen again in step 6); if none does, and `repetition` is `Implied`,
   the unrepeated forms are tried (the Pixel repetition bullet); `NotACtaTiming` with its
   `nearest` if none matches.
5. **The carried VIC against the timing's:** the outcomes of the first bullet below.
6. **The member and the rate:** `aspect_rule` picks the member of a pair (from the chosen
   aspect if the caller gave one, else the mode's `picture_aspect`, else the carried
   member), `fractional` and `hdmi_vic` are filled, and the caveats are collected.

**How a mode matches a VIC.**
- **A mode that carries its VIC** (its source's `vic()` is `Some(n)`, or its `hdmi_vic()` is
  `Some(k)`, for `k`'s VIC: an SVD or Y420 VDB entry, a DisplayID or table code; a code
  the table does not hold, such as a reserved VIC or an HDMI_VIC beyond 4, names nothing
  and the mode is looked up as one that carries none, without `SourceVicDiffers`) is that
  VIC, with `aspect_known`, when its timing is that VIC's by the rules below [1][2]. (The
  step from an HDMI_VIC origin to its VIC is this design's inference, not a source's: NVIDIA
  treats an HDMI_EXT timing as no CEA format [2].) When its timing is not, the timing
  decides, as for a mode that carries none [1][3][4]: a timing that is another VIC's gives
  that VIC with the caveat `SourceVicDiffers`, and a timing that is no VIC's gives
  `SourceVicMismatch { vic, differs }`. Linux, Tegra and Qualcomm carry no VIC with a mode and look it
  up from the timing every time; NVIDIA returns a stored VIC without comparing anything [2],
  the setting's other value, and the match carries `TimingUnchecked`. A carried VIC with no
  detailed timing takes the reduced check of step 3 (chosen: the sources that match by timing
  have no such mode, and NVIDIA compares nothing). The source
  identifies the VIC, not the sink's list: a parser may have dropped the other member of a
  pair as a duplicate, so the InfoFrame builder checks the sink's list.
- **Detailed timing** means the porches and sync were decoded: `h_blank` and `v_blank` give
  the blanking, and `h_sync_width` and `v_sync_width` are both non-zero (the porches are
  compared as they stand, so a front porch of 0, which no VIC has, is a timing that matches
  none). `VideoMode` reads 0 for a field it did not decode, and a signal has no zero-width
  sync pulse, so a zero sync width marks a mode built without its timing; one built with the
  horizontal half only, or the vertical half only, is not detailed. A mode without it and
  without a carried VIC is `Undetermined { missing: Porches }`, and a carried VIC takes the
  reduced check (step 3). `v_blank` being `None` is not "not detailed": the frame total is
  then unchecked (`VerticalTotalUnchecked`).
- **Pixel repetition.** A VIC the table holds at 1440 or 2880 wide is a pixel-repeated
  format: the same picture with each pixel sent two or four times. Its unrepeated form is the
  VIC's timing with the width and every horizontal quantity (porches, sync, blanking) and the
  pixel clock divided by a whole factor `f` (2 for VIC 6's 720 at 13.5 MHz, 4 for a 2880-wide
  VIC's 720), the vertical timing, scan and rate unchanged. A mode that matches no VIC at
  full width, and is 720 wide (the width every repeated VIC repeats, so `f` is 2 for a
  1440-wide VIC and 4 for a 2880-wide one) with every one of those quantities equal to the
  VIC's divided by `f` (the clock under `clock_tolerance`), is that VIC, with the caveat
  `PixelRepetitionImplied`. Another width is not an unrepeated form: a 2880-wide VIC halved to
  1440 would equal a 1440-wide VIC's own timing, and claim it when a setting had refused it.
  The match says the format, not what is sent: the factor is the VIC's width over 720, and
  how often each pixel is sent is a separate question (`vic_pixel_repetitions`, above). No source matches the unrepeated form from a descriptor:
  NVIDIA, Tegra and Qualcomm hold these VICs at full width [2][3][4], and Linux holds them at
  720 with `DBLCLK`, a flag no descriptor sets [1]. So the behaviour is chosen, recorded as
  chosen, with every source's as the setting: `repetition` is `Implied` (the default) or
  `Reject`, the match at full width only. Tests: VIC 6's timing at 720 wide and 13.5 MHz gives
  VIC 6 with the caveat; a 2880-wide VIC's form at 720 wide gives the lowest VIC with that
  form (VIC 10's gives VIC 6's); a 720-wide mode whose clock does not match gives
  `NotACtaTiming` with a `NearMiss`; under `Reject`
  the first gives `NotACtaTiming`, five fields from VIC 6 (width, front porch, sync width, blanking, clock) and five from VIC 2 (scan, both front porches, the vertical sync width, clock), so VIC 2, the lower, is `nearest`.
- **Stereo.** A mode is a stereo timing (`VideoMode::is_stereo`) when `stereo` is not `StereoMode::None` or
  `type_ix_stereo` is `Stereo` (`MonoOrStereoByUser` can be used as mono, `Mono` and
  `Reserved` are not stereo). NVIDIA, Qualcomm and Tegra do not read the stereo bits in their
  match [2][3][4]; Linux's match leaves the 3D flag bits out [1]. Settled, no setting: the
  lookup matches the timing, and the match carries `StereoIgnored` so that a caller sees the
  mode was stereo. Linux's DTD decoder gives no mode for a stereo descriptor [1]; that is a
  source that does not drive stereo (a capability), decided before a lookup and not by it.
  Whether a stereo mode is a candidate is the negotiation engine's question. No source reads `type_ix_stereo` in a VIC lookup;
  treating it as the DTD's bits is chosen.
- **An assumed interlace reading.** A mode whose `interlace_reading` is
  `Some(InterlaceReading::Assumed(_))` is `Undetermined`: its decoder applied a default where
  the descriptor's readings give different modes, so its vertical timing may not be the one
  the sink declared. `Agreed`, `Chosen` and no reading are looked up as given.
- **Timing.** Width, height, horizontal front porch, sync width and blanking, vertical front
  porch and sync width, and the frame total (`frame_total_lines`) are compared exactly; the
  lowest VIC that matches is returned [1][2][3][4]. The frame total carries the field rule, so
  VIC 20 (1125 lines) and VIC 39 (1250 lines) stay apart. When `frame_total_lines` is `None`
  (no `v_blank`, or `FieldRule::Unknown`) the total is not checked and the match carries
  `VerticalTotalUnchecked`.
- **Vertical variants.** VICs 8, 9, 12 and 13 (240 lines) and 23, 24, 27 and 28 (288 lines)
  have more than one vertical timing, differing in one or two lines of vertical front porch.
  display-types' table holds the shortest: front porch 4 and 262 lines, front porch 2 and 312
  lines, as Linux's, libdisplay-info's and edid-decode's tables do [1][10][6]. Front porch 5
  and 263 lines, and front porch 4 and 314 lines, are fbdev's and Amlogic's rows [4][5];
  front porch 3 and 313 lines is Xilinx's [8]. Linux's match accepts all of them [1], and
  Xilinx sends the VIC for each [8]. By default the lookup accepts all of them, and a match
  through a row other than the table's carries `VerticalVariant` (chosen: of the
  sources that match by timing, Linux accepts every variant, Tegra only fbdev's rows [4] and
  NVIDIA only its own [2]). `LongestFrontPorch` reproduces Tegra. `NvidiaRows` reproduces
  NVIDIA: VICs 8 and 9 at front porch 4 and 263 lines (the extra line in the back porch, a row
  no other source has), 12 and 13 at front porch 5 and 263 lines, 23 to 28 at 312 lines [2].
- **Borders.** No VIC has borders. A mode's borders count as blanking: its width and height
  are compared without them, its totals with them (the line total
  `width + 2 × h_border + h_blank`, and `frame_total_lines`), and a match of a bordered mode
  carries `BordersAsBlanking` [1][3][4]. Those sources never read a Detailed Timing
  Descriptor's border bytes and take its totals as active plus its blanking, which is this
  comparison for a mode decoded under `DtdBorderReading::Edid13` (the blanking includes the
  borders), the reading a decoder assumes when it has none (`dtd_border_reading` `None`). A
  mode decoded under `Edid14` has its borders outside the blanking, and the comparison takes
  its totals as decoded. NVIDIA compares the borders, so a bordered mode matches no VIC [2]:
  that is a setting. HiSilicon, Amlogic and Xilinx look a VIC up by their own mode
  identifiers, not by timing, and have no border behaviour [5][7][8].
- **Interlace**, progressive or interlaced, is compared [1][2][4]; not comparing it [3] is a
  setting, as a match with the caveat `InterlaceDiffers` (`Report`) or silently (`Ignore`).
  The field rule is compared through the frame total.
- **Sync polarities**: a difference does not reject the match, and is reported as
  `PolarityDiffers` (chosen: the sources split, Linux and Tegra compare [1][4], NVIDIA and
  Qualcomm do not [2][3]); rejecting, and ignoring silently, are settings. Polarity can be
  compared only when `sync` is `DigitalSeparate`: with none, or composite or analog sync
  (which have no vertical polarity), nothing is compared, `Reject` does not reject, and the
  match carries `PolarityUnchecked`.
- **Picture aspect.** A `picture_aspect` selects the member of a pair [1][2][4][7]; without
  one (and without a source VIC) the lower member is `vic` [1][2][3][4] and `aspect_known`
  is `false`. A stated aspect that is neither member's, or is stated for a VIC with no pair
  (4:3 on a 1920×1080p60 timing, 16:9 on VIC 1), is the setting `aspect_rule`, where the
  sources split three ways: Linux compares the aspect on every VIC and a mismatch is no
  match [1]; NVIDIA consults it only for a pair and always returns a VIC, by a measure of its
  own (below) [2]; Tegra takes the member whose aspect agrees and otherwise keeps the first
  (lowest) VIC [4]. With no majority the default is chosen: `NearestMember`, the member whose
  aspect is nearer the stated one in ratio (the lower VIC when equally near), with the caveat
  `AspectDiffers` whenever the returned VIC's own aspect is not the stated one. The reason for
  this default: the nearer ratio is the least distorted picture, it always returns a VIC (as
  NVIDIA and Tegra do), and it never drops a VIC the timing carries, as `Strict` does (a mode
  without a VIC is sent as VIC 0 [1][7]). It is not NVIDIA's rule: NVIDIA compares, for each
  member, the width that member's height would give at the stated aspect, rounded half up,
  with that member's own width, and takes the second member only when its difference is
  smaller [2]. The two differences are in different units, so the 4:3/16:9 pair gives 16:9
  for 16:9 and 256:135 but 4:3 for 16:10, 15:9, 2:1, 12:5, 21:9 and 64:27, and the
  16:9/64:27 pair differs from the nearer ratio at 32:9. `NvidiaPair` [2] is that rule, and,
  as NVIDIA does, never reads the aspect for a VIC with no pair; it still reports
  `AspectDiffers`. A pair is two VICs the table holds with one timing (`ExactTiming`, which
  ignores the aspect): 54 of them, found by comparing and not listed in code. NVIDIA's own list holds 41 [2]; the other 13 are VICs
  it predates (108 and above), and `NvidiaPair` applies its measure to them too (chosen: the
  measure is the setting, and a pair it did not list is still a pair). `FirstMatch` [4] takes the
  lower VIC, with the caveat; `Strict` [1] gives `NoVic::AspectMismatch { vic }`.
  A mode that carries its VIC keeps it when its `picture_aspect` contradicts that VIC's own
  aspect, with `AspectDiffers` (chosen: no source carries both; the VIC is what the sink
  listed, the aspect usually a decoder's inference). An aspect the caller *chose*
  (`VicQuery::with_aspect`) is not a declaration to weigh against the carried VIC: it
  decides the member, and the carried VIC then only names the timing.
- **Rate.** Every VIC has an integral rate, the one it names (`vic_to_mode(n).refresh_rate`,
  60 for VIC 1), and, when that rate is a multiple of 6, a ×1000/1001 rate (60000/1001), each
  with its clock. The table holds the 59.94 Hz clock for the 240- and 480-line VICs and the
  60 Hz clock for the others, and the other is the table clock ×1001/1000 or ×1000/1001
  rounded to the nearest kHz [1][2][5][6]: for VIC 1, 25200 kHz is the integral clock and
  25175 kHz the fractional one; for VIC 16, 148500 and 148352. Which VICs have a fractional
  rate is fixed: no source differs (Tegra's VIC lookup has no variants, its ±0.5% clock
  window covers both rates [4]). The mode's `pixel_clock_khz` must be within the tolerance of
  either clock, bounds included. The windows are 0.1% apart, so under the default tolerance
  they overlap; the nearer clock decides, the integral one when they are equally near, and
  `fractional` says which (chosen: no source reports the rate it matched). Tests cover VICs
  1, 2, 16 and 98 at both rates, by the clock and by the rate alone, and VICs 8 and 23 (the
  240- and 288-line bullet below). The tolerance is
  ±0.5% of the VIC's clock by default (chosen: the only figure two sources share [3][4], and
  they compute it differently: Qualcomm takes 0.5% of the table's clock in kHz, truncated,
  and applies the same to the rate; Tegra takes 0.5% of the input's period in picoseconds;
  both include the bounds [3][4]; Linux's match is exact to the picosecond [1], with a ±5 kHz
  correction of a DTD's clock while parsing the EDID [1]; NVIDIA compares the rate rounded to
  whole hertz [2]). Without a clock, `refresh_rate` must equal the VIC's integral rate or its
  ×1000/1001 rate exactly, for every VIC whichever clock the table holds; `fractional` says
  which. When the match is by the clock and the mode also states a `refresh_rate`, the clock
  decides and the stated rate is checked against the rate matched (the integral or the
  fractional one): if it is more than 0.5% from it, the match carries `RateDisagrees`. The
  0.5% is a named constant of its own (chosen), not the `clock_tolerance`, so a caller who
  asks for an exact clock is not warned about a rounded rate (60 stated for a 59.94 Hz
  clock). Tests: a 1080p60 timing with `refresh_rate` 50 gives VIC 16 with `RateDisagrees`;
  one with 60 for the fractional clock gives none.
- **The 240- and 288-line VICs (8, 9, 12, 13; 23, 24, 27, 28)** have the rate their name
  gives, nominal and not derived from a stored total [1][2]. The table's clock is the 59.94 Hz
  one (27 000 kHz for VIC 8, 54 000 for VIC 12) or the 50 Hz one (27 000 and 54 000), and the
  stored totals are whole lines (262 or 263; 312, 313 or 314) that give 60.054, 59.826,
  50.080, 49.920 or 49.761 Hz at the same clock, not the rate named; the clock over 262.5 or
  312.5 lines gives it exactly. So for these eight: the integral rate is 60 (VICs 8, 9, 12, 13) or
  50 (23, 24, 27, 28) and the clock windows are the table's, as for every VIC; the 60 Hz
  four have the ×1000/1001 pair (27 000 kHz is the 59.94 Hz clock, 27 027 the 60 Hz one),
  the 50 Hz four have none (50 is not a multiple of six); `fractional` is `true` for a clock
  nearer 27 000 or 54 000 on VICs 8, 9, 12 and 13, never on the others; a stated
  `refresh_rate` is compared with the nominal rate (exactly, without a clock; `RoundedRate`
  rounds 60.054 and 59.826 both to 60), and a rate derived from the mode's own total never
  decides. `vic_to_mode` gives these VICs the nominal rate (60 or 50), not the total's. Tests
  add VIC 8 (a 262-line and a 263-line descriptor, each by its clock, the stated 60.054 and
  59.826 not raising `RateDisagrees`) and VIC 23 (all three totals; 49.761 Hz is 0.48% from
  50, inside the 0.5% of `RateDisagrees`).
- **640×480p60 is VIC 1** by the timing match like any VIC, with no special case [1][8]
  (Xilinx's table has VIC 1 for its one 640×480p60 timing). NVIDIA's AVI builder is broader:
  it gives VIC 1 to any 640×480 progressive timing whose rounded rate is 60, whatever its
  porches [2], the setting `vic_1_fallback`, and a match through it carries `Vic1Fallback`.

**HDMI_VIC.** HDMI_VIC 1, 2, 3, 4 carry the timings of VIC 95, 94, 93 and 98 [1][2][5][6][9].
HDMI_VIC 1 and 3 also cover their ×1000/1001 rate; HDMI_VIC 2 is 25 Hz and has none by
default [1][5]. Tegra scales any mode flagged ×1000/1001 back up before its HDMI_VIC lookup,
so HDMI_VIC 2 covers 24.975 Hz there [4]. HDMI_VIC 4 covers 23.976 Hz too by default
[1][4][5]; with 24 Hz only [2], a 4096×2160 timing at 23.976 Hz is VIC 98 with no HDMI_VIC.
Under the default clock tolerance a 24.975 Hz clock is inside HDMI_VIC 2's window either way
(VIC 94 matches it at its integral rate: 25 is not a multiple of six, so the table has no
×1000/1001 rate for it), and `hdmi_vic_2` decides only whether the match carries the HDMI_VIC:
the nearer of 25 and 24.975 Hz, by the clock or else by the rate. Under the exact-clock
tolerances a 24.975 Hz clock matches no VIC 94 at all, so the setting is not reached there.

**`VicMatchOptions`** is `Copy`, `Clone`, `Debug`, `PartialEq` and `Eq`; `const fn new()` gives
the defaults (`Default` returns the same), and `const fn with_*` methods change one setting,
so a caller without `alloc` can keep its settings in a `static`.

| Setting | Default | Other values |
|---|---|---|
| `clock_tolerance: ClockTolerance` | `RelativePpm(5000)`, ±0.5% [3][4] | `AbsoluteKhz(khz)`, e.g. 5 for Linux's DTD correction [1]; `Either { khz, ppm }`, within either range (values are `ToleranceKhz` and `TolerancePpm`, below); `ExactPeriod`, Linux's match [1]; `RoundedRate`, NVIDIA [2] |
| `vertical_variants: VerticalVariants` | `AnyFrontPorch` (chosen) [1][8] | `LongestFrontPorch` [4]; `NvidiaRows` [2] |
| `borders: BorderRule` | `AsBlanking` [1][3][4] | `Reject` [2] |
| `interlace: InterlaceRule` | `Compare` [1][2][4] | `Report` (match with `InterlaceDiffers`, the outcome of [3]); `Ignore` [3] |
| `polarity: PolarityRule` | `Report` (chosen) | `Reject` [1][4]; `Ignore` [2][3] |
| `source_vic: SourceVicRule` | `TimingDecides` [1][3][4] | `Trust` [2] |
| `hdmi_vic_4: HdmiVic4Rates` | `BothRates` [1][4][5] | `IntegerOnly` [2] (its table only; its mode pool not examined) |
| `hdmi_vic_2: HdmiVic2Rates` | `IntegerOnly` [1][5] | `BothRates` [4] |
| `vic_1_fallback: Vic1Fallback` | `TimingOnly` [1][8] | `AnyRoundedRate60` [2] |
| `repetition: RepetitionRule` | `Implied` (chosen) | `Reject` [1][2][3][4], the match at full width only |
| `aspect_rule: AspectRule` | `NearestMember` (chosen) | `NvidiaPair` [2]; `FirstMatch` [4]; `Strict` [1] |

**Tolerance values are validated.** `RelativePpm` holds a `TolerancePpm` and `AbsoluteKhz` a
`ToleranceKhz` (both inside `Either`), newtypes whose `const fn new` returns
`Result<_, ToleranceOutOfRange>`: a `TolerancePpm` is at most 999 999 (a window of the whole
clock or more reaches zero), a `ToleranceKhz` is at most `MAX_TOLERANCE_KHZ`, 13 499, one
below the smallest clock the lookup compares, so no window reaches zero either. That clock is
13 500 kHz, the unrepeated form of VIC 6 (the table's 27 000 over its factor 2), not the
table's smallest (VIC 1's 25 175 kHz). `MAX_TOLERANCE_KHZ` is a named constant, and a test
checks it against every clock the lookup compares (each VIC's two, and its unrepeated form's),
so a VIC added below that clock fails the test and not a caller. An out-of-range
value is an error and is never clamped (a clamp is a silent change of what the caller asked
for); `ToleranceOutOfRange` implements `Display` and `core::error::Error`, and both newtypes
deserialize through `new` (`#[serde(try_from = "u32")]`), so a
document cannot build a window the API forbids. The window arithmetic is in `u64`:
`|mode clock − VIC clock| × 1 000 000 ≤ VIC clock × ppm`, and likewise for kHz, which cannot
overflow for any `u32` clock and any accepted ppm. A mode whose `pixel_clock_khz` is
`Some(0)` has no clock (no VIC has a zero one), as if it were `None`: the rate is compared by
`refresh_rate`, or the mode is `Undetermined { missing: ClockAndRate }`. Tests: the largest
accepted ppm and kHz, one past each (an error), a `u32::MAX` clock with the largest ppm (no
overflow), a deserialized out-of-range value (an error), and `Some(0)`.

**`ClockTolerance::RoundedRate`** (NVIDIA [2]) compares no clock. It reads the mode's
`refresh_rate`, rounded half up to whole hertz (`RefreshRate::rounded_hz`), and the VIC's
integral rate rounded the same way (`(rrx1k + 500) / 1000`, `nvt_edidext_861.c:37`); they must
be equal, and a mode without a `refresh_rate` is `Undetermined`. NVIDIA computes the rate
from the DTD's clock and totals, rounded half up (`nvt_edid.c:599–607`); piaf computes the
exact rate from the same two (`RefreshRate::from_ratio`), so the two agree for a progressive
timing (for an interlaced one, piaf's half-line option decides the total). It is a value of
`clock_tolerance` because it replaces the clock check, not adds one. `clock_tolerance` governs
the HDMI_VIC match as it governs the VIC match: Linux applies the same picosecond rule to
both (`drm_edid.c:4540–4541`), and Tegra the same ±0.5% (`hdmi2.0.c:2259`) [1][4]; the NVIDIA
code read here matches a timing against its CEA table only (its HDMI_VIC mode pool is not
examined).

**Versioning of the lookup** (decided 2026-11-26, the rest 2026-12-19). What the lookup
returns for an input under the default settings is what the sink sees, as the VIC in the frames a
source sends, so a change to it is a breaking change of this crate, released as one.
- **Changing a default** is breaking. It moves every caller of the shorthand `mode_to_vic`
  and of `VicMatchOptions::new()`; a caller that sets every setting itself does not move.
- **A new setting** takes the existing behaviour as its default, so it changes no outcome and
  is not breaking.
- **A new `NoVic` variant** that a mode can reach under the default settings, where it gave
  a match before, is breaking: a match becomes an error and the sink sees another frame. One
  reached only through a non-default setting, or one that splits a case that already gave
  `NoVic`, is not.
- **A new `VicCaveat` variant** is not breaking, even when a default-settings input raises
  it: a caveat changes no VIC, the sink sees the same frame, and `#[non_exhaustive]` is the
  mechanism for adding them. The CHANGELOG names it. A caller gates on the caveats it names
  and not on `caveats().is_empty()`, a set that can grow (the method's documentation says so).
- **A table correction** (a wrong value in `vic_to_mode`, in the aspect or the vertical
  blanking of a VIC) is a fix, a patch release, whose CHANGELOG entry names the VICs and the
  old and new values. It is a fix because the table is meant to be the standard's, and a
  value that is not is a bug.
- **A caller that must not move** passes its options explicitly, which pins the settings and
  nothing else: `VicMatchOptions` is `Copy` and `const`, so a `static` holds it. A table correction reaches such a caller with the patch release, as it
  reaches everyone. A caller that needs frozen output pins the crate with `=` and reads the
  CHANGELOG at each bump, or keeps its own test of the VICs it sends; the crate promises
  nothing more. Frozen named presets (`VicMatchOptions::v1()`) were weighed and not added: a
  preset cannot freeze outcomes while the table beneath it can be corrected, and a breaking
  release is the point at which a caller moves anyway. This is also why the defaults are
  settled from the sources now, since moving one later is a release train (see Versioning).

**Tests of the lookup.** The tests write their own expected values (a hand-written aspect and
rate per VIC, hand-computed aspect vectors), and not values the code under test produces,
so that they share none of its mistakes. Beyond the cases the bullets
name, they cover:
- **Every VIC and HDMI_VIC round-trips.** `mode_to_vic(&vic_to_mode(n))` returns `n` for every
  VIC in the table, with the VIC carried; with the `source` removed, a bare timing returns
  the lowest VIC of its group, `n` is that VIC or its `pair`, and a pair-less VIC returns
  itself. `hdmi_vic_to_mode(k)` returns the VIC whose `hdmi_vic` is `k`, for k = 1 to 4.
- **The aspect of every VIC**, by hand, and the vectors of `AspectRule`: each of
  `PictureAspect`'s eight ratios against the 4:3/16:9 pair and the 16:9/64:27 pair, with the
  member each rule gives (worked out apart from the lookup from the rule's definition, and
  written out). On the 16:9/64:27 pair `NearestMember` and `NvidiaPair` agree for all eight;
  the ratios named above that would tell them apart, such as 32:9, are not values of the type.
- **Rates**: VICs 1, 2, 16 and 98 at both rates, by the clock and by the rate alone; VICs 8
  and 23 (their bullet); the overlap of the two windows at the default tolerance.
- **Every caveat and every `NoVic` variant is reached** by one input, and its `Display`
  is read. These inputs are the recipes for a downstream crate (below).
- **A corpus run**, in the crate that parses the EDIDs (a parser's fixtures are not this
  crate's): each fixture's descriptors through the lookup against hand-written expected VICs,
  and the interlaced and standard-definition descriptors in particular.

**What a downstream crate builds in its tests.** `VicMatch`, `NoVic`, `NearMiss` and the
options are `#[non_exhaustive]`, so a crate outside this one cannot write one out. It builds a
`VicMatch` by running the lookup on a mode that produces it: the tests above name, for each
caveat and each `NoVic`, a mode and the settings that raise it, and are the recipes. The
options have `const fn new()` and `with_*`. A constructor or a `test-support` feature, should
a consumer need a `VicMatch` without a matching mode, is not decided.

### Lookup sources

Source read at these commits; line numbers refer to them.

- Linux, github.com/torvalds/linux `4dce97c6c265` (2026-11-24)
- NVIDIA, github.com/NVIDIA/open-gpu-kernel-modules `a4b95f6a2db0` (2026-11-18)
- Qualcomm, github.com/LineageOS/android_kernel_qcom_msm8998 `d152ec623891` (2026-08-14)
- NVIDIA Tegra, github.com/OE4T/linux-tegra-4.9 `ea4853708c52` (2024-06-29)
- Amlogic, github.com/CoreELEC/common_drivers `44c281f03228` (2026-11-24)
- edid-decode, git.linuxtv.org/v4l-utils.git `d2e89246cefc` (2026-10-30)
- HiSilicon, gitee.com/openharmony/device_soc_hisilicon `1ee91262fff0` (2025-07-07)
- Xilinx embeddedsw, github.com/Xilinx/embeddedsw `5aebf0defbcc` (2026-11-18)
- libdisplay-info, gitlab.freedesktop.org/emersion/libdisplay-info `548330bca9bd` (2026-11-26)

|     | Source | Location |
|-----|--------|----------|
| [1] | Linux | `drivers/gpu/drm/drm_edid.c:816` on (the CEA table: each VIC's timing and `.picture_aspect_ratio`), `4320–4338` (the variant clock: ×1001/1000 for the 240- and 480-line VICs, ×1000/1001 otherwise, multiples of 6 only), `4341–4372` (one or two more lines of vertical front porch), `854–862`, `878–885`, `936–944`, `960–967` (the 240- and 288-line rows: the shortest), `4417–4449` (first VIC whose clock, timings and flags match; `4426` the aspect when stated; `4448` 0 when none matches), `7542–7549`, `7620` (that VIC written to the AVI InfoFrame), `4472–4480` (`hdmi_mode_alternate_clock`: an HDMI_VIC's alternate clock is the CEA one), `4513–4546` (`drm_match_hdmi_mode`, the HDMI_VIC match used when frames are sent: the clock to the picosecond, timings, flags, the aspect when stated), `1624–1652` (HDMI_VIC timings), `5411–5423` (±5 kHz correction of a DTD's clock), `3640–3641` (a DTD's image size read as millimetres), `3557–3560`, `3607`, `3612` (a DTD's totals: active plus blanking, its border bytes never read); `drivers/gpu/drm/drm_modes.c:1491–1504` (timings, totals included), `1519–1524` (flags: polarities, interlace) |
| [2] | NVIDIA | `src/common/modeset/timing/nvt_edidext_861.c:2214–2278` (first match; `2226–2230` a stored VIC is returned, nothing compared; `2245–2266` the pair member by aspect), `54–270` (VIC rates: ×1000/1001 for multiples of 6; the aspect of each VIC), `64–84` (one vertical timing each: VICs 8 and 9 front porch 4 and 263 lines, 12 and 13 front porch 5 and 263, 23 to 28 front porch 2 and 312), `428–431` (HDMI_VIC timings; HDMI_VIC 4 at 24.000 Hz), `155` (VIC 98 at 23.976/24 Hz), `2348–2355` (VIC 1 for 640×480p60); `nvt_util.c:417–438` (borders compared, polarities not); `nvt_edid.c:607` (rate rounded); `nvt_displayid20.c:1644–1684` (DisplayID 2.x Type VII aspect code: the eight ratios, 8 calculated from the active size); `nvt_edidext_displayid.c:536–559` (DisplayID 1.x Type I aspect code: 1:1 to 16:10); `nvt_edid.c:2310–2313` (a DTD's image size read as millimetres, against the base block's size in cm) |
| [3] | Qualcomm | `drivers/video/fbdev/msm/mdss_hdmi_util.c:713–763` (first match; `725` polarities and interlace not compared; `732` ±0.5% of clock and rate); `mdss_hdmi_panel.c:845–855` (the VIC looked up from the timing on each mode set, the previous one kept when none matches); `mdss_hdmi_edid.c:1842–1849` (a DTD's back porches: blanking less front porch and sync, its border bytes never read) |
| [4] | NVIDIA Tegra | `nvidia/drivers/video/tegra/dc/hdmi2.0.c:1919–1967` (CEA lookup: first match, the member by aspect), `2238–2264` (HDMI_VIC lookup; `2246` ×1000/1001 removed first); `drivers/video/fbdev/core/modedb.c:2266–2293` (porches, sync widths, `sync` and `vmode` exact, clock within tolerance), `367–416`, `502–550` (fbdev's `cea_modes` rows for VICs 8, 9, 12, 13 and 23, 24, 27, 28: front porch 5 and 263 lines, front porch 4 and 314); `include/linux/fb.h:757–759` (±0.5%); `nvidia/drivers/video/tegra/dc/mode.c:782–785` (polarities kept); `nvidia/drivers/video/tegra/dc/edid.c:786` (the EDID decoded by fbdev); `drivers/video/fbdev/core/fbmon.c:592–597` (a DTD's porches from its blanking, its border bytes never read) |
| [5] | Amlogic | `drivers/media/vout/hdmitx_common/hdmitx_mode.c:599–609` (×1000/1001 for multiples of 6); `hdmitx_edid_parse.c:359–371` (HDMI_VIC → VIC); `hdmitx_packet.c:30` (HDMI_VIC 4 for VIC 98 at either rate); `hdmitx_mode.c:40–51`, `70–81` (VICs 8, 9, 12, 13 at front porch 5 and 263 lines, 23, 24, 27, 28 at front porch 4 and 314) |
| [6] | edid-decode | `utils/edid-decode/parse-cta-block.cpp:269` (HDMI_VIC → VIC); `edid-decode.cpp:563–573` (reduced rate for multiples of 6, HDMI_VICs included); `parse-displayid-block.cpp:274–321` (DisplayID Type I and VII aspect code: the eight ratios, 8 "undefined"), `476–525` (the same for Type III); `parse-cta-block.cpp:25–31`, `42–47` (the 240- and 288-line rows: the shortest); `edid-decode.cpp:694–695` (a DTD's image size printed in mm), `790–792` (a size under 100 mm warned as dubious) |
| [7] | HiSilicon | `hi3516dv300/sdk_linux/drv/mpp/component/hdmi/src/mkp/drv_hdmi_common.c:191–216` (VIC by timing and aspect, 0 when none matches); `drv_hdmi_infoframe.c:86`, `117`, `144` (that VIC written to the AVI InfoFrame) |
| [8] | Xilinx | `XilinxProcessorIPLib/drivers/v_hdmi_common/src/xv_hdmic.c:50–90` (VIC 1; the lower VIC first; the vertical variants of VICs 8, 9, 12, 13, 23, 24, 27, 28); `video_common/src/xvidc_timings_table.c:330–344` (their vertical totals, the 1440-wide rows: VICs 8, 9, 23, 24), `558–572` (the 2880-wide rows: VICs 12, 13, 27, 28) |
| [9] | Linux, amdgpu DC | `drivers/gpu/drm/amd/display/dc/core/dc_resource.c:5188–5203` (HDMI_VIC → VIC) |
| [10] | libdisplay-info | `cta-vic-table.c` (each VIC's timing and `picture_aspect_ratio`, e.g. `:1316` for VIC 1), `edid.c:401–406` (a DTD image size of 16 × 9 or 4 × 3 mm read as an aspect, the size zeroed and the aspect not exposed); `cta-vic-table.c:1382–1394`, `1479–1490`, `902–914`, `998–1010` (the 240- and 288-line rows: the shortest) |

## Versioning

Several crates re-export display-types' types in their own public APIs. A breaking release
of display-types is therefore a breaking release of each crate that re-exports the
changed types, and is released together with them.

[`DisplayCapabilities`]: https://docs.rs/display-types/latest/display_types/capabilities/struct.DisplayCapabilities.html
[`ResolvedDisplayConfig`]: https://docs.rs/display-types/latest/display_types/resolved/struct.ResolvedDisplayConfig.html
