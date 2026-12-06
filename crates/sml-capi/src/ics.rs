use crate::{INVALID_ARG, PANIC, PARSE};
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

/// Escapes ICS TEXT. The returned string comes from `CString::into_raw` and
/// must be released with `sml_string_free`; failure returns null.
///
/// # Safety
/// A non-null input must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_ics_escape_text(input: *const c_char) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| {
        if input.is_null() {
            return ptr::null_mut();
        }
        let Ok(input) = (unsafe { CStr::from_ptr(input) }).to_str() else {
            return ptr::null_mut();
        };
        CString::new(sml_ics::escape_text(input)).map(CString::into_raw).unwrap_or(ptr::null_mut())
    }))
    .unwrap_or(ptr::null_mut())
}

/// Unescapes ICS TEXT. The returned string comes from `CString::into_raw` and
/// must be released with `sml_string_free`; failure returns null.
///
/// # Safety
/// A non-null input must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_ics_unescape_text(input: *const c_char) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| {
        if input.is_null() {
            return ptr::null_mut();
        }
        let Ok(input) = (unsafe { CStr::from_ptr(input) }).to_str() else {
            return ptr::null_mut();
        };
        CString::new(sml_ics::unescape_text(input)).map(CString::into_raw).unwrap_or(ptr::null_mut())
    }))
    .unwrap_or(ptr::null_mut())
}

/// Counts matching components at every nesting level, ignoring ASCII case.
/// Null arguments or an empty name return INVALID_ARG; invalid UTF-8 returns
/// PARSE; a panic or a count exceeding i32::MAX returns PANIC. Counts can
/// overlap numerically with status constants.
///
/// # Safety
/// Each non-null argument must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_ics_component_count(input: *const c_char, name: *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if input.is_null() || name.is_null() {
            return INVALID_ARG;
        }
        let Ok(input) = (unsafe { CStr::from_ptr(input) }).to_str() else {
            return PARSE;
        };
        let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else {
            return PARSE;
        };
        if name.is_empty() {
            return INVALID_ARG;
        }
        let roots = sml_ics::parse(input);
        let mut pending: Vec<_> = roots.iter().collect();
        let mut count = 0i32;
        while let Some(component) = pending.pop() {
            if component.name.eq_ignore_ascii_case(name) {
                let Some(next) = count.checked_add(1) else { return PANIC };
                count = next;
            }
            pending.extend(&component.components);
        }
        count
    }))
    .unwrap_or(PANIC)
}
