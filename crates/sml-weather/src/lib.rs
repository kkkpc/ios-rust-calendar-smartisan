#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::CStr;

/// A WMO present-weather code, using the built-in subset exposed by [Self::info].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherCode(pub i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherInfo {
    pub icon: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
}

macro_rules! weather_codes {
    ($($code:literal => ($icon:literal, $zh:literal, $en:literal)),+ $(,)?) => {
        impl WeatherCode {
            fn entry(self) -> Option<(WeatherInfo, &'static CStr)> {
                match self.0 {
                    $($code => {
                        const ICON: &CStr = match CStr::from_bytes_with_nul(concat!($icon, "\0").as_bytes()) {
                            Ok(icon) => icon,
                            Err(_) => unreachable!(),
                        };
                        Some((WeatherInfo { icon: $icon, name_zh: $zh, name_en: $en }, ICON))
                    },)+
                    _ => None,
                }
            }
        }
    };
}

weather_codes! {
    0 => ("clear", "晴", "Clear"),
    1 => ("mostly-clear", "大部晴朗", "Mostly clear"),
    2 => ("partly-cloudy", "局部多云", "Partly cloudy"),
    3 => ("overcast", "阴", "Overcast"),
    45 => ("fog", "雾", "Fog"),
    48 => ("rime-fog", "雾凇", "Rime fog"),
    51 => ("drizzle-light", "轻度毛毛雨", "Light drizzle"),
    53 => ("drizzle", "毛毛雨", "Moderate drizzle"),
    55 => ("drizzle-heavy", "强毛毛雨", "Heavy drizzle"),
    56 => ("freezing-drizzle-light", "轻度冻毛毛雨", "Light freezing drizzle"),
    57 => ("freezing-drizzle-heavy", "强冻毛毛雨", "Heavy freezing drizzle"),
    61 => ("rain-light", "小雨", "Light rain"),
    63 => ("rain", "中雨", "Moderate rain"),
    65 => ("rain-heavy", "大雨", "Heavy rain"),
    66 => ("freezing-rain-light", "小冻雨", "Light freezing rain"),
    67 => ("freezing-rain-heavy", "强冻雨", "Heavy freezing rain"),
    71 => ("snow-light", "小雪", "Light snow"),
    73 => ("snow", "中雪", "Moderate snow"),
    75 => ("snow-heavy", "大雪", "Heavy snow"),
    77 => ("snow-grains", "米雪", "Snow grains"),
    80 => ("showers-light", "小阵雨", "Light rain showers"),
    81 => ("showers", "中阵雨", "Moderate rain showers"),
    82 => ("showers-heavy", "强阵雨", "Heavy rain showers"),
    85 => ("snow-showers-light", "小阵雪", "Light snow showers"),
    86 => ("snow-showers-heavy", "强阵雪", "Heavy snow showers"),
    95 => ("thunderstorm", "雷暴", "Thunderstorm"),
    96 => ("thunderstorm-hail", "雷暴伴小冰雹", "Thunderstorm with slight hail"),
    99 => ("thunderstorm-hail-heavy", "雷暴伴强冰雹", "Thunderstorm with heavy hail"),
}

impl WeatherCode {
    pub fn info(self) -> Option<WeatherInfo> {
        self.entry().map(|(info, _)| info)
    }

    pub fn icon_cstr(self) -> Option<&'static CStr> {
        self.entry().map(|(_, icon)| icon)
    }
}

/// Sixteen compass directions clockwise from north (0), with east at 4.
pub fn wind_direction(deg: f64) -> u8 {
    if !deg.is_finite() {
        return 0;
    }
    (((deg.rem_euclid(360.0) + 11.25) / 22.5) as u8) % 16
}

/// Beaufort force from a wind speed in meters per second.
pub fn wind_scale(speed_ms: f64) -> u8 {
    const THRESHOLDS: [f64; 12] = [0.3, 1.6, 3.4, 5.5, 8.0, 10.8, 13.9, 17.2, 20.8, 24.5, 28.5, 32.7];
    THRESHOLDS.iter().take_while(|&&threshold| speed_ms >= threshold).count() as u8
}

/// Original iOS resource-name tables, separate from the WMO API above.
pub const IOS_WEATHER_CODES: &[(&str, &str)] = &[
    ("00", "Sunny"),
    ("01", "Cloudy"),
    ("02", "Overcast"),
    ("03", "Shower"),
    ("04", "Thundershower"),
    ("05", "Thundershower with hail"),
    ("06", "Sleet"),
    ("07", "Light rain"),
    ("08", "Moderate rain"),
    ("09", "Heavy rain"),
    ("10", "Storm"),
    ("11", "Heavy storm"),
    ("12", "Severe storm"),
    ("13", "Snow flurry"),
    ("14", "Light snow"),
    ("15", "Moderate snow"),
    ("16", "Heavy snow"),
    ("17", "Snowstorm"),
    ("18", "Foggy"),
    ("19", "Ice rain"),
    ("20", "Duststorm"),
    ("21", "Light to moderate rain"),
    ("22", "Moderate to heavy rain"),
    ("23", "Heavy rain to storm"),
    ("24", "Storm to heavy storm"),
    ("25", "Heavy to severe storm"),
    ("26", "Light to moderate snow"),
    ("27", "Moderate to heavy snow"),
    ("28", "Heavy snow to snowstorm"),
    ("29", "Dust"),
    ("30", "Sand"),
    ("31", "Sandstorm"),
    ("53", "Haze"),
    ("99", "Unknown"),
];
pub const IOS_WIND_DIRECTIONS: &[(&str, &str)] = &[
    ("0", "No wind"),
    ("1", "Northeast"),
    ("2", "East"),
    ("3", "Southeast"),
    ("4", "South"),
    ("5", "Southwest"),
    ("6", "Northwest"),
    ("7", "Northwest"),
    ("8", "North"),
    ("9", "Whirl wind"),
];
pub const IOS_WIND_SPEED_ZH: &[(&str, &str)] = &[
    ("0", "微风"),
    ("1", "3-4级"),
    ("2", "4-5级"),
    ("3", "5-6级"),
    ("4", "6-7级"),
    ("5", "7-8级"),
    ("6", "8-9级"),
    ("7", "9-10级"),
    ("8", "10-11级"),
    ("9", "11-12级"),
];
pub const IOS_WIND_SPEED_EN: &[(&str, &str)] = &[
    ("0", "<10m/h"),
    ("1", "10~17m/h"),
    ("2", "17~25m/h"),
    ("3", "25~34m/h"),
    ("4", "34~43m/h"),
    ("5", "43~54m/h"),
    ("6", "54~65m/h"),
    ("7", "65~77m/h"),
    ("8", "77~89m/h"),
    ("9", "89~102m/h"),
];

fn lookup_code(table: &'static [(&str, &str)], code: &str) -> Option<&'static str> {
    table.iter().find(|(key, _)| *key == code).map(|(_, value)| *value)
}
/// iOS weather key to exact image resource name. Unknown keys return None;
/// the explicit key "99" maps to "Unknown".
pub fn ios_weather_icon(code: &str) -> Option<&'static str> { lookup_code(IOS_WEATHER_CODES, code) }
/// iOS wind direction key to the original English label.
pub fn ios_wind_direction(code: &str) -> Option<&'static str> { lookup_code(IOS_WIND_DIRECTIONS, code) }
/// iOS wind speed key to the original Chinese label.
pub fn ios_wind_speed_zh(code: &str) -> Option<&'static str> { lookup_code(IOS_WIND_SPEED_ZH, code) }
/// iOS wind speed key to the original English label.
pub fn ios_wind_speed_en(code: &str) -> Option<&'static str> { lookup_code(IOS_WIND_SPEED_EN, code) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_known_codes_and_handles_unknown_codes() {
        assert_eq!((0..100).filter(|&code| WeatherCode(code).info().is_some()).count(), 28);
        let rain = WeatherCode(61).info().unwrap();
        assert_eq!((rain.icon, rain.name_zh, rain.name_en), ("rain-light", "小雨", "Light rain"));
        assert_eq!(WeatherCode(61).icon_cstr().unwrap().to_bytes(), rain.icon.as_bytes());
        assert_eq!(WeatherCode(-1).info(), None);
    }

    #[test]
    fn direction_wraps_at_north_and_rounds_to_nearest_point() {
        assert_eq!(wind_direction(11.249), 0);
        assert_eq!(wind_direction(11.25), 1);
        assert_eq!(wind_direction(90.0), 4);
        assert_eq!(wind_direction(-22.5), 15);
        assert_eq!(wind_direction(348.75), 0);
        assert_eq!(wind_direction(360.0), 0);
    }

    #[test]
    fn beaufort_boundaries() {
        assert_eq!(wind_scale(-1.0), 0);
        assert_eq!(wind_scale(0.29), 0);
        assert_eq!(wind_scale(0.3), 1);
        assert_eq!(wind_scale(10.8), 6);
        assert_eq!(wind_scale(32.7), 12);
    }
}

