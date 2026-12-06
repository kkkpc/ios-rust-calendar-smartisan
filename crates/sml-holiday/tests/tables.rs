use sml_holiday::{lookup, HolidayType};
use std::collections::BTreeMap;

fn attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_once(&format!("{key}=\""))?.1.split_once('"').map(|x| x.0)
}
fn parse_date(s: &str, year: i32) -> i64 {
    let v: Vec<i32> = s.split('/').map(|n| n.parse().unwrap()).collect();
    let (y, m, d) = if v.len() == 3 { (v[0], v[1], v[2]) } else { (year, v[0], v[1]) };
    sml_time::days_from_civil(y, m as u32, d as u32)
}
#[test]
fn every_xml_date_matches_lookup() {
    let mut expected = BTreeMap::new();
    for (xml, android) in [(include_str!("../data/ios-holidays.xml"), false), (include_str!("../data/android-holidays.xml"), true)] {
        let mut year = 0; let mut name = "";
        for line in xml.lines().map(str::trim) {
            if line.starts_with("<year ") { year = attr(line, "value").unwrap().parse().unwrap(); }
            if line.starts_with("<group ") { name = attr(line, "name").unwrap(); }
            if line.starts_with("<days ") && (!android || year > 2015) {
                let start = parse_date(attr(line, "start").unwrap(), year);
                let end = attr(line, "end").map(|s| parse_date(s, year)).unwrap_or(start);
                let kind = if attr(line, "type") == Some("working") { HolidayType::Workday } else { HolidayType::Holiday };
                for day in start..=end {
                    let (y,m,d) = sml_time::civil_from_days(day);
                    assert!(expected.insert(y*10000+m as i32*100+d as i32, (kind, name)).is_none());
                }
            }
        }
    }
    let mut holidays = 0; let mut workdays = 0;
    for (&date, &(kind, name)) in &expected {
        let value = lookup(date).unwrap();
        assert!(value.is_holiday); assert_eq!((value.holiday_type, value.name.as_str()), (kind, name));
        if kind == HolidayType::Holiday { holidays += 1 } else { workdays += 1 }
    }
    assert_eq!((expected.len(), holidays, workdays), (308, 251, 57));
    assert_eq!(include_str!("../data/holidays.csv").lines().count()-1, expected.len());
    println!("XML matched: {}, holidays: {holidays}, workdays: {workdays}", expected.len());
}
#[test]
fn make_up_days_and_uncovered_years() {
    for date in [20200119, 20200426, 20200509, 20200628, 20200927, 20201010] {
        let h = lookup(date).unwrap(); assert!(h.is_holiday); assert_eq!(h.holiday_type, HolidayType::Workday);
        println!("{date}: is_holiday={}, holiday_type={:?}, name={}", h.is_holiday, h.holiday_type, h.name);
    }
    for year in 2021..=2027 { assert_eq!(lookup(year * 10000 + 101), None); }
    assert_eq!(lookup(20200230), None);
}
