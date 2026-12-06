#![deny(unsafe_op_in_unsafe_fn)]

use std::fmt::{self, Display, Formatter};
use std::ops::Range;

mod expansion;

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Frequency {
    Secondly,
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    fn parse(value: &str) -> Result<Self, RecurError> {
        match value {
            "SECONDLY" => Ok(Self::Secondly),
            "MINUTELY" => Ok(Self::Minutely),
            "HOURLY" => Ok(Self::Hourly),
            "DAILY" => Ok(Self::Daily),
            "WEEKLY" => Ok(Self::Weekly),
            "MONTHLY" => Ok(Self::Monthly),
            "YEARLY" => Ok(Self::Yearly),
            _ => Err(RecurError::InvalidValue("FREQ")),
        }
    }
}

impl Display for Frequency {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Secondly => "SECONDLY",
            Self::Minutely => "MINUTELY",
            Self::Hourly => "HOURLY",
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecurWarning {
    UntilAndCount,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecurError {
    MissingFrequency,
    MalformedPart,
    EmptyValue(String),
    UnknownPart(String),
    DuplicatePart(String),
    InvalidValue(&'static str),
    Unsupported,
}

impl Display for RecurError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFrequency => f.write_str("missing FREQ"),
            Self::MalformedPart => f.write_str("expected an RRULE name=value part"),
            Self::EmptyValue(name) => write!(f, "empty value for {name}"),
            Self::UnknownPart(name) => write!(f, "unknown RRULE part {name}"),
            Self::DuplicatePart(name) => write!(f, "duplicate RRULE part {name}"),
            Self::InvalidValue(name) => write!(f, "invalid value for {name}"),
            Self::Unsupported => f.write_str("unsupported recurrence expansion"),
        }
    }
}

impl std::error::Error for RecurError {}

impl RecurError {
    /// Legacy spelling used by callers to map unsupported expansion to their ABI.
    #[allow(non_upper_case_globals)]
    pub const NotYetImplemented: Self = Self::Unsupported;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recurrence {
    pub freq: Frequency,
    pub interval: u32,
    pub count: Option<u32>,
    /// RFC 5545 basic date or date-time, including a trailing Z when supplied.
    pub until: Option<String>,
    pub bysecond: Vec<i32>,
    pub byminute: Vec<i32>,
    pub byhour: Vec<i32>,
    /// Encoded as ordinal * 8 + weekday, with Monday = 1 and Sunday = 7.
    /// A plain weekday has ordinal zero.
    pub byday: Vec<i32>,
    pub bymonthday: Vec<i32>,
    pub byyearday: Vec<i32>,
    pub byweekno: Vec<i32>,
    pub bymonth: Vec<i32>,
    pub bysetpos: Vec<i32>,
    /// Week start, Monday = 1 through Sunday = 7. None implies Monday.
    pub wkst: Option<i32>,
    pub warnings: Vec<RecurWarning>,
}

impl Recurrence {
    pub fn parse(input: &str) -> Result<Self, RecurError> {
        let input = input.trim().to_ascii_uppercase();
        let rule = input.strip_prefix("RRULE:").unwrap_or(&input);
        let mut recurrence = Self {
            freq: Frequency::Daily,
            interval: 1,
            count: None,
            until: None,
            bysecond: Vec::new(),
            byminute: Vec::new(),
            byhour: Vec::new(),
            byday: Vec::new(),
            bymonthday: Vec::new(),
            byyearday: Vec::new(),
            byweekno: Vec::new(),
            bymonth: Vec::new(),
            bysetpos: Vec::new(),
            wkst: None,
            warnings: Vec::new(),
        };
        let mut seen = std::collections::HashSet::new();

        for part in rule.split(';') {
            let (name, value) = part.split_once('=').ok_or(RecurError::MalformedPart)?;
            if name.is_empty() {
                return Err(RecurError::MalformedPart);
            }
            if value.is_empty() {
                return Err(RecurError::EmptyValue(name.into()));
            }
            if !seen.insert(name) {
                return Err(RecurError::DuplicatePart(name.into()));
            }

            match name {
                "FREQ" => recurrence.freq = Frequency::parse(value)?,
                "INTERVAL" => recurrence.interval = parse_unsigned(value, "INTERVAL")?.max(1),
                "COUNT" => {
                    let count = parse_unsigned(value, "COUNT")?;
                    if count == 0 {
                        return Err(RecurError::InvalidValue("COUNT"));
                    }
                    recurrence.count = Some(count);
                }
                "UNTIL" if valid_until(value) => recurrence.until = Some(value.into()),
                "UNTIL" => return Err(RecurError::InvalidValue("UNTIL")),
                "BYSECOND" => recurrence.bysecond = parse_list(value, "BYSECOND", 0, 60)?,
                "BYMINUTE" => recurrence.byminute = parse_list(value, "BYMINUTE", 0, 59)?,
                "BYHOUR" => recurrence.byhour = parse_list(value, "BYHOUR", 0, 23)?,
                "BYDAY" => recurrence.byday = value.split(',').map(parse_byday).collect::<Result<_, _>>()?,
                "BYMONTHDAY" => recurrence.bymonthday = parse_list(value, "BYMONTHDAY", -31, 31)?,
                "BYYEARDAY" => recurrence.byyearday = parse_list(value, "BYYEARDAY", -366, 366)?,
                "BYWEEKNO" => recurrence.byweekno = parse_list(value, "BYWEEKNO", -53, 53)?,
                "BYMONTH" => recurrence.bymonth = parse_list(value, "BYMONTH", 1, 12)?,
                "BYSETPOS" => recurrence.bysetpos = parse_list(value, "BYSETPOS", -366, 366)?,
                "WKST" => recurrence.wkst = Some(weekday_number(value).ok_or(RecurError::InvalidValue("WKST"))?),
                extension if extension.starts_with("X-") => {}
                _ => return Err(RecurError::UnknownPart(name.into())),
            }
        }
        if !seen.contains("FREQ") {
            return Err(RecurError::MissingFrequency);
        }
        if recurrence.until.is_some() && recurrence.count.is_some() {
            recurrence.warnings.push(RecurWarning::UntilAndCount);
        }
        Ok(recurrence)
    }

    /// Expands a UTC recurrence. The legacy interface returns Unsupported for
    /// a nonempty range that collapses to one Android Time second.
    pub fn expand(&self, dtstart_ms: i64, range: Range<i64>) -> Result<Vec<i64>, RecurError> {
        if range.start < range.end
            && range.end != -1
            && range.start.div_euclid(1000) == range.end.div_euclid(1000)
        {
            return Err(RecurError::Unsupported);
        }
        self.expand_in_timezone(dtstart_ms, range, "UTC")
    }

    /// Expands using Android's local wall-clock comparisons and millisecond output.
    /// The epoch instant supplies the wall fields of DTSTART, including for all-day values.
    pub fn expand_in_timezone(
        &self,
        dtstart_ms: i64,
        range: Range<i64>,
        timezone: &str,
    ) -> Result<Vec<i64>, RecurError> {
        self.expand_with_exrules(dtstart_ms, range, timezone, &[])
    }

    /// Expands an inclusion rule and removes instances generated by its EXRULEs.
    pub fn expand_with_exrules(
        &self,
        dtstart_ms: i64,
        range: Range<i64>,
        timezone: &str,
        exrules: &[Self],
    ) -> Result<Vec<i64>, RecurError> {
        expansion::expand(self, dtstart_ms, range, timezone, exrules)
    }
}

fn parse_unsigned(value: &str, name: &'static str) -> Result<u32, RecurError> {
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(RecurError::InvalidValue(name));
    }
    value.parse().map_err(|_| RecurError::InvalidValue(name))
}

fn parse_list(value: &str, name: &'static str, min: i32, max: i32) -> Result<Vec<i32>, RecurError> {
    value
        .split(',')
        .map(|item| {
            if min >= 0 && !item.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(RecurError::InvalidValue(name));
            }
            let number = item.parse().map_err(|_| RecurError::InvalidValue(name))?;
            if (min..=max).contains(&number) && (number != 0 || min == 0) {
                Ok(number)
            } else {
                Err(RecurError::InvalidValue(name))
            }
        })
        .collect()
}

fn weekday_number(value: &str) -> Option<i32> {
    WEEKDAYS.iter().position(|&day| day == value).map(|index| index as i32 + 1)
}

fn parse_byday(value: &str) -> Result<i32, RecurError> {
    let invalid = RecurError::InvalidValue("BYDAY");
    let split = value.len().checked_sub(2).ok_or_else(|| invalid.clone())?;
    let (ordinal, weekday) = value.split_at_checked(split).ok_or_else(|| invalid.clone())?;
    let weekday = weekday_number(weekday).ok_or_else(|| invalid.clone())?;
    if ordinal.is_empty() {
        return Ok(weekday);
    }
    let ordinal: i32 = ordinal.parse().map_err(|_| invalid.clone())?;
    if ordinal == 0 || !(-53..=53).contains(&ordinal) {
        return Err(invalid);
    }
    Ok(ordinal * 8 + weekday)
}

fn valid_until(value: &str) -> bool {
    let bytes = value.as_bytes();
    let date = match bytes {
        date if date.len() == 8 => date,
        [date @ .., b'T', h1, h2, m1, m2, s1, s2]
        | [date @ .., b'T', h1, h2, m1, m2, s1, s2, b'Z'] if date.len() == 8 => {
            if !matches!(decimal(&[*h1, *h2]), Some(0..=23))
                || !matches!(decimal(&[*m1, *m2]), Some(0..=59))
                || !matches!(decimal(&[*s1, *s2]), Some(0..=60))
            {
                return false;
            }
            date
        }
        _ => return false,
    };
    let (Some(year), Some(month), Some(day)) = (
        decimal(&date[..4]), decimal(&date[4..6]), decimal(&date[6..]),
    ) else {
        return false;
    };
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => return false,
    };
    (1..=month_days).contains(&day)
}

fn decimal(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0, |number, byte| {
        byte.is_ascii_digit().then(|| number * 10 + u32::from(byte - b'0'))
    })
}

fn weekday_name(day: i32) -> Result<&'static str, fmt::Error> {
    let index = usize::try_from(day - 1).map_err(|_| fmt::Error)?;
    WEEKDAYS.get(index).copied().ok_or(fmt::Error)
}

impl Display for Recurrence {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "FREQ={}", self.freq)?;
        if let Some(until) = &self.until {
            write!(f, ";UNTIL={until}")?;
        }
        if let Some(count) = self.count {
            write!(f, ";COUNT={count}")?;
        }
        if self.interval != 1 {
            write!(f, ";INTERVAL={}", self.interval)?;
        }
        for (name, values) in [
            ("BYSECOND", &self.bysecond), ("BYMINUTE", &self.byminute),
            ("BYHOUR", &self.byhour), ("BYDAY", &self.byday),
            ("BYMONTHDAY", &self.bymonthday), ("BYYEARDAY", &self.byyearday),
            ("BYWEEKNO", &self.byweekno), ("BYMONTH", &self.bymonth), ("BYSETPOS", &self.bysetpos),
        ] {
            if values.is_empty() {
                continue;
            }
            write!(f, ";{name}=")?;
            for (index, &value) in values.iter().enumerate() {
                if index > 0 {
                    f.write_str(",")?;
                }
                if name == "BYDAY" {
                    let ordinal = value.div_euclid(8);
                    if ordinal != 0 {
                        write!(f, "{ordinal}")?;
                    }
                    f.write_str(weekday_name(value.rem_euclid(8))?)?;
                } else {
                    write!(f, "{value}")?;
                }
            }
        }
        if let Some(wkst) = self.wkst {
            write!(f, ";WKST={}", weekday_name(wkst)?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(input: &str) -> Recurrence {
        let rule = Recurrence::parse(input).unwrap();
        let canonical = rule.to_string();
        let reparsed = Recurrence::parse(&canonical).unwrap();
        assert_eq!(reparsed, rule);
        assert_eq!(reparsed.to_string(), canonical);
        rule
    }

    #[test]
    fn weekly_interval_and_weekdays() {
        let rule = roundtrip("FREQ=WEEKLY;BYDAY=MO,WE;INTERVAL=2");
        assert_eq!(rule.freq, Frequency::Weekly);
        assert_eq!(rule.interval, 2);
        assert_eq!(rule.byday, [1, 3]);
    }

    #[test]
    fn monthly_negative_day_and_set_position() {
        let rule = roundtrip("FREQ=MONTHLY;BYMONTHDAY=-1;BYSETPOS=1");
        assert_eq!(rule.bymonthday, [-1]);
        assert_eq!(rule.bysetpos, [1]);
    }

    #[test]
    fn count_and_until_are_kept_with_warning() {
        let rule = roundtrip("FREQ=DAILY;COUNT=3;UNTIL=20240229T120000Z");
        assert_eq!(rule.count, Some(3));
        assert_eq!(rule.until.as_deref(), Some("20240229T120000Z"));
        assert_eq!(rule.warnings, [RecurWarning::UntilAndCount]);
    }

    #[test]
    fn zero_interval_is_normalized() {
        let rule = roundtrip("FREQ=DAILY;INTERVAL=0");
        assert_eq!(rule.interval, 1);
        assert_eq!(rule.to_string(), "FREQ=DAILY");
    }

    #[test]
    fn count_and_until_stop_expansion_in_android_order() {
        let day = 86_400_000;
        let start = 1_704_067_200_000;
        let range = start..start + 20 * day;
        for text in [
            "FREQ=DAILY;COUNT=2;UNTIL=20240113T000000Z",
            "FREQ=DAILY;COUNT=8;UNTIL=20240102T000000Z",
        ] {
            let rule = Recurrence::parse(text).unwrap();
            assert_eq!(
                rule.expand(start, range.clone()),
                Ok(vec![start, start + day])
            );
        }

        let rule = Recurrence::parse("FREQ=DAILY;COUNT=1;BYDAY=FR;UNTIL=20240113T000000Z").unwrap();
        assert_eq!(
            rule.expand(start, range),
            Ok(vec![start, start + 4 * day, start + 11 * day])
        );
    }

    #[test]
    fn exrule_counts_its_first_matching_candidate() {
        let day = 86_400_000;
        let start = 1_704_067_200_000;
        let rule = Recurrence::parse("FREQ=DAILY;COUNT=7").unwrap();
        let exrule = Recurrence::parse("FREQ=DAILY;BYDAY=TU,WE,TH;COUNT=3").unwrap();
        assert_eq!(
            rule.expand_with_exrules(start, start..start + 7 * day, "UTC", &[exrule]),
            Ok(vec![start, start + 4 * day, start + 5 * day, start + 6 * day])
        );
    }

    #[test]
    fn wall_range_keeps_occurrence_shifted_by_dst_gap() {
        let start = 1_709_969_400_000; // 02:30 EST on March 9, 2024.
        let gap_occurrence = 1_710_052_200_000;
        let lower = gap_occurrence + 15 * 60_000;
        let end = start + 2 * 86_400_000;
        let rule = Recurrence::parse("FREQ=DAILY;COUNT=2").unwrap();
        assert_eq!(
            rule.expand_in_timezone(start, lower..end, "America/New_York"),
            Ok(vec![gap_occurrence])
        );
    }

    #[test]
    fn empty_value_is_rejected() {
        assert_eq!(Recurrence::parse("FREQ=DAILY;BYDAY="), Err(RecurError::EmptyValue("BYDAY".into())));
    }

    #[test]
    fn secondly_roundtrip_and_expansion_status() {
        let rule = roundtrip("FREQ=SECONDLY");
        assert_eq!(rule.freq, Frequency::Secondly);
        assert_eq!(rule.expand(0, 0..10_000), Ok(vec![0]));

        let rule = roundtrip("FREQ=SECONDLY;COUNT=4;BYHOUR=0;BYMINUTE=0;BYSECOND=0,1,2,3");
        assert_eq!(rule.expand(0, 0..10_000), Ok(vec![0, 1000, 2000, 3000]));
    }

    #[test]
    fn parses_remaining_parts_and_ignores_extensions() {
        let rule = roundtrip("rrule:freq=yearly;bysecond=0,60;byminute=0,59;byhour=0,23;byday=-2tu,+1fr;byyearday=-366;byweekno=53;bymonth=12;wkst=su;x-vendor=anything");
        assert_eq!(rule.bysecond, [0, 60]);
        assert_eq!(rule.byday, [-14, 13]);
        assert_eq!(rule.wkst, Some(7));
        assert!(!rule.to_string().contains("X-VENDOR"));
    }

    #[test]
    fn rejects_duplicates_unknown_parts_and_invalid_values() {
        for (input, expected) in [
            ("FREQ=DAILY;freq=WEEKLY", RecurError::DuplicatePart("FREQ".into())),
            ("FREQ=DAILY;OTHER=YES", RecurError::UnknownPart("OTHER".into())),
            ("FREQ=DAILY;X-A=1;x-a=2", RecurError::DuplicatePart("X-A".into())),
            ("FREQ=DAILY;UNTIL=20230229", RecurError::InvalidValue("UNTIL")),
            ("FREQ=DAILY;BYMONTHDAY=0", RecurError::InvalidValue("BYMONTHDAY")),
            ("FREQ=DAILY;BYDAY=😀", RecurError::InvalidValue("BYDAY")),
        ] {
            assert_eq!(Recurrence::parse(input), Err(expected));
        }
    }
}
