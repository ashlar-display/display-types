//! Ordering and grouping a list of modes.
//!
//! A parser lists every declaration of a mode, each with its [`ModeSource`]; which of them
//! comes first, and which are one mode, is the caller's policy. [`ModeOrder`] ranks two
//! modes, and the presets here are the orders a caller is likely to want.

use core::cmp::Ordering;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum OrderKind {
    /// [`ListOrder`].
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
pub fn sort_modes(modes: &mut [VideoMode], order: &impl ModeOrder) {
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
/// The order piaf applied silently when it merged declarations of one mode, until 0.9.0,
/// now named and opt-in: a group's representative under it is the declaration piaf used to
/// keep.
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
/// [`ExactTiming`], is chosen, not surveyed. A rule should be symmetric; it need not be
/// transitive (grouping takes each declaration to the first group whose leader it matches).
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
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct TimingFields: u16 {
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
/// `ntsc_fractional_refresh`, and `y420` (a declaration's 4:2:0-only property, which a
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode_source::{
        CvtRate, DescriptorPlace, DisplayIdContainer, DisplayIdTiming, DmtId, DtdArea,
        EstablishedIiiTiming, EstablishedTiming, TimingCode, Vic,
    };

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
