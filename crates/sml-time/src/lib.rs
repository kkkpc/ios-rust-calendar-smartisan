#![deny(unsafe_op_in_unsafe_fn)]

//! Proleptic Gregorian calendar and Unix-epoch day arithmetic.

const MILLIS_PER_DAY: i64 = 86_400_000;
const UNIX_EPOCH_JULIAN_DAY: i64 = 2_440_588;

/// Days since 1970-01-01. The caller supplies a valid Gregorian date.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let month = i64::from(month);
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let march_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * march_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Inverse of [`days_from_civil`] for dates whose year fits in an i32.
pub fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 { march_month + 3 } else { march_month - 9 };
    ((year + i64::from(month <= 2)) as i32, month as u32, day as u32)
}

/// Integer Julian day number for the civil date, for values that fit in i32.
pub fn julian_day(days: i64) -> i32 {
    (days + UNIX_EPOCH_JULIAN_DAY) as i32
}

/// The Julian day number of the civil date containing these wall milliseconds.
pub fn julian_day_from_wall_millis(millis: i64) -> i32 {
    julian_day(millis.div_euclid(MILLIS_PER_DAY))
}

/// Wall milliseconds at midnight of the given Julian day number.
pub fn wall_millis_from_julian_day(day: i32) -> i64 {
    (i64::from(day) - UNIX_EPOCH_JULIAN_DAY) * MILLIS_PER_DAY
}

/// Local wall time in milliseconds relative to midnight on 1970-01-01.
pub fn wall_millis(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> i64 {
    days_from_civil(year, month, day) * MILLIS_PER_DAY
        + (i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second)) * 1000
}

/// Converts local wall milliseconds to UTC using an offset in seconds east of UTC.
pub fn utc_millis_from_wall_millis(millis: i64, offset_seconds: i32) -> i64 {
    millis - i64::from(offset_seconds) * 1000
}

/// Converts UTC milliseconds to local wall time using an offset in seconds east of UTC.
pub fn wall_millis_from_utc_millis(millis: i64, offset_seconds: i32) -> i64 {
    millis + i64::from(offset_seconds) * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_epoch_and_previous_day() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(julian_day(0), 2_440_588);
        assert_eq!(julian_day_from_wall_millis(-1), 2_440_587);
        assert_eq!(wall_millis_from_julian_day(2_440_587), -86_400_000);
    }

    #[test]
    fn leap_and_common_centuries() {
        assert_eq!(days_from_civil(2000, 2, 29), 11_016);
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(days_from_civil(1900, 3, 1) - days_from_civil(1900, 2, 28), 1);
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2);
        assert_eq!(civil_from_days(days_from_civil(-400, 2, 29)), (-400, 2, 29));
    }

    #[test]
    fn wall_time_and_injected_offset() {
        let millis = wall_millis(1970, 1, 1, 8, 1, 2);
        assert_eq!(millis, 28_862_000);
        assert_eq!(utc_millis_from_wall_millis(millis, 28_800), 62_000);
        assert_eq!(wall_millis_from_utc_millis(62_000, 28_800), millis);
    }
}
