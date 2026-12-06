#![deny(unsafe_op_in_unsafe_fn)]

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolidayKind {
    Holiday,
    Workday,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayEntry {
    pub ymd: i32,
    pub kind: HolidayKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolidayError {
    InvalidRow { line: usize },
    InvalidDate { line: usize },
    InvalidType { line: usize },
    DuplicateDate { line: usize },
}

#[derive(Debug, Default)]
pub struct HolidayTable {
    entries: BTreeMap<i32, HolidayEntry>,
}

impl HolidayTable {
    /// Reads date,type,name rows with an optional header. Dates use YYYY-MM-DD
    /// or YYYYMMDD. A quoted name may contain commas and doubled quotes.
    pub fn load_from_csv(csv: &str) -> Result<Self, HolidayError> {
        let mut table = Self::default();
        let mut lines = csv.trim_start_matches('\u{feff}').lines().enumerate()
            .filter(|(_, row)| !row.trim().is_empty()).peekable();
        if lines.peek().is_some_and(|(_, row)| row.trim() == "date,type,name") {
            lines.next();
        }

        for (index, row) in lines {
            let line = index + 1;
            let mut fields = row.splitn(3, ',');
            let (Some(date), Some(kind), Some(name)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(HolidayError::InvalidRow { line });
            };
            let ymd = parse_date(date.trim()).ok_or(HolidayError::InvalidDate { line })?;
            let kind = match kind.trim() {
                "holiday" => HolidayKind::Holiday,
                "workday" => HolidayKind::Workday,
                _ => return Err(HolidayError::InvalidType { line }),
            };
            let name = parse_name(name.trim()).ok_or(HolidayError::InvalidRow { line })?;
            let entry = HolidayEntry { ymd, kind, name };
            if table.entries.insert(ymd, entry).is_some() {
                return Err(HolidayError::DuplicateDate { line });
            }
        }
        Ok(table)
    }

    pub fn lookup(&self, ymd: i32) -> Option<HolidayEntry> {
        self.entries.get(&ymd).cloned()
    }
}

pub fn load_from_csv(csv: &str) -> Result<HolidayTable, HolidayError> {
    HolidayTable::load_from_csv(csv)
}

fn parse_date(date: &str) -> Option<i32> {
    let digits = match date.as_bytes() {
        [_, _, _, _, b'-', _, _, b'-', _, _] => date.replace('-', ""),
        [_, _, _, _, _, _, _, _] => date.to_owned(),
        _ => return None,
    };
    if digits.len() != 8 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let ymd: i32 = digits.parse().ok()?;
    let year = ymd / 10_000;
    let month = (ymd / 100 % 100) as u32;
    let day = (ymd % 100) as u32;
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = sml_time::days_from_civil(year, month, day);
    (sml_time::civil_from_days(days) == (year, month, day)).then_some(ymd)
}

fn parse_name(name: &str) -> Option<String> {
    if let Some(quoted) = name.strip_prefix('"') {
        let content = quoted.strip_suffix('"')?;
        let mut name = String::new();
        let mut chars = content.chars();
        while let Some(ch) = chars.next() {
            if ch == '"' && chars.next() != Some('"') {
                return None;
            }
            name.push(ch);
        }
        Some(name)
    } else {
        (!name.contains([',', '"'])).then(|| name.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_holiday_and_workday_with_names() {
        let table = HolidayTable::load_from_csv(
            "date,type,name\r\n2024-02-10,holiday,春节\r\n20240218,workday,\"补班, \"\"春节\"\"\"",
        ).unwrap();
        assert_eq!(table.lookup(20240210).unwrap().kind, HolidayKind::Holiday);
        let entry = table.lookup(20240218).unwrap();
        assert_eq!(entry.kind, HolidayKind::Workday);
        assert_eq!(entry.name, "补班, \"春节\"");
    }

    #[test]
    fn returns_none_for_a_missing_date() {
        let table = load_from_csv("2024-02-10,holiday,春节").unwrap();
        assert_eq!(table.lookup(20240211), None);
    }

    #[test]
    fn rejects_invalid_and_duplicate_rows() {
        for (input, expected) in [
            ("2023-02-29,holiday,Invalid", HolidayError::InvalidDate { line: 1 }),
            ("2024-02-29,special,Invalid", HolidayError::InvalidType { line: 1 }),
            ("2024-02-29,holiday,A\n20240229,workday,B", HolidayError::DuplicateDate { line: 2 }),
        ] {
            assert_eq!(load_from_csv(input).unwrap_err(), expected);
        }
    }
}

/// Android HolidaysProvider type values: 1 means working, 2 means holiday.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolidayType { Workday = 1, Holiday = 2 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holiday {
    /// True for both a listed holiday and a listed make-up working day.
    pub is_holiday: bool,
    pub holiday_type: HolidayType,
    pub name: String,
}

/// Queries the bundled source entries by YYYYMMDD. Unlisted dates return None.
pub fn lookup(ymd: i32) -> Option<Holiday> {
    static TABLE: std::sync::OnceLock<Result<HolidayTable, HolidayError>> = std::sync::OnceLock::new();
    let entry = TABLE.get_or_init(|| load_from_csv(include_str!("../data/holidays.csv"))).as_ref().ok()?.lookup(ymd)?;
    Some(Holiday { is_holiday: true, holiday_type: match entry.kind {
        HolidayKind::Holiday => HolidayType::Holiday, HolidayKind::Workday => HolidayType::Workday,
    }, name: entry.name })
}
