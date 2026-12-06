package com.smartisan.calendar.smlib;

public final class SmlLunar {
    private SmlLunar() {}

    public static final class LunarDate {
        public final int year;
        public final int month;
        public final int day;
        public final boolean isLeapMonth;

        public LunarDate(int year, int month, int day, boolean isLeapMonth) {
            this.year = year;
            this.month = month;
            this.day = day;
            this.isLeapMonth = isLeapMonth;
        }
    }

    public static final class GregorianDate {
        public final int year;
        public final int month;
        public final int day;

        private GregorianDate(int year, int month, int day) {
            this.year = year;
            this.month = month;
            this.day = day;
        }
    }

    /** Converts a Gregorian date in 1900-01-01 through 2100-12-31. Months start at 1. */
    public static LunarDate fromGregorian(int year, int month, int day) {
        int[] date = SmlibNative.requireResult(SmlibNative.lunarFromGregorian(year, month, day));
        return new LunarDate(date[0], date[1], date[2], date[3] != 0);
    }

    /** Converts a lunar date whose Gregorian equivalent is in the supported range. */
    public static GregorianDate toGregorian(LunarDate lunar) {
        if (lunar == null) {
            throw new IllegalArgumentException("Lunar date is required");
        }
        int[] date = SmlibNative.requireResult(SmlibNative.lunarToGregorian(
                lunar.year, lunar.month, lunar.day, lunar.isLeapMonth));
        return new GregorianDate(date[0], date[1], date[2]);
    }
}
