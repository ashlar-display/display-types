# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Breaking changes

- `DisplayCapabilities`' `warnings` and `extension_data` are no longer public fields.
  `iter_warnings()`, `push_warning`, `add_warnings_dropped` and `warnings_dropped()` are there
  in every build; without `alloc` no warning is kept, and each is counted. With `alloc`,
  `warnings()`, `append_warnings` and `take_warnings` replace direct use of the list, and
  `iter_extension_data()` and `remove_extension_data` of the extension data. Its `Arc`s are no
  longer reachable: an entry is moved or copied into another value only by naming its type,
  which must be `Clone` (`take_extension_data` or `get_extension_data`, then
  `set_extension_data`); otherwise clone the whole value.
- `iter_warnings()` yields `&(dyn Error + Send + Sync + 'static)` instead of `&ParseWarning`:
  downcast with `w.downcast_ref()`, where `(**w).downcast_ref()` no longer compiles, and clone
  the `Arc`s from `warnings()`.
- Without `alloc`, `DisplayCapabilities` is no longer `UnwindSafe` or `RefUnwindSafe`, as it
  was not with `alloc`.
- `DisplayCapabilities::transfer_characteristic` is no longer a public field: with `alloc`,
  `transfer_characteristic()` reads it and `set_transfer_characteristic` sets or removes it.
  Without `alloc`, where none is kept, `transfer_characteristic_dropped()` says that loaded data
  had one.
- The serialized form of `DisplayCapabilities` is unchanged for this field with `alloc`. Without
  `alloc` it is now written, as none, and read: a self-describing format skips a characteristic
  and remembers it, and a positional format holding one fails to load. Data such a build wrote
  earlier in a positional format lacks the field, so it fails to load, or loads as other values
  without an error.
- `DisplayCapabilities`' `supported_modes` and `modes_order` are no longer public fields.
  `supported_modes()`, `modes_order()`, `push_mode` and `sort_modes` are there in every build;
  without `alloc`, where no mode is kept, `modes_dropped()` counts those given. `set_modes` and
  `take_modes`, with `alloc`, replace and remove the list. Only `sort_modes` records an order:
  `push_mode`, `set_modes` and `take_modes` set it back to `OrderKind::List`, which says none
  is recorded. Held modes can no longer be edited in place: take the list, edit it, set it, and
  sort it again if an order is to be recorded.
- The serialized form of `DisplayCapabilities` changes for these fields only without `alloc`:
  they are now written, the list empty, and read, so data with a mode or an order that build
  cannot parse fails to load, where the fields were ignored. Data such a build wrote earlier lacks them: in a
  self-describing format such as JSON it loads, with `alloc` too; in a positional format it fails
  to load, or loads as other values without an error.
- `DisplayIdStereoInterface::timing_codes` is no longer a public field: `timing_codes()` reads
  the codes and `push_timing_code` adds one, in every build. Without `alloc`, where none is kept,
  `timing_codes_dropped()` counts them. The count is part of equality and is not serialized, so
  there a value that dropped codes is not equal to itself saved and loaded again. A held code can
  no longer be removed, reordered or replaced in place: build a new value with `new` and
  `push_timing_code`.
- The serialized form of `DisplayIdStereoInterface` with `alloc` is unchanged. Without `alloc`
  the field is now written, empty, and read: data with a code that build cannot parse fails to
  load, where the field was ignored.
- Data a build without `alloc` wrote earlier has no `timing_codes`. In a self-describing format
  such as JSON it now loads with `alloc` too, as an empty list. In a positional format it fails to
  load, or loads as other values without an error, with `alloc` or without.
- `group_modes` takes its storage through a new trait, `GroupStorage`, so that a slot can be
  kept in a caller's own entry beside other things. Every type that is `AsRef<[GroupSlot]>` and
  `AsMut<[GroupSlot]>` implements it. `Groups` and `ModeGroup` take the storage's type as a new
  last parameter. Generic code that reads a `ModeGroups` under an `AsRef<[GroupSlot]>` bound
  now needs `GroupStorage`. `Groups`, `ModeGroup` and `members()` borrow the storage itself, so
  they are `Send` only where the storage is `Sync`.
- `NoVic`'s variants with fields and `SvdByte::Vic` are `#[non_exhaustive]`: code outside the
  crate can no longer build them, and a pattern on one needs `..`.
- The error of `ManufacturerId`'s `TryFrom<[u8; 3]>` is `NotAManufacturerId`, which holds the
  bytes and implements `Display` and `Error`, in place of a `&'static str`. The message is the
  same.
- `ResolvedDisplayConfig` holds more of the video signal a source is to send. `frl_rate` and
  `dsc_required` are now `link` (`LinkMode`), and `vrr_applicable` is `vrr` (`Vrr`, with the range
  of rates); `range`, `colorimetry`, `transfer`, `allm` and `pixel_repetition` are new. `mode` is
  no longer a public field: `mode()` reads it and `with_mode()` sets it, and a pixel-repeated mode
  given with its timing is stored with its pixels repeated, on loading too.
  `ResolvedDisplayConfig::new` takes the mode, encoding, bit depth, link and range; the other
  fields have `with_*` methods, and `effective_pixel_repetition` gives the repetition that applies.
  In a self-describing format such as JSON, data serialized by an earlier release does not load; a
  positional format may read it as another configuration without an error.
- `color_capabilities_from_edid` takes the CTA extension's flags (`Cea861Flags`) as a new
  third argument, and gives YCbCr 4:4:4 and 4:2:2 where either they or the base block declare
  them. Before, the flags were not read, so a sink that declares these encodings there alone
  was given neither.
- `color_capabilities_from_edid` gives YCbCr 4:2:2 at more than 8 bits: with an EDID 1.4 base
  block (`encoding` is `Some`), up to its depth; without one, as deep as RGB; at most 12 either way.
- `color_capabilities_from_edid` takes the depths of YCbCr 4:2:0 deep color (`dc_420`) in place
  of the HDMI Forum block, so that a caller with two Forum blocks can combine them.
- `HdmiForumDsc` gains `bpc16`, DSC at 16 bits per component, and `HdmiForumDsc::new` takes it
  as a new sixth argument, before `bpc12`. In self-describing formats such as JSON, data serialized without the field reads it as
  false.
- With a positional format, data that holds an `HdmiVsdb` or an `HdmiForumDsc` written by an
  earlier release (an `HdmiForumSinkCap` or a `Cea861Capabilities` with one, too) fails to load,
  or loads as other values without an error: both types have fields it lacks.
- With a positional format, every `DisplayCapabilities` and `Cea861Capabilities` written by an
  earlier release fails to load, or loads as other values without an error: they have the new
  fields `base_color_bit_depth` and `revision`.

### Added

- `ModeGroups::from_filled` reads a grouping back from the slots `group_modes` filled, without
  grouping again.
- `TMDS_SCRAMBLING_THRESHOLD_KHZ`, the TMDS character rate above which a link is scrambled.
- `VideoMode::is_stereo`, whether a mode is a stereo timing, by the rule the mode → VIC lookup
  uses.
- `HdmiForumSinkCap` and `HdmiForumDsc` are `Copy`. Clippy now objects to cloning them
  (`clone_on_copy`).
- `ColorCapabilities::new`, a `const` value with no format, equal to the `Default`.
- `DisplayCapabilities::base_color_bit_depth`, the base block's colour depth beside what a
  later block may put in `color_bit_depth`, and `Cea861Capabilities::revision`, the
  extension's revision. Both are for a negotiator's sink facts; a parser fills them.
  Self-describing data without them loads.
- `DisplayCapabilities` is re-exported at the crate root in every build, not only with `alloc`
  or `std`.
- `cea861::Audio3dChannels` and `cea861::Audio3dSpeakerAllocation` likewise.
- `ResolvedDisplayConfig::change_kind`, which says what differs between two configurations: a
  `ChangeKind` of `Nothing`, `Packets`, `Pipeline` or `Link`, ordered as listed.
- `HdmiForumSinkCap::dc_420`, the depths of a block's YCbCr 4:2:0 deep color flags, and
  `ColorBitDepths::union`.
- The `signal` module, for what a source sends beside the mode and the encoding, so that a
  crate that chooses these values and one that writes them can share the types:
  `SignalRange` (full or limited), `SignalColorimetry` (with `fits`: whether a colorimetry
  belongs to RGB, to YCbCr or to both), `Eotf` (the transfer function; a new type, with the same
  variants as cartouche's own `Eotf`), `SinkInterface` (DVI or HDMI), `PixelRepetition` (0 to 9
  extra copies of each pixel; `PixelRepetitionOutOfRange` is the error for more) and
  `AudioStream` (format, channels and sample rate, as the link carries them). `Vrr` says
  whether a configuration's refresh rate varies, is permitted to, or does not, and `VrrRange`
  between which rates.
- `Eotf::code` and `Eotf::from_code`, the code of a transfer function in the HDR static metadata
  InfoFrame, and `HdrEotf::declares`, whether a sink declares one.
- `format_default_range`: the default quantization range of a mode and encoding on a DVI or
  HDMI link.
- `vic_pixel_repetitions`: the pixel repetitions a VIC allows, with `Vic35Repetitions` for the
  VICs on which implementations' tables differ; `vic_pixel_repetition`: the one used when nobody
  chose.
- `repeated_form`: a mode as the link carries it, for the 720-pixel-wide form of a format sent
  with its pixels repeated.
- The `link` module, for the link a source drives: `LinkMode` (TMDS, or FRL at a rate, with
  or without compression; it converts to `HdmiForumFrl`, `NotSupported` for TMDS), `FrlRate`,
  the rates of `HdmiForumFrl` without `NotSupported`, for a
  value that only exists where the link is FRL. It converts to `HdmiForumFrl`, and from it with
  `TryFrom` (`NotAnFrlRate` for `NotSupported`). `DscConfig` says that a link carries Display
  Stream Compression; it holds no parameters. `tmds_character_rate_khz` is the TMDS character
  rate of an HDMI link for a pixel clock at an encoding and depth, rounded up.
- `cea861::VicSet`: a set of VICs in 32 bytes, in every build, for the lists a sink declares
  where only membership counts. It holds no code that cannot be a VIC, and serializes as the list
  of its VICs.
- `cea861::ForumBlocks`: how a sink with both HDMI Forum blocks (HF-SCDB and HF-VSDB) is read,
  `Merge` (the default), `PreferScdb` or `PreferVsdb`. `ForumBlocks::select` gives the blocks
  that count, and the crate that reads them combines their values. The type comes from
  spiritlevel, so that every crate that reads the blocks can share the setting.
- `HdmiVsdb::hdmi_video_present` and `HdmiVsdb::content_types`, with `with_hdmi_video_present`
  and `with_content_types`, and the flag set `cea861::ContentTypes`: whether the sink describes
  HDMI video formats, and which content types (graphics, photo, cinema, game) it declares. Both
  are `None` when the block is too short to say, and when the parser does not read them yet;
  `HdmiVsdb::new` keeps its arguments and leaves them `None`. A JSON dump without the fields
  still loads.

### Fixed

- Documentation: `HdmiVsdbFlags` was said to be byte 8 of the data block, and it is byte 6,
  counting the header as byte 0. `HdmiVsdb` now gives the byte of every field in that count.
- Documentation: `doc/architecture.md` and the rustdoc no longer point to documents that are not
  public; the reason or the driver's source is given in place. The tests of `AspectRule` are
  described as they are.
- Documentation: `HdrStaticMetadata`'s luminance fields were said to be `None` only when the
  byte is absent (or, for the minimum, without a maximum). A parser may leave them `None` for
  a byte of 0 too, as piaf does by default.

### Internal

- Every test compiles with `serde` but without `alloc`, three more `serde` tests run there, and CI
  tests that feature set.
- Coverage runs the shared steps in `ashlar-display/.github`, and the ratchet commit is signed.
- Mutation testing (cargo-mutants) runs the shared workflow in `ashlar-display/.github`: on
  pull requests for the changed lines, weekly in full.

## [0.8.1] - 2026-12-21

### Added

- `PictureAspect` (the eight ratios a DisplayID timing can declare) and
  `VideoMode::picture_aspect`, with `with_picture_aspect`: the picture aspect a source
  declares for a format, which tells VIC 2 from VIC 3. `vic_to_mode` fills it for every VIC
  (the aspect Linux's, libdisplay-info's and NVIDIA's tables all state); `None` in a mode
  nothing declared one for. `ExactTiming` does not compare it.
- `cea861::hdmi_vic_to_mode` and `hdmi_vic_to_vic`: the mode of an HDMI_VIC (1 to 4,
  the 4K timings of VICs 95, 94, 93 and 98) and the VIC it stands for. The mode carries the
  HDMI_VIC as its `source`. piaf had this function privately.
- `cea861::VicCaveat` and `VicCaveats`: the things a mode-to-VIC match could not check or
  found to differ (thirteen so far), and the `Copy` set that carries them, with
  `iter_caveats`. Gate on a caveat by name, never on the set being empty: a later version
  may raise a new one.
- `cea861::{VerticalVariants, BorderRule, InterlaceRule, PolarityRule, SourceVicRule,
  HdmiVic4Rates, HdmiVic2Rates, Vic1Fallback, RepetitionRule, AspectRule}`: the settings of
  the mode-to-VIC lookup, each a place where the public implementations differ, with the
  default most of them share (or a chosen one) and every other behaviour as a value.
- `cea861::ClockTolerance`, with `TolerancePpm` and `ToleranceKhz`, `MAX_TOLERANCE_PPM`,
  `MAX_TOLERANCE_KHZ` and `ToleranceOutOfRange`: how closely a mode's pixel clock must match
  a VIC's. The two values are validated and an out-of-range one is an error, never clamped
  (a window as wide as the clock would match every mode); they deserialize through the same
  check.
- `cea861::VicMatchOptions`: all the lookup's settings in one `Copy` struct. `new()` gives
  the defaults and `with_*` changes one setting; both are `const fn`, so a caller can keep its
  settings in a `static`.
- `cea861::NoVic`, `NearMiss` and `VicMissing`: why a mode has no VIC (its timing is no
  VIC's, with the nearest VIC and the fields that differ; it lacks what a match needs; it
  carries a VIC its timing disagrees with; its aspect fits neither member under
  `AspectRule::Strict`; or it has borders under `BorderRule::Reject`, which compares
  nothing and so is told apart from a miss). `NoVic` implements `Display` and `core::error::Error`, and
  `TimingFields` gains a `Display` that names its fields.
- `cea861::VicQuery` and `VicMatch`: what a mode-to-VIC lookup is asked (a borrowed mode and
  an optional chosen aspect) and what it answers (the VIC, its aspect pair, whether the
  aspect is known, whether the rate matched is the ×1000/1001 one, the VIC's HDMI_VIC, and
  the caveats).
- `AspectCode`, `PictureAspect::ratio` and `PictureAspect::from_size`: the 4-bit aspect code
  of a DisplayID timing (`from_byte` reads bits 3:0: values 0 to 7 are the eight ratios, 8 is
  `Undefined`, 9 to 15 are `Reserved` holding the value), a ratio's width and height, and the
  aspect a picture size reduces to when it is one of the eight. A parser decides what 8 means
  from the block type; these hold the decoding once.
- `PictureAspect::from_standard_timing_bits` and `from_cvt_code_bits`: the aspect the two
  aspect bits of a standard timing (1:1 before EDID 1.3 for `00`) or of a CVT 3-byte code state.
- `PictureAspect::from_aspect_multiplier`: the aspect a DisplayID Type VI timing's aspect
  multiplier (ratio in steps of 3/256) names, when it is the floor or ceiling of one of the
  eight ratios.
- `PictureAspect::from_dtd_image_size`: the aspect a Detailed Timing Descriptor declares by
  an image size of 16 × 9 mm (16:9) or 4 × 3 mm (4:3); any other size declares nothing.
- `cea861::mode_to_vic` and `mode_to_vic_with`: the VIC that carries a mode's timing, the
  reverse of `vic_to_mode`. The mode's detailed timing, pixel clock or refresh rate, and
  sync polarity are compared with the table's rows (the porches, sync widths and blanking
  by name, the clock inside a tolerance); the lowest VIC with the mode's timing is the
  answer, and the member of an aspect pair comes from the mode's `picture_aspect`, a VIC
  the mode carries, or an aspect the caller chooses on the `VicQuery`. What a match could
  not check or found to differ comes back as caveats, and a mode with no VIC says why and
  how near it came. Every place where the public implementations differ is a setting in
  `VicMatchOptions`. The lookup does no I/O and no allocation.

### Changed

- `vic_to_mode` and `hdmi_vic_to_mode` now return a mode with `picture_aspect` set (it was
  `None` before), so a mode a caller built by hand to compare with `vic_to_mode(n)` through
  `==` differs; `ExactTiming` does not compare the aspect and is unaffected. `VideoMode`
  derives `PartialEq` over every field, so compare timing with `ExactTiming` or set the aspect.

### Internal

- Release Tag and Publish use the shared workflows: publish runs `ci.yml` itself on the
  release tag and refuses a git dependency. Releases verify with `gh attestation verify` as
  before.
- Coverage runs in its own `coverage.yml`, and Release Tag waits for it as well as for CI.

## [0.8.0] - 2026-12-16

### Breaking changes

- **One Stereo Display Interface type for DisplayID 1.x and 2.x**: DisplayID 1.3's block
  `10h` (§4.13) has the layout of 2.x's `27h` (2.0 and 2.1a §4.6), so both are a
  `DisplayIdStereoInterface`, kept in `DisplayIdCapabilities::stereo_interfaces: Vec<_>`, one
  per block (`stereo_interface_v2: Option<_>` is gone). The 2.x types lose their suffix:
  `DisplayIdStereoInterfaceV2` is `DisplayIdStereoInterface`, which gains `tag` and `new`;
  `StereoViewingMethodV2` is `StereoViewingMethod`; `StereoTimingScopeV2` is
  `StereoTimingScope`. `StereoViewingMethod::StackedFrame`'s `top_half: StereoEye` is
  `views: StackedFrameViews` (`LeftOnTop`, `Reserved`, `RightOnTop`, `NotRead`), since bit 0 =
  1 is reserved. The 1.x types, which described a layout DisplayID does not define, are
  removed: `panel::DisplayIdStereoInterface`, `StereoViewingMode`, `StereoSyncInterface`, and
  `DisplayCapabilities::stereo_interface`. Re-exported at the root: `StereoViewingMethod`,
  `StereoEye`, `DualInterfaceMirroring`, `StackedFrameViews`.
- **`DisplayIdInterface` follows DisplayID 1.3 §4.12**: it described a 7-byte block (an
  interface type in the low nibble, a lane count, a pixel clock range, content protection in
  bits 1:0) that DisplayID does not define. It now holds the 10-byte block: `interface_type`
  (Table 4-53's codes) and `links` (or an analog subtype, `analog_subtype()`), the interface
  version and revision, `rgb_depths`, `ycbcr444_depths` and `ycbcr422_depths`
  (`InterfaceColorDepths`), `content_protection` (bits 2:0) and its version and revision,
  `spread_spectrum` (`SpreadSpectrumType`) and `spread_tenths_percent`, and the two interface
  type dependent attributes with `lvds_attributes()` (`LvdsAttributes`) and
  `proprietary_data_enable()` (`DataEnableSettings`). `DisplayIdInterface::new` is replaced by
  `from_bytes`. `DisplayInterfaceType`'s variants are DisplayID 1.3's codes and `from_nibble`
  is `from_code`; `InterfaceContentProtection` gains `Dtcp`, and `from_bits` is `from_code`,
  which decodes a code as given (`FIELD_MASK` is the standard's bits 2:0). New:
  `AnalogInterfaceSubtype`, `InterfaceColorDepths`, `SpreadSpectrumType`, `LvdsAttributes`,
  `DataEnableSettings`.
- **`PowerSequencing` follows DisplayID 1.3 §4.10**: its fields were six "minimum" delays in
  2 ms units, a layout DisplayID does not define. It now holds T1's minimum (0.1 ms) and
  maximum (2 ms), T2's and T3's maximums (2 ms), and T4's to T6's minimums (10 ms), named
  `t1_min`, `t1_max`, `t2_max`, `t3_max`, `t4_min`, `t5_min`, `t6_min`, with a `_us` method for
  each in microseconds. `PowerSequencing::new` is replaced by `PowerSequencing::from_bytes`,
  which decodes the block's 6-byte payload and clears its reserved bits, as edid-decode and
  NVIDIA's open-gpu-kernel-modules read it.
- **`Cea861Capabilities::y420_capability_map` is an `Option<Vec<u8>>`**, `None` without a
  Capability Map Data Block. As a `Vec`, a block with no bitmap, which says every Short
  Video Descriptor also takes YCbCr 4:2:0, could not be told from no block.
- **`T7VtdbBlock` has no `y420` field**, and `T7VtdbBlock::new` takes the revision and the
  mode only. The flag was read from a second header byte that DisplayID 2.1a §4.3.1's Type VII
  block does not have (its revision byte is followed by the descriptor, the block packed in a
  CTA data block without its length byte), and edid-decode, libdisplay-info and NVIDIA's
  open-gpu-kernel-modules read no 4:2:0 flag for it.
- **`ModeSource` names every kind of declaration**, one variant per encoding, so a mode's
  source tells apart every declaration of it: `Established`, `EstablishedIii`, `Standard`,
  `Cvt3Byte`, `Dtd`, `Svd`, `Y420Vdb`, `DisplayId`, `Table` and `Extension`, with the parts
  `DescriptorPlace`, `DtdArea`, `DisplayIdContainer`, `DisplayIdTiming` and `TimingCode`.
  The accessors `vic()`, `hdmi_vic()`, `dmt_id()` and `block()` read the code or block
  whatever the variant. From the old variants:

  | 0.7 | now | to read the code |
  |---|---|---|
  | `ModeSource::Vic(n)` (from `vic_to_mode`) | `ModeSource::Table(TimingCode::Vic(Vic::new(n)))` | `source.vic()` |
  | `ModeSource::DmtId(id)` (from `dmt_to_mode`) | `ModeSource::Table(TimingCode::Dmt(DmtId::new(id)))` | `source.dmt_id()` |
  | `ModeSource::Dtd { block, index }` | `ModeSource::Dtd { block, area: DtdArea::Descriptors, index }` | |

  `Vic` and `DmtId` are removed, not deprecated: a parser never produces them, so a match
  on them would compile and never match. Match on the accessors instead
  (`source.and_then(|s| s.vic())`).
  - **The `serde` form changes for every source**: `{"Vic":16}` is now
    `{"Table":{"Vic":16}}`, `{"DmtId":82}` is `{"Table":{"Dmt":82}}`, and
    `{"Dtd":{"block":0,"index":0}}` is `{"Dtd":{"block":0,"area":"Descriptors","index":0}}`.
    Dumps with the old forms no longer deserialize.
  - **`ModeSource` moved from `capabilities` to `mode_source`**; the crate-root path
    `display_types::ModeSource` is unchanged.
  - **`VideoMode` grows from 60 to 64 bytes**; `Option<ModeSource>` is 7 bytes, up from 4.
- **The DMT table is its own module, `dmt`, and its lookups take `DmtId`.** The table is
  VESA DMT's, not CTA-861's, so it leaves `cea861` as `vic_table`'s counterpart; the old path
  is removed, not re-exported (a `#[deprecated]` on a `pub use` has no effect). The four
  functions keep their names and take or return the `DmtId` that `ModeSource` already uses:

  | 0.7 | now |
  |---|---|
  | `cea861::dmt_to_mode(id: u16)` | `dmt::dmt_to_mode(id: DmtId)` |
  | `cea861::dmt_std_code(id: u16)` | `dmt::dmt_std_code(id: DmtId)` |
  | `cea861::dmt_cvt_code(id: u16)` | `dmt::dmt_cvt_code(id: DmtId)` |
  | `cea861::dmt_id_from_std_code(code) -> Option<u16>` | `dmt::dmt_id_from_std_code(code) -> Option<DmtId>` |
  | `cea861::dmt_table` (the module) | `dmt` |

  A loop over raw IDs maps them first: `(1..=0x58).filter_map(dmt_to_mode)` is
  `(1..=0x58).map(DmtId::new).filter_map(dmt_to_mode)`, and an ID read back is `id.get()`.
  `cea861::vic_to_mode` is unchanged.

### Added

- **`cea861::SvdByte`**: decodes a Short Video Descriptor's byte, `Vic { vic, native }` or
  `Reserved`. 129–192 are native VICs 1–64; 1–127 and 193–253 are the VIC itself; 0, 128,
  254 and 255 are reserved.
- **`SourceList<N>`, `DISPLAYID_PREFERRED_CAPACITY` and
  `DisplayCapabilities::displayid_preferred`**: a fixed-capacity list of `ModeSource`s in
  address order, with the number that did not fit (`dropped()`), in every build (no
  `alloc`). `displayid_preferred` holds the source of each DisplayID timing whose preferred
  bit is set (capacity 8), whether or not the timing gave a mode. With `serde` a list is
  `{ sources, dropped }`, a dump without the field loads as empty, and a dump whose sources
  are not in address order, or are more than the capacity, is an error.
- **`mode_source`, the codes and timings a mode's source names.**
  - **Code newtypes `DmtId`, `Vic` and `HdmiVic`**: two bytes each, since DisplayID 2.1a
    §4.3.2 allows 2-byte codes for all three. A code is held as the data carries it, 0
    included. With `serde` each serializes as a number.
  - **Timing enums `EstablishedTiming`** (E-EDID A.2 Table 3.18), **`EstablishedIiiTiming`**
    (Table 3.36) **and `CvtRate`** (Table 3.35): one variant per bit, named by size and rate
    (`M1280x768At60Rb`). Each has `ALL` in address order, is ordered (`Ord`) in that order,
    and gives its bit's `address()`
    (`CvtRate`: `bit()`); the established ones give `dmt_id()`, and `EstablishedTiming`
    the table's `size()` and `refresh_hz()`, for the five formats DMT does not list too;
    `CvtRate` gives its `refresh_hz()`.
  - **Flags types `EstablishedTimings`, `EstablishedIiiTimings` and `CvtRates`**: the bytes
    as read, every bit named, reserved and manufacturer bits included, with `from_bytes`
    (`CvtRates::from_byte`), `timings()` / `rates()` and `CvtRates::preferred_rate_hz()`.
- **`ModeOrder`, the order a list of modes is kept in** (`mode_list`): a trait ranking two
  modes, ties keeping the list's order, with closures as orders and three presets. The
  presets assume a list in address order, as piaf gives it; `sort_modes` sorts a list by
  an order stably, without allocating and without panicking on an inconsistent order, so
  any order can be derived from piaf's list in every build. `ListOrder` ranks every pair
  equal (the default). `EEdidOrder` follows E-EDID A.2
  Table 5.1 by each mode's source: base DTDs, extension DTDs, CVT 3-byte codes, standard
  timings, established timings, then the kinds the table does not place. `DetailOrder` puts
  a DTD first, then a mode with a pixel clock, then one with a source.
- **`ModeMatch`, whether two declarations are one mode, and why not** (`mode_list`): a
  trait whose one required method, `differences`, decides and explains: `None` for one
  mode, otherwise the reasons in the rule's own `Difference` type (`Some` never empty), so
  the explanation cannot disagree with the decision. `same` is derived in `ModeMatchExt`,
  which cannot be overridden. Closures returning `Option<D>` are rules. The default,
  `ExactTiming`, reports every differing field as `TimingFields`. Two declarations with a timing are one
  mode when every signal field both carry is equal (a 60 Hz VIC and a 59.94 Hz DTD stay
  apart); a declaration without one matches by size, scan and the rate to the hertz. How or
  where a declaration was read (`source`, the readings, `cvt_algorithm`,
  `ntsc_fractional_refresh`, `y420`) is not compared, so VIC 2 and VIC 3 are one mode.
  Chosen as the least judgement, not yet surveyed.
- **`group_modes`, grouping a list of modes** (`mode_list`): by a `ModeMatch`, in one
  pass, without allocating. A declaration joins the first group all of whose members it
  matches, else leads a new one, so the rule need not be transitive and no group holds two
  declarations it tells apart. The caller owns the storage, one opaque `GroupSlot` per
  declaration (`[GroupSlot::EMPTY; N]`, a `Vec` or `&mut [GroupSlot]`); a list longer than
  it is grouped up to the storage's length and the rest counted by `ungrouped()`, a correct
  grouping of that prefix. `ModeGroups` records the rule's `MatchKind`; each `ModeGroup`
  has its `leader()`, `position()`, `members()`, `len()` and `representative(&order)`.
- **`OrderKind` and `MatchKind`, which order or rule was used** (`mode_list`): `kind()` on
  `ModeOrder` and `ModeMatch` names the policy for a result or a trace to record. The
  presets name themselves; a caller's type gives `Custom(Some(name))` with a `PolicyName`
  (1 to 16 printable ASCII characters, stored inline, serialized as a string, checked at
  compile time in a `const`) to tell its policies apart; closures are `Custom(None)`.
  `OrderKind::List` is the default.
- **`DisplayCapabilities::modes_order`** (`alloc`): the `OrderKind` `supported_modes` was
  kept in, `List` by default; serialized results without the field (0.6.0's) load with
  `List`.
- **`DisplayCapabilities::mode_groups(&rule)`** (`alloc`): `supported_modes` grouped by a
  `ModeMatch` with `group_modes`, storage for every declaration included, so none is left
  ungrouped; each group's representative is read with an order.
- **`BaseTimingBits` and `DisplayCapabilities::timing_bits`**, the base block's timing bit
  sets as read, in every build: the established timings (bytes 23h–25h), each Established
  Timings III descriptor's bytes by slot, and each CVT 3-byte code's third byte by slot and
  code, indexed as the declarations' sources are. It keeps what no mode declares: byte 25h's
  manufacturer bits, Established Timings III's reserved bits, and a CVT code's preferred
  rate.
- **`Display` on `ModeSource`** and the parts it prints (the code newtypes, `TimingCode`,
  `CvtRate`, `DisplayIdTiming`): text for people, after edid-decode's wording and counting
  from 1 (`block 0, DTD 1`, `block 1, SVD 4 (VIC 16)`, `block 0, established timing 23h bit
  5 (DMT 0x04)`). The text is not covered by semver; the `serde` form is.

### Fixed

- **`VideoMode::y420` is documented as what it holds**: explicit YCbCr 4:2:0 support for the
  timing, in addition to its other encodings (DisplayID 2.1a §4.3.1, Table 4-18, "YCC 420
  Support"), not "YCbCr 4:2:0 only", and not set from CTA-861 Y420 capability data, which
  no decoder here did. The VICs only 4:2:0 can carry are in `Cea861Capabilities::y420_vics`.
  `ExactTiming`'s documentation says the same. No behaviour changes.
- **The `serde` feature builds without `std`.** `serde` is taken with `default-features = false`,
  and the `alloc` feature turns on `serde/alloc`; before, `--features serde` pulled in `std`
  and failed on bare targets. CI builds `serde` for `thumbv7em-none-eabi`, with and without
  `alloc`.
- **The docs build without `alloc`.** Nine doc links to items that exist only with `alloc`
  (`DisplayCapabilities` and its fields, `DisplayIdStereoInterfaceV2::timing_codes`) are
  links with `alloc` and plain code text without it; before, `cargo doc
  --no-default-features` reported them as broken. CI runs rustdoc without default features
  too.
- **The README and crate docs describe the bare `no_std` build as it is.** They said it
  exposes only scalar types; it has everything that holds no list, the tables, formulas and
  `DisplayCapabilities` without its list fields included. They, and the package
  description, now also state what the crate holds beside the types: the standards' fixed
  data and pure functions over it, with ordering and grouping a list of modes left to the
  caller's policy.

### Internal

- **The `serde` form of mode sources is pinned** in `testdata/serde/mode_source.json`: every
  `ModeSource` variant, each alternative of its parts, and every name of the timing enums and
  `DisplayIdTiming`, compared verbatim (`tests/serde_fixture.rs`). A rename fails there and
  is changed by hand, with a changelog entry.
- **Docs no longer cite licensed standards by edition, table or erratum.** The VIC table,
  the speaker location codes, the vendor-specific blocks and the HDMI Forum types name the
  standard as a concept and cite the public implementations their data was checked against
  (libdisplay-info, the Linux kernel, edid-decode); older entries in this changelog are
  reworded the same way.
- **Release Prep calls the shared workflow in `ashlar-display/.github`** (pinned to v1.0.0),
  which the crates keep in one place. Besides `cargo semver-checks`, it finds breaking changes
  that the check cannot see: a public dependency whose requirement no longer accepts a release
  the last one accepted, and a `### Breaking changes` heading under `[Unreleased]`; either one
  makes the release at least minor. A requested minor bump is no longer refused for a breaking
  change, and the checkout keeps no git credentials while the crate builds.
- **Release Tag calls the shared workflow in `ashlar-display/.github`** (pinned to v1.1.0).
  It waits for CI on the release commit to finish rather than reading a run still in progress
  as a failure, makes the promote commit and the release tag through GitHub's API. This signs
  the commit (not the tag), and keeps no git credentials on the runner. A run again after main was promoted but
  not tagged goes straight to the tag, and two runs at once wait for each other.

## [0.7.1] - 2026-12-05

### Added

- **DMT's standard timing and CVT codes** (VESA DMT 1.13 Table 2-1), beside `dmt_to_mode`
  in `cea861`: `dmt_id_from_std_code([u8; 2])` gives the DMT ID a standard timing's 2-byte
  code names (by code, as the standard has it, so `(81, 00)h` is 0x1C, not the
  reduced-blanking 0x1B), `dmt_std_code(id)` the code of a DMT ID, and `dmt_cvt_code(id)` the
  CVT 3-byte code the table gives a DMT ID. CVT codes are offered in that direction only,
  since a code names a size and a set of rates, not one DMT entry; the table's codes for 0x31
  and 0x3C (1440 × 900 and 1680 × 1050 @ 85 Hz) mark only 60 Hz as supported and are kept
  as published.

## [0.7.0] - 2026-12-04

### Breaking changes

- **`displayid::product_type`'s constants are replaced by `product_type::v1` and
  `product_type::v2`.** The old constants had the wrong values from 2 up (`MONITOR` 2,
  `TV` 3, `REPEATER` 4, `DIRECT_DRIVE` 5), so they are removed rather than corrected under
  the same names: code that used them stops compiling instead of comparing against a
  changed value. DisplayID 1.x product types are in `v1` (DisplayID 1.3 §2.3, Table 2-7):
  `EXTENSION` 0, `TEST` 1, `DISPLAY_PANEL` 2, `STANDALONE_DISPLAY` 3, `TV_RECEIVER` 4,
  `REPEATER_TRANSLATOR` 5 and `DIRECT_DRIVE_MONITOR` 6. Replace `MONITOR` with
  `v1::STANDALONE_DISPLAY`, `TV` with `v1::TV_RECEIVER`, `REPEATER` with
  `v1::REPEATER_TRANSLATOR` and `DIRECT_DRIVE` with `v1::DIRECT_DRIVE_MONITOR`, and check
  each comparison against the table.

### Added

- **DisplayID 2.x primary use cases** in `product_type::v2` (DisplayID 2.1a §2, Table
  2-3): `SAME_AS_BASE` 0, `TEST` 1, `GENERIC_DISPLAY` 2, `TELEVISION` 3,
  `DESKTOP_PRODUCTIVITY` 4, `DESKTOP_GAMING` 5, `PRESENTATION` 6, `HEAD_MOUNTED_VR` 7 and
  `HEAD_MOUNTED_AR` 8. `DisplayIdCapabilities::product_type` holds either table's value,
  by `version`.

### Fixed

- **`DisplayIdCapabilities::product_type`'s docs said it was bits 2:0 of the header's
  byte 3**; it is the whole product type byte, byte 3 of the extension block.

## [0.6.0] - 2026-11-29

### Added

- **`Scan` and `FieldRule` describe the scan type of a mode.** `Scan::Progressive` or
  `Scan::Interlaced(FieldRule)`; the rule (`SecondFieldLonger`, `FieldsEqual`, `Unknown`)
  says how the two fields share the frame's vertical blanking. `VideoMode::with_scan` and
  `VideoMode::is_interlaced` set and read it.
- **`VideoMode::v_blank` and `VideoMode::frame_total_lines`.** `v_blank` is the vertical
  blanking (the first field's for an interlaced mode, borders excluded), set by
  `with_v_blank` and by `vic_to_mode` and `dmt_to_mode` for every entry;
  `frame_total_lines` gives the frame's total lines from it and the field rule. The
  convention for an interlaced mode's `height`, `refresh_rate`, porches and borders is
  documented on `VideoMode` and in `doc/architecture.md`.
- **`VideoMode::interlace_reading` records how a decoder settled an ambiguous interlaced
  descriptor.** `InterlaceReading` (`Chosen`, `Assumed`, `Agreed`) wraps an
  `InterlaceDecoding`, which names the reading applied: `DtdInterlaceReading`,
  `DisplayIdInterlaceReading` or `TypeIiiRate`. Set with `with_interlace_reading`.
- **`RefreshRate::rounded_hz`** rounds a rate to the nearest hertz, halves up.
  A rate a decoder computes exactly prints through `Display` as a reduced fraction
  (`36007/250 Hz`); show it with `as_f64()` or `rounded_hz()`.
- **docs.rs marks the items that need a feature** (`alloc`, `std`, `serde`) with the
  `doc_cfg` badge, enabled only in docs.rs builds.

### Changed

- **Breaking: `VideoMode::scan` replaces `VideoMode::interlaced`.** `VideoMode::new` keeps
  its signature: `true` gives `Scan::Interlaced(FieldRule::Unknown)`, `false`
  `Scan::Progressive`. Read the scan type with `is_interlaced()`. A serialisation of 0.5,
  which has `interlaced`, no longer deserialises; `v_blank` and `interlace_reading` default
  to `None` when absent.
- **Breaking: interlaced VICs carry a field rule and a vertical blanking.** `vic_to_mode`
  returns `Scan::Interlaced(FieldRule::SecondFieldLonger)` for every interlaced VIC but
  VIC 39, which is `FieldsEqual`, with `v_blank` set for every VIC. Rates and every other
  value are unchanged.
- **Breaking: DMT 0x0F is 87 Hz and interlaced with a field rule.** `dmt_to_mode(0x0F)` is
  1024 × 768 at 87 Hz (was 43 Hz) with `Scan::Interlaced(FieldRule::SecondFieldLonger)` and
  `v_blank` 24; every DMT entry has `v_blank`.
- **The clock estimate of an interlaced mode** in `pixel_clock_khz` uses the field:
  `(width + 160) × (height / 2 + 8) × refresh_rate`, where it used the frame's height.
- **The README's Ashlar block links the stack's crate list** instead of naming every crate,
  so it no longer goes stale on crates.io when a crate is added.

### Internal

- **The README has Stack position, Out of scope and Documentation sections**, the last
  linking the architecture, setup, testing and roadmap documents.
- **`doc/roadmap.md` lists what comes next**, additive and breaking, without version
  numbers; the changelog stays the record of what shipped.
- **`doc/architecture.md` describes the crate**: its role between parser, negotiation and
  the layers below, the two models, the modules, what each build has, and the design rules.
- **`CONTRIBUTING.md` matches the CI checks** (clippy over all targets, rustdoc with
  `-D warnings`, every feature set, the bare-metal builds and the MSRV), and its publishing
  section links the crate list instead of naming two dependents.
- **`doc/setup.md` lists the checks CI runs**: clippy and the tests in every feature set,
  rustdoc with every feature, the bare-metal `no_std` builds and the MSRV check.
- **`doc/testing.md` describes the tests**: what each module's unit tests check, the
  doctests, the feature sets CI runs them in, and the coverage ratchet.
- **The MSRV is checked**: an `MSRV` job in CI and in the publish workflow (which waits for
  it) runs the tests in every feature set and the bare-metal builds on the `rust-version`
  from `Cargo.toml` (1.85) with `cargo msrv verify`; the crate declared it, and nothing
  checked it.
- **The `no_std` builds target a bare-metal target** (`thumbv7em-none-eabi`), in CI and in
  the publish workflow's `verify` job; on the host, `std` was still there for a dependency
  that pulls it in, so the builds did not show that the crate needs none.
- **The tests run in every feature set**: also with `alloc` only and with no default
  features, in CI and in the publish workflow's `verify` job; those builds were only
  compiled, which is how the `cea861::oui` example's failure went unnoticed.
- **rustdoc runs with every feature and `-D warnings`**, as docs.rs builds, in CI and in
  the publish workflow's `verify` job: `-D missing_docs` alone let broken intra-doc links
  through, and the `serde` items were not checked.
- **Clippy lints the tests too, in every feature set**: `--all-targets`, once each with the
  default features, none, `alloc` only and `serde`, in CI and in the publish workflow's
  `verify` job; it linted only the library with the default features.
- **CI fails on `main` when `Cargo.toml` has a `[patch]` section**: `cargo package` drops
  it, so a release built with one would not build from crates.io.
- **CI's test job does not keep the checkout's git credentials** (`persist-credentials:
  false`); it never pushes. The coverage job keeps them to push its ratchet branch.
- **CI runs with a read-only token by default**: `ci.yml` sets `permissions: contents: read`;
  the coverage job keeps the write permissions it needs to open its ratchet PR. The test job
  ran with the repository's default token permissions.
- **The documentation is built as docs.rs builds it, weekly**: `docs.yml` runs
  `cargo doc --all-features` with nightly and `--cfg docsrs` (and `-D warnings`), so a
  nightly change to the `doc_cfg` feature badges shows up before it breaks a docs.rs build.
- **The README's Rust examples run as doctests** (`ReadmeDoctests` in `lib.rs`, compiled
  only for `cargo test`), so an example added to it is checked against the API.
- **The published `.crate` holds only what the crate needs**: `include` in `Cargo.toml`
  limits it to the sources, `doc/`, the README, changelog and license; it also shipped the
  CI workflows, Dependabot configuration and coverage baseline.
- **Constructor tests for the types with many arguments of one type**
  (`PowerSequencing`, `HdrStaticMetadata`, `HdmiForumDsc`, `VesaDisplayDeviceBlock`):
  each argument lands in its own field, so two swapped arguments fail a test. They raise
  line coverage to 81.54%. They were added when CI measured 75.71% against the 76.14%
  baseline after the update to Rust 1.100; that drop came from the coverage cache (below),
  not from the code, which measures 76.56% on Rust 1.100 from a clean `target/`.
- **The coverage job's cache is keyed on the Rust version** as well as `Cargo.lock`. After
  the update to Rust 1.100, CI restored a `target/` built by 1.99; `cargo llvm-cov clean
  --workspace` leaves the old instrumented binaries there, and the report counted their
  lines as uncovered.
- **The publish workflow's `verify` job fails on a `[patch]` section** too, as `ci.yml`
  does on `main`: the release does not wait for `main`'s CI.
- **The coverage job runs cargo with `--locked`**, as the other jobs do, so it measures
  the build the tests ran; `doc/setup.md`'s commands match, and say which feature sets
  coverage covers (the default and `serde`).
- **The README has a Rust example**, a VIC lookup that runs as a doctest in every build;
  the README's doctest hook compiled nothing before. Usage now comes before the feature
  flags.
- **`doc/testing.md`'s table lists the constructor tests** in `hdr.rs`, `vesa_dddb.rs`,
  `panel.rs` and `hdmi_forum.rs`.
- **`CONTRIBUTING.md` matches the architecture document on `#[non_exhaustive]`** (values
  complete by definition are not), states the provenance rule for claims about HDMI
  behaviour, and gives the coverage tolerance as 0.1 percentage points, not 0.1%.
- **The `cea861::oui` example compiles without `alloc`**: it builds a
  `VendorSpecificBlock`, which needs `alloc`, so `cargo test --no-default-features`
  failed on it; it now runs only where that type exists.
- **The MSRV job shows why it failed**: `cargo msrv verify` runs without
  `--output-format minimal`, which printed only `true` or `false` and dropped the compiler
  error.
- **The docs say when a dependency's breaking release is one of this crate's** (not when
  the version requirement keeps accepting the old release), give the coverage tolerance as
  0.1 percentage points everywhere, and `doc/setup.md` installs the cargo-msrv version CI
  pins (0.19.6).
- **`doc/setup.md` says to measure the coverage baseline with the Rust version CI uses**:
  Rust versions count lines differently, so a baseline measured with another version can
  fail CI without a change in coverage.

## [0.5.1] - 2026-11-02

### Added

- **`DisplayCapabilities::preferred_timing`**: the preferred timing as a `VideoMode`, in
  every build (unlike `supported_modes`). It is the base block's first timing descriptor;
  EDID 1.4 and later always have one, EDID 1.3 and earlier only with the preferred-timing
  feature bit set (as edid-decode, libdisplay-info and Linux's DRM read it). Set only by
  the base block's decoder.

### Changed

- **`preferred_image_size_mm` follows the preferred timing.** Its documentation now ties
  it to the descriptor `preferred_timing` comes from, and makes it `None` when the EDID has
  no preferred timing; it was the first slot's size whatever the version and feature bit.
  Known gap until each descriptor's own size is decoded: an EDID 1.3 or earlier without the
  feature bit reports no image size, even when its first timing descriptor gives one; the
  field's documentation says where to read it meanwhile.
- **`ModeSource::Dtd { index }` is documented as counting timing descriptors** (non-zero
  pixel clock) per block, not every descriptor slot; in the base block that is
  edid-decode's numbering.

## [0.5.0] - 2026-10-28

### Breaking changes

- **`HdmiAudioBlock` describes the HDMI Audio Data Block as it is laid out.** It held a
  multi-stream flag and Short Audio Descriptors; the block has neither in that form. It
  now has `max_streams` (1 without Multi-Stream Audio, 2–4 with it), `ms_non_mixed`,
  `audio_3d_descriptors` (HDMI 3D Audio Descriptors: L-PCM or One Bit Audio, up to 32
  channels, as `ShortAudioDescriptor`s) and `speaker_allocation_3d`
  (`Audio3dSpeakerAllocation`: an `Audio3dChannels` layout and the speakers), with
  `multi_stream()`; `HdmiAudioBlock::new` takes the four fields. Layout as decoded by
  edid-decode and libdisplay-info. `multi_stream_audio` and `audio_descriptors` are
  removed.
- **`ModeSource::DtdIndex(u8)` is replaced by `ModeSource::Dtd { block, index }`.** The
  index alone was the position within the descriptor's EDID block, so the base block's
  first DTD and a CTA-861 extension's first DTD were both `DtdIndex(0)`. `block` is the
  EDID block number (0 for the base block), so `Dtd { block: 0, index: 0 }` is the
  preferred timing. Replace a match on `DtdIndex(0)` with `Dtd { block: 0, index: 0 }`.
- **`DisplayCapabilities::preferred_image_size_mm` is the preferred timing's image size.**
  It is defined as the size in the base block's first Detailed Timing Descriptor, `None`
  when that descriptor gives none. It was documented as the first non-zero DTD size, and
  DisplayID's image size could replace it; DisplayID's now has its own field (below).

### Added

- **`VideoMode::h_blank`**: the horizontal blanking in pixels (front porch, sync and back
  porch, not including borders), with `VideoMode::with_h_blank`. `None` where the source
  does not give it. Link capacity checks that work per line, such as HDMI FRL's, need it;
  the pixel clock alone does not give it.
- `vic_to_mode` and `dmt_to_mode` fill `h_blank` for every entry. The VIC values are
  from libdisplay-info's table, which is generated from the standard, checked against the
  Linux kernel's CTA mode table for every VIC; the DMT values are the kernel's, checked
  against libdisplay-info's DMT 1.13 table.
- **`VideoMode::dtd_border_reading`**: `Some(DtdBorderReading::Edid13 | Edid14)` when the
  decoder's caller settled whether a Detailed Timing Descriptor's blanking includes its
  borders (EDID 1.3) or not (EDID 1.4), with `VideoMode::with_dtd_border_reading`. `None`
  when it was not settled, so a consumer such as a link capacity check knows when to
  consider both readings.
- **`DisplayIdCapabilities::image_size`** (`DisplayIdImageSize`): the image size from a
  DisplayID Display Parameters block (1.x `0x01`, 2.x `0x21`), in the unit the block
  declares (`ImageSizeUnit::TenthMillimetre` or `Millimetre`), so no precision is lost;
  `tenths_mm()` gives either exactly.

### Fixed

- `vic_to_mode`'s documentation gave its range as VICs 1–64; it covers 1–127 and 193–219.
- **`dmt_to_mode` returned wrong timings for five DMT IDs.** 0x53 (1600×900 @ 60 Hz) and
  0x54 (2048×1152 @ 60 Hz) carried CVT reduced-blanking porches instead of DMT's: they
  now have front porch 24 and 26, sync 80, vertical front porch 1, vertical sync 3, and
  positive vertical sync. 0x0F (1024×768i @ 43 Hz) now has positive horizontal and
  vertical sync, and 0x57 and 0x58 (4096×2160 @ 60 and 59.94 Hz, CVT-RB v2) negative
  vertical sync. Totals and pixel clocks were right and are unchanged. Checked against
  VESA DMT (1.10 for 0x0F), libdisplay-info's table generated from DMT 1.13, the Linux
  kernel's and edid-decode's DMT tables.

## [0.4.3] - 2026-10-24

### Added

- `HdmiForumFrl::lanes()` — the data lanes a link at the rate carries, as the new
  `HdmiLanes` (`Three`, `Four`): three for TMDS (`NotSupported`, its three data channels)
  and the 3-lane FRL rates, four for the 4-lane rates. Defined here for every rate, so
  consumers need no rule of their own, and no wildcard guess for rates they do not know;
  a future rate gets its lane count where it is added. `HdmiLanes::count()` gives the
  number; `HdmiLanes` is ordered by lane count.

### Changed

- **Part of Ashlar** — the README now opens with a block naming the
  [Ashlar](https://ashlar-display.org) stack and linking the other crates in it. Keywords
  are aligned across the stack, with `ashlar` and `hdmi` on every crate; `ashlar` is added.
  Categories gain `no-std` and `no-std::no-alloc`. The crate's `homepage` is now the Ashlar
  website.
- **Moved to the `ashlar-display` organization** — the repository is now
  `ashlar-display/display-types` (the old URLs redirect), and `repository` points there.
  Releases are attested and published from the new repository; 0.4.0 to 0.4.2, attested
  before the move, verify with `--owner DracoWhitefire --signer-repo
  DracoWhitefire/display-types` (see "Verifying releases" in the README). The code of
  conduct is now the organization's, shared by every Ashlar repository; the repository's
  own copy is removed.

### Internal

- **No CI run on promotion PRs** — CI no longer runs on pull requests into `main`. The only
  ones are `release-tag`'s `release-promote/*` PRs, whose content already passed CI on
  `develop`; opened by `github-actions[bot]`, their runs were held for approval and listed
  as `action_required` or failed.

## [0.4.2] - 2026-10-08

### Internal

- **Release summary before approval** — `publish.yml` gains a `summary` job that shows the
  crate, version and commit, changes since the previous published release (ignoring
  pre-release or malformed tags, and flagging a baseline that is not on crates.io), changes
  to workflow, toolchain and build configuration, manifest changes, the changelog section,
  and the `.crate` sha256 with a command to reproduce it, on the run page while the publish
  job waits for approval. The publish job refuses to attest a package whose sha256 differs
  from the reviewed one; after upload it fails if crates.io's checksum differs.
- **Release workflows only run from `develop`** — `release-prep` and `release-tag` fail when
  started from another branch, so an outdated copy of the workflow is not run against
  `develop` by mistake.
- **README documents release provenance** — a badge shows whether crates.io requires trusted
  publishing for this crate, and "Verifying releases" now states which versions carry SLSA
  provenance (from 0.4.0), which were uploaded through trusted publishing (from 0.4.1) or
  with an API token (up to 0.4.0), and how to look up a version's publishing details on
  crates.io.

## [0.4.1] - 2026-10-08

### Added

- `TryFrom<[u8; 3]> for ManufacturerId` (checked, equivalent to `from_ascii`) and
  `From<ManufacturerId> for [u8; 3]`.

### Fixed

- **`ManufacturerId` deserialization bypassed its invariant** — with the `serde` feature,
  any three bytes deserialized successfully (e.g. `[255, 0, 0]`), and `Display` /
  `as_str` then panicked, including in release builds. Deserialization now rejects bytes
  that are not ASCII uppercase `A`–`Z` with an error; the wire format (a plain 3-byte
  array) is unchanged. For values built through the public field in violation of the
  invariant, `as_str` now returns `""` in release builds (it still panics in debug builds)
  and `Display` renders the raw bytes escaped, e.g. `\xff\x00\x00`, instead of panicking.

- **`pixel_clock_khz` estimate truncation** — the CVT-RB fallback estimate was narrowed
  from `u64` with `as u32`, silently dropping the high bits. EDID-supplied geometry such
  as a 65534×63842 @ 1024 Hz CTA Type X timing (≈4.3 THz) wrapped to ≈264 MHz and could
  pass bandwidth ceiling checks downstream. The intermediate product could also overflow
  `u64` for very large refresh-rate numerators. The estimate is now computed in `u128`
  and saturates at `u32::MAX`.

### Internal

- **Release promotion goes through a pull request** — `release-tag` now promotes `develop`
  to `main` via a `release-promote/v*` branch and PR instead of pushing to `main` directly,
  which branch protection rejects. Matches the workflow used by the other stack crates.
- **Automated publish can be triggered by `release-tag`** — `publish.yml` gains a
  `workflow_dispatch` trigger. Tags pushed with `GITHUB_TOKEN` do not start push-triggered
  workflows, so `release-tag`'s "Trigger publish workflow" step
  (`gh workflow run publish.yml`) could not start a publish run; `release-tag` also needed
  `actions: write` to dispatch it. Dispatches against a non-tag ref (e.g. `main`) are
  skipped, so they cannot publish or create a release.
- **`release-tag` no longer tags after a failed promotion** — a failed merge of the
  promote PR used to go unnoticed, after which the previous `main` commit was tagged with
  the new version. The step now fails, tagging requires `main` to hold exactly the promoted
  tree, and `publish.yml` refuses tags that do not match the `Cargo.toml` version.
- **Publishing uses crates.io trusted publishing** — `publish.yml` obtains a short-lived
  token through OIDC (`rust-lang/crates-io-auth-action`, revoked at the end of the job, and
  short-lived regardless) instead of the long-lived `CARGO_REGISTRY_TOKEN` secret. The
  upload job runs in the `release` environment, which only `v*` tags can deploy to and
  which requires a maintainer's approval. Quality gates moved to a separate `verify` job,
  so no dependency build scripts run and no cache is restored where publishing credentials
  exist. The attested `.crate` is kept as a separate copy; after upload the job fails if
  crates.io's checksum differs from it, and that same copy is attached to the GitHub
  release. Re-running a partially failed publish reuses an existing GitHub release.
- **Supply-chain hardening for CI** — every third-party action is pinned to a commit SHA
  of a release tag, with `dependabot.yml` keeping the pins (and `Cargo.lock`) current. The
  Rust toolchain itself still follows `stable`. `cargo-semver-checks` is installed as a
  checksum-verified prebuilt binary (the version listed by the pinned `install-action`)
  instead of being restored from a cached `~/.cargo/bin`. The security audit also runs
  weekly.

## [0.4.0] - 2026-05-07

### Added

- `DisplayCapabilities::take_extension_data<T>` — removes and returns a stored extension
  data entry by tag for take-mutate-restore patterns where multiple input sources contribute
  to a single extension's capability struct (e.g. CTA-861 data delivered both via the
  CEA-861 extension block and via the DisplayID 2.x CTA DisplayID block 0x81). Requires
  `T: ExtensionData + Clone`; the entry is left in place if the stored type does not match.
- `RefreshRate` — exact rational refresh rate type replacing `VideoMode::refresh_rate: u16`.
  Stored as `(numer: u32, denom: u32)` in lowest terms (fields private; use `numer()` /
  `denom()` accessors). Constructors: `integral(hz: u32)`, `fractional(numer, denom)`, and
  `from_ratio(numer: u64, denom: u64) -> Option<Self>` for computing rates from large
  intermediate values such as `pixel_clock_hz / (h_total × v_total)`. `Deserialize` also
  reduces via `fractional`. Implements `Ord` via cross-multiplication, `Display` as `"60 Hz"`
  / `"60000/1001 Hz"`, and `From<u32>` / `From<u16>` for ergonomic construction. `as_f64()`
  returns the normalised value. Deliberately does **not** implement `Default` — there is no
  meaningful default refresh rate, and the field is now `Option<RefreshRate>` so an unset
  rate has its own representation.
- `ChromaticityPoint12` — 12-bit fixed-point chromaticity coordinate pair for DisplayID 2.x
  block 0x21. Accessor methods `x()` and `y()` normalise to `[0.0, 1.0)` by dividing by 4096.
- `Chromaticity12` — four `ChromaticityPoint12` values (three primaries and white point).
- `DisplayParamsV2` — display parameters from 2.x block 0x21: factory-calibrated chromaticity,
  IEEE 754 half-precision luminance (max full/10%, min as `Option<f32>`), color bit depth,
  display technology, gamma EOTF, scan orientation, and audio jack flag.
- `DisplayTechnology` enum — decodes byte 10 of block 0x21 into `Unspecified`, `Amlcd`,
  `Amoled`, or `Other(u8)` for reserved/vendor-specific values. Provides `from_byte` /
  `as_byte` for round-trippable decoding.
- `ScanOrientation` enum — decodes bits 2:0 of byte 11 of block 0x21 into the eight
  defined fast-axis/slow-axis combinations (e.g. `LeftRightTopBottom` for conventional
  raster order). Provides `from_bits` / `as_bits`.
- `DynamicTimingRange` — dynamic timing range from 2.x block 0x25: min/max pixel clock in kHz
  (3-byte LE, 1 kHz resolution), min/max vertical refresh rate in Hz (9-bit), VRR support flag.
- `DisplayInterfaceFeatures` — interface features from 2.x block 0x26: per-encoding color depth
  bitmasks (RGB, YCbCr 4:4:4/4:2:2/4:2:0), minimum 4:2:0 pixel rate, audio flags, and color
  space/EOTF combination bitmask. Field doc comments now reference the source payload byte index.
  Color depth fields use typed `bitflags!` wrappers `ColorDepthsFull` (RGB and YCbCr 4:4:4 —
  6/8/10/12/14/16 bpc) and `ColorDepthsSubsampled` (YCbCr 4:2:2 and 4:2:0 — 8/10/12/14/16 bpc).
  `audio_flags` and `color_space_eotf_combos` (renamed from `color_space_eotf_1` — the
  `_1` suffix incorrectly implied sequel bytes; payload byte 6 is a single defined-combinations
  bitmask) remain `u8` pending full typing.
- `DisplayIdVendorSpecific` — envelope for 2.x block 0x7E: 3-byte IEEE OUI plus opaque
  vendor-defined `data: Vec<u8>`. The crate does not interpret payload semantics; consumers
  match on `oui` to dispatch to vendor-specific parsers (e.g. Dolby `00-D0-46`,
  Microsoft `CA-12-5C`). `requires alloc` (or `std`).
- `DisplayIdStereoInterfaceV2` — stereo display interface from 2.x block 0x27, alongside
  supporting types `StereoTimingScopeV2` (4 variants from revision bits 7:6),
  `StereoViewingMethodV2` (FieldSequential / SideBySide / PixelInterleaved / DualInterface /
  MultiView / StackedFrame / Proprietary / Reserved with method-specific parameters),
  `StereoEye` (Left / Right), and `DualInterfaceMirroring` (None / LeftRight / TopBottom /
  Reserved). `FieldSequential` carries `eye_on_high_half: StereoEye` (parallel to
  `SideBySide.left_half`) rather than a `right_eye_polarity_high: bool`. Inline timing-code
  list (when present) is detectable via `DisplayIdStereoInterfaceV2::has_timing_codes` but
  not currently parsed.
- `Default` derive (or impl) on `DisplayParamsV2`, `DynamicTimingRange`,
  `DisplayInterfaceFeatures`, and `DisplayIdStereoInterfaceV2`. Required to construct these
  `#[non_exhaustive]` structs from downstream crates (struct expressions are forbidden across
  crate boundaries); decoders use `Default::default()` plus field assignment.
- `DisplayIdCapabilities` gains six new `Option` fields and one `Vec` field:
  `manufacturer_oui: Option<[u8; 3]>`, `display_params_v2: Option<DisplayParamsV2>`,
  `dynamic_timing_range: Option<DynamicTimingRange>`,
  `interface_features: Option<DisplayInterfaceFeatures>`,
  `stereo_interface_v2: Option<DisplayIdStereoInterfaceV2>`, `container_id: Option<[u8; 16]>`,
  and `vendor_specific: Vec<DisplayIdVendorSpecific>`. Options default to `None`, the Vec
  defaults to empty; `new()` initialises them accordingly.
- `tag` module: V2 tag constants `V2_PRODUCT_ID` (0x20) through `V2_CONTAINER_ID` (0x29),
  `V2_VENDOR_SPECIFIC` (0x7E), and `V2_CTA_DISPLAYID` (0x81).
- `CvtAlgorithm` enum — CVT formula selector for DisplayID 2.x Type V (`0x11`) and Type IX
  (`0x24`) descriptors: `Cvt` (encoding `0`, standard CVT, no reduced blanking), `CvtRb`
  (encoding `1`, CVT-RB v1), `CvtR2` (encoding `2`, CVT-RB v2 / "CVT-R2"), plus
  `Reserved(u8)` for reserved encodings (`3`–`7`). Provides `from_bits(b)` decoding the
  3-bit field; marked `#[non_exhaustive]`.
- `TypeIxStereoMode` enum — per-mode stereo indicator decoded from Type V and Type IX
  descriptor byte 0 bits 6:5: `Mono` (`0b00`), `Stereo` (`0b01`),
  `MonoOrStereoByUser` (`0b10`), `Reserved` (`0b11`). Marked `#[non_exhaustive]`.
- `VideoMode::cvt_algorithm: Option<CvtAlgorithm>` — populated from Type V/IX byte 0 bits 2:0;
  `None` for all other sources.
- `VideoMode::y420: bool` — `true` for YCbCr 4:2:0-only modes. Set by CTA-861 Y420 VDB /
  capability map signalling and by DisplayID 2.x Type VII (block revision ≥ 2, byte 3 bit 7).
  Defaults to `false` for all other sources.
- `VideoMode::ntsc_fractional_refresh: bool` — `true` when NTSC-style fractional refresh
  (× 1000/1001) is supported alongside this timing. Decoded from Type V and Type IX
  descriptor byte 0 bit 3. Defaults to `false` for all other sources.
- `VideoMode::type_ix_stereo: Option<TypeIxStereoMode>` — per-mode stereo indicator from
  Type V/IX byte 0 bits 6:5. `None` for all other timing sources.
- `VideoMode::with_cvt_algorithm(alg)`, `VideoMode::with_y420(b)`,
  `VideoMode::with_ntsc_fractional_refresh(b)`, and `VideoMode::with_type_ix_stereo(s)` —
  builders for the new fields, consistent with `with_pixel_clock` / `with_source` /
  `with_detailed_timing`.
- `compute_type_ix_timing(width, height, refresh_rate, algorithm) -> Option<ComputedTiming>`
  in `display_types::timing` — evaluates the named CVT formula to derive pixel clock and
  blanking parameters from the four-tuple a DisplayID 2.x Type IX descriptor carries.
  Implements **CVT-RB v1** (`CvtRb`, VESA CVT 1.1 §3.4) and **CVT-RB v2 / CVT-R2**
  (`CvtR2`, VESA CVT 1.2 §4). Reference values: RB v1 1920×1080@60 = 138.500 MHz,
  2560×1440@60 = 241.500 MHz, 3840×2160@30 = 262.750 MHz; RB v2 1920×1080@60 =
  133.320 MHz, 2560×1440@120 = 483.120 MHz, 3840×2160@60 = 522.614 MHz. RB v2 differs
  from v1 in halved H blanking (80 vs 160 px), 1 kHz pixel-clock step (vs 0.25 MHz),
  wider V_SYNC (8 vs 4 lines), and slack lives in V_FPORCH rather than V_BPORCH.
  Standard CVT (`Cvt`) and reserved algorithm codes return `None`.
- `ComputedTiming` struct — `pixel_clock_khz`, `h_total`, `v_total`, `h_front_porch`,
  `h_sync_width`, `v_front_porch`, `v_sync_width`. Designed to feed
  `VideoMode::with_detailed_timing` directly. Marked `#[non_exhaustive]`.
- `CustomColorSpaceEotfCombo` — custom `(color space, EOTF)` pair from DisplayID 2.x block
  0x26 payload bytes 9+. Fields `color_space: u8` (bits 7:4, values 0–7) and `eotf: u8`
  (bits 3:0, values 0–10) hold raw nibble-sized indices as defined in the DisplayID 2.x §4.6
  table. Constructor: `CustomColorSpaceEotfCombo::new(color_space, eotf)`.
- `DisplayInterfaceFeatures::custom_color_space_eotf_combos: [CustomColorSpaceEotfCombo; 7]`
  and `custom_color_space_eotf_count: u8` — the custom `(color space, EOTF)` pairs from 0x26
  payload byte 8 (count, 0–7) and bytes 9+ (one packed byte per pair). Entries beyond the
  count are uninitialised and must not be read; iterate `0..custom_color_space_eotf_count`.
- `StereoTimingCodeType` enum — code-space selector for a [`StereoTimingCode`]: `Dmt`
  (bits 7:6 = `0b00`), `Vic` (`0b01`), `HdmiVic` (`0b10`), `Reserved` (`0b11`).
- `StereoTimingCode` — one entry from the inline timing-code list in a DisplayID 2.x block
  0x27. Fields `code_type: StereoTimingCodeType` and `code: u8`. Constructor:
  `StereoTimingCode::new(code_type, code)`.
- `DisplayIdStereoInterfaceV2::timing_codes: Vec<StereoTimingCode>` — decoded inline timing
  codes from block 0x27 when `has_timing_codes()` is `true`. Each record in the payload is a
  1-byte header (bits 7:6 = type, bits 4:0 = count) followed by that many 1-byte code values.
  Available in `alloc`/`std` builds only; empty in no_alloc builds.
- **SLSA Build Level 2 provenance** — release artifacts are attested via
  `actions/attest-build-provenance` and verified with
  `gh attestation verify <file> --repo DracoWhitefire/display-types`.

### Breaking changes

- `DisplayIdStereoInterfaceV2` no longer implements `Copy`. The new
  `timing_codes: Vec<StereoTimingCode>` field (alloc-gated) is not `Copy`; callers that
  relied on implicit copy semantics must switch to `.clone()`.
- `CvtAlgorithm` variants corrected to match DisplayID 2.x (cross-referenced
  against `edid-decode`). The prior variant set (`CvtRb1` / `CvtRb2` / `CvtRb3` /
  `ReducedBlankingCvtRb1` / `ReducedBlankingCvtRb2`) was based on a misreading of
  DisplayID 2.x — bits 2:0 = `0` is standard CVT (no reduced blanking), not CVT-RB v1. The
  corrected variants are `Cvt` (0), `CvtRb` (1), `CvtR2` (2), `Reserved(u8)` (3–7).
  `compute_type_ix_timing` dispatch updated accordingly: `Cvt` returns `None` (no
  evaluator), `CvtRb` → CVT-RB v1 evaluator, `CvtR2` → CVT-RB v2 evaluator.
- `VideoMode::refresh_rate` changed from `u16` to `Option<RefreshRate>`. `VideoMode::new` now
  accepts `impl Into<RefreshRate>` for the refresh rate parameter and stores it as `Some(...)`,
  so integer literals require a `u32` suffix (e.g. `60u32`) or explicit `RefreshRate::integral(60)`.
  Default-constructed `VideoMode` (and any code reading the field) must handle the `None` case.
  `pixel_clock_khz` returns `0` when `refresh_rate` is `None` and no DTD pixel clock is set.
- DMT 0x58 (4096×2160) is now stored as `RefreshRate::fractional(60000, 1001)` (≈ 59.94 Hz)
  rather than the truncated `60`.
- `DisplayIdCapabilities` no longer derives `Eq` (only `PartialEq`). The new
  `display_params_v2: Option<DisplayParamsV2>` field contains `Option<f32>` luminance values,
  which are `PartialEq` but not `Eq`. Downstream code that required `Eq`
  (e.g. `HashSet<DisplayIdCapabilities>`, trait bounds) must switch to `PartialEq`.

### Internal

- Added `release-prep` and `release-tag` GitHub Actions workflows. `release-prep`
  (workflow dispatch, bump input) runs `cargo semver-checks` to validate or auto-detect
  the required version bump, stamps `CHANGELOG.md`, regenerates `Cargo.lock`, and opens 
  a release PR against `develop`. `release-tag` verifies the release commit is on `develop`
  and CI is green, then merges to `main`, pushes the version tag, and triggers the publish workflow.
- Fixed coverage ratchet CI: added `LC_NUMERIC=C` to the baseline `printf` to prevent
  locale-dependent decimal separators from corrupting `.coverage-baseline` on non-C locales.

## [0.3.1] - 2026-03-28

### Added

- `ResolvedDisplayConfig` — hardware-ready output type produced by a negotiation engine,
  carrying the fields a DRM driver or InfoFrame encoder needs to configure a link:
  `VideoMode`, `ColorFormat`, `ColorBitDepth`, `HdmiForumFrl`, `dsc_required: bool`, and
  `vrr_applicable: bool`. Lives in `display-types` so downstream consumers can depend on
  it without a direct dependency on the negotiation engine. Constructor:
  `ResolvedDisplayConfig::new(mode, color_encoding, bit_depth, frl_rate, dsc_required,
  vrr_applicable)`. Marked `#[non_exhaustive]`.
- `HdmiForumFrl` re-exported at the crate root (`display_types::HdmiForumFrl`) for
  convenience alongside `ColorFormat`, `ColorBitDepth`, and the other negotiation types;
  previously only accessible as `display_types::cea861::HdmiForumFrl`.
- **Dependency audit pipeline** - dependencies get checked on cargo manifest changes.

## [0.3.0] - 2026-03-25

### Added

- `ModeSource` — enum recording the source from which a `VideoMode` was decoded:
  `Vic(u8)` for CTA-861 Video Identification Codes, `DmtId(u16)` for VESA DMT table
  entries, and `DtdIndex(u8)` for Detailed Timing Descriptors (zero-based index within
  the containing EDID block). Marked `#[non_exhaustive]`.
- `VideoMode::source: Option<ModeSource>` — populated automatically by `vic_to_mode` and
  `dmt_to_mode`; parsers decoding DTDs should set it via `with_source`. `None` for modes
  constructed directly via `VideoMode::new`. Preserves the identifier that was silently
  dropped before, enabling reliable KMS mode correlation and per-mode capability checks
  (e.g. CTA Y420 VDB / CMDB).
- `VideoMode::with_source(ModeSource) -> Self` — builder for setting the source, consistent
  with `with_pixel_clock` and `with_detailed_timing`.
- `VideoMode::with_pixel_clock(pixel_clock_khz: u32) -> Self` — builder that sets the exact
  pixel clock in kHz, bypassing the CVT-RB fallback in `pixel_clock_khz()`. Intended for
  firmware and embedded callers that have the exact clock from a hardware PLL or timing
  register but do not have full Detailed Timing Descriptor fields. Chain after
  `VideoMode::new`: `VideoMode::new(w, h, r, i).with_pixel_clock(clk)`.

### Breaking changes

- `pixel_clock_khz_cvt_rb_estimate` was renamed to `pixel_clock_khz` to avoid the suggestion that it always estimates.
- `VideoMode::refresh_rate` is now `u16` (was `u8`). The `VideoMode::new` constructor signature changes accordingly.
 Values previously clamped to 255 now reflect the true encoded rate; 360 Hz panels and the 256 Hz maximum of DisplayID
 Type V descriptors are represented correctly.

## [0.2.2] - 2026-03-24

### Added

- `pixel_clock_khz_cvt_rb_estimate(mode: &VideoMode) -> u32` — free function in
  `display_types::timing` that returns the pixel clock in kHz for any `VideoMode`.
  When `mode.pixel_clock_khz` is `Some`, returns that exact value unchanged. When it is
  `None` (modes decoded from standard timings, established timings, or SVD entries), applies
  the CVT Reduced Blanking fixed-blanking model: `(width + 160) × (height + 8) × refresh_rate / 1000`.
  Accurate to ~2% for typical consumer resolutions using CVT-RB timings; biased toward
  under-estimation, so suitable as a conservative input to TMDS bandwidth ceiling checks
  but not as a substitute for an exact clock.

### Internal

- Unit tests for `color_capabilities_from_edid` covering all code paths: RGB with and
  without VSDB, base-depth fallback, DC flag combinations, `DC_Y444` interaction with
  YCbCr 4:4:4 depth mirroring, YCbCr 4:2:2 fixed at 8 bpc, and all YCbCr 4:2:0 deep
  color flag combinations.
- Coverage ratchet: CI now measures line coverage with `cargo-llvm-cov` across `std`
  and `serde` feature sets and fails if coverage drops below `.coverage-baseline`. When
  coverage improves on a push to `main` or `develop`, CI opens a PR automatically to
  ratchet the baseline forward.

## [0.2.1] - 2026-03-24

### Added

- `ColorBitDepths` — compact u8 bitset of supported bit depths for a single color
  format. Constants `BPC_6`…`BPC_16`; methods `is_empty()`, `supports(ColorBitDepth)`,
  and `with(ColorBitDepth)` for building and querying the set.
- `ColorCapabilities` — aggregate of four `ColorBitDepths` fields (one per `ColorFormat`:
  `rgb444`, `ycbcr444`, `ycbcr422`, `ycbcr420`). Method `for_format(&self, ColorFormat)`
  returns the supported depths for that format. Replaces the scattered
  `DigitalColorEncoding` + `ColorBitDepth` + Deep Color booleans as the primary
  color-capability surface.
- `color_capabilities_from_edid(encoding, base_depth, hdmi_vsdb, hdmi_forum) -> ColorCapabilities`
  — free function that derives a `ColorCapabilities` from the four raw EDID/HDMI fields
  that encode color support: the EDID base block encoding field, the base block bit depth
  field, the HDMI 1.x VSDB deep color flags, and the HF-SCDB YCbCr 4:2:0 deep color flags.
  Plain 8 bpc YCbCr 4:2:0 (signaled via the CEA/CTA Y420VDB) is not covered by these
  fields; callers should supplement `ycbcr420` with `BPC_8` after calling this function
  when that block is present.

## [0.2.0] - 2026-03-23

### Breaking changes

- `VideoMode::with_detailed_timing` has a new first parameter `pixel_clock_khz: u32`.

  Before:
  ```rust
  VideoMode::new(w, h, r, i).with_detailed_timing(
      h_front_porch, h_sync_width,
      v_front_porch, v_sync_width,
      h_border, v_border,
      stereo, sync,
  )
  ```
  After:
  ```rust
  VideoMode::new(w, h, r, i).with_detailed_timing(
      pixel_clock_khz,
      h_front_porch, h_sync_width,
      v_front_porch, v_sync_width,
      h_border, v_border,
      stereo, sync,
  )
  ```
  The pixel clock is the first two bytes of a DTD (little-endian, in 10 kHz units for
  EDID/DisplayID Type I–II; 1 kHz units for DisplayID Type VI). Multiply accordingly before
  passing.

### Added

- `VideoMode::pixel_clock_khz: Option<u32>` — pixel clock in kHz, populated from Detailed
  Timing Descriptors. `None` for modes decoded from Standard Timings or SVD entries, which
  carry no authoritative clock value.
- `ColorFormat` — a single color encoding format (`Rgb444`, `YCbCr444`, `YCbCr422`,
  `YCbCr420`) for use in negotiated or candidate configurations. Distinct from
  `DigitalColorEncoding`, which models the 2-bit EDID base block field. `YCbCr420` is
  included here because it is signaled through CEA/CTA extension blocks rather than the
  base block.
- `HdmiForumFrl` now implements `PartialOrd` and `Ord`. Ordering is by bandwidth: higher
  variant = greater link capacity. The implementation compares the `Max_FRL_Rate`
  discriminant values directly rather than relying on declaration order.

### Changed

- `HdmiForumFrl` is now `#[repr(u8)]` with explicit discriminants matching the
  `Max_FRL_Rate` nibble values (0–6).
- `vic_to_mode` now populates `pixel_clock_khz` for all VICs 1–64 and 65–127, 193–219,
  from the standard's VIC table.
- `dmt_to_mode` now populates `pixel_clock_khz` for all DMT IDs 0x01–0x58. Pixel clocks
  are sourced from VESA DMT v1.13.

## [0.1.3] - 2026-03-22

### Added

**DisplayID 1.x types** (`display_types::displayid`)

- `DisplayIdCapabilities` — version byte and product primary use case decoded from a
  DisplayID section header (`alloc`/`std` only); retrieve via
  `caps.get_extension_data::<DisplayIdCapabilities>(0x70)`
- `displayid::tag` — data block tag constants (`PRODUCT_ID`, `DISPLAY_PARAMS`,
  `COLOR_CHARACTERISTICS`, `TYPE_I_TIMING` … `TYPE_VI_TIMING`; all 20 implemented tags)
- `displayid::product_type` — display product primary use case constants (`EXTENSION`,
  `TEST`, `MONITOR`, `TV`, `REPEATER`, `DIRECT_DRIVE`) for comparing against
  `DisplayIdCapabilities::product_type`

## [0.1.2] - 2026-03-22

### Added

**CEA-861 / CTA-861 extension types** (`display_types::cea861`)

- `Cea861Flags` — capability flags from byte 3 of a CEA-861 extension block (underscan,
  basic audio, YCbCr 4:4:4/4:2:2)
- `Cea861Capabilities` — all decoded data from a CEA-861 extension block, including VICs,
  audio descriptors, colorimetry, HDR metadata, speaker allocation, vendor-specific blocks,
  and more (`alloc`/`std` only)
- `HdmiAudioBlock` — HDMI Audio Data Block (extended tag `0x12`), carrying Multi-Stream
  Audio support flag and Short Audio Descriptors (`alloc`/`std` only)
- `AudioFormat`, `AudioFormatInfo`, `AudioSampleRates`, `ShortAudioDescriptor` — audio
  descriptor types from CEA Audio Data Blocks (tag `0x01`)
- `HdmiVsdb`, `HdmiVsdbFlags` — HDMI 1.x Vendor-Specific Data Block (OUI `0x000C03`)
- `VideoCapability`, `VideoCapabilityFlags` — Video Capability Data Block (extended tag `0x00`)
- `ColorimetryBlock`, `ColorimetryFlags` — Colorimetry Data Block (extended tag `0x05`)
- `HdrEotf`, `HdrStaticMetadata`, `HdrDynamicMetadataDescriptor` — HDR Static and Dynamic
  Metadata Data Blocks (extended tags `0x06`, `0x07`)
- `SpeakerAllocationFlags`, `SpeakerAllocationFlags2`, `SpeakerAllocationFlags3`,
  `SpeakerAllocation`, `RoomConfigurationBlock`, `SpeakerLocationEntry` — Speaker Allocation,
  Room Configuration, and Speaker Location Data Blocks
- `DtcPointEncoding`, `VesaTransferCharacteristic` — VESA Display Transfer Characteristic
  Data Block (standard tag `0x05`; `VesaTransferCharacteristic` is `alloc`/`std` only)
- `HdmiForumFrl`, `HdmiDscMaxSlices`, `HdmiForumDsc`, `HdmiForumSinkCap` — HDMI Forum
  Sink Capability Data Block (extended tags `0x78`, `0x79`)
- `T7VtdbBlock`, `T8VtdbBlock`, `T10VtdbEntry`, `T10VtdbBlock`, `VtbExtBlock` — DisplayID
  Type VII/VIII/X Video Timing Data Blocks and VESA VTB-EXT (`T8VtdbBlock`, `T10VtdbBlock`,
  `VtbExtBlock` are `alloc`/`std` only)
- `InfoFrameDescriptor`, `infoframe_type` — InfoFrame Data Block (extended tag `0x20`)
- `VendorSpecificBlock` — Vendor-Specific Video/Audio Data Blocks (extended tags `0x01`,
  `0x11`; `alloc`/`std` only)
- `VesaDisplayDeviceBlock` — VESA Display Device Data Block (extended tag `0x02`)
- `vic_to_mode(vic: u8) -> Option<VideoMode>` — resolves a CEA-861 Video Identification
  Code (VICs 1–64, 65–127 and 193–219) to a `VideoMode`
- `dmt_to_mode(id: u16) -> Option<VideoMode>` — resolves a VESA DMT ID (0x01–0x58) to
  a `VideoMode`

**OUI constants** (`display_types::cea861::oui`)

- `HDMI_LICENSING` (`0x000C03`) — HDMI Licensing, LLC (HDMI 1.x VSDB)
- `HDMI_FORUM` (`0xC45DD8`) — HDMI Forum (HF-VSDB)
- `DOLBY_VISION` (`0x00D046`) — Dolby Laboratories
- `HDR10_PLUS` (`0x90848B`) — Samsung Electronics / HDR10+ Technology

## [0.1.1] - 2026-03-22

### Added

- `VideoMode::new(width, height, refresh_rate, interlaced)` — constructor for simple
  (non-DTD) modes such as those decoded from established timings, standard timings, and SVDs
- `VideoMode::with_detailed_timing(h_front_porch, h_sync_width, v_front_porch, v_sync_width,
  h_border, v_border, stereo, sync) -> Self` — builder that sets the blanking-interval and
  sync fields; intended to be chained after `VideoMode::new` for DTD-sourced modes

### Changed

- `VideoMode` is now marked `#[non_exhaustive]`, consistent with all other public structs
  in this crate. External crates must use `VideoMode::new` (and optionally
  `with_detailed_timing`) instead of struct literal syntax.

## [0.1.0] - 2026-03-22

### Added

**Core capability type**
- `DisplayCapabilities` — the top-level struct carrying all decoded display properties,
  produced by EDID/DisplayID parsers and consumed by negotiation engines
- `ExtensionData` — type-erased trait for extension-specific decoded data attached to
  `DisplayCapabilities`
- `ParseWarning` — `Arc<dyn Error + Send + Sync>` alias for parser-emitted diagnostic values
- `EdidVersion` — EDID standard version and revision
- `VideoMode` — a single supported video timing (resolution, refresh rate, sync, blanking)
- `SyncDefinition` — sync type decoded from a detailed timing descriptor
- `StereoMode` — stereo viewing mode decoded from a detailed timing descriptor

**Color types** (`display_types::color`)
- `Chromaticity` — CIE xy primary and white point coordinates decoded from EDID bytes 25–34
- `ChromaticityPoint` — a single CIE xy coordinate pair
- `WhitePoint` — additional white point descriptor
- `ColorManagementData` — DCM channel coefficients (a3, a2 per channel)
- `DcmChannel` — per-channel DCM coefficients
- `ColorBitDepth` — digital interface color bit depth per primary
- `DigitalColorEncoding` — digital color encoding standard (RGB, YCbCr 4:4:4 / 4:2:2)
- `AnalogColorType` — analog display color type
- `DisplayGamma` — display gamma value (100× encoded integer)

**Input types** (`display_types::input`)
- `VideoInputFlags` — bitflags for video input definition byte
- `VideoInterface` — digital video interface standard
- `AnalogSyncLevel` — analog sync signal level

**Feature flags** (`display_types::features`)
- `DisplayFeatureFlags` — bitflags for EDID Feature Support byte (byte 24)

**Manufacture types** (`display_types::manufacture`)
- `ManufacturerId` — ISA PNP three-letter manufacturer code
- `ManufactureDate` — week and year decoded from EDID bytes 16–17
- `MonitorString` — heap-allocated (`alloc`/`std`) or fixed-length (`no_std`) monitor string

**Screen size** (`display_types::screen`)
- `ScreenSize` — physical dimensions, aspect ratio, or undefined

**Timing formula types** (`display_types::timing`)
- `TimingFormula` — secondary timing formula reported in display range limits (GTF, CVT, or none)
- `GtfSecondaryParams` — secondary GTF curve parameters
- `CvtSupportParams` — CVT support parameters including pixel clock adjustment and scaling
- `CvtAspectRatios` — bitflags for supported CVT aspect ratios
- `CvtAspectRatio` — preferred CVT aspect ratio
- `CvtScaling` — bitflags for display scaling capabilities

**Panel and interface types** (`display_types::panel`)
- `DisplayTechnology` — panel technology (LCD, OLED, etc.)
- `OperatingMode` — display operating mode
- `BacklightType` — backlight technology
- `PhysicalOrientation` — physical panel mounting orientation
- `RotationCapability` — supported rotation angles
- `ZeroPixelLocation` — location of the zero pixel
- `ScanDirection` — horizontal and vertical scan direction
- `SubpixelLayout` — sub-pixel arrangement
- `DisplayInterfaceType` — interface standard (DisplayPort, HDMI, etc.)
- `InterfaceContentProtection` — content protection supported on the interface
- `DisplayIdInterface` — decoded DisplayID interface block fields
- `StereoViewingMode` — stereo viewing method
- `StereoSyncInterface` — sync interface used for stereo
- `DisplayIdStereoInterface` — decoded DisplayID stereo interface block fields
- `PowerSequencing` — display power sequence timing parameters (T1–T6)
- `TileBezelInfo` — bezel widths for a tiled display tile
- `TileTopologyBehavior` — tiled display topology behavior flags
- `DisplayIdTiledTopology` — decoded DisplayID tiled topology block fields
- `DisplayIdStereoInterface` — decoded DisplayID stereo interface block fields

**Transfer characteristic types** (`display_types::transfer`)
- `TransferPointEncoding` — bit depth used to pack luminance sample values (8, 10, or 12 bit)
- `TransferCurve` — luminance transfer curve samples, single or per-primary (`alloc`/`std` only)
- `DisplayIdTransferCharacteristic` — decoded DisplayID Transfer Characteristics block
  (`alloc`/`std` only)

**Feature flags**
- `std` *(default)* — enables `std`-dependent types; implies `alloc`
- `alloc` — enables heap-allocated types (`Vec`, `Arc`, `String`) without full `std`
- `serde` — derives `Serialize`/`Deserialize` for all public types via `serde` and `bitflags`

**Project infrastructure**
- `#![no_std]`, `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`
- `#[non_exhaustive]` on all public structs and enums for forward-compatible extensibility
- `pub fn new(...)` constructors on all `#[non_exhaustive]` structs
- Full rustdoc coverage enforced via `cargo rustdoc -- -D missing_docs`
- CI workflow: format, clippy, docs, tests across `std`, `std + serde`, `alloc`, and bare `no_std`
- Publish workflow: triggered on version tags, gated to commits reachable from `main`
