package com.smartisan.calendar.smlib;

/** JNI declarations. Use the typed wrappers for rules, dates, and weather. */
public final class SmlibNative {
    static {
        System.loadLibrary("sml_jni");
    }

    private SmlibNative() {}

    /** Eagerly initializes the native library, for example in Application.onCreate(). */
    public static void load() {}

    /** Returns the C API version, or null if an unexpected native panic escapes the C API. */
    public static native String version();

    /** Returns the C API feature mask, or -1 on failure. */
    public static native long features();

    static native long rruleParse(String rule);
    static native int rruleFree(long handle);
    static native long[] rruleExpand(long handle, long startMs, long endMs);
    static native long[] rruleExpandInTimeZone(
            long handle, long dtstartMs, long startMs, long endMs, String timeZone);

    static native int[] lunarFromGregorian(int year, int month, int day);
    static native int[] lunarToGregorian(int year, int month, int day, boolean isLeapMonth);
    static native String[] weatherInfo(int code);

    static <T> T requireResult(T result) {
        if (result == null) {
            throw new IllegalStateException("smlib native failure");
        }
        return result;
    }
}
