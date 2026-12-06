package com.smartisan.calendar.smlib;

/** A parsed RRULE. Use try-with-resources to release its native handle. */
public final class SmlRule implements AutoCloseable {
    private static final long INVALID_ARG = 1;
    private static final long PARSE = 2;
    private long handle;

    private SmlRule(String rule) {
        long handle = SmlibNative.rruleParse(rule);
        if (handle == -INVALID_ARG || handle == -PARSE) {
            throw new IllegalArgumentException("Invalid RRULE (smlib code " + -handle + ")");
        }
        if (handle <= 0) {
            throw new IllegalStateException("Could not parse RRULE (smlib code " + -handle + ")");
        }
        this.handle = handle;
    }

    public static SmlRule parse(String rule) {
        return new SmlRule(rule);
    }

    /** Expands over [startMs, endMs) in UTC using startMs as DTSTART. */
    public synchronized long[] expand(long startMs, long endMs) {
        return SmlibNative.requireResult(SmlibNative.rruleExpand(openHandle(), startMs, endMs));
    }

    /**
     * Expands one inclusion rule, with a separate DTSTART, over [startMs, endMs).
     * All times are Unix epoch milliseconds. An end of -1 or Long.MAX_VALUE
     * requests an open-ended window and requires COUNT or UNTIL.
     * Supported time-zone IDs are UTC, America/New_York, and Asia/Shanghai.
     */
    public synchronized long[] expand(long dtstartMs, long startMs, long endMs, String timeZone) {
        return SmlibNative.requireResult(SmlibNative.rruleExpandInTimeZone(
                openHandle(), dtstartMs, startMs, endMs, timeZone));
    }

    @Override
    public synchronized void close() {
        if (handle != 0) {
            int status = SmlibNative.rruleFree(handle);
            if (status != 0) {
                throw new IllegalStateException("Could not free RRULE (smlib code " + status + ")");
            }
            handle = 0;
        }
    }

    private long openHandle() {
        if (handle == 0) {
            throw new IllegalStateException("RRULE is closed");
        }
        return handle;
    }
}
