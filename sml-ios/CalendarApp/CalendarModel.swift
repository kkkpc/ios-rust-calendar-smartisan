import Foundation

enum CalendarAgendaContentState: Equatable {
    case loading
    case permissionRequired
    case writeOnly
    case denied
    case restricted
    case requestFailed
    case unavailable
    case empty
    case events

    static func resolve(isLoading: Bool, isChecking: Bool, hasFullAccess: Bool, needsPermission: Bool, writeOnly: Bool, denied: Bool, restricted: Bool, requestFailed: Bool, eventCount: Int) -> CalendarAgendaContentState {
        if isLoading || isChecking { return .loading }
        if requestFailed { return .requestFailed }
        if denied { return .denied }
        if restricted { return .restricted }
        if writeOnly { return .writeOnly }
        if needsPermission { return .permissionRequired }
        guard hasFullAccess else { return .unavailable }
        return eventCount == 0 ? .empty : .events
    }
}

struct EventOccurrenceKey: Hashable {
    let identifier: String
    let occurrence: Date
}

struct CalendarEventRequest {
    let selectedDate: Date
    let month: Date
    let visibleDays: [Date?]
    let calendar: Calendar
}

struct CalendarRequestState {
    private(set) var latest: CalendarEventRequest?
    private(set) var error: String?
    mutating func update(_ request: CalendarEventRequest) { latest = request }
    mutating func begin() { error = nil }
    mutating func fail(_ message: String) { error = message }
    mutating func observedFullAccess() { error = nil }
    static func canRequest(isInProgress: Bool, isUndetermined: Bool, isWriteOnly: Bool) -> Bool {
        !isInProgress && (isUndetermined || isWriteOnly)
    }
}

struct CalendarModel {
    var calendar: Calendar
    var month: Date
    var selected: Date
    var today: Date
    init(now: Date = Date(), timeZone: TimeZone = .current) {
        var cal = Calendar(identifier: .gregorian); cal.timeZone = timeZone
        calendar = cal; today = cal.startOfDay(for: now); selected = today
        month = cal.date(from: cal.dateComponents([.year, .month], from: now))!
    }
    mutating func move(_ offset: Int) {
        if let next = calendar.date(byAdding: .month, value: offset, to: month) { month = next }
    }
    mutating func goToday(_ now: Date = Date(), timeZone: TimeZone = .current) {
        refresh(now, timeZone: timeZone); selected = today
        month = calendar.date(from: calendar.dateComponents([.year, .month], from: today))!
    }
    mutating func refresh(_ now: Date = Date(), timeZone: TimeZone = .current) {
        let components = calendar.dateComponents([.year, .month], from: month)
        let selectedComponents = calendar.dateComponents([.year, .month, .day], from: selected)
        calendar.timeZone = timeZone
        month = calendar.date(from: components) ?? month
        // Prefer the earlier day when two representable days are equally close.
        if let y = selectedComponents.year, let m = selectedComponents.month, let d = selectedComponents.day {
            let candidates = Array(1...31).sorted { a, b in
                let da = abs(a - d), db = abs(b - d)
                return da == db ? a < b : da < db
            }
            selected = candidates.compactMap { validDate(year: y, month: m, day: $0) }.first ?? selected
        }
        today = calendar.startOfDay(for: now)
    }
    private func validDate(year: Int, month: Int, day: Int) -> Date? {
        guard let date = calendar.date(from: DateComponents(year: year, month: month, day: day, hour: 12)) else { return nil }
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        guard parts.year == year, parts.month == month, parts.day == day else { return nil }
        return date
    }
    var monthTitle: String {
        let year = calendar.component(.year, from: month)
        let monthNumber = calendar.component(.month, from: month)
        return "\(year) 年 \(monthNumber) 月"
    }
    var monthGridDays: [Date?] {
        let current = calendar.dateComponents([.year, .month], from: month)
        guard let year = current.year, let monthNumber = current.month,
              let first = calendar.date(from: DateComponents(year: year, month: monthNumber, day: 1, hour: 12)),
              let previous = calendar.date(byAdding: .month, value: -1, to: first),
              let next = calendar.date(byAdding: .month, value: 1, to: first),
              let previousCount = calendar.range(of: .day, in: .month, for: previous)?.count,
              let currentRange = calendar.range(of: .day, in: .month, for: first) else {
            return Array(repeating: nil, count: 42)
        }
        let previousParts = calendar.dateComponents([.year, .month], from: previous)
        let nextParts = calendar.dateComponents([.year, .month], from: next)
        guard let previousYear = previousParts.year, let previousMonth = previousParts.month,
              let nextYear = nextParts.year, let nextMonth = nextParts.month else {
            return Array(repeating: nil, count: 42)
        }
        let leadingDays = (calendar.component(.weekday, from: first) + 5) % 7
        return (0..<42).map { index in
            let day = index - leadingDays + 1
            if day < 1 {
                return validDate(year: previousYear, month: previousMonth, day: previousCount + day)
            }
            if day <= currentRange.count {
                return validDate(year: year, month: monthNumber, day: day)
            }
            return validDate(year: nextYear, month: nextMonth, day: day - currentRange.count)
        }
    }
    var selectedWeekDays: [Date?] {
        let offset = (calendar.component(.weekday, from: selected) + 5) % 7
        guard let monday = calendar.date(byAdding: .day, value: -offset, to: calendar.startOfDay(for: selected)) else {
            return Array(repeating: nil, count: 7)
        }
        return (0..<7).map { calendar.date(byAdding: .day, value: $0, to: monday) }
    }
    func isInDisplayedMonth(_ date: Date) -> Bool {
        let current = calendar.dateComponents([.year, .month], from: month)
        let candidate = calendar.dateComponents([.year, .month], from: date)
        return current.year == candidate.year && current.month == candidate.month
    }
    mutating func select(_ date: Date) {
        selected = date
        if !isInDisplayedMonth(date) {
            month = calendar.date(from: calendar.dateComponents([.year, .month], from: date)) ?? month
        }
    }
    var days: [Date?] {
        guard let range = calendar.range(of: .day, in: .month, for: month) else { return [] }
        let parts = calendar.dateComponents([.year, .month], from: month)
        guard let year = parts.year, let monthNumber = parts.month else { return [] }
        let offset = (calendar.component(.weekday, from: month) + 5) % 7
        return Array(repeating: nil, count: offset) + range.map { validDate(year: year, month: monthNumber, day: $0) }
    }
    static func dayInterval(for date: Date, calendar: Calendar) -> DateInterval? {
        let start = calendar.startOfDay(for: date)
        guard let end = calendar.date(byAdding: .day, value: 1, to: start), end > start else { return nil }
        return DateInterval(start: start, end: end)
    }
    func dayInterval(for date: Date) -> DateInterval? {
        Self.dayInterval(for: date, calendar: calendar)
    }
    static func eventQueryRanges(visibleDays: [Date?], selectedDate: Date, month: Date, calendar: Calendar) -> [DateInterval]? {
        let parts = calendar.dateComponents([.year, .month], from: month)
        guard let year = parts.year, let monthNumber = parts.month,
              let monthStart = calendar.date(from: DateComponents(year: year, month: monthNumber, day: 1)),
              let monthEnd = calendar.date(byAdding: .month, value: 1, to: monthStart),
              let selectedInterval = dayInterval(for: selectedDate, calendar: calendar) else { return nil }
        let dates = visibleDays.compactMap { $0 }
        let visibleStart = dates.first.map { calendar.startOfDay(for: $0) } ?? monthStart
        let lastVisible = dates.last.map { calendar.startOfDay(for: $0) } ?? calendar.startOfDay(for: monthEnd)
        guard let visibleEnd = calendar.date(byAdding: .day, value: 1, to: lastVisible), visibleEnd > visibleStart else { return nil }
        let visible = DateInterval(start: visibleStart, end: visibleEnd)
        // Reject unexpected broad input rather than allowing EventKit to truncate it.
        guard let cap = calendar.date(byAdding: .year, value: 4, to: visible.start), visible.end < cap else { return nil }
        if selectedInterval.start >= visible.start && selectedInterval.end <= visible.end { return [visible] }
        return [visible, selectedInterval]
    }
    static func markerDays(eventStart: Date, eventEnd: Date, range: DateInterval, calendar: Calendar) -> Set<Date> {
        let start = max(eventStart, range.start), end = min(eventEnd, range.end)
        guard end > start else { return [] }
        var result = Set<Date>()
        var day = calendar.startOfDay(for: start)
        while day < end {
            result.insert(day)
            guard let next = calendar.date(byAdding: .day, value: 1, to: day), next > day else { break }
            day = next
        }
        return result
    }
    func overlapsDay(start: Date, end: Date, day: Date) -> Bool {
        guard end > start, let interval = dayInterval(for: day) else { return false }
        return start < interval.end && end > interval.start
    }
    func sameDay(_ a: Date, _ b: Date) -> Bool { calendar.isDate(a, inSameDayAs: b) }
}

struct LunarLabel {
    static let months = ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月"]
    static let days = ["初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十"]
    static func text(year: Int, month: Int, day: Int, convert: (Int, Int, Int) throws -> (Int, Int, Bool)) -> String {
        guard (1900...2100).contains(year) else { return "超出范围" }
        guard let value = try? convert(year, month, day), (1...12).contains(value.0), (1...30).contains(value.1) else { return "农历不可用" }
        return value.1 == 1 ? (value.2 ? "闰" : "") + months[value.0 - 1] : days[value.1 - 1]
    }
}
