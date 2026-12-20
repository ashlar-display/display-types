//! How closely a mode's pixel clock must match a VIC's: the tolerance and its validated values.
//!
//! A tolerance is a window around the VIC's clock. A window as wide as the clock itself
//! reaches zero, where every mode would match, so a tolerance is a validated value and an
//! out-of-range one is an error, never clamped: a clamp would silently change what the caller
//! asked for.

use core::fmt;

/// The largest [`TolerancePpm`]: 999 999 parts per million. A window of the whole clock or
/// more reaches zero.
pub const MAX_TOLERANCE_PPM: u32 = 999_999;

/// The largest [`ToleranceKhz`]: one below the smallest pixel clock in the VIC table (VIC 1's
/// 25 175 kHz), so no window reaches zero. A test checks it against every clock of the table,
/// so a VIC added with a smaller clock fails that test and not a caller.
pub const MAX_TOLERANCE_KHZ: u32 = 25_174;

/// A tolerance outside its type's range.
///
/// Carries the value given and the largest the type accepts.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToleranceOutOfRange {
    /// The value that was given.
    pub value: u32,
    /// The largest value the type accepts.
    pub max: u32,
}

impl fmt::Display for ToleranceOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tolerance {} is out of range (at most {})",
            self.value, self.max
        )
    }
}

impl core::error::Error for ToleranceOutOfRange {}

macro_rules! tolerance {
    ($(#[$meta:meta])* $name:ident, $max:ident) => {
        $(#[$meta])*
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[cfg_attr(feature = "serde", serde(try_from = "u32", into = "u32"))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(u32);

        impl $name {
            /// Checks `value` against the type's range.
            ///
            /// # Errors
            ///
            /// [`ToleranceOutOfRange`] when `value` exceeds the type's largest, which is
            #[doc = concat!("[`", stringify!($max), "`].")]
            pub const fn new(value: u32) -> Result<Self, ToleranceOutOfRange> {
                if value <= $max {
                    Ok(Self(value))
                } else {
                    Err(ToleranceOutOfRange { value, max: $max })
                }
            }

            /// The value.
            pub const fn get(self) -> u32 {
                self.0
            }
        }

        impl TryFrom<u32> for $name {
            type Error = ToleranceOutOfRange;

            fn try_from(value: u32) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for u32 {
            fn from(tolerance: $name) -> u32 {
                tolerance.0
            }
        }
    };
}

tolerance! {
    /// A relative clock tolerance in parts per million of the VIC's clock, at most
    /// [`MAX_TOLERANCE_PPM`]. The lookup's default is 5000, ±0.5%.
    TolerancePpm, MAX_TOLERANCE_PPM
}

impl TolerancePpm {
    /// The value the lookup's default settings use: 5000, ±0.5%.
    pub const DEFAULT: Self = Self(5_000);
}

impl Default for TolerancePpm {
    fn default() -> Self {
        Self::DEFAULT
    }
}

tolerance! {
    /// An absolute clock tolerance in kHz, at most [`MAX_TOLERANCE_KHZ`]. 5 is
    /// Linux's correction for a Detailed Timing Descriptor's rounded clock.
    ToleranceKhz, MAX_TOLERANCE_KHZ
}

/// How closely a mode's pixel clock must match a VIC's clock.
///
/// The window arithmetic is in `u64`: `|mode clock − VIC clock| × 1 000 000 ≤ VIC clock × ppm`,
/// and likewise for kHz, which cannot overflow for any `u32` clock and any accepted value.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClockTolerance {
    /// Within a fraction of the VIC's clock. The default, at ±0.5% (Tegra's window).
    RelativePpm(TolerancePpm),
    /// Within an absolute number of kHz, e.g. 5 for Linux's correction.
    AbsoluteKhz(ToleranceKhz),
    /// Within either range.
    Either {
        /// The absolute range.
        khz: ToleranceKhz,
        /// The relative range.
        ppm: TolerancePpm,
    },
    /// The clock's period to the picosecond, as Linux matches.
    ExactPeriod,
    /// No clock check: the mode's `refresh_rate`, rounded to whole hertz, against the VIC's
    /// integral rate rounded the same way, as NVIDIA matches. A mode without a
    /// `refresh_rate` is undetermined.
    RoundedRate,
}

impl Default for ClockTolerance {
    fn default() -> Self {
        Self::RelativePpm(TolerancePpm::DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cea861::vic_to_mode;

    #[test]
    fn the_largest_accepted_value_is_accepted_and_one_past_it_is_an_error() {
        assert_eq!(TolerancePpm::new(MAX_TOLERANCE_PPM).unwrap().get(), 999_999);
        assert_eq!(
            TolerancePpm::new(1_000_000),
            Err(ToleranceOutOfRange {
                value: 1_000_000,
                max: 999_999
            })
        );
        assert_eq!(ToleranceKhz::new(MAX_TOLERANCE_KHZ).unwrap().get(), 25_174);
        assert_eq!(
            ToleranceKhz::new(25_175),
            Err(ToleranceOutOfRange {
                value: 25_175,
                max: 25_174
            })
        );
        assert!(TolerancePpm::new(u32::MAX).is_err());
        assert!(ToleranceKhz::new(u32::MAX).is_err());
        assert_eq!(TolerancePpm::new(0).unwrap().get(), 0);
        assert_eq!(ToleranceKhz::new(0).unwrap().get(), 0);
    }

    #[test]
    fn max_tolerance_khz_is_one_below_the_smallest_clock_in_the_table() {
        let smallest = (0..=u8::MAX)
            .filter_map(vic_to_mode)
            .filter_map(|mode| mode.pixel_clock_khz)
            .min()
            .unwrap();
        assert_eq!(smallest, 25_175, "VIC 1's clock");
        assert_eq!(MAX_TOLERANCE_KHZ, smallest - 1);
    }

    #[test]
    fn the_default_is_half_a_percent() {
        assert_eq!(TolerancePpm::default().get(), 5_000);
        assert_eq!(
            ClockTolerance::default(),
            ClockTolerance::RelativePpm(TolerancePpm::new(5_000).unwrap())
        );
    }

    #[test]
    fn an_out_of_range_error_says_the_value_and_the_limit() {
        extern crate std;
        let error = ToleranceKhz::new(30_000).unwrap_err();
        assert_eq!(
            std::format!("{error}"),
            "tolerance 30000 is out of range (at most 25174)"
        );
        let _: &dyn core::error::Error = &error;
    }

    #[cfg(feature = "serde")]
    #[test]
    fn deserializing_goes_through_the_range_check() {
        let ok: TolerancePpm = serde_json::from_str("999999").unwrap();
        assert_eq!(ok.get(), 999_999);
        assert!(serde_json::from_str::<TolerancePpm>("1000000").is_err());
        assert!(serde_json::from_str::<ToleranceKhz>("25175").is_err());
        let tolerance = ClockTolerance::Either {
            khz: ToleranceKhz::new(5).unwrap(),
            ppm: TolerancePpm::new(100).unwrap(),
        };
        let json = serde_json::to_string(&tolerance).unwrap();
        assert_eq!(
            serde_json::from_str::<ClockTolerance>(&json).unwrap(),
            tolerance
        );
        // A document cannot build a window the API forbids.
        assert!(serde_json::from_str::<ClockTolerance>(r#"{"AbsoluteKhz":99999}"#).is_err());
    }
}
