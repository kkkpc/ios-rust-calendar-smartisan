use sml_weather::WeatherCode;
use std::ffi::{CStr, CString};
use std::ptr;
use sml_capi::{sml_weather_info, WeatherInfoC, INVALID_ARG, OK};

#[test]
fn known_codes_and_c_info() {
    for code in [0, 61, 95] {
        let info = WeatherCode(code).info().unwrap();
        assert_eq!(WeatherCode(code).icon_cstr().unwrap().to_bytes_with_nul().last(), Some(&0));
        let mut out = WeatherInfoC { icon: ptr::null(), name_zh: ptr::null(), name_en: ptr::null() };
        assert_eq!(unsafe { sml_weather_info(code, &mut out) }, OK);
        assert_eq!(unsafe { CStr::from_ptr(out.icon) }.to_str().unwrap(), info.icon);
        assert_eq!(unsafe { CStr::from_ptr(out.name_zh) }.to_str().unwrap(), info.name_zh);
        assert_eq!(unsafe { CStr::from_ptr(out.name_en) }.to_str().unwrap(), info.name_en);
    }
    assert_eq!(unsafe { sml_weather_info(-1, ptr::null_mut()) }, INVALID_ARG);
}

#[test]
fn ios_mappings_and_invalid_input() {
    let code = CString::new("0").unwrap();
    let weather = CString::new("00").unwrap();
    unsafe {
        assert_eq!(CStr::from_ptr(sml_capi::sml_ios_weather_icon(weather.as_ptr())).to_bytes(), b"Sunny");
        assert_eq!(CStr::from_ptr(sml_capi::sml_ios_wind_direction(code.as_ptr())).to_bytes(), b"No wind");
        assert_eq!(CStr::from_ptr(sml_capi::sml_ios_wind_speed_zh(code.as_ptr())).to_str().unwrap(), "微风");
        assert_eq!(CStr::from_ptr(sml_capi::sml_ios_wind_speed_en(code.as_ptr())).to_bytes(), b"<10m/h");
        assert!(sml_capi::sml_ios_weather_icon(ptr::null()).is_null());
        assert!(sml_capi::sml_ios_weather_icon(code.as_ptr()).is_null());
    }
}
