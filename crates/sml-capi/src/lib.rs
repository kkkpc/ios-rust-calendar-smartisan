#![deny(unsafe_op_in_unsafe_fn)]

use sml_holiday::{HolidayKind, HolidayTable};
use sml_recurrence::{RecurError, Recurrence};
use sml_weather::WeatherCode;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::{Mutex, OnceLock};

pub const OK: i32 = 0;
pub const INVALID_ARG: i32 = 1;
pub const PARSE: i32 = 2;
pub const IO: i32 = 3;
pub const UNSUPPORTED: i32 = 4;
pub const PANIC: i32 = 5;
pub const FEATURE_DISABLED: i32 = 6;
pub const NO_SPACE: i32 = 7;

static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
static UNKNOWN_ICON: &str = "unknown\0";

enum Handle {
    Rule(Box<Recurrence>),
    Holidays(HolidayTable),
}

struct Registry {
    next_id: u64,
    handles: HashMap<u64, Handle>,
}

impl Registry {
    fn insert(&mut self, value: Handle) -> u64 {
        let id = self.next_id;
        let Some(next_id) = id.checked_add(1) else {
            return 0;
        };
        self.handles.insert(id, value);
        self.next_id = next_id;
        id
    }
}

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY
        .get_or_init(|| Mutex::new(Registry { next_id: 8, handles: HashMap::new() }))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Returns a borrowed, process-lifetime string.
#[no_mangle]
pub extern "C" fn sml_version() -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| VERSION.as_ptr().cast())).unwrap_or(ptr::null())
}

#[no_mangle]
pub extern "C" fn sml_features() -> u64 {
    catch_unwind(AssertUnwindSafe(|| 0b011_1111 | (u64::from(cfg!(feature = "smartrec")) << 6)))
        .unwrap_or(PANIC as u64)
}

/// Returns a handle (at least 8), 0 on invalid input, or 5 on panic.
///
/// # Safety
/// A non-null input must point to a readable NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn sml_rrule_parse(input: *const c_char) -> u64 {
    catch_unwind(AssertUnwindSafe(|| {
        if input.is_null() {
            return 0;
        }
        let input = unsafe { CStr::from_ptr(input) };
        let Ok(input) = input.to_str() else {
            return 0;
        };
        let Ok(rule) = Recurrence::parse(input) else {
            return 0;
        };
        registry().insert(Handle::Rule(Box::new(rule)))
    }))
    .unwrap_or(PANIC as u64)
}

/// # Safety
/// If non-null and capacity is positive, output must be writable for capacity bytes.
#[no_mangle]
pub unsafe extern "C" fn sml_rrule_to_string(id: u64, output: *mut c_char, capacity: usize) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let text = match registry().handles.get(&id) {
            Some(Handle::Rule(rule)) => rule.to_string(),
            _ => return INVALID_ARG,
        };
        unsafe { write_string(&text, output, capacity) }
    }))
    .unwrap_or(PANIC)
}

/// Expands within [start_ms, end_ms), using start_ms as DTSTART.
///
/// # Safety
/// A non-null written pointer must be writable for one usize. A non-null output
/// with positive capacity must be writable for that many i64 values. The two
/// output regions must be aligned for their respective types and disjoint.
#[no_mangle]
pub unsafe extern "C" fn sml_rrule_expand(
    id: u64,
    start_ms: i64,
    end_ms: i64,
    output: *mut i64,
    capacity: usize,
    written: *mut usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if written.is_null() {
            return INVALID_ARG;
        }
        unsafe { written.write(0) };
        if start_ms > end_ms || (output.is_null() && capacity > 0) {
            return INVALID_ARG;
        }
        let result = match registry().handles.get(&id) {
            Some(Handle::Rule(rule)) => rule.expand(start_ms, start_ms..end_ms),
            _ => return INVALID_ARG,
        };
        let instances = match result {
            Ok(instances) => instances,
            Err(RecurError::NotYetImplemented) => return UNSUPPORTED,
            Err(_) => return PARSE,
        };
        unsafe { written.write(instances.len()) };
        if instances.len() > capacity {
            return NO_SPACE;
        }
        if !instances.is_empty() {
            unsafe { ptr::copy_nonoverlapping(instances.as_ptr(), output, instances.len()) };
        }
        OK
    }))
    .unwrap_or(PANIC)
}

#[no_mangle]
pub extern "C" fn sml_rrule_free(id: u64) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let mut registry = registry();
        if matches!(registry.handles.get(&id), Some(Handle::Rule(_))) {
            registry.handles.remove(&id);
            OK
        } else {
            INVALID_ARG
        }
    }))
    .unwrap_or(PANIC)
}

/// Returns a handle (at least 8), 0 on invalid input, or 5 on panic.
///
/// # Safety
/// A non-null input with positive length must point to length initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn sml_holiday_load(input: *const u8, length: usize) -> u64 {
    catch_unwind(AssertUnwindSafe(|| {
        if input.is_null() || length == 0 || length > isize::MAX as usize {
            return 0;
        }
        let bytes = unsafe { std::slice::from_raw_parts(input, length) };
        let Ok(csv) = std::str::from_utf8(bytes) else {
            return 0;
        };
        let Ok(table) = HolidayTable::load_from_csv(csv) else {
            return 0;
        };
        registry().insert(Handle::Holidays(table))
    }))
    .unwrap_or(PANIC as u64)
}

/// Returns 0 for a missing date or invalid handle, 1 for a holiday, 2 for a workday.
#[no_mangle]
pub extern "C" fn sml_holiday_lookup(id: u64, ymd: i32) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let entry = match registry().handles.get(&id) {
            Some(Handle::Holidays(table)) => table.lookup(ymd),
            _ => None,
        };
        match entry.map(|entry| entry.kind) {
            Some(HolidayKind::Holiday) => 1,
            Some(HolidayKind::Workday) => 2,
            None => 0,
        }
    }))
    .unwrap_or(PANIC)
}

/// Returns a borrowed, process-lifetime icon identifier.
#[no_mangle]
pub extern "C" fn sml_weather_icon(code: i32) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| {
        WeatherCode(code).icon_cstr().map_or(UNKNOWN_ICON.as_ptr().cast(), CStr::as_ptr)
    }))
    .unwrap_or(ptr::null())
}

/// With smartrec enabled, writes the recognized draft title as UTF-8.
///
/// # Safety
/// A non-null input must point to a readable NUL-terminated string. A non-null
/// output with positive capacity must be writable for capacity bytes.
#[no_mangle]
pub unsafe extern "C" fn sml_smartrec_parse(
    input: *const c_char,
    output: *mut c_char,
    capacity: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        #[cfg(feature = "smartrec")]
        {
            if input.is_null() {
                return INVALID_ARG;
            }
            let input = unsafe { CStr::from_ptr(input) };
            let Ok(input) = input.to_str() else {
                return PARSE;
            };
            let draft = sml_smartrec::parse(input);
            unsafe { write_string(&draft.title, output, capacity) }
        }
        #[cfg(not(feature = "smartrec"))]
        {
            let _ = (input, output, capacity);
            FEATURE_DISABLED
        }
    }))
    .unwrap_or(PANIC)
}

/// Frees a string returned by `sml_ics_escape_text` or `sml_ics_unescape_text`.
/// Null is accepted. Never free borrowed strings from `sml_version`, weather
/// functions or `sml_lunar_solar_term`, or caller-owned output buffers.
///
/// # Safety
/// A non-null value must be an unmodified, not-yet-freed pointer returned by
/// one of the owned-string functions above. It must be freed exactly once.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[no_mangle]
pub extern "C" fn sml_string_free(value: *mut c_char) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !value.is_null() {
            unsafe { drop(CString::from_raw(value)) };
        }
    }));
}

/// The caller must satisfy the output contract of the exported functions.
unsafe fn write_string(text: &str, output: *mut c_char, capacity: usize) -> i32 {
    if output.is_null() && capacity > 0 {
        return INVALID_ARG;
    }
    if text.len() >= capacity {
        return NO_SPACE;
    }
    unsafe {
        ptr::copy_nonoverlapping(text.as_ptr(), output.cast::<u8>(), text.len());
        output.add(text.len()).write(0);
    }
    OK
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn reports_version_weather_and_features() {
        assert_eq!(unsafe { CStr::from_ptr(sml_version()) }.to_bytes(), b"0.1.0");
        assert_eq!(sml_features(), 63 + 64 * u64::from(cfg!(feature = "smartrec")));
        assert_eq!(unsafe { CStr::from_ptr(sml_weather_icon(0)) }.to_bytes(), b"clear");
        assert_eq!(unsafe { CStr::from_ptr(sml_weather_icon(-1)) }.to_bytes(), b"unknown");
    }

    #[test]
    fn rule_lifecycle_and_unsupported_expansion() {
        let input = CString::new("FREQ=WEEKLY;BYDAY=MO,WE").unwrap();
        let id = unsafe { sml_rrule_parse(input.as_ptr()) };
        assert!(id >= 8);
        let mut output = [0; 64];
        assert_eq!(unsafe { sml_rrule_to_string(id, output.as_mut_ptr(), 2) }, NO_SPACE);
        assert_eq!(unsafe { sml_rrule_to_string(id, output.as_mut_ptr(), output.len()) }, OK);
        assert_eq!(unsafe { CStr::from_ptr(output.as_ptr()) }, input.as_c_str());
        let mut written = 1;
        assert_eq!(unsafe { sml_rrule_expand(id, 0, 100, ptr::null_mut(), 0, &mut written) }, UNSUPPORTED);
        assert_eq!(written, 0);
        assert_eq!(sml_rrule_free(id), OK);
        assert_eq!(sml_rrule_free(id), INVALID_ARG);
    }

    #[test]
    fn holiday_load_and_lookup_statuses() {
        let csv = b"date,type,name\n2024-02-10,holiday,A\n2024-02-18,workday,B\n";
        let id = unsafe { sml_holiday_load(csv.as_ptr(), csv.len()) };
        assert!(id >= 8);
        assert_eq!(sml_holiday_lookup(id, 20240210), 1);
        assert_eq!(sml_holiday_lookup(id, 20240218), 2);
        assert_eq!(sml_holiday_lookup(id, 20240211), 0);
        assert_eq!(sml_rrule_free(id), INVALID_ARG);
    }

    #[test]
    fn smartrec_respects_feature() {
        let input = CString::new("  meeting  ").unwrap();
        let mut output = [0; 16];
        let status = unsafe { sml_smartrec_parse(input.as_ptr(), output.as_mut_ptr(), output.len()) };
        if cfg!(feature = "smartrec") {
            assert_eq!(status, OK);
            assert_eq!(unsafe { CStr::from_ptr(output.as_ptr()) }.to_bytes(), b"meeting");
        } else {
            assert_eq!(status, FEATURE_DISABLED);
        }
    }
}

mod weather;
pub use weather::*;

use sml_lunar as lunar;

#[repr(C)]
pub struct LunarC {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub is_leap_month: bool,
}

#[repr(C)]
pub struct YmdC {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Converts Gregorian dates from 1900-01-01 through 2100-12-31.
/// Returns INVALID_ARG for invalid or out-of-range dates, leaving out unchanged.
///
/// # Safety
/// A non-null out must be aligned and writable for one LunarC.
#[no_mangle]
pub unsafe extern "C" fn sml_lunar_from_gregorian(
    y: i32,
    m: u32,
    d: u32,
    out: *mut LunarC,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if out.is_null() {
            return INVALID_ARG;
        }
        let Ok(date) = lunar::LunarDate::from_gregorian(y, m, d) else {
            return INVALID_ARG;
        };
        unsafe {
            out.write(LunarC {
                year: date.year,
                month: date.month,
                day: date.day,
                is_leap_month: date.is_leap_month,
            });
        }
        OK
    }))
    .unwrap_or(PANIC)
}

/// Returns INVALID_ARG for invalid or out-of-range dates, leaving out unchanged.
///
/// # Safety
/// Non-null lunar and out must be aligned and valid for one LunarC read and one
/// YmdC write respectively. The input must contain a valid C boolean.
#[no_mangle]
pub unsafe extern "C" fn sml_lunar_to_gregorian(lunar: *const LunarC, out: *mut YmdC) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if lunar.is_null() || out.is_null() {
            return INVALID_ARG;
        }
        let date = unsafe { &*lunar };
        let date = lunar::LunarDate {
            year: date.year,
            month: date.month,
            day: date.day,
            is_leap_month: date.is_leap_month,
        };
        let Ok((year, month, day)) = date.to_gregorian() else {
            return INVALID_ARG;
        };
        unsafe { out.write(YmdC { year, month, day }) };
        OK
    }))
    .unwrap_or(PANIC)
}

/// Expands a single inclusion rule with independent DTSTART and [start_ms, end_ms).
/// Milliseconds are Unix epoch times. An end of -1 or i64::MAX is unbounded
/// and requires COUNT or UNTIL. On NO_SPACE, written is the required capacity.
///
/// # Safety
/// A non-null timezone must point to a readable NUL-terminated string.
/// A non-null written must be writable for one usize. A non-null output with
/// positive capacity must be writable for capacity i64s. All regions must be
/// aligned for their respective types and disjoint.
#[no_mangle]
pub unsafe extern "C" fn sml_rrule_expand_in_timezone(
    id: u64,
    dtstart_ms: i64,
    start_ms: i64,
    end_ms: i64,
    timezone: *const c_char,
    output: *mut i64,
    capacity: usize,
    written: *mut usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if written.is_null() {
            return INVALID_ARG;
        }
        unsafe { written.write(0) };
        if (end_ms != -1 && start_ms > end_ms)
            || timezone.is_null()
            || (output.is_null() && capacity > 0)
        {
            return INVALID_ARG;
        }
        let Ok(timezone) = unsafe { CStr::from_ptr(timezone) }.to_str() else {
            return INVALID_ARG;
        };
        let result = match registry().handles.get(&id) {
            Some(Handle::Rule(rule)) => {
                rule.expand_in_timezone(dtstart_ms, start_ms..end_ms, timezone)
            }
            _ => return INVALID_ARG,
        };
        let instances = match result {
            Ok(instances) => instances,
            Err(RecurError::Unsupported) => return UNSUPPORTED,
            Err(_) => return PARSE,
        };
        unsafe { written.write(instances.len()) };
        if instances.len() > capacity {
            return NO_SPACE;
        }
        if !instances.is_empty() {
            unsafe { ptr::copy_nonoverlapping(instances.as_ptr(), output, instances.len()) };
        }
        OK
    }))
    .unwrap_or(PANIC)
}

mod ics;
pub use ics::*;

/// Returns a borrowed process-lifetime solar-term string, or null when absent.
/// On invalid input, returns INVALID_ARG and leaves out unchanged.
///
/// # Safety
/// Both pointers must be aligned and valid for a LunarC read and pointer write;
/// the input must contain a valid C boolean. The returned string must not be freed.
#[no_mangle]
pub unsafe extern "C" fn sml_lunar_solar_term(lunar: *const LunarC, out: *mut *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if lunar.is_null() || out.is_null() { return INVALID_ARG; }
        let date = unsafe { &*lunar };
        let date = lunar::LunarDate { year: date.year, month: date.month, day: date.day, is_leap_month: date.is_leap_month };
        let Ok(term) = date.displayed_solar_term() else { return INVALID_ARG; };
        static TERMS: OnceLock<Mutex<HashMap<&'static str, CString>>> = OnceLock::new();
        let pointer = term.map_or(ptr::null(), |term| {
            let mut terms = TERMS.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            terms.entry(term).or_insert_with(|| CString::new(term).expect("solar term contains NUL")).as_ptr()
        });
        unsafe { out.write(pointer) };
        OK
    })).unwrap_or(PANIC)
}

