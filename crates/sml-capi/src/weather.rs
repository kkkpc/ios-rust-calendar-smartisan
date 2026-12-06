use crate::{INVALID_ARG, OK, PANIC};
use sml_weather::WeatherCode;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::{Mutex, OnceLock};

/// Weather labels are borrowed NUL-terminated UTF-8 strings valid for the process lifetime.
#[repr(C)]
pub struct WeatherInfoC {
    /// WMO icon identifier; dimensionless.
    pub icon: *const c_char,
    /// Chinese description; dimensionless.
    pub name_zh: *const c_char,
    /// English description; dimensionless.
    pub name_en: *const c_char,
}

// The source tables are finite and static. Keep each C string alive for the process lifetime.
fn c_string(text: &'static str) -> *const c_char {
    static STRINGS: OnceLock<Mutex<HashMap<&'static str, CString>>> = OnceLock::new();
    let mut strings = STRINGS.get_or_init(|| Mutex::new(HashMap::new())).lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    strings.entry(text).or_insert_with(|| CString::new(text).expect("weather table contains NUL")).as_ptr()
}

/// Looks up a WMO code; unknown codes return INVALID_ARG and leave `out` unchanged.
///
/// # Safety
/// `out`, when non-null, must be aligned and writable for one `WeatherInfoC`.
#[no_mangle]
pub unsafe extern "C" fn sml_weather_info(code: i32, out: *mut WeatherInfoC) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if out.is_null() { return INVALID_ARG; }
        let Some(info) = WeatherCode(code).info() else { return INVALID_ARG; };
        let value = WeatherInfoC { icon: c_string(info.icon), name_zh: c_string(info.name_zh), name_en: c_string(info.name_en) };
        unsafe { out.write(value) };
        OK
    })).unwrap_or(PANIC)
}

unsafe fn lookup(code: *const c_char, f: fn(&str) -> Option<&'static str>) -> *const c_char {
    if code.is_null() { return ptr::null(); }
    let Ok(code) = (unsafe { CStr::from_ptr(code) }).to_str() else { return ptr::null(); };
    f(code).map_or(ptr::null(), c_string)
}

macro_rules! ios_export {
    ($name:ident, $lookup:path) => {
        /// Returns a borrowed process-lifetime UTF-8 C string, or null for invalid/unknown input or panic.
        /// Do not free the returned pointer.
        ///
        /// # Safety
        /// If non-null, `code` must point to a readable NUL-terminated C string.
        #[no_mangle]
        pub unsafe extern "C" fn $name(code: *const c_char) -> *const c_char {
            catch_unwind(AssertUnwindSafe(|| unsafe { lookup(code, $lookup) })).unwrap_or(ptr::null())
        }
    };
}
ios_export!(sml_ios_weather_icon, sml_weather::ios_weather_icon);
ios_export!(sml_ios_wind_direction, sml_weather::ios_wind_direction);
ios_export!(sml_ios_wind_speed_zh, sml_weather::ios_wind_speed_zh);
ios_export!(sml_ios_wind_speed_en, sml_weather::ios_wind_speed_en);
