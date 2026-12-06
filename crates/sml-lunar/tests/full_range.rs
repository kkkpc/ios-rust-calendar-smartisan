use sml_lunar::{LunarDate, LunarError};

type Gregorian = (i32, u32, u32);

const FIRST: Gregorian = (1900, 1, 1);
const LAST: Gregorian = (2100, 12, 31);
const DB_FIRST: Gregorian = (1969, 12, 29);
const DB_LAST: Gregorian = (2038, 1, 3);
const DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
    "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
    "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
const MONTHS: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月",
    "腊月",
];
const TERMS: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨", "立夏", "小满", "芒种",
    "夏至", "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪",
    "大雪", "冬至",
];

fn gregorian(date: &str) -> Gregorian {
    let mut parts = date.split('-');
    let year = parts.next().unwrap().parse().unwrap();
    let month = parts.next().unwrap().parse().unwrap();
    let day = parts.next().unwrap().parse().unwrap();
    assert_eq!(parts.next(), None);
    (year, month, day)
}

fn next_gregorian((year, month, day): Gregorian) -> Gregorian {
    let days = match month {
        2 if year % 400 == 0 || year % 4 == 0 && year % 100 != 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day < days {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}

fn lunar(year: i32, month: u32, day: u32, is_leap_month: bool) -> LunarDate {
    LunarDate {
        year,
        month,
        day,
        is_leap_month,
    }
}

fn from((year, month, day): Gregorian) -> Result<LunarDate, LunarError> {
    LunarDate::from_gregorian(year, month, day)
}

fn label_matches(label: &str, expected: LunarDate, next: Option<LunarDate>) -> bool {
    if let Some(day) = DAYS.iter().position(|&name| name == label) {
        return expected.day as usize == day + 1;
    }
    if let Some(month) = MONTHS.iter().position(|&name| name == label) {
        return expected.day == 1 && expected.month as usize == month + 1;
    }
    let (month, day) = match label {
        "春节" => (1, 1),
        "元宵" => (1, 15),
        "端午" => (5, 5),
        "七夕" => (7, 7),
        "中秋" => (8, 15),
        "重阳" => (9, 9),
        "腊八" => (12, 8),
        "小年" => (12, 23),
        "除夕" => return next == Some(lunar(expected.year + 1, 1, 1, false)),
        _ => return TERMS.contains(&label),
    };
    (expected.month, expected.day, expected.is_leap_month) == (month, day, false)
}

#[test]
fn matches_every_day_in_both_directions() {
    let mut lines = include_str!("full_range.tsv").lines();
    assert_eq!(
        lines.next(),
        Some("gregorian\tlunar_year\tlunar_month\tlunar_day\tleap\tsource\tlunnarStr\tfestivalInLaw")
    );
    let mut next_civil = FIRST;
    let mut days = 0;
    let mut from_mismatch = 0;
    let mut to_mismatch = 0;
    let mut db_days = 0;
    let mut law_days = 0;
    let mut raw_label_conflicts = 0;
    let mut displayed_terms = 0;
    let mut new_years = Vec::new();

    for line in lines {
        let columns: Vec<_> = line.split('\t').collect();
        let [civil, year, month, day, leap, source, label, law] = columns[..] else {
            panic!("invalid fixture row {line}");
        };
        let civil = gregorian(civil);
        assert_eq!(civil, next_civil);
        next_civil = next_gregorian(civil);
        let expected = lunar(
            year.parse().unwrap(),
            month.parse().unwrap(),
            day.parse().unwrap(),
            match leap {
                "0" => false,
                "1" => true,
                _ => panic!("invalid leap flag {leap}"),
            },
        );

        let actual = from(civil);
        let db_day = (DB_FIRST..=DB_LAST).contains(&civil);
        let term = TERMS.contains(&label).then_some(label);
        displayed_terms += usize::from(term.is_some());
        if actual != Ok(expected) || actual.and_then(LunarDate::displayed_solar_term) != Ok(term) {
            if from_mismatch < 5 {
                eprintln!("from_gregorian {civil:?}: expected {expected:?} / {term:?}, got {actual:?}");
            }
            from_mismatch += 1;
        }
        let reverse = expected.to_gregorian();
        if reverse != Ok(civil) || reverse.and_then(from) != Ok(expected) {
            if to_mismatch < 5 {
                eprintln!("to_gregorian {expected:?}: expected {civil:?}, got {reverse:?}");
            }
            to_mismatch += 1;
        }
        if db_day {
            db_days += 1;
            assert_eq!(source, "db");
            assert!(matches!(law, "0" | "1"));
            law_days += usize::from(law == "1");
            let normalized = match civil {
                (1987, 5, 10) => Some("十三"),
                (1988, 5, 8) => Some("廿三"),
                _ => None,
            };
            if normalized.is_some() {
                assert_eq!(label, "初七");
                assert!(!label_matches(label, expected, None));
                raw_label_conflicts += 1;
            }
            let next = (label == "除夕").then(|| from(next_civil).unwrap());
            assert!(label_matches(normalized.unwrap_or(label), expected, next), "{line}");
        } else {
            assert_eq!((source, label, law), ("astronomy", "", ""));
        }
        if (expected.month, expected.day, expected.is_leap_month) == (1, 1, false) {
            assert_eq!(expected.year, civil.0);
            assert_eq!(db_day, label == "春节");
            new_years.push((days, civil));
        }
        days += 1;
    }

    println!("days={days} from_gregorian_mismatch={from_mismatch} to_gregorian_mismatch={to_mismatch}");
    println!("db_days={db_days} astronomy_days={} raw_label_conflicts={raw_label_conflicts} displayed_solar_terms={displayed_terms}", days - db_days);
    assert_eq!(next_civil, next_gregorian(LAST));
    assert_eq!((days, from_mismatch, to_mismatch), (73_414, 0, 0));
    assert_eq!((db_days, law_days), (24_843, 748));
    assert_eq!((raw_label_conflicts, displayed_terms), (2, 1_566));
    assert_eq!(new_years.len(), 201);
    for pair in new_years.windows(2) {
        let (left_day, left) = pair[0];
        let (right_day, right) = pair[1];
        assert_eq!(right.0, left.0 + 1);
        assert!(matches!(right_day - left_day, 353..=355 | 383..=385));
    }
    for (year, bounds) in [
        (1969, ((1969, 2, 17), (1970, 2, 6))),
        (2037, ((2037, 2, 15), (2038, 2, 4))),
    ] {
        assert_eq!((new_years[year - 1900].1, new_years[year - 1899].1), bounds);
    }
}

#[test]
fn validates_boundaries_and_leap_months() {
    for (civil, expected) in [
        (FIRST, lunar(1899, 12, 1, false)),
        ((1900, 1, 31), lunar(1900, 1, 1, false)),
        ((1900, 9, 23), lunar(1900, 8, 30, false)),
        ((1900, 9, 24), lunar(1900, 8, 1, true)),
        ((1900, 10, 22), lunar(1900, 8, 29, true)),
        ((1900, 10, 23), lunar(1900, 9, 1, false)),
        ((1969, 12, 28), lunar(1969, 11, 20, false)),
        (DB_FIRST, lunar(1969, 11, 21, false)),
        ((2000, 2, 5), lunar(2000, 1, 1, false)),
        ((2033, 8, 25), lunar(2033, 7, 1, true)),
        ((2033, 9, 22), lunar(2033, 7, 29, true)),
        ((2033, 12, 22), lunar(2033, 11, 1, false)),
        ((2034, 2, 19), lunar(2034, 1, 1, false)),
        (DB_LAST, lunar(2037, 11, 28, false)),
        ((2038, 1, 4), lunar(2037, 11, 29, false)),
        ((2100, 2, 9), lunar(2100, 1, 1, false)),
        (LAST, lunar(2100, 12, 1, false)),
    ] {
        assert_eq!(from(civil), Ok(expected), "{civil:?}");
        assert_eq!(expected.to_gregorian(), Ok(civil));
    }

    for civil in [(1899, 12, 31), (2101, 1, 1), (i32::MIN, 1, 1), (i32::MAX, 1, 1)] {
        assert_eq!(from(civil), Err(LunarError::OutOfRange));
    }
    for civil in [(1900, 2, 29), (2100, 2, 29), (2000, 2, 30), (2000, 0, 1), (2000, 1, 0), (2000, u32::MAX, 1)] {
        assert_eq!(from(civil), Err(LunarError::InvalidGregorianDate));
    }
    assert!(from((2000, 2, 29)).is_ok());
    for date in [lunar(1899, 11, 29, false), lunar(2100, 12, 2, false), lunar(i32::MAX, 1, 1, false)] {
        assert_eq!(date.to_gregorian(), Err(LunarError::OutOfRange));
    }
    for date in [
        lunar(2000, 1, 1, true),
        lunar(2033, 11, 1, true),
        lunar(2033, 7, 30, true),
        lunar(2000, 0, 1, false),
        lunar(2000, 1, u32::MAX, false),
    ] {
        assert_eq!(date.to_gregorian(), Err(LunarError::InvalidLunarDate));
    }
}
