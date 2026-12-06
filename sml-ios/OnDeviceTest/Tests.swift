import XCTest
import SmlKit

final class OnDeviceTestTests: XCTestCase {
    func checkRule(_ rule: String, _ start: Int64, _ end: Int64) throws {
        let parsed = try SmlRule(rule)
        let values = try parsed.expand(startMs: start, endMs: end)
        XCTAssertEqual(values, values.sorted())
        XCTAssertEqual(Set(values).count, values.count)
        XCTAssertTrue(values.allSatisfy { $0 >= start && $0 < end })
    }
    func checkLunar(_ year: Int32, _ month: UInt32, _ day: UInt32) throws {
        let lunar = try SmlLunar.LunarDate(year: year, month: month, day: day)
        let back = try lunar.toGregorian()
        XCTAssertEqual(back.year, year); XCTAssertEqual(back.month, month); XCTAssertEqual(back.day, day)
    }
    func checkWeather(_ code: Int32) {
        let key = (0...99).contains(code) ? String(format: "%02d", code) : String(code)
        _ = try? SmlWeather.info(code)
        _ = SmlWeather.iosIcon(key); _ = SmlWeather.iosWindDirection(key)
        _ = SmlWeather.iosWindSpeedZh(key); _ = SmlWeather.iosWindSpeedEn(key)
    }
    func testBridgeVersion() { XCTAssertFalse(smlBridgeVersion.isEmpty) }
    func testDailyKnown() throws {
        let r = try SmlRule("FREQ=DAILY;COUNT=10")
        XCTAssertEqual(try r.expand(startMs: 1704099600000, endMs: 1706745600000), (0..<10).map { 1704099600000 + Int64($0) * 86400000 })
    }
    func testWeatherKnown() throws { let info = try SmlWeather.info(0); XCTAssertFalse(info.nameEn.isEmpty) }
    func testWeatherValues() throws {
        let info = try SmlWeather.info(61)
        XCTAssertEqual(info.icon, "rain-light"); XCTAssertEqual(info.nameZh, "小雨"); XCTAssertEqual(info.nameEn, "Light rain")
        XCTAssertEqual(SmlWeather.iosIcon("00"), "Sunny")
        XCTAssertEqual(SmlWeather.iosWindDirection("2"), "East")
        XCTAssertEqual(SmlWeather.iosWindSpeedZh("0"), "微风")
        XCTAssertEqual(SmlWeather.iosWindSpeedEn("0"), "<10m/h")
        XCTAssertThrowsError(try SmlWeather.info(-1))
    }
    func testLeapMonth() throws { let lunar = try SmlLunar.LunarDate(year: 2023, month: 3, day: 22); XCTAssertTrue(lunar.isLeapMonth); let back = try lunar.toGregorian(); XCTAssertEqual(back.year, 2023); XCTAssertEqual(back.month, 3); XCTAssertEqual(back.day, 22) }
    func testRule_daily_count_utc() throws { try checkRule("FREQ=DAILY;COUNT=10", 1704099600000, 1706745600000) }
    func testRule_daily_count_ny() throws { try checkRule("FREQ=DAILY;COUNT=10", 1704117600000, 1706763600000) }
    func testRule_daily_count_sh() throws { try checkRule("FREQ=DAILY;COUNT=10", 1704070800000, 1706716800000) }
    func testRule_weekly_mo_we_utc() throws { try checkRule("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5", 1704099600000, 1706745600000) }
    func testRule_weekly_mo_we_ny() throws { try checkRule("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5", 1704117600000, 1706763600000) }
    func testRule_weekly_mo_we_sh() throws { try checkRule("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5", 1704070800000, 1706716800000) }
    func testRule_monthly_first_utc() throws { try checkRule("FREQ=MONTHLY;BYMONTHDAY=1;COUNT=12", 1704099600000, 1740787200000) }
    func testRule_monthly_first_ny() throws { try checkRule("FREQ=MONTHLY;BYMONTHDAY=1;COUNT=12", 1704117600000, 1740805200000) }
    func testRule_monthly_first_sh() throws { try checkRule("FREQ=MONTHLY;BYMONTHDAY=1;COUNT=12", 1704070800000, 1740758400000) }
    func testRule_yearly_jan_first_utc() throws { try checkRule("FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=10", 1577869200000, 1924992000000) }
    func testRule_yearly_jan_first_ny() throws { try checkRule("FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=10", 1577887200000, 1925010000000) }
    func testRule_yearly_jan_first_sh() throws { try checkRule("FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=10", 1577840400000, 1924963200000) }
    func testRule_until_midnight_utc() throws { try checkRule("FREQ=DAILY;UNTIL=20210101T000000Z", 1609200000000, 1609718400000) }
    func testRule_until_midnight_ny() throws { try checkRule("FREQ=DAILY;UNTIL=20210101T000000Z", 1609218000000, 1609736400000) }
    func testRule_until_midnight_sh() throws { try checkRule("FREQ=DAILY;UNTIL=20210101T000000Z", 1609171200000, 1609689600000) }
    func testRule_until_timed_utc() throws { try checkRule("FREQ=DAILY;BYHOUR=9,17;UNTIL=20240310T153000Z", 1709888400000, 1710288000000) }
    func testRule_until_timed_ny() throws { try checkRule("FREQ=DAILY;BYHOUR=9,17;UNTIL=20240310T153000Z", 1709906400000, 1710302400000) }
    func testRule_until_timed_sh() throws { try checkRule("FREQ=DAILY;BYHOUR=9,17;UNTIL=20240310T153000Z", 1709859600000, 1710259200000) }
    func testRule_until_exact_utc() throws { try checkRule("FREQ=DAILY;BYHOUR=9,17;UNTIL=20240103T090000Z", 1704099600000, 1704412800000) }
    func testRule_until_exact_ny() throws { try checkRule("FREQ=DAILY;BYHOUR=9,17;UNTIL=20240103T090000Z", 1704117600000, 1704430800000) }
    func testRule_setpos_first_utc() throws { try checkRule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1", 1704099600000, 1711929600000) }
    func testRule_weekno_yearly_utc() throws { try checkRule("FREQ=YEARLY;BYWEEKNO=1;BYDAY=MO", 1578301200000, 1640995200000) }
    func testLunar_1900_1_1() throws { try checkLunar(1900, 1, 1) }
    func testLunar_1900_1_30() throws { try checkLunar(1900, 1, 30) }
    func testLunar_1900_1_31() throws { try checkLunar(1900, 1, 31) }
    func testLunar_1900_2_1() throws { try checkLunar(1900, 2, 1) }
    func testLunar_1900_2_4() throws { try checkLunar(1900, 2, 4) }
    func testLunar_1900_7_1() throws { try checkLunar(1900, 7, 1) }
    func testLunar_1900_9_23() throws { try checkLunar(1900, 9, 23) }
    func testLunar_1900_9_24() throws { try checkLunar(1900, 9, 24) }
    func testLunar_1900_9_25() throws { try checkLunar(1900, 9, 25) }
    func testLunar_1901_7_1() throws { try checkLunar(1901, 7, 1) }
    func testLunar_1902_7_1() throws { try checkLunar(1902, 7, 1) }
    func testLunar_1903_7_1() throws { try checkLunar(1903, 7, 1) }
    func testLunar_1904_7_1() throws { try checkLunar(1904, 7, 1) }
    func testLunar_1905_7_1() throws { try checkLunar(1905, 7, 1) }
    func testLunar_1906_7_1() throws { try checkLunar(1906, 7, 1) }
    func testLunar_1907_7_1() throws { try checkLunar(1907, 7, 1) }
    func testLunar_1908_7_1() throws { try checkLunar(1908, 7, 1) }
    func testLunar_1909_7_1() throws { try checkLunar(1909, 7, 1) }
    func testLunar_1910_7_1() throws { try checkLunar(1910, 7, 1) }
    func testLunar_1911_7_1() throws { try checkLunar(1911, 7, 1) }
    func testLunar_2050_12_31() throws { try checkLunar(2050, 12, 31) }
    func testWeather_00() { checkWeather(-2147483648) }
    func testWeather_01() { checkWeather(-1) }
    func testWeather_02() { checkWeather(0) }
    func testWeather_03() { checkWeather(1) }
    func testWeather_04() { checkWeather(2) }
    func testWeather_05() { checkWeather(3) }
    func testWeather_06() { checkWeather(4) }
    func testWeather_07() { checkWeather(5) }
    func testWeather_08() { checkWeather(6) }
    func testWeather_09() { checkWeather(7) }
}
