#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(any(target_os = "android", feature = "host-jni"))]
mod jni;

pub const fn api_level() -> u32 {
    27
}
