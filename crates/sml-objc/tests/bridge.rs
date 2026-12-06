use sml_capi::{INVALID_ARG, NO_SPACE, OK};
use sml_objc::*;
use std::ffi::{c_char, CStr};
use std::ptr;

#[test]
fn lunar_round_trip_preserves_leap_month_and_rejects_invalid_input() {
    let mut lunar = LunarC {
        year: 0,
        month: 0,
        day: 0,
        is_leap_month: false,
    };
    let mut gregorian = YmdC {
        year: 0,
        month: 0,
        day: 0,
    };
    unsafe {
        assert_eq!(sml_objc_lunar_from_gregorian(2023, 3, 22, &mut lunar), OK);
        assert_eq!((lunar.year, lunar.month, lunar.day), (2023, 2, 1));
        assert!(lunar.is_leap_month);
        assert_eq!(sml_objc_lunar_to_gregorian(&lunar, &mut gregorian), OK);
        assert_eq!((gregorian.year, gregorian.month, gregorian.day), (2023, 3, 22));
        assert_eq!(
            sml_objc_lunar_from_gregorian(2023, 2, 29, &mut lunar),
            INVALID_ARG
        );
        assert_eq!((lunar.year, lunar.month, lunar.day), (2023, 2, 1));
        assert!(lunar.is_leap_month);
        lunar.day = 31;
        assert_eq!(
            sml_objc_lunar_to_gregorian(&lunar, &mut gregorian),
            INVALID_ARG
        );
        assert_eq!((gregorian.year, gregorian.month, gregorian.day), (2023, 3, 22));
        assert_eq!(
            sml_objc_lunar_from_gregorian(2023, 3, 22, ptr::null_mut()),
            INVALID_ARG
        );
    }
}

#[test]
fn rule_queries_required_capacity_and_rejects_freed_handle() {
    const DAY: i64 = 86_400_000;
    let handle = unsafe { sml_objc_rrule_parse(c"FREQ=DAILY;COUNT=3".as_ptr()) };
    assert!(handle >= 8);
    let mut written = 0;
    let mut output = [-1; 3];
    unsafe {
        assert_eq!(sml_objc_rrule_parse(ptr::null()), 0);
        assert_eq!(
            sml_objc_rrule_expand(handle, 0, DAY * 3, ptr::null_mut(), 0, &mut written),
            NO_SPACE
        );
        assert_eq!(written, 3);
        assert_eq!(
            sml_objc_rrule_expand(handle, 0, DAY * 3, output.as_mut_ptr(), 2, &mut written),
            NO_SPACE
        );
        assert_eq!(written, 3);
        assert_eq!(output, [-1; 3]);
        assert_eq!(
            sml_objc_rrule_expand(
                handle,
                0,
                DAY * 3,
                output.as_mut_ptr(),
                output.len(),
                &mut written,
            ),
            OK
        );
        assert_eq!(written, 3);
        assert_eq!(output, [0, DAY, DAY * 2]);
        assert_eq!(sml_objc_rrule_free(handle), OK);
        assert_eq!(
            sml_objc_rrule_expand(handle, 0, DAY * 3, ptr::null_mut(), 0, &mut written),
            INVALID_ARG
        );
        assert_eq!(written, 0);
    }
    assert_eq!(sml_objc_rrule_free(handle), INVALID_ARG);
}

#[test]
fn weather_strings_are_utf8_and_borrowed() {
    let mut weather = WeatherInfoC {
        icon: ptr::null(),
        name_zh: ptr::null(),
        name_en: ptr::null(),
    };
    unsafe {
        assert_eq!(
            CStr::from_ptr(sml_objc_bridge_version()).to_str().unwrap(),
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(sml_objc_weather_info(61, &mut weather), OK);
        assert_eq!(CStr::from_ptr(weather.icon), c"rain-light");
        assert_eq!(CStr::from_ptr(weather.name_zh), c"小雨");
        assert_eq!(CStr::from_ptr(weather.name_en), c"Light rain");
        let icon = weather.icon;
        assert_eq!(sml_objc_weather_info(-1, &mut weather), INVALID_ARG);
        assert_eq!(weather.icon, icon);
        let sunny = sml_objc_ios_weather_icon(c"00".as_ptr());
        assert_eq!(CStr::from_ptr(sunny), c"Sunny");
        assert_eq!(sml_objc_ios_weather_icon(c"00".as_ptr()), sunny);
        assert_eq!(
            CStr::from_ptr(sml_objc_ios_weather_icon(c"99".as_ptr())),
            c"Unknown"
        );
        assert!(sml_objc_ios_weather_icon(c"0".as_ptr()).is_null());
        assert!(sml_objc_ios_weather_icon(ptr::null()).is_null());
        let invalid_utf8 = [0xffu8, 0];
        assert!(sml_objc_ios_weather_icon(invalid_utf8.as_ptr().cast::<c_char>()).is_null());
        assert_eq!(
            CStr::from_ptr(sml_objc_ios_wind_direction(c"2".as_ptr())),
            c"East"
        );
        assert_eq!(
            CStr::from_ptr(sml_objc_ios_wind_speed_zh(c"0".as_ptr())),
            c"微风"
        );
        assert_eq!(
            CStr::from_ptr(sml_objc_ios_wind_speed_en(c"0".as_ptr())),
            c"<10m/h"
        );
    }
}
