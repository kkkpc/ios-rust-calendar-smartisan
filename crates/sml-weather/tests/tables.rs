use sml_weather::*;

type TableCase = (&'static str, &'static [(&'static str, &'static str)], fn(&str) -> Option<&'static str>);

#[test]
fn all_source_keys_match() {
    let tables: [TableCase; 4] = [
        (include_str!("../data/WeatherCode.tsv"), IOS_WEATHER_CODES, ios_weather_icon),
        (include_str!("../data/WindDirectionCode.tsv"), IOS_WIND_DIRECTIONS, ios_wind_direction),
        (include_str!("../data/WindSpeedCode.tsv"), IOS_WIND_SPEED_ZH, ios_wind_speed_zh),
        (include_str!("../data/WindSpeedCodeEn.tsv"), IOS_WIND_SPEED_EN, ios_wind_speed_en),
    ];
    for (source, table, lookup) in tables {
        let mut count = 0;
        for row in source.lines() {
            let (key, value) = row.split_once('\t').unwrap();
            assert_eq!(lookup(key), Some(value), "key {key}");
            count += 1;
        }
        assert_eq!(count, table.len());
        assert_eq!(lookup("invalid"), None);
        println!("source entries: {count}, matched: {count}, missing: 0");
    }
    assert_eq!(ios_weather_icon("99"), Some("Unknown"));
}
