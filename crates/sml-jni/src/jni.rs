use sml_capi::{INVALID_ARG, NO_SPACE, OK, PANIC, PARSE, UNSUPPORTED};
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::MaybeUninit;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

type JObject = *mut c_void;
type JNIEnv = *const JniFunctions;

// Slots from jni.h. Padding preserves the function indices of the C JNI table.
#[repr(C)]
struct JniFunctions {
    reserved_through_5: [*const c_void; 6],
    find_class: unsafe extern "system" fn(*mut JNIEnv, *const c_char) -> JObject,
    slots_7_to_13: [*const c_void; 7],
    throw_new: unsafe extern "system" fn(*mut JNIEnv, JObject, *const c_char) -> i32,
    slots_15_to_22: [*const c_void; 8],
    delete_local_ref: unsafe extern "system" fn(*mut JNIEnv, JObject),
    slots_24_to_162: [*const c_void; 139],
    new_string: unsafe extern "system" fn(*mut JNIEnv, *const u16, i32) -> JObject,
    get_string_length: unsafe extern "system" fn(*mut JNIEnv, JObject) -> i32,
    slots_165_to_171: [*const c_void; 7],
    new_object_array: unsafe extern "system" fn(*mut JNIEnv, i32, JObject, JObject) -> JObject,
    slot_173: *const c_void,
    set_object_array_element: unsafe extern "system" fn(*mut JNIEnv, JObject, i32, JObject),
    slots_175_to_178: [*const c_void; 4],
    new_int_array: unsafe extern "system" fn(*mut JNIEnv, i32) -> JObject,
    new_long_array: unsafe extern "system" fn(*mut JNIEnv, i32) -> JObject,
    slots_181_to_210: [*const c_void; 30],
    set_int_array_region: unsafe extern "system" fn(*mut JNIEnv, JObject, i32, i32, *const i32),
    set_long_array_region: unsafe extern "system" fn(*mut JNIEnv, JObject, i32, i32, *const i64),
    slots_213_to_219: [*const c_void; 7],
    get_string_region: unsafe extern "system" fn(*mut JNIEnv, JObject, i32, i32, *mut u16),
    slots_221_to_227: [*const c_void; 7],
    exception_check: unsafe extern "system" fn(*mut JNIEnv) -> u8,
}

struct Env {
    raw: *mut JNIEnv,
}

impl Env {
    fn table(&self) -> &JniFunctions {
        // A JVM native call supplies a thread-local JNIEnv for the entire call.
        unsafe { &**self.raw }
    }

    fn exception_pending(&self) -> bool {
        unsafe { (self.table().exception_check)(self.raw) != 0 }
    }

    fn throw_status(&self, status: i32) {
        if self.exception_pending() {
            return;
        }
        let (class, message) = match status {
            INVALID_ARG => (c"java/lang/IllegalArgumentException", c"smlib INVALID_ARG"),
            PARSE => (c"java/lang/IllegalArgumentException", c"smlib PARSE"),
            UNSUPPORTED => (
                c"java/lang/UnsupportedOperationException",
                c"smlib UNSUPPORTED",
            ),
            NO_SPACE => (c"java/lang/RuntimeException", c"smlib NO_SPACE"),
            _ => (c"java/lang/RuntimeException", c"smlib native failure"),
        };
        unsafe {
            let class = (self.table().find_class)(self.raw, class.as_ptr());
            if !class.is_null() {
                (self.table().throw_new)(self.raw, class, message.as_ptr());
                (self.table().delete_local_ref)(self.raw, class);
            }
        }
    }

    fn read_c_string(&self, string: JObject) -> Result<CString, i32> {
        if string.is_null() {
            return Err(INVALID_ARG);
        }
        let len = unsafe { (self.table().get_string_length)(self.raw, string) };
        let size = usize::try_from(len).map_err(|_| INVALID_ARG)?;
        let mut utf16 = vec![0; size];
        if len != 0 {
            // GetStringRegion copies into Rust-owned storage and needs no release.
            unsafe {
                (self.table().get_string_region)(self.raw, string, 0, len, utf16.as_mut_ptr())
            };
            if self.exception_pending() {
                return Err(INVALID_ARG);
            }
        }
        let text = String::from_utf16(&utf16).map_err(|_| INVALID_ARG)?;
        CString::new(text).map_err(|_| INVALID_ARG)
    }

    fn new_string(&self, text: &str) -> Result<JObject, i32> {
        let utf16: Vec<_> = text.encode_utf16().collect();
        let len = array_length(utf16.len())?;
        non_null(unsafe { (self.table().new_string)(self.raw, utf16.as_ptr(), len) })
    }

    fn int_array(&self, values: &[i32]) -> Result<JObject, i32> {
        let len = array_length(values.len())?;
        let array = non_null(unsafe { (self.table().new_int_array)(self.raw, len) })?;
        unsafe { (self.table().set_int_array_region)(self.raw, array, 0, len, values.as_ptr()) };
        Ok(array)
    }

    fn long_array(&self, values: &[i64]) -> Result<JObject, i32> {
        let len = array_length(values.len())?;
        let array = non_null(unsafe { (self.table().new_long_array)(self.raw, len) })?;
        if len != 0 {
            unsafe {
                (self.table().set_long_array_region)(self.raw, array, 0, len, values.as_ptr())
            };
        }
        Ok(array)
    }

    fn weather_array(&self, info: sml_capi::WeatherInfoC) -> Result<JObject, i32> {
        let class =
            non_null(unsafe { (self.table().find_class)(self.raw, c"java/lang/String".as_ptr()) })?;
        let array = unsafe { (self.table().new_object_array)(self.raw, 3, class, ptr::null_mut()) };
        unsafe { (self.table().delete_local_ref)(self.raw, class) };
        let array = non_null(array)?;
        for (index, field) in [info.icon, info.name_zh, info.name_en]
            .into_iter()
            .enumerate()
        {
            // sml_weather_info returns borrowed NUL-terminated UTF-8 on success.
            let text = unsafe { CStr::from_ptr(field) }
                .to_str()
                .map_err(|_| INVALID_ARG)?;
            let string = self.new_string(text)?;
            unsafe {
                (self.table().set_object_array_element)(self.raw, array, index as i32, string);
                (self.table().delete_local_ref)(self.raw, string);
            }
            if self.exception_pending() {
                return Err(PANIC);
            }
        }
        Ok(array)
    }
}

fn array_length(len: usize) -> Result<i32, i32> {
    i32::try_from(len).map_err(|_| NO_SPACE)
}

fn non_null(object: JObject) -> Result<JObject, i32> {
    if object.is_null() {
        Err(PANIC)
    } else {
        Ok(object)
    }
}

fn check(status: i32) -> Result<(), i32> {
    if status == OK {
        Ok(())
    } else {
        Err(status)
    }
}

// Reference-returning entry points throw for ordinary errors. A panic returns
// null because the JVM may already have an exception pending. The Java wrappers
// check for null and throw IllegalStateException when no exception was raised.
fn object_result(
    raw: *mut JNIEnv,
    operation: impl FnOnce(&Env) -> Result<JObject, i32>,
) -> JObject {
    catch_unwind(AssertUnwindSafe(|| {
        let env = Env { raw };
        match operation(&env) {
            Ok(object) => object,
            Err(status) => {
                env.throw_status(status);
                ptr::null_mut()
            }
        }
    }))
    .unwrap_or(ptr::null_mut())
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_version(
    env: *mut JNIEnv,
    _class: JObject,
) -> JObject {
    object_result(env, |env| {
        let version = sml_capi::sml_version();
        if version.is_null() {
            return Err(PANIC);
        }
        let version = unsafe { CStr::from_ptr(version) }
            .to_str()
            .map_err(|_| INVALID_ARG)?;
        env.new_string(version)
    })
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_features(
    _env: *mut JNIEnv,
    _class: JObject,
) -> i64 {
    // Feature masks are nonnegative. -1 indicates a panic in either layer.
    catch_unwind(AssertUnwindSafe(|| {
        let features = sml_capi::sml_features();
        if features == PANIC as u64 {
            -1
        } else {
            features as i64
        }
    }))
    .unwrap_or(-1)
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_rruleParse(
    env: *mut JNIEnv,
    _class: JObject,
    rule: JObject,
) -> i64 {
    // Positive values are handles. Negative values carry the C status code.
    catch_unwind(AssertUnwindSafe(|| {
        let env = Env { raw: env };
        let rule = match env.read_c_string(rule) {
            Ok(rule) => rule,
            Err(status) => return -i64::from(status),
        };
        let handle = unsafe { sml_capi::sml_rrule_parse(rule.as_ptr()) };
        match handle {
            0 => -i64::from(PARSE),
            handle if handle == PANIC as u64 => -i64::from(PANIC),
            handle => match i64::try_from(handle) {
                Ok(handle) => handle,
                Err(_) => {
                    sml_capi::sml_rrule_free(handle);
                    -i64::from(NO_SPACE)
                }
            },
        }
    }))
    .unwrap_or(-i64::from(PANIC))
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_rruleFree(
    _env: *mut JNIEnv,
    _class: JObject,
    handle: i64,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| sml_capi::sml_rrule_free(handle as u64))).unwrap_or(PANIC)
}

fn expand(env: &Env, run: impl Fn(*mut i64, usize, *mut usize) -> i32) -> Result<JObject, i32> {
    let mut written = 0;
    match run(ptr::null_mut(), 0, &mut written) {
        OK => env.long_array(&[]),
        NO_SPACE => {
            array_length(written)?;
            let mut instances = Vec::new();
            instances.try_reserve_exact(written).map_err(|_| NO_SPACE)?;
            instances.resize(written, 0);
            check(run(instances.as_mut_ptr(), instances.len(), &mut written))?;
            env.long_array(&instances[..written])
        }
        status => Err(status),
    }
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_rruleExpand(
    env: *mut JNIEnv,
    _class: JObject,
    handle: i64,
    start_ms: i64,
    end_ms: i64,
) -> JObject {
    object_result(env, |env| {
        expand(env, |out, capacity, written| unsafe {
            sml_capi::sml_rrule_expand(handle as u64, start_ms, end_ms, out, capacity, written)
        })
    })
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_rruleExpandInTimeZone(
    env: *mut JNIEnv,
    _class: JObject,
    handle: i64,
    dtstart_ms: i64,
    start_ms: i64,
    end_ms: i64,
    time_zone: JObject,
) -> JObject {
    object_result(env, |env| {
        let time_zone = env.read_c_string(time_zone)?;
        expand(env, |out, capacity, written| unsafe {
            sml_capi::sml_rrule_expand_in_timezone(
                handle as u64,
                dtstart_ms,
                start_ms,
                end_ms,
                time_zone.as_ptr(),
                out,
                capacity,
                written,
            )
        })
    })
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_lunarFromGregorian(
    env: *mut JNIEnv,
    _class: JObject,
    year: i32,
    month: i32,
    day: i32,
) -> JObject {
    object_result(env, |env| {
        let month = u32::try_from(month).map_err(|_| INVALID_ARG)?;
        let day = u32::try_from(day).map_err(|_| INVALID_ARG)?;
        let mut out = MaybeUninit::uninit();
        check(unsafe { sml_capi::sml_lunar_from_gregorian(year, month, day, out.as_mut_ptr()) })?;
        let date = unsafe { out.assume_init() };
        env.int_array(&[
            date.year,
            date.month as i32,
            date.day as i32,
            i32::from(date.is_leap_month),
        ])
    })
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_lunarToGregorian(
    env: *mut JNIEnv,
    _class: JObject,
    year: i32,
    month: i32,
    day: i32,
    is_leap_month: u8,
) -> JObject {
    object_result(env, |env| {
        let date = sml_capi::LunarC {
            year,
            month: u32::try_from(month).map_err(|_| INVALID_ARG)?,
            day: u32::try_from(day).map_err(|_| INVALID_ARG)?,
            is_leap_month: is_leap_month != 0,
        };
        let mut out = MaybeUninit::uninit();
        check(unsafe { sml_capi::sml_lunar_to_gregorian(&date, out.as_mut_ptr()) })?;
        let date = unsafe { out.assume_init() };
        env.int_array(&[date.year, date.month as i32, date.day as i32])
    })
}

#[no_mangle]
extern "system" fn Java_com_smartisan_calendar_smlib_SmlibNative_weatherInfo(
    env: *mut JNIEnv,
    _class: JObject,
    code: i32,
) -> JObject {
    object_result(env, |env| {
        let mut out = MaybeUninit::uninit();
        check(unsafe { sml_capi::sml_weather_info(code, out.as_mut_ptr()) })?;
        env.weather_array(unsafe { out.assume_init() })
    })
}
