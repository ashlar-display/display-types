# Testing strategy

display-types holds data types, the standards' fixed data and pure functions over it:
lookup tables, timing formulas, single-field decoders, color capability derivation, and
ordering and grouping a list of modes. Every test is deterministic: unit tests, property
checks over generated lists, a fixture for the `serde` wire form, and doctests. There is no
I/O to simulate.

Nothing is fuzzed. Each decoder takes one field's value, a small domain the tests cover
exhaustively (every bit of a flags byte, every code of a table); walking EDID bytes from a
display is the parser's, and the arithmetic reachable from them runs under piaf's fuzz
targets.

## Test structure

### Unit tests

Unit tests live next to the code they test, in a `#[cfg(test)]` module at the end of each
file:

| File | What the tests check |
|---|---|
| `src/timing.rs` | Pixel clock estimation (exact clocks returned unchanged, saturation on oversized geometry) and the CVT reduced-blanking formulas, v1 and v2, against known modes and degenerate input |
| `src/cea861/vic_table.rs` | Lookups of individual VICs (including interlaced and aliased entries), the codes that have no mode, that every entry carries its horizontal blanking, and that every VIC the table answers (154, counted) records itself as its `Table` source |
| `src/dmt.rs` | Lookups by DMT ID, the fractional NTSC rate, every entry's horizontal blanking, the rows corrected against VESA DMT, and that every ID the table answers (88, 01h to 58h) records itself as its `Table` source |
| `src/mode_source.rs` | The named timings against E-EDID A.2's Tables 3.18, 3.35 and 3.36 row by row (address, bit, DMT ID), their order being that address order, each name against its DMT mode, every bit of the flags types named and decoded from its byte, the flag names matching the enum names, the accessors, `Display` for each kind of declaration, and the `serde` text forms |
| `src/mode_list.rs` | The presets' orders on a list in address order, and `EEdidOrder` ranking base DTDs before extension DTDs on a list that is not; `sort_modes`' stability, that it neither panics nor loses a mode on an inconsistent order, and that it takes an order as `&dyn ModeOrder`; `ExactTiming` reporting exactly the field that differs, for each compared field, and deciding as it explains on every pair of table modes; policy names and kinds; the grouping rule on worked examples, representatives, short storage, the `MAX_CAPACITY` cap, the storage kinds, and its properties on generated lists; `ModeGroups::from_filled` against `group_modes` on those lists with short and long storage, an empty list, unfilled slots, a gap, slots that point forward or past the end, and its cap |
| `src/cea861/hdmi_forum.rs` | Lane count and order for every FRL rate; `HdmiForumDsc::new` keeps each flag in its field; the default `ForumBlocks` rule, which blocks each rule selects, the serde names, and that the block types are `Copy` |
| `src/cea861/hdr.rs` | `HdrStaticMetadata::new` keeps each luminance value in its field |
| `src/cea861/vesa_dddb.rs` | `VesaDisplayDeviceBlock::new` keeps each number and each flag in its field |
| `src/cea861/hdmi_vsdb.rs` | That `new` keeps its arguments in their fields and what it leaves unstated, the setters, the content-type bits against raw bytes, and the serde round trip, also of a JSON dump without the newer fields |
| `src/color.rs` | Color capability derivation: bit depths per color format from the base block, the HDMI VSDB deep-color flags and the HF-SCDB; that `ColorCapabilities::new` has no format |
| `src/displayid/mod.rs` | DisplayID field decoding: chromaticity normalisation, display technology and scan orientation codes (including reserved and unknown values), color depth bit layouts, the stereo timing scope bits |
| `src/capabilities.rs` | `RefreshRate` arithmetic (reduction, canonical equality, ordering, rounding to hertz), `VideoMode`'s scan type, frame total and whether it is stereo, extension data storage, listing and removal, the preferred timing, and the serde round trips. The mode list, warnings and transfer characteristic, with and without `alloc`: what is kept or counted, what records an order, the auto traits being the same in every build, and a positional dump written with `alloc` loading in every build |
| `src/counted.rs` | The list that counts without `alloc`: kept or counted, saturation, equality, `Debug`, and the `serde` form as a token sequence in both builds |
| `src/transfer_slot.rs` | The transfer characteristic's storage: what it prints, and a loaded one kept, or flagged without `alloc` |
| `src/attached.rs` | What the warnings and extension data storage print |
| `src/source_list.rs` | The order sources are kept in whatever order they are pushed, what a full list drops and counts, and the `serde` form with the lists it refuses |
| `src/cea861/capabilities.rs` | Multi-stream audio from the stream count, and the 3D speaker allocation's fields |
| `src/cea861/svd.rs` | Every boundary between the byte ranges of a Short Video Descriptor |
| `src/cea861/vic_match.rs` | How a mode's timing is compared with each VIC: clocks and tolerances, interlace, borders and repetition, polarities and aspect, carried VICs, near misses, and the settings that change the answer |
| `src/cea861/vic_lookup.rs` | The lookup's result types: the caveat set, the messages of each failure, and the `serde` round trips |
| `src/cea861/vic_options.rs` | Every setting's default, and that setting one leaves the others |
| `src/cea861/vic_tolerance.rs` | The default tolerance, the limit and its error, also when deserialized |
| `src/resolved/change.rs` | What `change_kind` reports for each difference between two configurations, the furthest-reaching of several, and the stored names |
| `src/manufacture.rs` | `ManufacturerId` invariants, `MonitorString` trimming, and their serde wire format |
| `src/screen.rs`, `src/resolved.rs` | Aspect ratio formulas; `ResolvedDisplayConfig` construction |
| `src/signal.rs` | `format_default_range` by encoding, sink and mode, VIC 1 and a mode without its timing included; the repetitions of every VIC number and what `Vic35Repetitions` changes; `repeated_form` multiplying each horizontal value and the mode's own clock, twice and four times, and leaving every other mode alone; which encodings each colorimetry fits; `PixelRepetition`'s limit and its error text; `AudioStream::new` and `VrrRange::new` keep each value in its field; the `serde` names, `Vrr`'s included, each as literal JSON |
| `src/link.rs` | `FrlRate` converts to and from `HdmiForumFrl` rate by rate and refuses `NotSupported`; its lane counts and order; the `serde` names are the declaration's. `LinkMode`'s lanes, its rate as `HdmiForumFrl` and its `serde` form; `DscConfig` is stored as `{}` in JSON. `tmds_character_rate_khz` at every depth and encoding, its rounding up and the rate past `u32`; the scrambling threshold's value |
| `src/cea861/vic_set.rs` | Every byte value: which codes the set takes, and that it then holds that code and no other; the order it lists VICs in; its size; `Debug`; the `serde` list, with the codes it refuses and the error texts |
| `src/panel.rs` | `PowerSequencing::from_bytes` reads each delay from its bits, reserved bits cleared; the units. `DisplayIdInterface::from_bytes` reads each field, the analog subtype, LVDS and proprietary attributes, and content protection from bits 2:0 (reserved bit 3 ignored); `from_code` keeps any code |

### Property checks

`mode_list`'s grouping is checked on 300 lists of 20 declarations from a fixed generator
(duplicates, DTD and size-only twins, 59.94 Hz variants, a changed porch), under
`ExactTiming` and under a rule that is deliberately not transitive: every declaration in
exactly one group, every two members matching, each leader differing from a member of every
earlier group, the leader
first, representatives ranked first, and the grouping of every prefix equal to the whole
grouping restricted to it. The generator is part of the test, so a failure reproduces from
its seed.

### Integration tests

`tests/serde_fixture.rs` pins the `serde` wire form of mode sources: every `ModeSource`
variant and the names of the enums a dump holds, compared verbatim with
`testdata/serde/mode_source.json`, with the old forms rejected. A rename fails it; such a
change breaks existing dumps, so the fixture is changed by hand and the change recorded as
breaking. There is deliberately no mode that rewrites the fixture.

`tests/link.rs` uses the link types as another crate does: named from the root,
`NotAnFrlRate` written as a value and used as an error, with its text, and
`tmds_character_rate_khz` evaluated in a constant.

`tests/root_exports.rs` names the paths that must resolve in every build.

`tests/vic_lookup.rs` runs the mode → VIC lookup through its public API: round trips, rates,
and a recipe for every caveat and every failure, the expected values written by hand.

### Doctests

Examples in the rustdoc comments run as doctests. The README's Rust examples run as
doctests too (`ReadmeDoctests` in `src/lib.rs`, compiled only for `cargo test`). An
example that needs a feature-gated type is wrapped in a hidden
`# #[cfg(feature = "alloc")] { … # }` block, so it compiles to nothing in builds without
that feature instead of failing.

## Feature sets

Tests that need heap types are gated on `alloc` or `std`, and the serde tests on `serde`,
like the code they test. CI runs the tests with the default features, with `serde`, with
`alloc` only, with no default features and with `serde` but no `alloc`, so each gate is
exercised; the same sets run on the MSRV. The `no_std` builds, with and without `alloc` and
`serde`, are compiled for `thumbv7em-none-eabi`, which has no `std`.

## Coverage

Coverage is measured with `cargo-llvm-cov` over the default and `serde` feature sets and
kept from falling by a ratchet: CI fails when line coverage drops below
`.coverage-baseline` (with a 0.1 point tolerance), and opens a PR raising the baseline when
a push improves it. See [setup.md](setup.md#coverage) for the commands.

## Mutation testing

Coverage shows which lines the tests run; mutation testing shows whether they would notice
those lines being wrong. [`cargo-mutants`](https://mutants.rs) makes one small change at a
time and runs the tests again: a change no test fails on is a missed mutant.

On a pull request CI tests the mutants in the changed lines and fails on a miss. Weekly, and
by hand, it tests all of them and keeps the misses in one issue labelled `mutants`. A mutant
that no test can catch is excluded in `.cargo/mutants.toml`, with the reason, and listed in
`.cargo/mutants-excluded.txt`.

## Philosophy

- **Check computed values against the standard's own numbers.** Timing formulas and
  tables are tested against modes the VESA and CTA documents list, not against values
  the code produced once.
- **Test the edges.** Zero and unreachable inputs, reserved and unknown codes, and
  saturation are tested explicitly, so a type never panics or wraps on unusual data.
- **Check a mechanism's properties, not only examples.** Where code applies a caller's
  policy (an order, a match rule), the tests state what must hold for any policy and check
  it on generated input, with a policy that breaks the easy assumptions.
- **Every build is tested, not only compiled.** A feature gate that hides a test or an
  example is exercised by the feature set that turns it off.
