use std::ffi::{c_char, CStr, CString};
use std::ptr;
use sml_capi::{WeatherInfoC, OK};

extern "C" {
    fn sml_weather_info(code: i32, out: *mut WeatherInfoC) -> i32;
    fn sml_ios_weather_icon(code: *const c_char) -> *const c_char;
}

#[test]
fn c_symbols_have_expected_calling_convention() {
    let mut info = WeatherInfoC { icon: ptr::null(), name_zh: ptr::null(), name_en: ptr::null() };
    let key = CString::new("00").unwrap();
    unsafe {
        assert_eq!(sml_weather_info(0, &mut info), OK);
        assert_eq!(CStr::from_ptr(info.icon).to_bytes(), b"clear");
        assert_eq!(CStr::from_ptr(sml_ios_weather_icon(key.as_ptr())).to_bytes(), b"Sunny");
    }
}
