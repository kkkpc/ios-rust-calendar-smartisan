import SmlKit

public struct SmlError: Error {
    public let code: Int32

    public init(code: Int32) {
        self.code = code
    }
}

public var smlBridgeVersion: String {
    guard let version = sml_objc_bridge_version() else { return "" }
    return String(cString: version)
}

public final class SmlRule {
    private let handle: UInt64

    public init(_ input: String) throws {
        guard !input.utf8.contains(0) else { throw SmlError(code: SML_INVALID_ARG) }
        let handle = input.withCString { sml_objc_rrule_parse($0) }
        guard handle >= 8 else {
            throw SmlError(code: handle == UInt64(SML_PANIC) ? SML_PANIC : SML_PARSE)
        }
        self.handle = handle
    }

    deinit {
        _ = sml_objc_rrule_free(handle)
    }

    /// Expands in UTC in [startMs, endMs), using startMs as DTSTART.
    public func expand(startMs: Int64, endMs: Int64) throws -> [Int64] {
        var written = 0
        let query = sml_objc_rrule_expand(handle, startMs, endMs, nil, 0, &written)
        if query == SML_OK {
            return []
        }
        guard query == SML_NO_SPACE else { throw SmlError(code: query) }

        var instances = [Int64](repeating: 0, count: written)
        let status = instances.withUnsafeMutableBufferPointer { buffer in
            sml_objc_rrule_expand(handle, startMs, endMs, buffer.baseAddress, buffer.count, &written)
        }
        guard status == SML_OK else { throw SmlError(code: status) }
        return Array(instances.prefix(written))
    }
}

public enum SmlLunar {
    public struct LunarDate: Equatable {
        public let year: Int32
        public let month: UInt32
        public let day: UInt32
        public let isLeapMonth: Bool

        /// Converts Gregorian components to a lunar date.
        public init(year: Int32, month: UInt32, day: UInt32) throws {
            var date = LunarC()
            let status = sml_objc_lunar_from_gregorian(year, month, day, &date)
            guard status == SML_OK else { throw SmlError(code: status) }
            self.init(lunarYear: date.year, month: date.month, day: date.day,
                      isLeapMonth: date.is_leap_month)
        }

        /// Stores lunar components. Conversion to Gregorian validates them.
        public init(lunarYear: Int32, month: UInt32, day: UInt32, isLeapMonth: Bool) {
            self.year = lunarYear
            self.month = month
            self.day = day
            self.isLeapMonth = isLeapMonth
        }

        public func toGregorian() throws -> (year: Int32, month: UInt32, day: UInt32) {
            var input = LunarC(year: year, month: month, day: day,
                               is_leap_month: isLeapMonth)
            var output = YmdC()
            let status = sml_objc_lunar_to_gregorian(&input, &output)
            guard status == SML_OK else { throw SmlError(code: status) }
            return (output.year, output.month, output.day)
        }
    }
}

public enum SmlWeather {
    public struct Info {
        public let icon: String
        public let nameZh: String
        public let nameEn: String
    }

    public static func info(_ code: Int32) throws -> Info {
        var output = WeatherInfoC()
        let status = sml_objc_weather_info(code, &output)
        guard status == SML_OK else { throw SmlError(code: status) }
        return Info(icon: String(cString: output.icon),
                    nameZh: String(cString: output.name_zh),
                    nameEn: String(cString: output.name_en))
    }

    /// The iOS weather resource name. Returns an empty string for a missing code.
    public static func iosIcon(_ code: String) -> String {
        lookup(code, using: sml_objc_ios_weather_icon)
    }

    /// The iOS wind direction label. Returns an empty string for a missing code.
    public static func iosWindDirection(_ code: String) -> String {
        lookup(code, using: sml_objc_ios_wind_direction)
    }

    /// The Chinese iOS wind speed label. Returns an empty string for a missing code.
    public static func iosWindSpeedZh(_ code: String) -> String {
        lookup(code, using: sml_objc_ios_wind_speed_zh)
    }

    /// The English iOS wind speed label. Returns an empty string for a missing code.
    public static func iosWindSpeedEn(_ code: String) -> String {
        lookup(code, using: sml_objc_ios_wind_speed_en)
    }

    private static func lookup(
        _ code: String,
        using lookup: (UnsafePointer<CChar>) -> UnsafePointer<CChar>?
    ) -> String {
        guard !code.utf8.contains(0) else { return "" }
        return code.withCString { input in
            guard let result = lookup(input) else { return "" }
            return String(cString: result)
        }
    }
}
