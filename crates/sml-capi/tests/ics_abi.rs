use sml_capi::{sml_ics_component_count, sml_ics_escape_text, sml_ics_unescape_text, sml_string_free, INVALID_ARG, PARSE};
use std::ffi::{CStr, CString};
use std::ptr;

#[test]
fn text_roundtrips_and_releases_both_results() {
    let cases = [
        "", "ASCII", "hello world", ",", ";", "\\", "\n", "中文", "😀", "a,b",
        "a;b", "a\\b", "a\nb", ",;\\\n", "会议,提醒;明天", "😀,🌞;🚀", "two\nlines\n",
        "\\n", "a,,b", ";;", " leading and trailing ", "混合 UTF-8 😀\\,;\n",
    ];
    for case in cases {
        let input = CString::new(case).unwrap();
        let escaped = unsafe { sml_ics_escape_text(input.as_ptr()) };
        assert!(!escaped.is_null(), "escape: {case:?}");
        let decoded = unsafe { sml_ics_unescape_text(escaped) };
        assert!(!decoded.is_null(), "unescape: {case:?}");
        assert_eq!(unsafe { CStr::from_ptr(decoded) }.to_str().unwrap(), case);
        assert!(std::panic::catch_unwind(|| {
            sml_string_free(escaped);
            sml_string_free(decoded);
        }).is_ok());
    }
}

#[test]
fn invalid_text_inputs_return_null() {
    let invalid = [0xffu8, 0];
    for function in [sml_ics_escape_text, sml_ics_unescape_text] {
        assert!(unsafe { function(ptr::null()) }.is_null());
        assert!(unsafe { function(invalid.as_ptr().cast()) }.is_null());
    }
}

#[test]
fn counts_nested_and_top_level_components() {
    let input = CString::new("BEGIN:VCALENDAR\nBEGIN:VEVENT\nBEGIN:VALARM\nEND:VALARM\nEND:VEVENT\nBEGIN:VEVENT\nEND:VEVENT\nBEGIN:VTODO\nEND:VTODO\nEND:VCALENDAR\nBEGIN:VTODO\nEND:VTODO\n").unwrap();
    for (name, expected) in [("VCALENDAR", 1), ("vevent", 2), ("VTODO", 2), ("valarm", 1), ("VJOURNAL", 0)] {
        let name = CString::new(name).unwrap();
        assert_eq!(unsafe { sml_ics_component_count(input.as_ptr(), name.as_ptr()) }, expected);
    }
    let empty = c"";
    let invalid = [0xffu8, 0];
    assert_eq!(unsafe { sml_ics_component_count(ptr::null(), empty.as_ptr()) }, INVALID_ARG);
    assert_eq!(unsafe { sml_ics_component_count(input.as_ptr(), ptr::null()) }, INVALID_ARG);
    assert_eq!(unsafe { sml_ics_component_count(input.as_ptr(), empty.as_ptr()) }, INVALID_ARG);
    assert_eq!(unsafe { sml_ics_component_count(invalid.as_ptr().cast(), input.as_ptr()) }, PARSE);
    assert_eq!(unsafe { sml_ics_component_count(input.as_ptr(), invalid.as_ptr().cast()) }, PARSE);
}
