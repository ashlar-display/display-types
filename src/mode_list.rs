//! Ordering and grouping a list of modes.
//!
//! A parser lists every declaration of a mode, each with its [`ModeSource`]; which of them
//! comes first, and which are one mode, is the caller's policy. [`ModeOrder`] ranks two
//! modes, and the presets here are the orders a caller is likely to want.

use core::cmp::Ordering;
use core::fmt;

use crate::{ModeSource, VideoMode};

/// A caller's name for an order or a match rule of its own: 1 to 16 printable ASCII
/// characters, stored inline, so it is recorded in every build.
///
/// It is what tells two custom policies apart where a result or a trace records which one
/// was used ([`OrderKind::Custom`], [`MatchKind::Custom`]). Unique names are the caller's
/// concern; a name never stands for a preset, whose kinds are variants of their own.
/// Serialized as a string.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PolicyName {
    len: u8,
    bytes: [u8; PolicyName::MAX_LEN],
}

impl PolicyName {
    /// The longest name, in bytes.
    pub const MAX_LEN: usize = 16;

    /// The name, or `None` when it is empty, longer than [`MAX_LEN`][Self::MAX_LEN] or not
    /// printable ASCII (`' '` to `'~'`).
    pub const fn try_new(name: &str) -> Option<Self> {
        let src = name.as_bytes();
        if src.is_empty() || src.len() > Self::MAX_LEN {
            return None;
        }
        let mut bytes = [0; Self::MAX_LEN];
        let mut i = 0;
        while i < src.len() {
            if !matches!(src[i], b' '..=b'~') {
                return None;
            }
            bytes[i] = src[i];
            i += 1;
        }
        Some(Self {
            len: src.len() as u8,
            bytes,
        })
    }

    /// The name, for constants: `const NAME: PolicyName = PolicyName::new("hdmi-first");`
    /// fails to compile when the name is not valid.
    ///
    /// # Panics
    ///
    /// When called at run time with a name [`try_new`][Self::try_new] rejects.
    pub const fn new(name: &str) -> Self {
        match Self::try_new(name) {
            Some(name) => name,
            None => panic!("a PolicyName is 1 to 16 printable ASCII characters"),
        }
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        // Printable ASCII by construction, so always UTF-8.
        core::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }
}

impl core::fmt::Debug for PolicyName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl core::fmt::Display for PolicyName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for PolicyName {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PolicyName {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = PolicyName;
            fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str("1 to 16 printable ASCII characters")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<PolicyName, E> {
                PolicyName::try_new(v)
                    .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Str(v), &self))
            }
        }
        deserializer.deserialize_str(Visitor)
    }
}

/// Which [`ModeOrder`] a list was kept or a representative chosen by, for a result or a
/// trace to record.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum OrderKind {
    /// [`ListOrder`], the default. On
    /// [`DisplayCapabilities`][crate::DisplayCapabilities::modes_order] it also stands for no
    /// order recorded.
    #[default]
    List,
    /// [`EEdidOrder`].
    EEdid,
    /// [`DetailOrder`].
    Detail,
    /// A caller's order, by the name it gives; `None` for one that gives none (a closure).
    Custom(Option<PolicyName>),
}

/// Which [`ModeMatch`] a list was grouped by, for a result or a trace to record.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MatchKind {
    /// [`ExactTiming`].
    ExactTiming,
    /// A caller's rule, by the name it gives; `None` for one that gives none (a closure).
    Custom(Option<PolicyName>),
}

/// Ranks two modes: the order a list of modes is kept in.
///
/// An order ranks, it does not sort: modes it ranks [`Equal`][Ordering::Equal] keep the order
/// the list gives them, and [`ListOrder`] ranks every pair equal.
///
/// **The presets assume a list in address order** (lowest address first, as edid-decode
/// prints), which is the order a parser that keeps that contract lists declarations in;
/// piaf does. A [`ModeSource`] cannot restore address order by itself: it orders blocks, but
/// not, for example, a base-block DTD against a display descriptor, since a DTD's `index`
/// counts timing descriptors only. For a list in another order the presets keep that
/// order within their ranks. To have a list in another order with address order inside its
/// ranks, sort a copy of piaf's list with [`sort_modes`].
///
/// A `cmp` that is not a consistent total order gives a deterministic but unspecified order;
/// code that stores by a `ModeOrder` must not panic on it. Closures
/// `Fn(&VideoMode, &VideoMode) -> Ordering` are orders, and an order can hold state (a limit
/// it ranks by).
pub trait ModeOrder {
    /// How `a` ranks against `b`: [`Less`][Ordering::Less] when `a` comes first.
    fn cmp(&self, a: &VideoMode, b: &VideoMode) -> Ordering;

    /// Which order this is, for a result or a trace to record. The presets name
    /// themselves; a caller's type returns `OrderKind::Custom(Some(name))` to be told apart
    /// from its other orders. The default, which closures get, is `Custom(None)`.
    fn kind(&self) -> OrderKind {
        OrderKind::Custom(None)
    }
}

impl<F> ModeOrder for F
where
    F: Fn(&VideoMode, &VideoMode) -> Ordering,
{
    fn cmp(&self, a: &VideoMode, b: &VideoMode) -> Ordering {
        self(a, b)
    }
}

/// Sorts `modes` by `order`, stably: modes it ranks equal keep their order in the slice.
///
/// So a list in address order (piaf's, under the default [`ListOrder`]) sorted by any order
/// gives that order with address order inside its ranks; this is how to derive another
/// order from piaf's list in every build, since `core` has no stable sort of its own.
///
/// Allocation-free, and it never panics: an `order` that is not a consistent total order
/// gives a deterministic but unspecified permutation of `modes`. An insertion sort, so
/// quadratic in comparisons, which suits the tens of modes an EDID declares.
///
/// `order` may be unsized, so an order chosen at run time can be passed as a
/// `&dyn ModeOrder`, and one held in a `Box<dyn ModeOrder>` as `&*boxed` (a `&Box` is not a
/// [`ModeOrder`]):
///
/// ```
/// # #[cfg(feature = "alloc")] {
/// use display_types::{DetailOrder, EEdidOrder, ModeOrder, VideoMode, sort_modes};
///
/// let mut modes = [VideoMode::new(1920, 1080, 60u32, false)];
/// let by_detail = true;
/// let boxed: Box<dyn ModeOrder> = if by_detail {
///     Box::new(DetailOrder)
/// } else {
///     Box::new(EEdidOrder)
/// };
/// sort_modes(&mut modes, &*boxed);
/// # }
/// ```
pub fn sort_modes<O: ModeOrder + ?Sized>(modes: &mut [VideoMode], order: &O) {
    for i in 1..modes.len() {
        // Move `modes[i]` before the run of modes that rank strictly after it.
        let mut j = i;
        while j > 0 && order.cmp(&modes[j - 1], &modes[i]) == Ordering::Greater {
            j -= 1;
        }
        modes[j..=i].rotate_right(1);
    }
}

/// The list's own order: every pair ranks equal, so nothing moves.
///
/// For a list in address order (piaf's) that is address order: blocks by number, each in
/// byte order, as edid-decode prints them. The default: it makes no judgement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ListOrder;

impl ModeOrder for ListOrder {
    fn cmp(&self, _: &VideoMode, _: &VideoMode) -> Ordering {
        Ordering::Equal
    }

    fn kind(&self) -> OrderKind {
        OrderKind::List
    }
}

/// E-EDID A.2 §5, Table 5.1, "Timing Information Priority Order", by each mode's
/// [`ModeSource`]: base-block DTDs, then extension blocks' DTDs (CTA and VTB-EXT), CVT
/// 3-byte codes, standard timings, and established timings I, II and III; the list's order
/// within each, which for a list in address order is Table 5.1's (note 1: "in the order
/// listed", lowest address first).
///
/// Table 5.1 lists the preferred timing first and the other base DTDs second. The preferred
/// timing is the base block's first DTD, so in a list in address order the base DTDs already
/// put it first.
///
/// Kinds Table 5.1 does not place (SVDs, Y420 VDB VICs, DisplayID timings, extension
/// handlers' declarations, table lookups) and modes without a source come after its
/// categories, in the list's order: this order ranks only what E-EDID ranks. Chosen, open to
/// review: with a small fixed capacity it keeps established timings before SVDs, which an
/// HDMI source may not want; it supplies its own order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EEdidOrder;

impl EEdidOrder {
    /// The mode's Table 5.1 category, 0 first.
    fn category(mode: &VideoMode) -> u8 {
        match mode.source {
            Some(ModeSource::Dtd { block: 0, .. }) => 0,
            Some(ModeSource::Dtd { .. }) => 1,
            Some(ModeSource::Cvt3Byte { .. }) => 2,
            Some(ModeSource::Standard { .. }) => 3,
            Some(ModeSource::Established { .. } | ModeSource::EstablishedIii { .. }) => 4,
            _ => 5,
        }
    }
}

impl ModeOrder for EEdidOrder {
    fn cmp(&self, a: &VideoMode, b: &VideoMode) -> Ordering {
        Self::category(a).cmp(&Self::category(b))
    }

    fn kind(&self) -> OrderKind {
        OrderKind::EEdid
    }
}

/// The declaration that says most about the timing first: a DTD, then a mode with a timing
/// (a pixel clock), then a mode with a source; the list's order within each.
///
/// The ranking piaf applied silently when it merged declarations of one mode, until 0.9.0,
/// now named and opt-in. piaf merged by its own rule (size, scan, refresh rate to the hertz
/// and frame total), which [`ExactTiming`] does not follow: it keeps apart a 59.94 Hz DTD
/// and a 60 Hz VIC, and two DTDs that differ only in their porches. So a group's
/// representative under this order is the declaration piaf kept only where the group is
/// one piaf also formed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DetailOrder;

impl DetailOrder {
    /// `false` sorts first: a DTD, a pixel clock, a source.
    fn key(mode: &VideoMode) -> (bool, bool, bool) {
        (
            !matches!(mode.source, Some(ModeSource::Dtd { .. })),
            mode.pixel_clock_khz.is_none(),
            mode.source.is_none(),
        )
    }
}

impl ModeOrder for DetailOrder {
    fn cmp(&self, a: &VideoMode, b: &VideoMode) -> Ordering {
        Self::key(a).cmp(&Self::key(b))
    }

    fn kind(&self) -> OrderKind {
        OrderKind::Detail
    }
}

/// Whether two declarations are one mode, and if not, why: the rule a list of modes is
/// grouped by.
///
/// Which declarations an implementation lists as one mode is behaviour an integrator
/// replacing a driver may depend on, so the rule is the caller's. The default,
/// [`ExactTiming`], is this crate's choice, not a driver's behaviour. A rule should be
/// symmetric; it need not be transitive (grouping takes each declaration to the first group
/// whose every member it matches).
///
/// **One method decides and explains.** [`differences`][Self::differences] is the rule:
/// `None` when the two are one mode, otherwise the reasons in the rule's own terms
/// ([`Difference`][Self::Difference]), so the explanation cannot disagree with the
/// decision. [`same`][ModeMatchExt::same] is derived from it and cannot be overridden, and
/// grouping uses `differences` alone. A consumer generic over the rule can always ask why,
/// and show the answer through its `Debug`.
///
/// **Contract:** `Some` holds at least one reason. A rule whose `Difference` is a
/// collection must not return `Some` of an empty one; [`TimingFields::non_empty`] shows
/// one way to make that hold by construction.
///
/// Closures `Fn(&VideoMode, &VideoMode) -> Option<D>` are rules, with `D` their difference:
/// `|a, b| (a.width != b.width).then_some("width")`.
pub trait ModeMatch {
    /// Why two declarations are not one mode, in this rule's own terms.
    type Difference: core::fmt::Debug;

    /// `None` when `a` and `b` declare one mode; otherwise why they do not.
    fn differences(&self, a: &VideoMode, b: &VideoMode) -> Option<Self::Difference>;

    /// Which rule this is, for a result or a trace to record. [`ExactTiming`] names itself;
    /// a caller's type returns `MatchKind::Custom(Some(name))` to be told apart from its
    /// other rules. The default, which closures get, is `Custom(None)`.
    fn kind(&self) -> MatchKind {
        MatchKind::Custom(None)
    }
}

/// Whether two declarations are one mode, derived from [`ModeMatch::differences`].
///
/// Implemented for every [`ModeMatch`] and for nothing else, so `same` always agrees with
/// `differences`.
pub trait ModeMatchExt: ModeMatch {
    /// Whether `a` and `b` declare one mode: `differences(a, b).is_none()`.
    fn same(&self, a: &VideoMode, b: &VideoMode) -> bool {
        self.differences(a, b).is_none()
    }
}

impl<M: ModeMatch + ?Sized> ModeMatchExt for M {}

impl<F, D> ModeMatch for F
where
    F: Fn(&VideoMode, &VideoMode) -> Option<D>,
    D: core::fmt::Debug,
{
    type Difference = D;

    fn differences(&self, a: &VideoMode, b: &VideoMode) -> Option<D> {
        self(a, b)
    }
}

bitflags::bitflags! {
    /// The fields on which [`ExactTiming`] finds two declarations apart: its
    /// [`Difference`][ModeMatch::Difference].
    ///
    /// Each flag is a compared [`VideoMode`] field. Between two declarations with a timing a
    /// set flag means the field differs; with a declaration without a timing on one side
    /// only `WIDTH`, `HEIGHT`, `SCAN` and `REFRESH_RATE` are compared, the rate to the
    /// hertz. The values are the modes' own.
    ///
    /// A `u32`, so a field added to `VideoMode` and compared gets a flag of its own without
    /// changing the type: sixteen bits are in use.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct TimingFields: u32 {
        /// [`VideoMode::width`].
        const WIDTH = 1 << 0;
        /// [`VideoMode::height`].
        const HEIGHT = 1 << 1;
        /// [`VideoMode::scan`]: progressive against interlaced, or two known field rules.
        const SCAN = 1 << 2;
        /// [`VideoMode::refresh_rate`]: exactly, or to the hertz without a timing.
        const REFRESH_RATE = 1 << 3;
        /// [`VideoMode::h_front_porch`].
        const H_FRONT_PORCH = 1 << 4;
        /// [`VideoMode::h_sync_width`].
        const H_SYNC_WIDTH = 1 << 5;
        /// [`VideoMode::v_front_porch`].
        const V_FRONT_PORCH = 1 << 6;
        /// [`VideoMode::v_sync_width`].
        const V_SYNC_WIDTH = 1 << 7;
        /// [`VideoMode::h_border`].
        const H_BORDER = 1 << 8;
        /// [`VideoMode::v_border`].
        const V_BORDER = 1 << 9;
        /// [`VideoMode::h_blank`].
        const H_BLANK = 1 << 10;
        /// [`VideoMode::v_blank`].
        const V_BLANK = 1 << 11;
        /// [`VideoMode::stereo`].
        const STEREO = 1 << 12;
        /// [`VideoMode::sync`].
        const SYNC = 1 << 13;
        /// [`VideoMode::pixel_clock_khz`].
        const PIXEL_CLOCK = 1 << 14;
        /// [`VideoMode::type_ix_stereo`].
        const TYPE_IX_STEREO = 1 << 15;
    }
}

impl TimingFields {
    /// `None` for the empty set, so a rule returning it never gives `Some` with no reason.
    pub const fn non_empty(self) -> Option<Self> {
        if self.is_empty() { None } else { Some(self) }
    }
}

impl core::fmt::Display for TimingFields {
    /// The names of the fields in the set, lower case with spaces, in flag order and
    /// separated by commas (`width, height, h front porch`); `none` for the empty set.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.is_empty() {
            return f.write_str("none");
        }
        let mut first = true;
        for (name, _) in self.iter_names() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            for c in name.chars() {
                core::fmt::Write::write_char(
                    f,
                    if c == '_' {
                        ' '
                    } else {
                        c.to_ascii_lowercase()
                    },
                )?;
            }
        }
        Ok(())
    }
}

/// One mode when the timings are the same: the default rule, chosen as the least judgement.
///
/// **Two declarations with a timing** (a pixel clock) are one mode when every field that
/// describes the signal is equal: size, refresh rate (exactly: a 60 Hz VIC and a 59.94 Hz
/// DTD stay apart), scan, porches, sync widths, borders, blanking, sync, pixel clock and
/// stereo. A field one of them does not carry (an `Option` that is `None`, an interlaced
/// field rule that is [`Unknown`][crate::FieldRule::Unknown]) is not compared.
///
/// **A declaration without a timing** (a standard timing DMT does not list, an established
/// format known by size and rate, a DisplayID short timing) matches by size, scan and
/// refresh rate rounded to the nearest hertz: the one documented judgement, since it carries
/// nothing else to compare.
///
/// **Not compared**, because they record how or where a declaration was read, not the
/// signal: `source`, `dtd_border_reading`, `interlace_reading`, `cvt_algorithm`,
/// `ntsc_fractional_refresh`, and `y420` (a declaration's explicit 4:2:0 support, which a
/// group combines rather than splits by). So VIC 2 and VIC 3, one timing in two picture
/// aspects, are one mode.
///
/// Its [`differences`][ModeMatch::differences] are every compared field that differs
/// ([`TimingFields`]), not only the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ExactTiming;

impl ExactTiming {
    /// Whether two interlaced field rules, or progressive scans, agree; `Unknown` is a rule
    /// not carried.
    fn scans_agree(a: crate::Scan, b: crate::Scan) -> bool {
        use crate::{FieldRule, Scan};
        match (a, b) {
            (Scan::Progressive, Scan::Progressive) => true,
            (Scan::Interlaced(x), Scan::Interlaced(y)) => {
                x == y || x == FieldRule::Unknown || y == FieldRule::Unknown
            }
            _ => false,
        }
    }

    /// Equal when both are `Some`; `None` on either side is not compared.
    fn agree<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }

    /// The rate rounded to the nearest hertz, halves up.
    fn whole_hz(rate: crate::RefreshRate) -> u64 {
        let (numer, denom) = (u64::from(rate.numer()), u64::from(rate.denom()));
        (numer + denom / 2) / denom
    }
}

impl ModeMatch for ExactTiming {
    type Difference = TimingFields;

    fn differences(&self, a: &VideoMode, b: &VideoMode) -> Option<TimingFields> {
        // Every field, by name and without `..`: a field added to `VideoMode` does not
        // compile here until it is placed among the compared or the not compared.
        let VideoMode {
            width,
            height,
            refresh_rate,
            scan,
            h_front_porch,
            h_sync_width,
            h_blank,
            v_front_porch,
            v_sync_width,
            h_border,
            v_border,
            v_blank,
            dtd_border_reading: _,
            interlace_reading: _,
            stereo,
            sync,
            pixel_clock_khz,
            source: _,
            cvt_algorithm: _,
            y420: _,
            ntsc_fractional_refresh: _,
            type_ix_stereo,
            // Not compared: VICs 2 and 3 are one mode, told apart by this field alone.
            picture_aspect: _,
        } = a;

        let mut apart = TimingFields::empty();
        apart.set(TimingFields::WIDTH, *width != b.width);
        apart.set(TimingFields::HEIGHT, *height != b.height);
        apart.set(TimingFields::SCAN, !Self::scans_agree(*scan, b.scan));

        if pixel_clock_khz.is_none() || b.pixel_clock_khz.is_none() {
            // Without a timing on one side: size, scan and the rate to the hertz.
            let rate_apart = match (refresh_rate, b.refresh_rate) {
                (Some(x), Some(y)) => Self::whole_hz(*x) != Self::whole_hz(y),
                _ => false,
            };
            apart.set(TimingFields::REFRESH_RATE, rate_apart);
            return apart.non_empty();
        }

        let fields = [
            (
                TimingFields::REFRESH_RATE,
                Self::agree(*refresh_rate, b.refresh_rate),
            ),
            (
                TimingFields::H_FRONT_PORCH,
                *h_front_porch == b.h_front_porch,
            ),
            (TimingFields::H_SYNC_WIDTH, *h_sync_width == b.h_sync_width),
            (
                TimingFields::V_FRONT_PORCH,
                *v_front_porch == b.v_front_porch,
            ),
            (TimingFields::V_SYNC_WIDTH, *v_sync_width == b.v_sync_width),
            (TimingFields::H_BORDER, *h_border == b.h_border),
            (TimingFields::V_BORDER, *v_border == b.v_border),
            (TimingFields::H_BLANK, Self::agree(*h_blank, b.h_blank)),
            (TimingFields::V_BLANK, Self::agree(*v_blank, b.v_blank)),
            (TimingFields::STEREO, *stereo == b.stereo),
            (TimingFields::SYNC, Self::agree(*sync, b.sync)),
            (
                TimingFields::PIXEL_CLOCK,
                Self::agree(*pixel_clock_khz, b.pixel_clock_khz),
            ),
            (
                TimingFields::TYPE_IX_STEREO,
                Self::agree(*type_ix_stereo, b.type_ix_stereo),
            ),
        ];
        for (flag, agrees) in fields {
            apart.set(flag, !agrees);
        }
        apart.non_empty()
    }

    fn kind(&self) -> MatchKind {
        MatchKind::ExactTiming
    }
}

/// One entry of a grouping's table: storage the caller owns, its contents private.
///
/// [`group_modes`] records each declaration's group in one slot, so it needs as many slots
/// as declarations: `[GroupSlot::EMPTY; N]`, `vec![GroupSlot::EMPTY; n]`, a
/// `&mut [GroupSlot]`, or slots kept in a caller's own entries ([`GroupStorage`]). What a
/// slot holds is not part of the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroupSlot(u16);

impl GroupSlot {
    /// An unused slot, to fill storage with.
    pub const EMPTY: Self = Self(u16::MAX);

    /// The most declarations one grouping can hold, whatever the storage's length.
    pub const MAX_CAPACITY: usize = u16::MAX as usize;

    /// Whether the declaration at `position` leads its group.
    fn leads(self, position: usize) -> bool {
        usize::from(self.0) == position
    }
}

impl Default for GroupSlot {
    fn default() -> Self {
        Self::EMPTY
    }
}

/// The storage of a grouping: one [`GroupSlot`] for each declaration.
///
/// Every type that is `AsRef<[GroupSlot]>` and `AsMut<[GroupSlot]>` is storage already:
/// arrays, `Vec`s, slices, `&mut` to them and others. Implement it to keep each slot in an
/// entry that holds more, such as something looked up once for each declaration.
///
/// [`group_modes`] takes its storage by value, and `&mut` to your own implementation is not
/// storage: to lend entries, implement this for a type that holds the `&mut`, as below.
/// [`slot`][Self::slot] must give back what [`set_slot`][Self::set_slot] last stored at that
/// position: storage that does not gives wrong groups.
///
/// ```
/// use display_types::{ExactTiming, GroupSlot, GroupStorage, VideoMode, group_modes};
///
/// #[derive(Clone, Copy)]
/// struct Entry {
///     group: GroupSlot,
///     preferred: bool,
/// }
///
/// struct Entries<'a>(&'a mut [Entry]);
///
/// impl GroupStorage for Entries<'_> {
///     fn slot_count(&self) -> usize {
///         self.0.len()
///     }
///     fn slot(&self, position: usize) -> GroupSlot {
///         self.0[position].group
///     }
///     fn set_slot(&mut self, position: usize, slot: GroupSlot) {
///         self.0[position].group = slot;
///     }
/// }
///
/// let mode = VideoMode::new(1920, 1080, 60u32, false);
/// let list = [mode.clone(), mode];
/// let mut entries = [Entry { group: GroupSlot::EMPTY, preferred: false }; 2];
/// entries[1].preferred = true;
/// let groups = group_modes(&list, &ExactTiming, Entries(&mut entries));
/// assert_eq!(groups.len(), 1);
/// drop(groups);
/// assert!(entries[1].preferred);
/// ```
pub trait GroupStorage {
    /// The number of slots, one for each declaration it can group: for a `Vec`, its length,
    /// not its capacity.
    fn slot_count(&self) -> usize;

    /// The slot at `position`, which is below [`slot_count`][Self::slot_count].
    fn slot(&self, position: usize) -> GroupSlot;

    /// Stores `slot` at `position`, which is below [`slot_count`][Self::slot_count].
    fn set_slot(&mut self, position: usize, slot: GroupSlot);
}

impl<S: AsRef<[GroupSlot]> + AsMut<[GroupSlot]> + ?Sized> GroupStorage for S {
    fn slot_count(&self) -> usize {
        self.as_ref().len()
    }

    fn slot(&self, position: usize) -> GroupSlot {
        self.as_ref()[position]
    }

    fn set_slot(&mut self, position: usize, slot: GroupSlot) {
        self.as_mut()[position] = slot;
    }
}

/// Groups a list of declarations by a [`ModeMatch`], in one pass, without allocating.
///
/// **The grouping rule:** each declaration, in the list's order, joins the first group all
/// of whose members it matches, and starts a group, which it leads, when there is none.
/// Each declaration is in exactly one group, deterministically, and every two members of a
/// group match. The rule need not be transitive: a declaration that matches two others
/// which differ (one without a timing, two timings) does not bring them into one group, it
/// goes with the first. The groups therefore follow the list's order, and a list kept by
/// another [`ModeOrder`] can group differently.
///
/// `modes` is walked again for each group's members, so it must be cloneable (a slice's
/// iterator, piaf's `iter_modes()`). `storage` holds one [`GroupSlot`] per declaration.
/// **When the list is longer than the storage** the first [`slot_count`][GroupStorage::slot_count]
/// declarations are
/// grouped and the rest counted by [`ModeGroups::ungrouped`]: the groups are then exactly
/// those of the whole list restricted to that prefix (the grouping rule looks only back),
/// so they are incomplete but never wrong. At most one comparison for each pair of
/// declarations.
///
/// Storage that is lent (`&mut slots[..]`) keeps the grouping after the result is dropped, and
/// [`ModeGroups::from_filled`] reads it again without the rule.
///
/// ```
/// use display_types::{DetailOrder, ExactTiming, GroupSlot, VideoMode, group_modes};
/// use display_types::cea861::vic_to_mode;
///
/// let list = [
///     vic_to_mode(16).unwrap(),
///     VideoMode::new(1920, 1080, 60u32, false), // the same mode, known by size and rate
///     vic_to_mode(4).unwrap(),
/// ];
/// let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 8]);
/// assert_eq!((groups.len(), groups.ungrouped()), (2, 0));
/// for group in &groups {
///     let shown = group.representative(&DetailOrder);
///     assert!(shown.pixel_clock_khz.is_some()); // the timed declaration, not the size-only one
/// }
/// ```
pub fn group_modes<'a, I, M, S>(modes: I, rule: &M, mut storage: S) -> ModeGroups<I::IntoIter, S>
where
    I: IntoIterator<Item = &'a VideoMode>,
    I::IntoIter: Clone,
    M: ModeMatch + ?Sized,
    S: GroupStorage,
{
    let modes = modes.into_iter();
    let capacity = storage.slot_count().min(GroupSlot::MAX_CAPACITY);
    let (mut grouped, mut ungrouped) = (0, 0);
    for (i, mode) in modes.clone().enumerate() {
        if i >= capacity {
            ungrouped += 1;
            continue;
        }
        // The first earlier group all of whose members `mode` matches, else its own.
        let earlier = modes.clone().take(i).enumerate();
        // The leader is tried first, so only a group whose leader matches is walked.
        let leader = earlier
            .clone()
            .find(|&(j, first)| {
                storage.slot(j).leads(j)
                    && rule.same(first, mode)
                    && earlier
                        .clone()
                        .skip(j + 1)
                        .filter(|&(k, _)| usize::from(storage.slot(k).0) == j)
                        .all(|(_, member)| rule.same(member, mode))
            })
            .map_or(i, |(j, _)| j);
        // `leader <= i < capacity <= u16::MAX`, so it fits and is never `EMPTY`.
        storage.set_slot(i, GroupSlot(leader as u16));
        grouped += 1;
    }
    ModeGroups {
        modes,
        storage,
        grouped,
        ungrouped,
        rule: rule.kind(),
    }
}

/// A list of declarations grouped by [`group_modes`]: its groups, by [`iter`][Self::iter].
/// [`from_filled`][Self::from_filled] reads one back from the storage.
///
/// Why two declarations are in different groups is the rule's to say, on the fly: a later
/// group's leader differs from at least one earlier member of every earlier group, so the
/// rule's [`differences`][ModeMatch::differences] against that member say why it starts a
/// group of its own. Nothing is stored for it.
#[derive(Debug, Clone)]
pub struct ModeGroups<I, S> {
    modes: I,
    storage: S,
    grouped: usize,
    ungrouped: usize,
    rule: MatchKind,
}

impl<'a, I, S> ModeGroups<I, S>
where
    I: Iterator<Item = &'a VideoMode> + Clone,
    S: GroupStorage,
{
    /// The groups [`group_modes`] left in `storage`, read back without grouping again.
    ///
    /// Given the list it grouped, the storage it filled and its rule's
    /// [`kind`][ModeMatch::kind], the result is what it returned, [`rule`][Self::rule]
    /// included. Nothing is compared, and `kind` is recorded as given.
    ///
    /// The declarations grouped are the leading run of slots that are not
    /// [`GroupSlot::EMPTY`], within the list and [`GroupSlot::MAX_CAPACITY`]; the rest of the
    /// list is counted by [`ungrouped`][Self::ungrouped]. So slots never filled group nothing.
    ///
    /// Slots filled for another list, or changed since, give wrong groups, in which a
    /// declaration can be in none, and never a panic.
    ///
    /// ```
    /// use display_types::{ExactTiming, GroupSlot, ModeGroups, ModeMatch, VideoMode, group_modes};
    ///
    /// let mode = VideoMode::new(1920, 1080, 60u32, false);
    /// let list = [mode.clone(), mode];
    /// let mut slots = [GroupSlot::EMPTY; 8];
    /// group_modes(&list, &ExactTiming, &mut slots[..]);
    ///
    /// let groups = ModeGroups::from_filled(&list, slots, ExactTiming.kind());
    /// assert_eq!((groups.len(), groups.grouped()), (1, 2));
    /// ```
    pub fn from_filled<L>(modes: L, storage: S, kind: MatchKind) -> Self
    where
        L: IntoIterator<Item = &'a VideoMode, IntoIter = I>,
    {
        let modes = modes.into_iter();
        let capacity = storage.slot_count().min(GroupSlot::MAX_CAPACITY);
        let grouped = modes
            .clone()
            .take(capacity)
            .enumerate()
            .take_while(|&(i, _)| storage.slot(i) != GroupSlot::EMPTY)
            .count();
        let ungrouped = modes.clone().skip(grouped).count();
        Self {
            modes,
            storage,
            grouped,
            ungrouped,
            rule: kind,
        }
    }

    /// The groups, in the order of their leaders in the list.
    pub fn iter(&self) -> Groups<'_, I, S> {
        Groups {
            positions: self.modes.clone().take(self.grouped).enumerate(),
            modes: self.modes.clone(),
            storage: &self.storage,
            grouped: self.grouped,
        }
    }

    /// The number of groups.
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Whether there are no groups: an empty list, storage of length 0, or slots never
    /// filled ([`from_filled`][Self::from_filled]).
    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    /// The number of declarations grouped.
    pub fn grouped(&self) -> usize {
        self.grouped
    }

    /// The number of declarations the storage had no slot for, at the end of the list; 0
    /// when it held them all.
    pub fn ungrouped(&self) -> usize {
        self.ungrouped
    }

    /// The rule the list was grouped by.
    pub fn rule(&self) -> MatchKind {
        self.rule
    }
}

impl<'g, 'a, I, S> IntoIterator for &'g ModeGroups<I, S>
where
    I: Iterator<Item = &'a VideoMode> + Clone,
    S: GroupStorage,
{
    type Item = ModeGroup<'g, 'a, I, S>;
    type IntoIter = Groups<'g, I, S>;

    fn into_iter(self) -> Groups<'g, I, S> {
        self.iter()
    }
}

/// The groups of a [`ModeGroups`], in the order of their leaders.
pub struct Groups<'g, I, S> {
    positions: core::iter::Enumerate<core::iter::Take<I>>,
    modes: I,
    storage: &'g S,
    grouped: usize,
}

// Written out, as deriving would ask the borrowed storage to be `Clone` and `Debug` too.
impl<I: Clone, S> Clone for Groups<'_, I, S> {
    fn clone(&self) -> Self {
        Self {
            positions: self.positions.clone(),
            modes: self.modes.clone(),
            storage: self.storage,
            grouped: self.grouped,
        }
    }
}

impl<I: fmt::Debug, S: GroupStorage> fmt::Debug for Groups<'_, I, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Groups")
            .field("positions", &self.positions)
            .field("modes", &self.modes)
            .field("slots", &Slots(self.storage, self.grouped))
            .finish()
    }
}

/// The slots a grouping filled, for `Debug`.
struct Slots<'g, S>(&'g S, usize);

impl<S: GroupStorage> fmt::Debug for Slots<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries((0..self.1).map(|position| self.0.slot(position)))
            .finish()
    }
}

impl<'g, 'a, I, S> Iterator for Groups<'g, I, S>
where
    I: Iterator<Item = &'a VideoMode> + Clone,
    S: GroupStorage,
{
    type Item = ModeGroup<'g, 'a, I, S>;

    fn next(&mut self) -> Option<Self::Item> {
        let storage = self.storage;
        let (position, leader) = self.positions.find(|&(i, _)| storage.slot(i).leads(i))?;
        Some(ModeGroup {
            modes: self.modes.clone(),
            storage,
            grouped: self.grouped,
            position,
            leader,
        })
    }
}

/// One group: a leader and the declarations that joined it.
pub struct ModeGroup<'g, 'a, I, S> {
    modes: I,
    storage: &'g S,
    grouped: usize,
    position: usize,
    leader: &'a VideoMode,
}

impl<I: Clone, S> Clone for ModeGroup<'_, '_, I, S> {
    fn clone(&self) -> Self {
        Self {
            modes: self.modes.clone(),
            storage: self.storage,
            grouped: self.grouped,
            position: self.position,
            leader: self.leader,
        }
    }
}

impl<I: fmt::Debug, S: GroupStorage> fmt::Debug for ModeGroup<'_, '_, I, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModeGroup")
            .field("modes", &self.modes)
            .field("slots", &Slots(self.storage, self.grouped))
            .field("position", &self.position)
            .field("leader", &self.leader)
            .finish()
    }
}

impl<'a, I, S> ModeGroup<'_, 'a, I, S>
where
    I: Iterator<Item = &'a VideoMode> + Clone,
    S: GroupStorage,
{
    /// The declaration that started the group: its first member in the list.
    pub fn leader(&self) -> &'a VideoMode {
        self.leader
    }

    /// The leader's position in the list, counting from 0.
    pub fn position(&self) -> usize {
        self.position
    }

    /// The members, the leader first, in the list's order.
    pub fn members(&self) -> impl Iterator<Item = &'a VideoMode> + Clone {
        let (storage, leader) = (self.storage, self.position);
        // A shared reference, so the closure is `Clone` whatever the storage is.
        self.modes
            .clone()
            .take(self.grouped)
            .enumerate()
            .skip(leader)
            .filter(move |&(i, _)| usize::from(storage.slot(i).0) == leader)
            .map(|(_, mode)| mode)
    }

    /// The number of members, at least 1.
    pub fn len(&self) -> usize {
        self.members().count()
    }

    /// Always `false`: a group has its leader. For symmetry with [`len`][Self::len].
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The member that represents the group under `order`: the first one it ranks first,
    /// so under [`ListOrder`] the leader. A caller passing the result on records
    /// `order.kind()` with it.
    pub fn representative<O: ModeOrder + ?Sized>(&self, order: &O) -> &'a VideoMode {
        self.members().fold(self.leader, |best, mode| {
            if order.cmp(mode, best) == Ordering::Less {
                mode
            } else {
                best
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode_source::{
        CvtRate, DescriptorPlace, DisplayIdContainer, DisplayIdTiming, DmtId, DtdArea,
        EstablishedIiiTiming, EstablishedTiming, TimingCode, Vic,
    };

    /// Storage in entries that hold more than their slot.
    struct Entries<const N: usize>([(u8, GroupSlot); N]);

    impl<const N: usize> GroupStorage for Entries<N> {
        fn slot_count(&self) -> usize {
            N
        }
        fn slot(&self, position: usize) -> GroupSlot {
            self.0[position].1
        }
        fn set_slot(&mut self, position: usize, slot: GroupSlot) {
            self.0[position].1 = slot;
        }
    }

    /// Each declaration's group, as the position of its leader.
    fn leaders<'a, S: GroupStorage>(
        groups: &ModeGroups<core::slice::Iter<'a, VideoMode>, S>,
        list: &'a [VideoMode],
    ) -> [usize; 6] {
        let mut leaders = [usize::MAX; 6];
        for group in groups {
            for member in group.members() {
                let position = list.iter().position(|mode| core::ptr::eq(mode, member));
                leaders[position.unwrap()] = group.position();
            }
        }
        leaders
    }

    #[test]
    fn a_callers_own_storage_groups_as_slots_do() {
        let large = VideoMode::new(1920, 1080, 60u32, false);
        let small = VideoMode::new(1280, 720, 60u32, false);
        let list = [
            large.clone(),
            small.clone(),
            large.clone(),
            small.clone(),
            large,
            small,
        ];
        let slots = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 6]);
        let entries = group_modes(&list, &ExactTiming, Entries([(7, GroupSlot::EMPTY); 6]));
        assert_eq!(leaders(&slots, &list), [0, 1, 0, 1, 0, 1]);
        assert_eq!(leaders(&entries, &list), [0, 1, 0, 1, 0, 1]);
        assert_eq!((entries.len(), entries.ungrouped()), (2, 0));

        // A shorter storage groups the first declarations and counts the rest.
        let short = group_modes(&list, &ExactTiming, Entries([(7, GroupSlot::EMPTY); 4]));
        assert_eq!((short.grouped(), short.ungrouped()), (4, 2));
        assert_eq!(leaders(&short, &list)[..4], [0, 1, 0, 1]);
    }

    #[test]
    fn each_pair_of_declarations_is_compared_at_most_once() {
        let mode = VideoMode::new(1920, 1080, 60u32, false);
        let list = [mode.clone(), mode.clone(), mode.clone(), mode];
        let compared = core::cell::Cell::new(0);
        let rule = |_: &VideoMode, _: &VideoMode| {
            compared.set(compared.get() + 1);
            None::<()>
        };
        let groups = group_modes(&list, &rule, [GroupSlot::EMPTY; 4]);
        assert_eq!(groups.len(), 1);
        // Four declarations of one group make six pairs.
        assert_eq!(compared.get(), 6);
    }

    #[test]
    fn the_iterators_show_the_slots_and_can_be_cloned() {
        extern crate std;
        let mode = VideoMode::new(1920, 1080, 60u32, false);
        let list = [mode.clone(), mode];
        // Entries are neither `Debug` nor `Clone`, and nothing asks them to be.
        let groups = group_modes(&list, &ExactTiming, Entries([(7, GroupSlot::EMPTY); 3]));
        let mut iter = groups.iter();
        let shown = std::format!("{iter:?}");
        assert!(
            shown.contains("slots: [GroupSlot(0), GroupSlot(0)]"),
            "{shown}"
        );
        let mut again = iter.clone();
        let group = iter.next().unwrap();
        assert_eq!(again.next().unwrap().position(), group.position());
        let shown = std::format!("{:?}", group.clone());
        assert!(
            shown.contains("slots: [GroupSlot(0), GroupSlot(0)]"),
            "{shown}"
        );
        assert!(shown.contains("position: 0"), "{shown}");
        assert_eq!(group.clone().len(), 2);
    }

    fn mode(source: Option<ModeSource>) -> VideoMode {
        let mode = VideoMode::new(1920, 1080, 60u32, false);
        match source {
            Some(source) => mode.with_source(source),
            None => mode,
        }
    }

    fn dtd(block: u8, area: DtdArea, index: u8) -> VideoMode {
        mode(Some(ModeSource::Dtd { block, area, index })).with_pixel_clock(148_500)
    }

    /// The positions of `modes` sorted stably by `order`, as a list kept by it is.
    fn sorted<const N: usize>(order: &impl ModeOrder, modes: &[VideoMode; N]) -> [usize; N] {
        let mut positions: [usize; N] = core::array::from_fn(|i| i);
        positions.sort_by(|&a, &b| order.cmp(&modes[a], &modes[b]));
        positions
    }

    /// Ten declarations in address order: base block, then a CTA block (1) and a VTB-EXT
    /// block (2).
    fn in_address_order() -> [VideoMode; 10] {
        [
            mode(Some(ModeSource::Established {
                timing: EstablishedTiming::M640x480At60,
            })),
            mode(Some(ModeSource::Standard {
                place: None,
                index: 0,
                dmt_id: Some(DmtId::new(0x52)),
            })),
            dtd(0, DtdArea::Descriptors, 0),
            mode(Some(ModeSource::EstablishedIii {
                slot: 1,
                timing: EstablishedIiiTiming::M1280x768At60,
            })),
            mode(Some(ModeSource::Cvt3Byte {
                place: DescriptorPlace::Descriptor { slot: 2 },
                index: 0,
                rate: CvtRate::At60,
            })),
            dtd(0, DtdArea::Descriptors, 1),
            mode(Some(ModeSource::Svd {
                block: 1,
                index: 0,
                vic: Vic::new(16),
            })),
            dtd(1, DtdArea::Descriptors, 0),
            dtd(2, DtdArea::VtbExt, 0),
            mode(Some(ModeSource::DisplayId {
                block: 3,
                container: DisplayIdContainer::Section,
                timing: DisplayIdTiming::TypeVIII,
                index: 0,
                code: Some(TimingCode::Vic(Vic::new(16))),
            })),
        ]
    }

    #[test]
    fn list_order_keeps_the_list_order() {
        assert_eq!(
            sorted(&ListOrder, &in_address_order()),
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
    }

    #[test]
    fn eedid_order_follows_table_5_1() {
        // Base DTDs (2, 5), extension DTDs (7, 8), CVT (4), standard (1), established I-III
        // (0, 3), the rest (6, 9); address order within each.
        assert_eq!(
            sorted(&EEdidOrder, &in_address_order()),
            [2, 5, 7, 8, 4, 1, 0, 3, 6, 9]
        );
    }

    /// Table 5.1 ranks base-block DTDs before extension DTDs whatever the list's order: a
    /// list with an extension DTD first (not in address order) still sorts the base DTD
    /// first, so the two are separate categories.
    #[test]
    fn eedid_order_ranks_base_dtds_before_extension_dtds() {
        let list = [
            dtd(1, DtdArea::Descriptors, 0),
            dtd(2, DtdArea::VtbExt, 0),
            dtd(0, DtdArea::Descriptors, 0),
        ];
        assert_eq!(sorted(&EEdidOrder, &list), [2, 0, 1]);
    }

    #[test]
    fn detail_order_puts_dtds_then_timings_then_sources_first() {
        let [established, _, base_dtd, ..] = in_address_order();
        let list = [
            mode(None),
            established.clone(),
            mode(None).with_pixel_clock(148_500),
            mode(Some(ModeSource::Table(TimingCode::Vic(Vic::new(16))))).with_pixel_clock(148_500),
            base_dtd,
            mode(None),
            established,
            dtd(1, DtdArea::Descriptors, 0),
        ];
        // DTDs (4, 7), then a timing with a source (3) before one without (2), then a source
        // without a timing (1, 6), then neither (0, 5).
        assert_eq!(sorted(&DetailOrder, &list), [4, 7, 3, 2, 1, 6, 0, 5]);
    }

    #[test]
    fn sort_modes_derives_an_order_from_an_address_ordered_list() {
        let m = in_address_order();
        let mut modes = m.clone();
        sort_modes(&mut modes, &EEdidOrder);
        assert_eq!(modes, [2, 5, 7, 8, 4, 1, 0, 3, 6, 9].map(|i| m[i].clone()));
        // Sorting again changes nothing, and `ListOrder` moves nothing.
        let once = modes.clone();
        sort_modes(&mut modes, &EEdidOrder);
        assert_eq!(modes, once);
        sort_modes(&mut modes, &ListOrder);
        assert_eq!(modes, once);
    }

    #[test]
    fn sort_modes_takes_an_order_chosen_at_run_time() {
        let m = in_address_order();
        let mut by_static = m.clone();
        sort_modes(&mut by_static, &DetailOrder);
        let chosen: &dyn ModeOrder = if m.len() > 1 {
            &DetailOrder
        } else {
            &ListOrder
        };
        let mut by_dyn = m.clone();
        sort_modes(&mut by_dyn, chosen);
        assert_eq!(by_dyn, by_static);
    }

    #[test]
    fn sort_modes_takes_empty_and_single_lists() {
        sort_modes(&mut [], &EEdidOrder);
        let mut one = [dtd(0, DtdArea::Descriptors, 0)];
        sort_modes(&mut one, &EEdidOrder);
        assert_eq!(one, [dtd(0, DtdArea::Descriptors, 0)]);
    }

    #[test]
    fn sort_modes_survives_an_inconsistent_order() {
        let m = in_address_order();
        // Not an order at all: "a after b" for every pair, both ways round.
        let always_greater = |_: &VideoMode, _: &VideoMode| Ordering::Greater;
        // Cyclic, by block modulo 3: 0 before 1, 1 before 2, and 2 before 0 (blocks 0 to 3
        // in the list, so the cycle is there).
        let cyclic = |a: &VideoMode, b: &VideoMode| {
            let key = |v: &VideoMode| v.source.and_then(|s| s.block()).unwrap_or(0) % 3;
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                Ordering::Equal
            } else if (ka + 1) % 3 == kb {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        };
        let mut first = m.clone();
        sort_modes(&mut first, &always_greater);
        let mut second = m.clone();
        sort_modes(&mut second, &always_greater);
        assert_eq!(first, second, "deterministic");
        // A permutation: every mode is still there once (they are all distinct).
        assert!(
            m.iter()
                .all(|x| first.iter().filter(|y| *y == x).count() == 1)
        );

        let mut cyc = m.clone();
        sort_modes(&mut cyc, &cyclic);
        assert!(
            m.iter()
                .all(|x| cyc.iter().filter(|y| *y == x).count() == 1)
        );
    }

    fn vic(n: u8) -> VideoMode {
        crate::cea861::vic_to_mode(n).unwrap()
    }

    /// VIC 16's timing as a DTD declares it: the same signal, another source.
    fn vic16_dtd() -> VideoMode {
        let mut m = vic(16);
        m.source = Some(ModeSource::Dtd {
            block: 0,
            area: DtdArea::Descriptors,
            index: 0,
        });
        m
    }

    #[test]
    fn exact_timing_matches_one_timing_from_two_places() {
        assert!(ExactTiming.same(&vic(16), &vic16_dtd()));
        // One timing in two picture aspects.
        assert!(ExactTiming.same(&vic(2), &vic(3)));
        assert!(!ExactTiming.same(&vic(16), &vic(4)));
    }

    #[test]
    fn exact_timing_keeps_apart_what_differs_in_the_signal() {
        let mut ntsc = vic16_dtd();
        ntsc.refresh_rate = Some(crate::RefreshRate::fractional(60_000, 1001));
        ntsc.pixel_clock_khz = Some(148_352);
        assert!(!ExactTiming.same(&vic(16), &ntsc), "60 Hz and 59.94 Hz");

        let mut porch = vic16_dtd();
        porch.h_front_porch += 1;
        assert!(!ExactTiming.same(&vic(16), &porch), "a front porch");

        let mut border = vic16_dtd();
        border.h_border = 2;
        assert!(!ExactTiming.same(&vic(16), &border), "a border");

        let mut stereo = vic16_dtd();
        stereo.stereo = crate::StereoMode::FieldSequentialRightFirst;
        assert!(!ExactTiming.same(&vic(16), &stereo), "stereo");
    }

    #[test]
    fn exact_timing_ignores_how_and_where_a_declaration_was_read() {
        let mut other = vic16_dtd();
        other.y420 = true;
        other.ntsc_fractional_refresh = true;
        other.cvt_algorithm = Some(crate::CvtAlgorithm::CvtRb);
        other.source = None;
        other.picture_aspect = Some(crate::PictureAspect::R64_27);
        assert!(ExactTiming.same(&vic(16), &other));
        // A field one side does not carry is not compared.
        let mut no_blank = vic16_dtd();
        no_blank.h_blank = None;
        no_blank.sync = None;
        assert!(ExactTiming.same(&vic(16), &no_blank));
    }

    #[test]
    fn exact_timing_matches_a_declaration_without_a_timing_by_size_scan_and_hertz() {
        let size_only = VideoMode::new(1920, 1080, 60u32, false);
        assert!(ExactTiming.same(&size_only, &vic(16)));
        assert!(ExactTiming.same(&vic(16), &size_only), "symmetric");
        // 59.94 Hz rounds to 60: the documented judgement at the edge.
        let mut ntsc = vic16_dtd();
        ntsc.refresh_rate = Some(crate::RefreshRate::fractional(60_000, 1001));
        ntsc.pixel_clock_khz = Some(148_352);
        assert!(ExactTiming.same(&size_only, &ntsc));
        assert!(!ExactTiming.same(&VideoMode::new(1920, 1080, 50u32, false), &vic(16)));
        assert!(!ExactTiming.same(&VideoMode::new(1920, 1200, 60u32, false), &vic(16)));
        assert!(!ExactTiming.same(&VideoMode::new(1920, 1080, 60u32, true), &vic(16)));
    }

    #[test]
    fn exact_timing_takes_an_unknown_field_rule_as_not_carried() {
        use crate::{FieldRule, Scan};
        let interlaced =
            |rule| VideoMode::new(1920, 1080, 60u32, false).with_scan(Scan::Interlaced(rule));
        assert!(ExactTiming.same(
            &interlaced(FieldRule::Unknown),
            &interlaced(FieldRule::SecondFieldLonger)
        ));
        assert!(!ExactTiming.same(
            &interlaced(FieldRule::FieldsEqual),
            &interlaced(FieldRule::SecondFieldLonger)
        ));
        // VIC 5 (1080i60) against itself from a DTD.
        let mut dtd = vic(5);
        dtd.source = None;
        assert!(ExactTiming.same(&vic(5), &dtd));
        assert!(!ExactTiming.same(&vic(5), &vic(16)));
    }

    #[test]
    fn policy_names_take_1_to_16_printable_ascii_characters() {
        const NAME: PolicyName = PolicyName::new("hdmi-first");
        assert_eq!(NAME.as_str(), "hdmi-first");
        extern crate std;
        assert_eq!(std::format!("{NAME}"), "hdmi-first");
        assert_eq!(std::format!("{NAME:?}"), "\"hdmi-first\"");
        assert_eq!(
            PolicyName::try_new("0123456789abcdef").map(|n| n.as_str().len()),
            Some(16)
        );
        for bad in ["", "0123456789abcdefg", "tab\there", "café"] {
            assert_eq!(PolicyName::try_new(bad), None, "{bad:?}");
        }
    }

    #[test]
    #[should_panic(expected = "1 to 16 printable ASCII")]
    fn policy_name_new_panics_at_run_time_on_a_bad_name() {
        let long = core::hint::black_box("0123456789abcdefg");
        let _ = PolicyName::new(long);
    }

    #[cfg(any(feature = "alloc", feature = "std"))]
    #[test]
    fn display_capabilities_group_every_declaration() {
        use crate::DisplayCapabilities;
        use crate::cea861::vic_to_mode;
        let mut caps = DisplayCapabilities::default();
        caps.set_modes(crate::prelude::Vec::from([
            vic_to_mode(16).unwrap(),
            VideoMode::new(1920, 1080, 60u32, false), // VIC 16 known by size and rate
            vic_to_mode(4).unwrap(),
            vic_to_mode(16).unwrap(), // VIC 16 again
        ]));
        let groups = caps.mode_groups(&ExactTiming);
        assert_eq!(
            (groups.len(), groups.grouped(), groups.ungrouped()),
            (2, 4, 0)
        );
        let first = groups.iter().next().unwrap();
        assert_eq!(first.len(), 3);
        assert!(first.representative(&DetailOrder).pixel_clock_khz.is_some());

        // Storage for every declaration, however many.
        caps.set_modes(
            (0..300u16)
                .map(|w| VideoMode::new(640 + w, 480, 60u32, false))
                .collect(),
        );
        let groups = caps.mode_groups(&ExactTiming);
        assert_eq!((groups.len(), groups.ungrouped()), (300, 0));
    }

    #[test]
    fn the_list_order_is_the_default_kind() {
        assert_eq!(OrderKind::default(), OrderKind::List);
        assert_eq!(
            crate::DisplayCapabilities::default().modes_order(),
            OrderKind::List
        );
    }

    #[test]
    fn presets_name_themselves_and_closures_are_custom() {
        assert_eq!(ListOrder.kind(), OrderKind::List);
        assert_eq!(EEdidOrder.kind(), OrderKind::EEdid);
        assert_eq!(DetailOrder.kind(), OrderKind::Detail);
        assert_eq!(ExactTiming.kind(), MatchKind::ExactTiming);
        let order = |_: &VideoMode, _: &VideoMode| Ordering::Equal;
        assert_eq!(order.kind(), OrderKind::Custom(None));
        let rule = |_: &VideoMode, _: &VideoMode| None::<()>;
        assert_eq!(rule.kind(), MatchKind::Custom(None));
    }

    #[test]
    fn a_callers_types_tell_their_policies_apart() {
        struct ByWidth;
        impl ModeOrder for ByWidth {
            fn cmp(&self, a: &VideoMode, b: &VideoMode) -> Ordering {
                b.width.cmp(&a.width)
            }
            fn kind(&self) -> OrderKind {
                OrderKind::Custom(Some(PolicyName::new("widest-first")))
            }
        }
        struct SameSize;
        impl ModeMatch for SameSize {
            type Difference = ((u16, u16), (u16, u16));
            fn differences(&self, a: &VideoMode, b: &VideoMode) -> Option<Self::Difference> {
                let (x, y) = ((a.width, a.height), (b.width, b.height));
                (x != y).then_some((x, y))
            }
            fn kind(&self) -> MatchKind {
                MatchKind::Custom(Some(PolicyName::new("same-size")))
            }
        }
        assert_eq!(
            ByWidth.kind(),
            OrderKind::Custom(Some(PolicyName::new("widest-first")))
        );
        assert_ne!(ByWidth.kind(), OrderKind::Custom(None));
        assert_eq!(
            SameSize.kind(),
            MatchKind::Custom(Some(PolicyName::new("same-size")))
        );
        // Still usable where an order or a rule is taken.
        assert!(SameSize.same(&vic(2), &vic(3)));
        let mut modes = [vic(1), vic(16)];
        sort_modes(&mut modes, &ByWidth);
        assert_eq!(modes[0].width, 1920);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn kinds_serialize_with_the_name_as_a_string() {
        let custom = OrderKind::Custom(Some(PolicyName::new("hdmi-first")));
        let cases = [
            (custom, r#"{"Custom":"hdmi-first"}"#),
            (OrderKind::Custom(None), r#"{"Custom":null}"#),
            (OrderKind::EEdid, r#""EEdid""#),
        ];
        for (kind, json) in cases {
            assert_eq!(serde_json::to_string(&kind).unwrap(), json);
            assert_eq!(serde_json::from_str::<OrderKind>(json).unwrap(), kind);
        }
        assert_eq!(
            serde_json::to_string(&MatchKind::ExactTiming).unwrap(),
            r#""ExactTiming""#
        );
        assert!(serde_json::from_str::<PolicyName>(r#""""#).is_err());
        assert!(serde_json::from_str::<PolicyName>(r#""0123456789abcdefg""#).is_err());
    }

    #[test]
    fn closures_are_match_rules_with_their_own_difference() {
        let same_size = |a: &VideoMode, b: &VideoMode| {
            ((a.width, a.height) != (b.width, b.height)).then_some("size")
        };
        assert!(same_size.same(&vic(2), &vic(3)));
        assert_eq!(same_size.differences(&vic(16), &vic(4)), Some("size"));
    }

    /// A change to one field of a mode.
    type Change = fn(&mut VideoMode);

    /// The flag each compared field is reported by, and a change to that field alone.
    fn one_field_changes() -> [(TimingFields, Change); 16] {
        use crate::{FieldRule, RefreshRate, Scan, StereoMode};
        [
            (TimingFields::WIDTH, |m| m.width += 1),
            (TimingFields::HEIGHT, |m| m.height += 1),
            (TimingFields::SCAN, |m| {
                m.scan = Scan::Interlaced(FieldRule::FieldsEqual)
            }),
            (TimingFields::REFRESH_RATE, |m| {
                m.refresh_rate = Some(RefreshRate::fractional(60_000, 1001));
            }),
            (TimingFields::H_FRONT_PORCH, |m| m.h_front_porch += 1),
            (TimingFields::H_SYNC_WIDTH, |m| m.h_sync_width += 1),
            (TimingFields::V_FRONT_PORCH, |m| m.v_front_porch += 1),
            (TimingFields::V_SYNC_WIDTH, |m| m.v_sync_width += 1),
            (TimingFields::H_BORDER, |m| m.h_border += 1),
            (TimingFields::V_BORDER, |m| m.v_border += 1),
            (TimingFields::H_BLANK, |m| {
                m.h_blank = m.h_blank.map(|v| v + 1)
            }),
            (TimingFields::V_BLANK, |m| {
                m.v_blank = m.v_blank.map(|v| v + 1)
            }),
            (TimingFields::STEREO, |m| {
                m.stereo = StereoMode::FieldSequentialRightFirst
            }),
            (TimingFields::SYNC, |m| {
                m.sync = Some(crate::SyncDefinition::DigitalSeparate {
                    v_sync_positive: false,
                    h_sync_positive: true,
                });
            }),
            (TimingFields::PIXEL_CLOCK, |m| {
                m.pixel_clock_khz = Some(148_351)
            }),
            (TimingFields::TYPE_IX_STEREO, |m| {
                m.type_ix_stereo = Some(crate::TypeIxStereoMode::Mono);
            }),
        ]
    }

    #[test]
    fn exact_timing_reports_exactly_the_field_that_differs() {
        let base = {
            let mut m = vic16_dtd();
            // Both sides carry the optional fields, so each is compared.
            m.type_ix_stereo = Some(crate::TypeIxStereoMode::Stereo);
            m.sync = Some(crate::SyncDefinition::DigitalSeparate {
                v_sync_positive: true,
                h_sync_positive: true,
            });
            m
        };
        assert!(base.h_blank.is_some() && base.v_blank.is_some());
        for (flag, change) in one_field_changes() {
            let mut other = base.clone();
            change(&mut other);
            let expected = Some(flag);
            assert_eq!(ExactTiming.differences(&base, &other), expected, "{flag:?}");
            assert_eq!(
                ExactTiming.differences(&other, &base),
                expected,
                "{flag:?} reversed"
            );
        }
        // Every compared field has its flag, and every flag a field.
        let all = one_field_changes()
            .iter()
            .fold(TimingFields::empty(), |acc, (f, _)| acc | *f);
        assert_eq!(all, TimingFields::all());
    }

    #[test]
    fn exact_timing_reports_every_field_that_differs() {
        let mut other = vic16_dtd();
        other.h_front_porch += 1;
        other.pixel_clock_khz = Some(148_351);
        assert_eq!(
            ExactTiming.differences(&vic(16), &other),
            Some(TimingFields::H_FRONT_PORCH | TimingFields::PIXEL_CLOCK)
        );
        other.width = 1280;
        other.stereo = crate::StereoMode::FieldSequentialRightFirst;
        assert_eq!(
            ExactTiming.differences(&vic(16), &other),
            Some(
                TimingFields::WIDTH
                    | TimingFields::H_FRONT_PORCH
                    | TimingFields::PIXEL_CLOCK
                    | TimingFields::STEREO
            )
        );
    }

    #[test]
    fn exact_timing_without_a_timing_reports_size_scan_and_hertz_only() {
        let size_only = VideoMode::new(1280, 1080, 50u32, true);
        assert_eq!(
            ExactTiming.differences(&size_only, &vic(16)),
            Some(TimingFields::WIDTH | TimingFields::SCAN | TimingFields::REFRESH_RATE)
        );
    }

    #[test]
    fn exact_timing_decides_and_explains_alike_on_every_pair_of_table_modes() {
        let modes: [Option<VideoMode>; 256] =
            core::array::from_fn(|n| crate::cea861::vic_to_mode(n as u8));
        let size_only = |m: &VideoMode| {
            let mut s = VideoMode::new(m.width, m.height, 60u32, false).with_scan(m.scan);
            s.refresh_rate = m.refresh_rate;
            s
        };
        let mut pairs = 0;
        for a in modes.iter().flatten() {
            for b in modes.iter().flatten() {
                for (a, b) in [(a.clone(), b.clone()), (size_only(a), b.clone())] {
                    let d = ExactTiming.differences(&a, &b);
                    assert_eq!(ExactTiming.same(&a, &b), d.is_none());
                    assert_ne!(d, Some(TimingFields::empty()), "never Some of nothing");
                    assert_eq!(d, ExactTiming.differences(&b, &a), "symmetric");
                    pairs += 1;
                }
            }
        }
        assert!(pairs > 10_000);
    }

    /// 1080p60 known only by size, scan and rate.
    fn size_only_1080p60() -> VideoMode {
        VideoMode::new(1920, 1080, 60u32, false)
    }

    /// VIC 16's timing at 59.94 Hz, as a DTD.
    fn vic16_ntsc() -> VideoMode {
        let mut m = vic16_dtd();
        m.refresh_rate = Some(crate::RefreshRate::fractional(60_000, 1001));
        m.pixel_clock_khz = Some(148_352);
        m
    }

    /// The position of `mode` in `list`, by address.
    fn at(list: &[VideoMode], mode: &VideoMode) -> usize {
        list.iter()
            .position(|m| core::ptr::eq(m, mode))
            .expect("a member of the list")
    }

    #[test]
    fn group_modes_takes_the_first_group_that_matches_entirely() {
        let list = [
            vic16_dtd(),
            vic(4),
            vic(16),
            size_only_1080p60(),
            vic16_ntsc(),
        ];
        let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 8]);
        let mut found = [[usize::MAX; 3]; 3];
        for (g, group) in groups.iter().enumerate() {
            for (k, m) in group.members().enumerate() {
                found[g][k] = at(&list, m);
            }
        }
        let none = usize::MAX;
        // The size-only declaration matches the 59.94 Hz DTD too, but joins the group that
        // comes first; the 59.94 Hz DTD differs from that group's timings and leads its own.
        assert_eq!(found, [[0, 2, 3], [1, none, none], [4, none, none]]);
        assert_eq!(
            (groups.len(), groups.grouped(), groups.ungrouped()),
            (3, 5, 0)
        );
        assert_eq!(groups.rule(), MatchKind::ExactTiming);
        let positions = groups.iter().map(|g| g.position());
        assert!(positions.eq([0, 1, 4]));
        // Why the third group is apart from the first: the rule says, on the fly.
        assert_eq!(
            ExactTiming.differences(&list[0], &list[4]),
            Some(TimingFields::REFRESH_RATE | TimingFields::PIXEL_CLOCK)
        );
    }

    /// The size-only declaration matches both timings, which differ from each other: it
    /// does not bring them into one group.
    #[test]
    fn group_modes_keeps_timings_apart_that_one_declaration_matches() {
        let list = [size_only_1080p60(), vic16_dtd(), vic16_ntsc()];
        let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 3]);
        let lens = groups.iter().map(|g| g.len());
        assert!(
            lens.eq([2, 1]),
            "with the first timing, and the second apart"
        );
    }

    #[test]
    fn group_modes_follows_the_lists_order() {
        // The size-only declaration goes with whichever timing comes first.
        let list = [size_only_1080p60(), vic16_ntsc(), vic16_dtd()];
        let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 3]);
        let first = groups.iter().next().expect("a group");
        assert!(first.members().map(|m| at(&list, m)).eq([0, 1]));
    }

    #[test]
    fn a_groups_representative_is_its_first_member_under_an_order() {
        let list = [vic(16), size_only_1080p60(), vic16_dtd()];
        let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 3]);
        let group = groups.iter().next().expect("one group");
        assert_eq!(group.len(), 3);
        assert_eq!(at(&list, group.representative(&ListOrder)), 0);
        assert_eq!(at(&list, group.representative(&DetailOrder)), 2, "the DTD");
        assert_eq!(
            at(&list, group.representative(&EEdidOrder)),
            2,
            "a base DTD"
        );
        let fewest_details = |a: &VideoMode, b: &VideoMode| DetailOrder.cmp(a, b).reverse();
        assert_eq!(at(&list, group.representative(&fewest_details)), 1);
    }

    #[test]
    fn group_modes_groups_a_prefix_when_the_storage_is_short() {
        let list = [vic(16), vic(4), vic16_dtd(), vic(4), vic(1)];
        let groups = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 3]);
        assert_eq!((groups.grouped(), groups.ungrouped()), (3, 2));
        let lens = groups.iter().map(|g| g.len());
        assert!(
            lens.eq([2, 1]),
            "VIC 16 with its DTD, VIC 4; the rest not grouped"
        );

        let none = group_modes(&list, &ExactTiming, [GroupSlot::EMPTY; 0]);
        assert!(none.is_empty());
        assert_eq!((none.len(), none.ungrouped()), (0, 5));
        let empty: [VideoMode; 0] = [];
        assert!(group_modes(&empty, &ExactTiming, [GroupSlot::EMPTY; 4]).is_empty());
    }

    /// Storage longer than `GroupSlot::MAX_CAPACITY` groups no more than that many: one
    /// declaration past it is counted as ungrouped, though a slot is free for it.
    #[test]
    fn group_modes_groups_at_most_max_capacity() {
        const N: usize = GroupSlot::MAX_CAPACITY + 1;
        let one = vic(16);
        // Every declaration matches the first, so each finds its leader at once.
        let same = |_: &VideoMode, _: &VideoMode| None::<()>;
        let groups = group_modes(core::iter::repeat_n(&one, N), &same, [GroupSlot::EMPTY; N]);
        assert_eq!(
            (groups.len(), groups.grouped(), groups.ungrouped()),
            (1, GroupSlot::MAX_CAPACITY, 1)
        );
    }

    #[test]
    fn group_modes_takes_any_storage() {
        let list = [vic(16), vic16_dtd(), vic(4)];
        let mut slots = [GroupSlot::default(); 3];
        let borrowed = group_modes(list.iter(), &ExactTiming, &mut slots[..]);
        assert_eq!(borrowed.len(), 2);
        #[cfg(feature = "alloc")]
        {
            let owned = group_modes(&list, &ExactTiming, alloc::vec![GroupSlot::EMPTY; 3]);
            assert_eq!(owned.len(), 2);
        }
        // A closure as the rule is recorded as a custom one.
        let by_size = |a: &VideoMode, b: &VideoMode| (a.width != b.width).then_some(());
        let custom = group_modes(&list, &by_size, [GroupSlot::EMPTY; 3]);
        assert_eq!(custom.rule(), MatchKind::Custom(None));
        assert_eq!(custom.len(), 2);
        for group in &custom {
            assert_ne!(group.len(), 0, "a group has its leader");
        }
    }

    /// The members of each group of `groups`, as positions in `list`; unused entries are 9.
    fn positions<'a, S: GroupStorage>(
        groups: &ModeGroups<core::slice::Iter<'a, VideoMode>, S>,
        list: &'a [VideoMode],
    ) -> [[usize; 4]; 4] {
        let mut found = [[9; 4]; 4];
        for (g, group) in groups.iter().enumerate() {
            for (k, m) in group.members().enumerate() {
                found[g][k] = at(list, m);
            }
        }
        found
    }

    fn filled<const N: usize>(leaders: [u16; N]) -> [GroupSlot; N] {
        leaders.map(GroupSlot)
    }

    #[test]
    fn from_filled_groups_an_empty_list_and_unfilled_slots_as_nothing() {
        let empty: [VideoMode; 0] = [];
        let stale = filled([0, 0]);
        let groups = ModeGroups::from_filled(&empty, stale, MatchKind::ExactTiming);
        assert_eq!(
            (groups.grouped(), groups.ungrouped(), groups.len()),
            (0, 0, 0)
        );
        assert!(groups.is_empty());

        let list = [vic(16), vic(4)];
        let never = [GroupSlot::EMPTY; 4];
        let groups = ModeGroups::from_filled(&list, never, MatchKind::ExactTiming);
        assert_eq!(
            (groups.grouped(), groups.ungrouped(), groups.len()),
            (0, 2, 0)
        );
        assert!(groups.is_empty());

        let groups = ModeGroups::from_filled(&list, filled([]), MatchKind::ExactTiming);
        assert_eq!((groups.grouped(), groups.ungrouped()), (0, 2));
    }

    #[test]
    fn from_filled_takes_the_leading_run_of_filled_slots() {
        let list = [vic(16), vic(4), vic(1), vic(2)];
        let slots = [GroupSlot(0), GroupSlot(1), GroupSlot::EMPTY, GroupSlot(0)];
        let kind = MatchKind::Custom(Some(PolicyName::new("mine")));
        let groups = ModeGroups::from_filled(&list, slots, kind);
        assert_eq!((groups.grouped(), groups.ungrouped()), (2, 2));
        assert_eq!(groups.rule(), kind);
        assert!(!groups.is_empty());
        // The slot past the gap does not count, so VIC 2 is not with VIC 16.
        let none = [9; 4];
        assert_eq!(
            positions(&groups, &list),
            [[0, 9, 9, 9], [1, 9, 9, 9], none, none]
        );
    }

    /// Slots of another list, or changed ones: wrong groups, and no panic.
    #[test]
    fn from_filled_takes_slots_that_point_forward_or_past_the_end() {
        let list = [vic(16), vic(4), vic(1), vic(2)];
        let none = [9; 4];

        let groups =
            ModeGroups::from_filled(&list, filled([3, 1, 0, 9000]), MatchKind::ExactTiming);
        assert_eq!(
            (groups.grouped(), groups.ungrouped(), groups.len()),
            (4, 0, 1)
        );
        // Only position 1 leads itself. Position 2 points at 0, which leads no group.
        assert_eq!(positions(&groups, &list), [[1, 9, 9, 9], none, none, none]);

        // No slot leads: there are declarations grouped and no group.
        let groups = ModeGroups::from_filled(&list, filled([1, 2, 3, 4]), MatchKind::ExactTiming);
        assert_eq!((groups.grouped(), groups.len()), (4, 0));
        assert!(groups.is_empty());
        assert_eq!(positions(&groups, &list), [none; 4]);
    }

    #[test]
    fn from_filled_groups_at_most_max_capacity() {
        const N: usize = GroupSlot::MAX_CAPACITY + 1;
        let one = vic(16);
        let groups = ModeGroups::from_filled(
            core::iter::repeat_n(&one, N),
            [GroupSlot(0); N],
            MatchKind::ExactTiming,
        );
        assert_eq!(
            (groups.len(), groups.grouped(), groups.ungrouped()),
            (1, GroupSlot::MAX_CAPACITY, 1)
        );
    }

    /// A deterministic list of `N` declarations from `seed`: table modes, their DTD twins,
    /// size-only twins, 59.94 Hz variants and a changed porch, so lists hold duplicates,
    /// near-duplicates and declarations without a timing.
    fn generated<const N: usize>(seed: u32) -> [VideoMode; N] {
        let mut state = seed.wrapping_mul(2_654_435_761).max(1);
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        core::array::from_fn(|_| {
            let base = vic([1, 2, 3, 4, 5, 16, 19, 31][next() as usize % 8]);
            match next() % 5 {
                0 => base,
                1 => {
                    let mut m = base.clone();
                    m.source = None;
                    m
                }
                2 => VideoMode::new(base.width, base.height, 60u32, false).with_scan(base.scan),
                3 => {
                    let mut m = base.clone();
                    m.refresh_rate = Some(crate::RefreshRate::fractional(60_000, 1001));
                    m
                }
                _ => {
                    let mut m = base.clone();
                    m.h_front_porch += 1;
                    m
                }
            }
        })
    }

    fn check_grouping<M: ModeMatch>(list: &[VideoMode; 20], rule: &M) {
        let groups = group_modes(list, rule, [GroupSlot::EMPTY; 20]);
        assert_eq!((groups.grouped(), groups.ungrouped()), (20, 0));
        let mut leader_of = [usize::MAX; 20];
        let mut leaders = [usize::MAX; 20];
        let mut count = 0;
        for group in &groups {
            let leader = at(list, group.leader());
            assert_eq!(group.position(), leader);
            assert_eq!(
                group.members().next().map(|m| at(list, m)),
                Some(leader),
                "leader first"
            );
            // The groups come in the order of their leaders, so these are the ones the
            // leader could have joined, with the members they had by then.
            for &earlier in &leaders[..count] {
                assert!(
                    list[..leader]
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| leader_of[i] == earlier)
                        .any(|(_, member)| !rule.same(member, group.leader())),
                    "a leader differs from a member of every earlier group"
                );
            }
            leaders[count] = leader;
            count += 1;
            for m in group.members() {
                let i = at(list, m);
                assert_eq!(leader_of[i], usize::MAX, "in exactly one group");
                assert!(
                    group.members().all(|other| rule.same(other, m)),
                    "every two members match"
                );
                leader_of[i] = leader;
            }
            // The representative is a member no other member ranks before.
            for order in [&EEdidOrder as &dyn ModeOrder, &DetailOrder, &ListOrder] {
                let rep = group.representative(order);
                assert!(group.members().any(|m| core::ptr::eq(m, rep)));
                assert!(group.members().all(|m| order.cmp(m, rep) != Ordering::Less));
            }
            assert!(core::ptr::eq(
                group.representative(&ListOrder),
                group.leader()
            ));
        }
        assert!(leader_of.iter().all(|l| *l != usize::MAX), "a partition");
        assert_eq!(groups.len(), count);

        // Read back from the slots, with storage as long as the list, longer, and shorter.
        for k in 0..=22 {
            let mut slots = [GroupSlot::EMPTY; 22];
            let filled = group_modes(list, rule, &mut slots[..k]);
            let counts = (filled.grouped(), filled.ungrouped(), filled.len());
            let mut leaders = [[usize::MAX; 20]; 2];
            for group in &filled {
                for m in group.members() {
                    leaders[0][at(list, m)] = group.position();
                }
            }
            let kind = filled.rule();
            let read = ModeGroups::from_filled(list, &mut slots[..k], kind);
            assert_eq!(read.rule(), rule.kind(), "k = {k}");
            assert_eq!(
                (read.grouped(), read.ungrouped(), read.len()),
                counts,
                "k = {k}"
            );
            for group in &read {
                for m in group.members() {
                    leaders[1][at(list, m)] = group.position();
                }
            }
            assert_eq!(leaders[0], leaders[1], "k = {k}");
        }

        // Prefix stability: grouping the first k is the whole grouping restricted to them.
        for k in 0..=20 {
            let mut slots = [GroupSlot::EMPTY; 20];
            let prefix = group_modes(list, rule, &mut slots[..k]);
            assert_eq!((prefix.grouped(), prefix.ungrouped()), (k, 20 - k));
            for group in &prefix {
                for m in group.members() {
                    assert_eq!(leader_of[at(list, m)], group.position(), "k = {k}");
                }
            }
        }
    }

    #[test]
    fn group_modes_holds_its_properties_on_generated_lists() {
        // Within 300 pixels of width: deliberately not transitive.
        let near_width =
            |a: &VideoMode, b: &VideoMode| (a.width.abs_diff(b.width) > 300).then_some(());
        for seed in 0..300 {
            let list: [VideoMode; 20] = generated(seed);
            check_grouping(&list, &ExactTiming);
            check_grouping(&list, &near_width);
        }
    }

    #[test]
    fn closures_are_orders() {
        // The highest block first, by a closure; equal blocks keep address order.
        let by_block = |a: &VideoMode, b: &VideoMode| {
            let block = |v: &VideoMode| v.source.and_then(|s| s.block());
            block(b).cmp(&block(a))
        };
        assert_eq!(
            sorted(&by_block, &in_address_order()),
            [9, 8, 6, 7, 0, 1, 2, 3, 4, 5]
        );
    }
}
