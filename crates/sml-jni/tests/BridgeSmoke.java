import com.smartisan.calendar.smlib.SmlibNative;
import com.smartisan.calendar.smlib.SmlLunar;
import com.smartisan.calendar.smlib.SmlRule;
import com.smartisan.calendar.smlib.SmlWeather;
import java.util.Arrays;

public final class BridgeSmoke {
    private static final long DAY_MS = 86_400_000L;

    public static void main(String[] args) {
        SmlibNative.load();
        require("0.1.0".equals(SmlibNative.version()));
        require(SmlibNative.features() == 63);

        SmlLunar.LunarDate lunar = SmlLunar.fromGregorian(2023, 3, 22);
        require(lunar.year == 2023 && lunar.month == 2 && lunar.day == 1 && lunar.isLeapMonth);
        SmlLunar.GregorianDate gregorian = SmlLunar.toGregorian(lunar);
        require(gregorian.year == 2023 && gregorian.month == 3 && gregorian.day == 22);
        expectException(IllegalArgumentException.class, () -> SmlLunar.fromGregorian(2024, 2, 30));
        expectException(IllegalArgumentException.class,
                () -> SmlLunar.toGregorian(new SmlLunar.LunarDate(2024, 1, 1, true)));

        SmlWeather.WeatherInfo weather = SmlWeather.lookup(61);
        require("rain-light".equals(weather.icon));
        require("小雨".equals(weather.nameZh));
        require("Light rain".equals(weather.nameEn));
        expectException(IllegalArgumentException.class, () -> SmlWeather.lookup(-1));

        SmlRule daily = SmlRule.parse("FREQ=DAILY;COUNT=3");
        try (SmlRule rule = daily) {
            require(Arrays.equals(rule.expand(0, DAY_MS * 3), new long[] {0, DAY_MS, DAY_MS * 2}));
            require(Arrays.equals(rule.expand(0, DAY_MS, DAY_MS * 2, "Asia/Shanghai"),
                    new long[] {DAY_MS}));
            require(Arrays.equals(rule.expand(0, DAY_MS, -1, "UTC"),
                    new long[] {DAY_MS, DAY_MS * 2}));
            require(rule.expand(0, DAY_MS * 3, DAY_MS * 4, "UTC").length == 0);
            expectException(IllegalArgumentException.class, () -> rule.expand(0, 0, 1, null));
            expectException(UnsupportedOperationException.class, () -> rule.expand(0, 500));
        }
        daily.close();
        expectException(IllegalStateException.class, () -> daily.expand(0, DAY_MS));
        expectException(IllegalArgumentException.class, () -> SmlRule.parse("FREQ=INVALID"));
        expectException(IllegalArgumentException.class, () -> SmlRule.parse("FREQ=DAILY\u0000"));
        expectException(IllegalArgumentException.class, () -> SmlRule.parse("\ud800"));

        // DTSTART 09:00 EST before the DST change. The next occurrence is
        // 09:00 EDT, 23 hours later, and the upper bound is exclusive.
        long beforeDst = 1_709_992_800_000L;
        long afterDst = beforeDst + 23 * 3_600_000L;
        try (SmlRule rule = SmlRule.parse("FREQ=DAILY;COUNT=2")) {
            require(Arrays.equals(rule.expand(beforeDst, afterDst, afterDst + 1_000, "America/New_York"),
                    new long[] {afterDst}));
        }
        System.out.println("JNI smoke test passed");
    }

    private static void require(boolean condition) {
        if (!condition) {
            throw new AssertionError("Unexpected JNI result");
        }
    }

    private static void expectException(Class<? extends RuntimeException> type, Runnable action) {
        try {
            action.run();
        } catch (RuntimeException error) {
            if (type.isInstance(error)) {
                return;
            }
            throw error;
        }
        throw new AssertionError("Expected " + type.getName());
    }
}
