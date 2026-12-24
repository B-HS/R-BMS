//! A day as the player has one: from one midnight of the machine's own time zone to the next.
//!
//! The score database counts days in UTC, whose midnight is nine in the morning in Seoul. What was
//! played "today" is asked with these ends instead. The zone is read as a skin's own script reads it
//! ([`local_time`]), so a day begins when the clock of the screen says it does.

use rbms_skin::lua::{LocalTime, local_time};

const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: i64 = 24 * SECONDS_PER_HOUR;

/// Days of a week, and the day of it 1 January 1970 was, counted from Sunday.
const WEEK_DAYS: i64 = 7;
const EPOCH_WEEK_DAY: i64 = 4;

/// One day of the machine's time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LocalDay {
    /// Epoch second of its midnight, and of the next one.
    pub(crate) from: i64,
    pub(crate) to: i64,
    /// Days from 1 January 1970 to it, on the calendar.
    number: i64,
}

impl LocalDay {
    /// The day the epoch second `at` is in.
    pub(crate) fn of(at: i64) -> LocalDay {
        LocalDay::numbered(at, &zone_offset)
    }

    /// The day `at` is in where the clock stands `offset` seconds ahead of UTC at a moment.
    fn numbered(at: i64, offset: &impl Fn(i64) -> i64) -> LocalDay {
        let number = (at + offset(at)).div_euclid(SECONDS_PER_DAY);
        LocalDay { from: midnight(number, offset), to: midnight(number + 1, offset), number }
    }

    /// Its day of the week, Sunday being 0.
    pub(crate) fn week_day(self) -> usize {
        (self.number + EPOCH_WEEK_DAY).rem_euclid(WEEK_DAYS) as usize
    }

    /// Its year, month and day of the month.
    pub(crate) fn date(self) -> (i64, u32, u32) {
        civil_from_days(self.number)
    }
}

/// How far ahead of UTC the machine's clock stands at `at`, in seconds: nothing when the system has no
/// date for that moment.
fn zone_offset(at: i64) -> i64 {
    local_time(at).map_or(0, |local| seconds_of(&local) - at)
}

/// A local date and time as seconds from the epoch, as though it were UTC's.
fn seconds_of(local: &LocalTime) -> i64 {
    let days = days_from_civil(i64::from(local.year), i64::from(local.month), i64::from(local.day));
    days * SECONDS_PER_DAY + i64::from(local.hour) * SECONDS_PER_HOUR + i64::from(local.minute) * SECONDS_PER_MINUTE + i64::from(local.second)
}

/// The epoch second the calendar day `number` begins at. The offset is read twice, the second time at
/// the midnight the first made, since a clock put forward or back on the day stood elsewhere then.
fn midnight(number: i64, offset: &impl Fn(i64) -> i64) -> i64 {
    let local = number * SECONDS_PER_DAY;
    let guess = local - offset(local);
    local - offset(guess)
}

/// Days of the calendar's 400-year round and the days before 1 March of the year 0 that 1 January
/// 1970 is after, for the two conversions below, which count years from March so that a leap day is
/// the last of one.
const ROUND_YEARS: i64 = 400;
const ROUND_DAYS: i64 = 146_097;
const EPOCH_FROM_MARCH_0: i64 = 719_468;

/// Days from 1 January 1970 to a date of the calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let round = year.div_euclid(ROUND_YEARS);
    let of_round = year.rem_euclid(ROUND_YEARS);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    round * ROUND_DAYS + of_round * 365 + of_round / 4 - of_round / 100 + of_year - EPOCH_FROM_MARCH_0
}

/// The year, month and day of the month `days` after 1 January 1970.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + EPOCH_FROM_MARCH_0;
    let round = days.div_euclid(ROUND_DAYS);
    let of_round = days.rem_euclid(ROUND_DAYS);
    let years = (of_round - of_round / 1_460 + of_round / 36_524 - of_round / 146_096) / 365;
    let of_year = of_round - (365 * years + years / 4 - years / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    let year = round * ROUND_YEARS + years + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEOUL: i64 = 9 * SECONDS_PER_HOUR;

    #[test]
    fn a_day_of_the_calendar_and_its_number_are_one_and_the_same() {
        for (date, number) in [((1970, 1, 1), 0), ((2000, 2, 29), 11_016), ((2026, 12, 24), 20_811), ((1969, 12, 31), -1)] {
            assert_eq!(days_from_civil(date.0, i64::from(date.1), i64::from(date.2)), number);
            assert_eq!(civil_from_days(number), date);
        }
        assert!((-200_000..200_000).step_by(97).all(|number| {
            let (year, month, day) = civil_from_days(number);
            days_from_civil(year, i64::from(month), i64::from(day)) == number
        }));
    }

    #[test]
    fn a_day_runs_from_midnight_to_midnight_of_the_zone() {
        let noon_utc = 20_811 * SECONDS_PER_DAY + 12 * SECONDS_PER_HOUR;
        let day = LocalDay::numbered(noon_utc, &|_| SEOUL);
        assert_eq!((day.date(), day.week_day()), ((2026, 12, 24), 4), "a Thursday");
        assert_eq!((day.from, day.to), (20_811 * SECONDS_PER_DAY - SEOUL, 20_812 * SECONDS_PER_DAY - SEOUL));
        assert_eq!(LocalDay::numbered(day.from, &|_| SEOUL), day);
        assert_eq!(LocalDay::numbered(day.from - 1, &|_| SEOUL).to, day.from, "the day before ends where it begins");
        assert_eq!(LocalDay::numbered(day.to, &|_| SEOUL).from, day.to);
    }

    #[test]
    fn a_day_the_clock_is_put_forward_on_is_an_hour_short() {
        let change = 20_811 * SECONDS_PER_DAY + 10 * SECONDS_PER_HOUR;
        let offset = |at: i64| if at < change { -8 * SECONDS_PER_HOUR } else { -7 * SECONDS_PER_HOUR };
        for at in [change - 1, change, change + 5 * SECONDS_PER_HOUR] {
            let day = LocalDay::numbered(at, &offset);
            assert_eq!((day.from, day.to - day.from), (20_811 * SECONDS_PER_DAY + 8 * SECONDS_PER_HOUR, 23 * SECONDS_PER_HOUR));
        }
    }

    #[test]
    fn the_machines_own_day_holds_the_moment_it_was_asked_for() {
        let at = 1_798_000_000;
        let day = LocalDay::of(at);
        assert!((day.from..day.to).contains(&at));
    }
}
