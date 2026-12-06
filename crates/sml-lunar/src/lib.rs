#![deny(unsafe_op_in_unsafe_fn)]

mod data;

use std::{fmt, sync::OnceLock};

const FIRST_YEAR: i32 = 1900;
const LAST_YEAR: i32 = 2100;
const DAY_LIMIT: i32 = year_start(LAST_YEAR + 1);
const MONTH_STARTS: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub is_leap_month: bool,
}

impl LunarDate {
    /// Converts a Gregorian date from 1900-01-01 through 2100-12-31, inclusive.
    pub fn from_gregorian(year: i32, month: u32, day: u32) -> Result<Self, LunarError> {
        let offset = gregorian_offset(year, month, day)?;
        let index = data::MONTHS.partition_point(|entry| entry.start <= offset);
        let entry = data::MONTHS[index - 1];
        Ok(Self {
            year: entry.year,
            month: entry.month,
            day: (offset - entry.start + 1) as u32,
            is_leap_month: entry.is_leap,
        })
    }

    /// Converts a lunar date whose Gregorian equivalent is in the supported range.
    pub fn to_gregorian(self) -> Result<(i32, u32, u32), LunarError> {
        Ok(gregorian_from_offset(self.offset()?))
    }

    /// Returns the solar term shown by the iOS database on this date, if present.
    ///
    /// Dates outside the database and dates whose display label is something
    /// other than a solar term return `None`.
    pub fn displayed_solar_term(self) -> Result<Option<&'static str>, LunarError> {
        let offset = self.offset()?;
        Ok(data::DISPLAYED_SOLAR_TERMS
            .binary_search_by_key(&offset, |&(day, _)| day)
            .ok()
            .map(|index| data::DISPLAYED_SOLAR_TERMS[index].1))
    }

    fn offset(self) -> Result<i32, LunarError> {
        if !(FIRST_YEAR - 1..=LAST_YEAR).contains(&self.year) {
            return Err(LunarError::OutOfRange);
        }
        if !(1..=12).contains(&self.month) || !(1..=30).contains(&self.day) {
            return Err(LunarError::InvalidLunarDate);
        }
        let key = (self.year, self.month, self.is_leap_month);
        let index = data::MONTHS
            .binary_search_by_key(&key, LunarMonth::key)
            .map_err(|_| LunarError::InvalidLunarDate)?;
        let entry = data::MONTHS[index];
        if self.day > entry.length {
            return Err(LunarError::InvalidLunarDate);
        }
        let offset = entry.start + self.day as i32 - 1;
        if !(0..DAY_LIMIT).contains(&offset) {
            return Err(LunarError::OutOfRange);
        }
        Ok(offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LunarError {
    DataNotLoaded,
    EmptyData,
    AlreadyLoaded,
    OutOfRange,
    InvalidGregorianDate,
    InvalidLunarDate,
}

impl fmt::Display for LunarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DataNotLoaded => "lunar data is not loaded",
            Self::EmptyData => "injected lunar data is empty",
            Self::AlreadyLoaded => "lunar data was already injected",
            Self::OutOfRange => "date is outside Gregorian 1900-01-01 through 2100-12-31",
            Self::InvalidGregorianDate => "invalid Gregorian date",
            Self::InvalidLunarDate => "invalid lunar date",
        })
    }
}

impl std::error::Error for LunarError {}

#[derive(Clone, Copy)]
struct LunarMonth {
    start: i32,
    year: i32,
    month: u32,
    is_leap: bool,
    length: u32,
}

impl LunarMonth {
    const fn new(start: i32, year: i32, month: u32, is_leap: bool, length: u32) -> Self {
        Self {
            start,
            year,
            month,
            is_leap,
            length,
        }
    }

    fn key(&self) -> (i32, u32, bool) {
        (self.year, self.month, self.is_leap)
    }
}

const fn year_start(year: i32) -> i32 {
    let previous = year - 1;
    let base = FIRST_YEAR - 1;
    (year - FIRST_YEAR) * 365 + previous / 4 - previous / 100 + previous / 400
        - (base / 4 - base / 100 + base / 400)
}

fn month_start(year: i32, month: usize) -> i32 {
    let after_february = month > 2;
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    MONTH_STARTS[month - 1] + i32::from(after_february && leap_year)
}

fn gregorian_offset(year: i32, month: u32, day: u32) -> Result<i32, LunarError> {
    if !(FIRST_YEAR..=LAST_YEAR).contains(&year) {
        return Err(LunarError::OutOfRange);
    }
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(LunarError::InvalidGregorianDate);
    }
    let start = year_start(year) + month_start(year, month as usize);
    let end = if month == 12 {
        year_start(year + 1)
    } else {
        year_start(year) + month_start(year, month as usize + 1)
    };
    let offset = start + day as i32 - 1;
    if offset >= end {
        return Err(LunarError::InvalidGregorianDate);
    }
    Ok(offset)
}

fn gregorian_from_offset(offset: i32) -> (i32, u32, u32) {
    // With at most 201 years in the table, division by 365 can overshoot by
    // at most one year.
    let mut year = FIRST_YEAR + offset / 365;
    if offset < year_start(year) {
        year -= 1;
    }
    let day_of_year = offset - year_start(year);
    let mut month = 12;
    while day_of_year < month_start(year, month) {
        month -= 1;
    }
    let day = day_of_year - month_start(year, month) + 1;
    (year, month as u32, day as u32)
}

#[derive(Default)]
pub struct LunarCalendar {
    data: OnceLock<Box<[u8]>>,
}

impl LunarCalendar {
    pub const fn new() -> Self {
        Self {
            data: OnceLock::new(),
        }
    }

    /// Retains the opaque bytes accepted by the legacy injection interface.
    /// Date conversions use the embedded calendar.
    pub fn set_data(&self, data: impl Into<Box<[u8]>>) -> Result<(), LunarError> {
        let data = data.into();
        if data.is_empty() {
            return Err(LunarError::EmptyData);
        }
        self.data.set(data).map_err(|_| LunarError::AlreadyLoaded)
    }

    pub fn from_gregorian(&self, year: i32, month: u32, day: u32) -> Result<LunarDate, LunarError> {
        LunarDate::from_gregorian(year, month, day)
    }

    pub fn to_gregorian(&self, date: LunarDate) -> Result<(i32, u32, u32), LunarError> {
        date.to_gregorian()
    }
}

static DEFAULT_CALENDAR: LunarCalendar = LunarCalendar::new();

pub fn set_data(data: impl Into<Box<[u8]>>) -> Result<(), LunarError> {
    DEFAULT_CALENDAR.set_data(data)
}

pub fn from_gregorian(year: i32, month: u32, day: u32) -> Result<LunarDate, LunarError> {
    LunarDate::from_gregorian(year, month, day)
}

pub fn to_gregorian(date: LunarDate) -> Result<(i32, u32, u32), LunarError> {
    date.to_gregorian()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_with_embedded_data_on_all_entry_points() {
        let calendar = LunarCalendar::new();
        let date = LunarDate {
            year: 2024,
            month: 1,
            day: 1,
            is_leap_month: false,
        };
        assert_eq!(from_gregorian(2024, 2, 10), Ok(date));
        assert_eq!(calendar.from_gregorian(2024, 2, 10), Ok(date));
        assert_eq!(calendar.to_gregorian(date), Ok((2024, 2, 10)));
        assert_eq!(to_gregorian(date), Ok((2024, 2, 10)));
    }

    #[test]
    fn injects_one_nonempty_table() {
        let calendar = LunarCalendar::new();
        assert_eq!(calendar.set_data(&[][..]), Err(LunarError::EmptyData));
        assert_eq!(calendar.set_data(&[1, 2, 3][..]), Ok(()));
        assert_eq!(calendar.set_data(&[4][..]), Err(LunarError::AlreadyLoaded));
        assert!(calendar.from_gregorian(2024, 2, 10).is_ok());
    }
}
