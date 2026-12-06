#![deny(unsafe_op_in_unsafe_fn)]

pub use sml_capi::{LunarC, WeatherInfoC, YmdC};
use sml_capi::PANIC;
use std::ffi::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");

/// Returns a process-lifetime UTF-8 version string.
#[no_mangle]
pub extern "C" fn sml_objc_bridge_version() -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| VERSION.as_ptr().cast())).unwrap_or(ptr::null())
}

/// Converts a Gregorian date. On error the output is unchanged.
///
/// # Safety
/// A non-null output must be aligned and writable for one LunarC.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_lunar_from_gregorian(
    year: i32,
    month: u32,
    day: u32,
    output: *mut LunarC,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_lunar_from_gregorian(year, month, day, output)
    }))
    .unwrap_or(PANIC)
}

/// Converts a lunar date. On error the output is unchanged.
///
/// # Safety
/// A non-null input must be aligned and readable for an initialized LunarC,
/// including a valid C boolean. A non-null output must be aligned and writable
/// for one YmdC.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_lunar_to_gregorian(input: *const LunarC, output: *mut YmdC) -> i32 {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_lunar_to_gregorian(input, output)
    }))
    .unwrap_or(PANIC)
}

/// Returns a caller-owned handle (at least 8), 0 for invalid input, or 5 on panic.
///
/// # Safety
/// A non-null input must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_rrule_parse(input: *const c_char) -> u64 {
    catch_unwind(AssertUnwindSafe(|| unsafe { sml_capi::sml_rrule_parse(input) }))
        .unwrap_or(PANIC as u64)
}

/// Expands within [start_ms, end_ms), using start_ms as DTSTART.
/// Returns NO_SPACE and sets written to the required count if capacity is too small.
///
/// # Safety
/// A non-null written pointer must be aligned and writable for one usize.
/// A non-null output with positive capacity must be aligned and writable for
/// capacity i64 values. The output and written regions must be disjoint.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_rrule_expand(
    handle: u64,
    start_ms: i64,
    end_ms: i64,
    output: *mut i64,
    capacity: usize,
    written: *mut usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_rrule_expand(handle, start_ms, end_ms, output, capacity, written)
    }))
    .unwrap_or(PANIC)
}

/// Releases an RRULE handle. Invalid or already released handles return INVALID_ARG.
#[no_mangle]
pub extern "C" fn sml_objc_rrule_free(handle: u64) -> i32 {
    catch_unwind(AssertUnwindSafe(|| sml_capi::sml_rrule_free(handle))).unwrap_or(PANIC)
}

/// Writes process-lifetime UTF-8 weather strings for a WMO code.
///
/// # Safety
/// A non-null output must be aligned and writable for one WeatherInfoC.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_weather_info(code: i32, output: *mut WeatherInfoC) -> i32 {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_weather_info(code, output)
    }))
    .unwrap_or(PANIC)
}

/// Returns a process-lifetime iOS weather resource name or NULL on failure.
///
/// # Safety
/// A non-null code must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_ios_weather_icon(code: *const c_char) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_ios_weather_icon(code)
    }))
    .unwrap_or(ptr::null())
}

/// Returns a process-lifetime iOS wind direction label or NULL on failure.
///
/// # Safety
/// A non-null code must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_ios_wind_direction(code: *const c_char) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_ios_wind_direction(code)
    }))
    .unwrap_or(ptr::null())
}

/// Returns a process-lifetime Chinese iOS wind speed label or NULL on failure.
///
/// # Safety
/// A non-null code must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_ios_wind_speed_zh(code: *const c_char) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_ios_wind_speed_zh(code)
    }))
    .unwrap_or(ptr::null())
}

/// Returns a process-lifetime English iOS wind speed label or NULL on failure.
///
/// # Safety
/// A non-null code must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_objc_ios_wind_speed_en(code: *const c_char) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        sml_capi::sml_ios_wind_speed_en(code)
    }))
    .unwrap_or(ptr::null())
}
