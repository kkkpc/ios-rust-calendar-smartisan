use sml_capi::*;
use std::ffi::{CStr, CString};
use std::ptr;

#[test]
fn lunar_roundtrips_twenty_four_dates() {
    for year in 2000..2024 {
        let mut lunar = LunarC { year: 0, month: 0, day: 0, is_leap_month: false };
        let mut result = YmdC { year: 0, month: 0, day: 0 };
        assert_eq!(unsafe { sml_lunar_from_gregorian(year, 2, 10, &mut lunar) }, OK);
        assert_eq!(unsafe { sml_lunar_to_gregorian(&lunar, &mut result) }, OK);
        assert_eq!((result.year, result.month, result.day), (year, 2, 10));
    }
}

#[test]
fn lunar_checks_invalid_and_solar_term() {
    let mut lunar = LunarC { year: 0, month: 0, day: 0, is_leap_month: false };
    assert_eq!(unsafe { sml_lunar_from_gregorian(2024, 2, 30, &mut lunar) }, INVALID_ARG);
    assert_eq!(unsafe { sml_lunar_from_gregorian(2024, 2, 4, &mut lunar) }, OK);
    let mut term = ptr::null();
    assert_eq!(unsafe { sml_lunar_solar_term(&lunar, &mut term) }, OK);
    if !term.is_null() { assert!(!unsafe { CStr::from_ptr(term) }.to_bytes().is_empty()); }
    assert_eq!(unsafe { sml_lunar_solar_term(ptr::null(), &mut term) }, INVALID_ARG);
}

#[test]
fn ics_roundtrips_twenty_four_texts_and_frees_results() {
    for i in 0..24 {
        let text = format!("日历 {i}, semi; slash\\ line\nnext");
        let input = CString::new(text.as_str()).unwrap();
        let escaped = unsafe { sml_ics_escape_text(input.as_ptr()) };
        assert!(!escaped.is_null());
        let restored = unsafe { sml_ics_unescape_text(escaped) };
        assert!(!restored.is_null());
        assert_eq!(unsafe { CStr::from_ptr(restored) }.to_str().unwrap(), text);
        sml_string_free(escaped);
        sml_string_free(restored);
    }
    sml_string_free(ptr::null_mut());
    assert!(unsafe { sml_ics_escape_text(ptr::null()) }.is_null());
    let invalid = [0xff_u8, 0];
    assert!(unsafe { sml_ics_unescape_text(invalid.as_ptr().cast()) }.is_null());
}
