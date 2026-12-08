//! A calendar day (UTC) without a date crate: the conversions are Howard Hinnant's
//! public-domain `days_from_civil` and `civil_from_days` (proleptic Gregorian calendar,
//! loop-free, exact over the whole range used here).

use std::{fmt, str::FromStr};

use serde::{Serialize, Serializer};
use thiserror::Error;

const SECONDS_PER_DAY: i64 = 86_400;
/// Days from 0000-03-01 (where the algorithm's eras start) to 1970-01-01.
const EPOCH_SHIFT: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;

/// One UTC calendar day, as days since 1970-01-01. Written as `YYYY-MM-DD`, years 1 to 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(i64);

/// Text that is not a valid `YYYY-MM-DD` day.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("not a YYYY-MM-DD day: {0:?}")]
pub struct BadDay(String);

impl Day {
    /// The day `days` after 1970-01-01 (before it, if negative).
    pub const fn from_unix_days(days: i64) -> Self {
        Self(days)
    }

    /// The UTC day holding the Unix time `seconds`.
    pub const fn from_unix_seconds(seconds: i64) -> Self {
        Self(seconds.div_euclid(SECONDS_PER_DAY))
    }

    /// The day before this one.
    #[must_use]
    pub const fn previous(self) -> Self {
        Self(self.0 - 1)
    }

    /// Whole days from `earlier` to this day (negative if `earlier` is later).
    pub const fn days_since(self, earlier: Self) -> i64 {
        self.0 - earlier.0
    }

    /// The day for a year, month (1 to 12) and day of month (1 to 31), if it exists.
    fn from_civil(year: i64, month: i64, day: i64) -> Option<Self> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        // Count from March, so the leap day is the last day of the counting year.
        let march_year = if month <= 2 { year - 1 } else { year };
        let era = march_year.div_euclid(400);
        let year_of_era = march_year.rem_euclid(400);
        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let found = Self(era * DAYS_PER_ERA + day_of_era - EPOCH_SHIFT);
        // Day 31 of a 30-day month (or February 29 of a common year) lands in the next
        // month: only a day that converts back unchanged exists.
        (found.civil() == (year, month, day)).then_some(found)
    }

    /// The year, month (1 to 12) and day of month of this day.
    fn civil(self) -> (i64, i64, i64) {
        let days = self.0 + EPOCH_SHIFT;
        let era = days.div_euclid(DAYS_PER_ERA);
        let day_of_era = days.rem_euclid(DAYS_PER_ERA);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, month, day)
    }
}

impl FromStr for Day {
    type Err = BadDay;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || BadDay(s.to_owned());
        let shaped = s.len() == 10
            && s.bytes().enumerate().all(|(i, byte)| match i {
                4 | 7 => byte == b'-',
                _ => byte.is_ascii_digit(),
            });
        if !shaped {
            return Err(bad());
        }
        let number = |range: std::ops::Range<usize>| s.get(range).and_then(|n| n.parse().ok());
        let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10))
        else {
            return Err(bad());
        };
        if year == 0 {
            return Err(bad());
        }
        Self::from_civil(year, month, day).ok_or_else(bad)
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.civil();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

impl Serialize for Day {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }

    #[test]
    fn the_epoch_and_its_neighbors() {
        assert_eq!(day("1970-01-01"), Day::from_unix_days(0));
        assert_eq!(day("1969-12-31"), Day::from_unix_days(-1));
        assert_eq!(day("1970-01-02").days_since(day("1969-12-31")), 2);
        assert_eq!(Day::from_unix_seconds(-1), Day::from_unix_days(-1));
        assert_eq!(Day::from_unix_seconds(86_399), Day::from_unix_days(0));
        assert_eq!(Day::from_unix_seconds(86_400), Day::from_unix_days(1));
    }

    #[test]
    fn leap_years_follow_the_gregorian_rules() {
        // Divisible by 4: leap; by 100: not; by 400: leap again.
        assert_eq!(day("2004-03-01").days_since(day("2004-02-28")), 2);
        assert_eq!(day("1900-03-01").days_since(day("1900-02-28")), 1);
        assert_eq!(day("2000-03-01").days_since(day("2000-02-28")), 2);
        assert!("1900-02-29".parse::<Day>().is_err());
        assert!("2000-02-29".parse::<Day>().is_ok());
    }

    #[test]
    fn every_day_round_trips_through_text() {
        // Four centuries both sides of the epoch: every month length and leap rule.
        for n in -146_097..=146_097 {
            let original = Day::from_unix_days(n);
            assert_eq!(original.to_string().parse::<Day>(), Ok(original), "day {n}");
        }
        assert_eq!(Day::from_unix_days(0).previous().to_string(), "1969-12-31");
    }

    #[test]
    fn malformed_or_impossible_days_are_rejected() {
        for bad in [
            "",
            "1970-1-01",
            "1970/01/01",
            "1970-00-10",
            "1970-13-01",
            "1970-04-31",
            "1970-01-32",
            "0000-01-01",
            "+970-01-01",
            "1970-01-01T00:00:00Z",
        ] {
            assert_eq!(bad.parse::<Day>(), Err(BadDay(bad.to_owned())), "{bad:?}");
        }
    }

    #[test]
    fn a_day_serializes_as_its_text() {
        assert_eq!(
            serde_json::to_value(day("2000-02-29")).unwrap(),
            serde_json::json!("2000-02-29")
        );
    }
}
