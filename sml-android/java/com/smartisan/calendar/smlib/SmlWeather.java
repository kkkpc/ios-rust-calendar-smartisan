package com.smartisan.calendar.smlib;

public final class SmlWeather {
    private SmlWeather() {}

    public static final class WeatherInfo {
        public final String icon;
        public final String nameZh;
        public final String nameEn;

        private WeatherInfo(String icon, String nameZh, String nameEn) {
            this.icon = icon;
            this.nameZh = nameZh;
            this.nameEn = nameEn;
        }
    }

    /** Looks up a supported WMO present-weather code. Unknown codes throw IllegalArgumentException. */
    public static WeatherInfo lookup(int code) {
        String[] info = SmlibNative.requireResult(SmlibNative.weatherInfo(code));
        return new WeatherInfo(info[0], info[1], info[2]);
    }
}
