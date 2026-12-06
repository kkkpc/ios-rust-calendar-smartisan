use std::collections::BTreeSet;
use std::ops::Range;
use std::slice;

use super::{decimal, valid_until, Frequency, RecurError, Recurrence};

const DAY: i64 = 86_400;
const DAYS_PER_MONTH: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

pub(super) fn expand(
    rule: &Recurrence,
    dtstart_ms: i64,
    range: Range<i64>,
    timezone: &str,
    exrules: &[Recurrence],
) -> Result<Vec<i64>, RecurError> {
    let zone = Zone::parse(timezone)?;
    let start = zone.to_wall(dtstart_ms);
    let lower = zone.to_wall(range.start);
    let upper = if matches!(range.end, -1 | i64::MAX) {
        i64::MAX
    } else {
        zone.to_wall(range.end)
    };
    let mut instances = BTreeSet::new();
    generate(rule, start, lower..upper, true, zone, &mut instances)?;
    for exrule in exrules {
        // The reverse pass uses an exclusive end. Keep the final day available
        // to the EXRULE when the caller ends the window at that occurrence.
        let exclusion_end = upper.saturating_add(DAY);
        generate(
            exrule,
            start,
            lower..exclusion_end,
            false,
            zone,
            &mut instances,
        )?;
    }

    instances.into_iter().map(|wall| zone.to_utc(wall)).collect()
}

fn generate(
    rule: &Recurrence,
    start: i64,
    range: Range<i64>,
    include: bool,
    zone: Zone,
    instances: &mut BTreeSet<i64>,
) -> Result<(), RecurError> {
    use Frequency::*;

    // The existing Rust parser accepts leap seconds. Android's recurrence
    // parser caps BYSECOND at 59, even though Time itself normalizes overflow.
    if rule.bysecond.iter().any(|value| !(0..=59).contains(value)) {
        return Err(RecurError::InvalidValue("BYSECOND"));
    }
    // Android only evaluates BYWEEKNO as a filter through WEEKLY.
    if rule.freq <= Weekly && !rule.byweekno.is_empty() {
        return Err(RecurError::Unsupported);
    }
    if range.end == i64::MAX && rule.count.is_none() && rule.until.is_none() {
        return Err(RecurError::InvalidValue("range end"));
    }

    let seeded = include && range.contains(&start);
    if seeded {
        instances.insert(start);
    }
    let mut count = u64::from(seeded);
    let until = until_wall(rule, zone)?;
    let expand_days =
        rule.freq >= Weekly && !(rule.byday.is_empty() && rule.bymonthday.is_empty());
    let mut anchor = Wall::from_seconds(start);
    let original_day = anchor.day;
    if rule.freq == Monthly && expand_days {
        anchor.day = 1;
    }

    // The Android processor stops after 2,001 iterations even for rules
    // whose filters never yield a candidate.
    for _ in 0..=2000 {
        anchor = Wall::from_seconds(anchor.seconds()?);
        let [month, hour, minute, second] = [anchor.month, anchor.hour, anchor.minute, anchor.second]
            .map(|field| field as i32);
        let months = expanded_values(rule.freq > Monthly, &rule.bymonth, &month);
        let hours = expanded_values(rule.freq > Hourly, &rule.byhour, &hour);
        let minutes = expanded_values(rule.freq > Minutely, &rule.byminute, &minute);
        let seconds = expanded_values(rule.freq > Secondly, &rule.bysecond, &second);

        let days = if !expand_days {
            anchor.day..=anchor.day
        } else if rule.freq == Weekly {
            let week_start = i64::from(rule.wkst.unwrap_or(1)).rem_euclid(7);
            let first = anchor.day - (anchor.weekday() - week_start).rem_euclid(7);
            first..=first + 6
        } else {
            1..=month_length(anchor.year, anchor.month)
        };

        for &month in months {
            for day in days.clone() {
                if expand_days && !matches_expanded_day(rule, anchor, day)? {
                    continue;
                }
                for &hour in hours {
                    for &minute in minutes {
                        for &second in seconds {
                            let wall = Wall {
                                month: i64::from(month),
                                day,
                                hour: i64::from(hour),
                                minute: i64::from(minute),
                                second: i64::from(second),
                                ..anchor
                            }
                            .seconds()?;
                            if wall < start || !matches_filters(rule, Wall::from_seconds(wall))? {
                                continue;
                            }
                            if wall != start || !seeded {
                                count += 1;
                            }
                            if wall > until || wall >= range.end {
                                return Ok(());
                            }
                            if wall >= range.start {
                                if include {
                                    instances.insert(wall);
                                } else {
                                    instances.remove(&wall);
                                }
                            }
                            // The seeded DTSTART is counted even if filtered.
                            // Android checks for equality after a candidate.
                            if rule.count.map(u64::from) == Some(count) {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
        anchor = advance(rule, anchor, original_day)?;
    }
    Ok(())
}

fn expanded_values<'a>(expand: bool, values: &'a [i32], fallback: &'a i32) -> &'a [i32] {
    if expand && !values.is_empty() {
        values
    } else {
        slice::from_ref(fallback)
    }
}

fn until_wall(rule: &Recurrence, zone: Zone) -> Result<i64, RecurError> {
    let Some(until) = &rule.until else {
        return Ok(i64::MAX);
    };
    // Public recurrence fields can also be assigned without going through parse().
    if !valid_until(until) {
        return Err(RecurError::InvalidValue("UNTIL"));
    }
    let bytes = until.as_bytes();
    let field = |start, end| decimal(&bytes[start..end]).map_or(0, i64::from);
    let mut wall = Wall {
        year: field(0, 4),
        month: field(4, 6),
        day: field(6, 8),
        hour: 0,
        minute: 0,
        second: 0,
    };
    if bytes.len() > 8 {
        // The processor appends Z to an UNTIL containing a time with no suffix.
        wall.hour = field(9, 11);
        wall.minute = field(11, 13);
        wall.second = field(13, 15);
    }
    Ok(zone.to_wall(wall.seconds()? * 1000))
}

fn matches_expanded_day(rule: &Recurrence, anchor: Wall, day: i64) -> Result<bool, RecurError> {
    let date = if (1..=28).contains(&day) {
        Wall { day, ..anchor }
    } else {
        Wall::from_seconds(Wall { day, ..anchor }.seconds()?)
    };
    let last = month_length(date.year, date.month);
    let byday = rule.byday.iter().any(|value| {
        let ordinal = i64::from(value.div_euclid(8));
        if i64::from(value.rem_euclid(8)) % 7 != date.weekday() {
            return false;
        }
        match ordinal {
            0 => true,
            1.. => ordinal == (date.day - 1) / 7 + 1,
            _ => ordinal == -((last - date.day) / 7 + 1),
        }
    });

    if rule.freq == Frequency::Weekly || rule.bymonthday.is_empty() {
        return Ok(byday);
    }

    if rule.byday.is_empty() {
        return Ok(rule.bymonthday.iter().any(|&value| {
            let value = i64::from(value);
            date.day == if value < 0 { last + 1 + value } else { value }
        }));
    }

    Ok(byday && rule.bymonthday.contains(&(date.day as i32)))
}

fn matches_filters(rule: &Recurrence, date: Wall) -> Result<bool, RecurError> {
    use Frequency::*;

    if rule.freq <= Monthly
        && !rule.bymonth.is_empty()
        && !rule.bymonth.contains(&(date.month as i32))
    {
        return Ok(false);
    }

    if rule.freq <= Daily {
        let year_day = date.civil_day() - days_from_civil(date.year, 1, 1);
        let last_year_day =
            days_from_civil(date.year + 1, 1, 1) - days_from_civil(date.year, 1, 1) - 1;
        if !matches_number(&rule.byyearday, year_day, last_year_day)
            || !matches_number(&rule.bymonthday, date.day, month_length(date.year, date.month))
            || (!rule.byday.is_empty() && !matches_weekday(&rule.byday, date.weekday()))
        {
            return Ok(false);
        }
    }

    // Unlike the date filters, the subdaily time filters run on empty lists.
    if (rule.freq <= Hourly && !rule.byhour.contains(&(date.hour as i32)))
        || (rule.freq <= Minutely && !rule.byminute.contains(&(date.minute as i32)))
        || (rule.freq <= Secondly && !rule.bysecond.contains(&(date.second as i32)))
    {
        return Ok(false);
    }

    if rule.freq != Monthly
        || rule.bysetpos.is_empty()
        || rule.byday.is_empty()
        || rule.byday.iter().any(|value| value.div_euclid(8) != 0)
    {
        return Ok(true);
    }

    let first_weekday = (date.weekday() - date.day + 1).rem_euclid(7);
    let days: Vec<_> = (1..=month_length(date.year, date.month))
        .filter(|day| matches_weekday(&rule.byday, (first_weekday + day - 1) % 7))
        .collect();
    for &position in rule.bysetpos.iter().rev() {
        let index = match position {
            1.. => i64::from(position) - 1,
            ..=-1 => days.len() as i64 + i64::from(position),
            0 => return Err(RecurError::InvalidValue("BYSETPOS")),
        };
        if usize::try_from(index).ok().and_then(|index| days.get(index)) == Some(&date.day) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn matches_weekday(values: &[i32], weekday: i64) -> bool {
    values.iter().any(|value| i64::from(value.rem_euclid(8)) % 7 == weekday)
}

fn matches_number(values: &[i32], value: i64, mut maximum: i64) -> bool {
    values.is_empty()
        || values.iter().any(|&entry| {
            let entry = i64::from(entry);
            if entry > 0 {
                entry == value
            } else {
                // The original filter accumulates successive negative offsets.
                maximum += entry;
                maximum == value
            }
        })
}

fn advance(rule: &Recurrence, anchor: Wall, original_day: i64) -> Result<Wall, RecurError> {
    use Frequency::*;
    let interval = i64::from(rule.interval.max(1));
    let restore_day = rule.freq == Monthly && original_day > 28;
    let day = if restore_day { original_day } else { anchor.day };
    let calendar_step = matches!(rule.freq, Monthly | Yearly);

    // The month/day pattern repeats over the 400-year Gregorian cycle.
    for attempt in 1..=4800 {
        let mut next = anchor;
        let step = interval * attempt;
        match rule.freq {
            Secondly => next.second += step,
            Minutely => next.minute += step,
            Hourly => next.hour += step,
            Daily => next.day += step,
            Weekly => next.day += step * 7,
            Monthly => next.month += step,
            Yearly => next.year += step,
        }
        if restore_day {
            next.day = day;
        }
        next = Wall::from_seconds(next.seconds()?);
        if restore_day && next.day <= 3 && next.day != day {
            // Android keeps the overflow month in play for BYDAY/BYMONTHDAY.
            next.month -= 1;
            next.day = anchor.day - next.day;
            return Ok(next);
        }
        if !calendar_step || next.day == day {
            return Ok(next);
        }
    }
    Err(RecurError::InvalidValue("INTERVAL"))
}

#[derive(Clone, Copy)]
struct Wall {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl Wall {
    fn from_seconds(seconds: i64) -> Self {
        let (year, month, day) = civil_from_days(seconds.div_euclid(DAY));
        let time = seconds.rem_euclid(DAY);
        Self {
            year,
            month,
            day,
            hour: time / 3600,
            minute: time / 60 % 60,
            second: time % 60,
        }
    }

    fn civil_day(self) -> i64 {
        let month = self.month - 1;
        days_from_civil(
            self.year + month.div_euclid(12),
            month.rem_euclid(12) + 1,
            self.day,
        )
    }

    fn weekday(self) -> i64 {
        (self.civil_day() + 4).rem_euclid(7)
    }

    fn seconds(self) -> Result<i64, RecurError> {
        self.civil_day()
            .checked_mul(DAY)
            .and_then(|date| date.checked_add(self.hour * 3600 + self.minute * 60 + self.second))
            .ok_or(RecurError::InvalidValue("date"))
    }
}

fn month_length(year: i64, month: i64) -> i64 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    DAYS_PER_MONTH[(month - 1) as usize] + i64::from(month == 2 && leap)
}

// Gregorian epoch-day arithmetic with a wide year for recurrence stepping.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year = year.rem_euclid(400);
    let month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month + 2) / 5 + day - 1;
    era * 146_097 + year * 365 + year / 4 - year / 100 + day_of_year - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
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
    (year + i64::from(month <= 2), month, day)
}

#[derive(Clone, Copy)]
enum Zone {
    Utc,
    NewYork,
    Shanghai,
}

impl Zone {
    fn parse(id: &str) -> Result<Self, RecurError> {
        match id {
            "UTC" => Ok(Self::Utc),
            "America/New_York" => Ok(Self::NewYork),
            "Asia/Shanghai" => Ok(Self::Shanghai),
            _ => Err(RecurError::InvalidValue("timezone")),
        }
    }

    fn to_wall(self, millis: i64) -> i64 {
        let seconds = millis.div_euclid(1000);
        seconds + self.offset_at(seconds)
    }

    fn to_utc(self, wall: i64) -> Result<i64, RecurError> {
        // Match the oracle Time shim's two offset lookups, including gaps
        // and overlaps. All bucket and count decisions precede this conversion.
        let first_offset = self.offset_at(wall);
        let offset = self.offset_at(wall - first_offset);
        (wall - offset)
            .checked_mul(1000)
            .ok_or(RecurError::InvalidValue("date"))
    }

    fn offset_at(self, seconds: i64) -> i64 {
        match self {
            Self::Utc => 0,
            Self::Shanghai => shanghai_offset(seconds),
            Self::NewYork => new_york_offset(seconds),
        }
    }
}

fn sunday(year: i64, month: i64, first_day: i64) -> i64 {
    let first = days_from_civil(year, month, first_day);
    first + (-(first + 4)).rem_euclid(7)
}

fn new_york_offset(seconds: i64) -> i64 {
    let (year, _, _) = civil_from_days(seconds.div_euclid(DAY));
    let last_march = || sunday(year, 3, 25);
    let last_april = || sunday(year, 4, 24);
    let last_september = || sunday(year, 9, 24);
    let last_october = || sunday(year, 10, 25);

    let (start, end) = match year {
        ..=1917 => return -5 * 3600,
        1918..=1920 => (last_march(), last_october()),
        1921..=1941 | 1946..=1954 => (last_april(), last_september()),
        1942..=1945 => (days_from_civil(1942, 2, 9), days_from_civil(1945, 9, 30)),
        1974 => (days_from_civil(year, 1, 6), last_october()),
        1975 => (days_from_civil(year, 2, 23), last_october()),
        1955..=1986 => (last_april(), last_october()),
        1987..=2006 => (sunday(year, 4, 1), last_october()),
        _ => (sunday(year, 3, 8), sunday(year, 11, 1)),
    };
    if (start * DAY + 7 * 3600..end * DAY + 6 * 3600).contains(&seconds) {
        -4 * 3600
    } else {
        -5 * 3600
    }
}

// UTC transition fields from java.util.TimeZone, the fixture's offset provider.
const SHANGHAI_TRANSITIONS: &[(i64, i64, i64, i64, i64)] = &[
    (1919, 4, 12, 16, 9),
    (1919, 9, 30, 15, 8),
    (1940, 5, 31, 16, 9),
    (1940, 10, 12, 15, 8),
    (1941, 3, 14, 16, 9),
    (1941, 11, 1, 15, 8),
    (1942, 1, 30, 16, 9),
    (1945, 9, 1, 15, 8),
    (1946, 5, 14, 16, 9),
    (1946, 9, 30, 15, 8),
    (1947, 4, 14, 16, 9),
    (1947, 10, 31, 15, 8),
    (1948, 4, 30, 16, 9),
    (1948, 9, 30, 15, 8),
    (1949, 4, 30, 16, 9),
    (1949, 5, 27, 15, 8),
    (1986, 5, 3, 18, 9),
    (1986, 9, 13, 17, 8),
    (1987, 4, 11, 18, 9),
    (1987, 9, 12, 17, 8),
    (1988, 4, 16, 18, 9),
    (1988, 9, 10, 17, 8),
    (1989, 4, 15, 18, 9),
    (1989, 9, 16, 17, 8),
    (1990, 4, 14, 18, 9),
    (1990, 9, 15, 17, 8),
    (1991, 4, 13, 18, 9),
    (1991, 9, 14, 17, 8),
];

fn shanghai_offset(seconds: i64) -> i64 {
    if seconds >= days_from_civil(1991, 9, 15) * DAY {
        return 8 * 3600;
    }
    if (days_from_civil(1900, 1, 1) * DAY
        ..days_from_civil(1901, 1, 1) * DAY - 29_143)
        .contains(&seconds)
    {
        return 29_143;
    }
    let index = SHANGHAI_TRANSITIONS.partition_point(|&(year, month, day, hour, _)| {
        days_from_civil(year, month, day) * DAY + hour * 3600 <= seconds
    });
    index
        .checked_sub(1)
        .map_or(8 * 3600, |index| SHANGHAI_TRANSITIONS[index].4 * 3600)
}
