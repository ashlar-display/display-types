//! The storage of what [`DisplayCapabilities`][crate::DisplayCapabilities] carries beside the
//! decoded data: warnings and handlers' extension data. Both are `Arc`ed trait objects with
//! `alloc` and nothing without it, with the same auto traits either way.

#[cfg(any(feature = "alloc", feature = "std"))]
use crate::capabilities::{ExtensionData, ParseWarning};
#[cfg(any(feature = "alloc", feature = "std"))]
use crate::prelude::{Arc, Vec};

/// Holds nothing, with the auto traits of a `Vec` of `Arc`ed trait objects.
#[cfg(not(any(feature = "alloc", feature = "std")))]
type NoStore = core::marker::PhantomData<&'static (dyn core::error::Error + Send + Sync)>;

/// The warnings, and how many were not kept.
#[derive(Clone, Default)]
pub(crate) struct WarningList {
    #[cfg(any(feature = "alloc", feature = "std"))]
    items: Vec<ParseWarning>,
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    items: NoStore,
    dropped: u16,
}

impl WarningList {
    pub(crate) fn push(&mut self, warning: impl core::error::Error + Send + Sync + 'static) {
        #[cfg(any(feature = "alloc", feature = "std"))]
        self.items.push(Arc::new(warning));
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            drop(warning);
            self.add_dropped(1);
        }
    }

    pub(crate) fn iter(
        &self,
    ) -> impl Iterator<Item = &(dyn core::error::Error + Send + Sync + 'static)> {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            self.items.iter().map(|warning| &**warning)
        }
        // Not `core::iter::empty()`, which is unwind safe where the iterator above is not.
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            const NONE: &[NoStore] = &[];
            NONE.iter().filter_map(|_| None)
        }
    }

    pub(crate) fn dropped(&self) -> u16 {
        self.dropped
    }

    pub(crate) fn add_dropped(&mut self, count: u16) {
        self.dropped = self.dropped.saturating_add(count);
    }

    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn as_slice(&self) -> &[ParseWarning] {
        &self.items
    }

    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn append(&mut self, warnings: impl IntoIterator<Item = ParseWarning>) {
        self.items.extend(warnings);
    }

    /// Takes the warnings out. The count is left as it is.
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) fn take(&mut self) -> Vec<ParseWarning> {
        core::mem::take(&mut self.items)
    }
}

impl core::fmt::Debug for WarningList {
    /// As a list, saying how many were dropped when any were.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.iter()).finish()?;
        if self.dropped > 0 {
            write!(f, " ({} dropped)", self.dropped)?;
        }
        Ok(())
    }
}

/// Handlers' data by extension tag. Attached only by code with `alloc`, so there is nothing
/// to count without it.
#[derive(Clone, Default)]
pub(crate) struct ExtensionList {
    // A `Vec` of pairs, not a `HashMap`, so that it works without `std`: the number of
    // distinct tags in any real EDID is small enough for a linear scan.
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub(crate) entries: Vec<(u8, Arc<dyn ExtensionData>)>,
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    _entries: NoStore,
}

impl core::fmt::Debug for ExtensionList {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            core::fmt::Debug::fmt(&self.entries, f)
        }
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        {
            f.write_str("[]")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    #[derive(Debug)]
    struct Odd;

    impl core::fmt::Display for Odd {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("odd")
        }
    }

    impl core::error::Error for Odd {}

    struct Buffer([u8; 32], usize);

    impl Write for Buffer {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let end = self.1 + s.len();
            let room = self.0.get_mut(self.1..end).ok_or(core::fmt::Error)?;
            room.copy_from_slice(s.as_bytes());
            self.1 = end;
            Ok(())
        }
    }

    fn assert_prints(value: &dyn core::fmt::Debug, text: &str) {
        let mut buffer = Buffer([0; 32], 0);
        write!(buffer, "{value:?}").unwrap();
        assert_eq!(core::str::from_utf8(&buffer.0[..buffer.1]), Ok(text));
    }

    #[test]
    fn warnings_print_as_a_list_saying_what_was_dropped() {
        let mut list = WarningList::default();
        assert_prints(&list, "[]");
        list.push(Odd);
        if cfg!(any(feature = "alloc", feature = "std")) {
            assert_prints(&list, "[Odd]");
        } else {
            assert_prints(&list, "[] (1 dropped)");
        }
    }

    #[test]
    fn extension_data_prints_as_a_list() {
        #[allow(unused_mut)]
        let mut list = ExtensionList::default();
        assert_prints(&list, "[]");
        #[cfg(any(feature = "alloc", feature = "std"))]
        {
            list.entries.push((2, Arc::new(7u8)));
            assert_prints(&list, "[(2, 7)]");
        }
    }
}
