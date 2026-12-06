import Combine
import EventKit
import Foundation

struct CalendarEventItem: Identifiable, Sendable {
    let id = UUID()
    let title: String
    let startDate: Date
    let endDate: Date
    let isAllDay: Bool

    var timeLabel: String {
        guard !isAllDay else { return "全天" }
        let start = startDate.formatted(date: .omitted, time: .shortened)
        let end = endDate.formatted(date: .omitted, time: .shortened)
        return "\(start)–\(end)"
    }
}

@MainActor
final class CalendarEventReader: ObservableObject {
    enum AccessState: Equatable {
        case checking
        case notDetermined
        case requesting
        case fullAccess
        case writeOnly
        case denied
        case restricted
        case unavailable
    }

    @Published private(set) var accessState: AccessState = .checking
    @Published private(set) var selectedEvents: [CalendarEventItem] = []
    @Published private(set) var markedDays: Set<Date> = []
    @Published private(set) var isLoading = false
    var requestErrorMessage: String? { requestState.error }

    private enum AccessRequestResult {
        case granted
        case denied
        case failed(Int)
    }

    private let store = EKEventStore()
    private let eventQuery = CalendarEventQuery()
    private var refreshGeneration = 0
    private var requestState = CalendarRequestState()
    private var accessRequestInProgress = false

    var accessMessage: String {
        if let requestErrorMessage { return requestErrorMessage }
        switch accessState {
        case .checking, .requesting: return "正在检查系统日历权限…"
        case .notDetermined: return "尚未获得日历读取权限。"
        case .fullAccess: return "已获系统日历完整读取权限。"
        case .writeOnly: return "当前权限为仅写入，不能读取日程。"
        case .denied: return "未获系统日历读取权限，请在系统设置中允许访问。"
        case .restricted: return "系统限制了日历访问，无法读取日程。"
        case .unavailable: return "当前无法读取系统日历。"
        }
    }

    var canRequestAccess: Bool {
        CalendarRequestState.canRequest(isInProgress: accessRequestInProgress, isUndetermined: accessState == .notDetermined, isWriteOnly: accessState == .writeOnly)
    }

    var shouldOpenSettings: Bool { accessState == .denied }

    var contentState: CalendarAgendaContentState {
        CalendarAgendaContentState.resolve(
            isLoading: isLoading,
            isChecking: accessState == .checking || accessState == .requesting,
            hasFullAccess: accessState == .fullAccess,
            needsPermission: accessState == .notDetermined,
            writeOnly: accessState == .writeOnly,
            denied: accessState == .denied,
            restricted: accessState == .restricted,
            requestFailed: requestErrorMessage != nil,
            eventCount: selectedEvents.count
        )
    }

    func requestAccessAndRefresh(selectedDate: Date, month: Date, visibleDays: [Date?], calendar: Calendar) async {
        requestState.update(CalendarEventRequest(selectedDate: selectedDate, month: month, visibleDays: visibleDays, calendar: calendar))
        guard !accessRequestInProgress else { return }
        let status = EKEventStore.authorizationStatus(for: .event)
        if status == .notDetermined || isWriteOnly(status) {
            accessRequestInProgress = true
            accessState = .requesting
            requestState.begin()
            let result: AccessRequestResult
            if #available(iOS 17.0, *) {
                result = await requestFullAccess()
            } else {
                result = await requestLegacyAccess()
            }
            accessRequestInProgress = false
            if case let .failed(code) = result {
                requestState.fail("系统未能完成日历权限请求（错误码 \(code)），请稍后重试。")
            }
        }
        if let latest = requestState.latest {
            refresh(selectedDate: latest.selectedDate, month: latest.month, visibleDays: latest.visibleDays, calendar: latest.calendar)
        }
    }

    func refresh(selectedDate: Date, month: Date, visibleDays: [Date?], calendar: Calendar) {
        requestState.update(CalendarEventRequest(selectedDate: selectedDate, month: month, visibleDays: visibleDays, calendar: calendar))
        refreshGeneration += 1
        let generation = refreshGeneration
        let status = currentAccessState()
        accessState = accessRequestInProgress && (status == .notDetermined || status == .writeOnly) ? .requesting : status
        if accessState == .fullAccess { requestState.observedFullAccess() }
        guard accessState == .fullAccess else {
            selectedEvents = []
            markedDays = []
            isLoading = false
            return
        }

        guard let queryRanges = CalendarModel.eventQueryRanges(visibleDays: visibleDays, selectedDate: selectedDate, month: month, calendar: calendar),
              let selectedDay = CalendarModel.dayInterval(for: selectedDate, calendar: calendar) else {
            selectedEvents = []
            markedDays = []
            isLoading = false
            accessState = .unavailable
            return
        }
        let dayStart = selectedDay.start
        let dayEnd = selectedDay.end

        isLoading = true
        Task { [weak self, eventQuery] in
            let result = await eventQuery.fetchEvents(ranges: queryRanges, dayStart: dayStart, dayEnd: dayEnd, calendar: calendar)
            guard let self, self.refreshGeneration == generation else { return }
            let latestAccessState = self.currentAccessState()
            guard latestAccessState == .fullAccess else {
                self.accessState = latestAccessState
                self.selectedEvents = []
                self.markedDays = []
                self.isLoading = false
                return
            }
            self.selectedEvents = result.events
            self.markedDays = result.markedDays
            self.isLoading = false
        }
    }

    func hasEvents(on date: Date, calendar: Calendar) -> Bool {
        markedDays.contains(calendar.startOfDay(for: date))
    }

    private func currentAccessState() -> AccessState {
        let status = EKEventStore.authorizationStatus(for: .event)
        if #available(iOS 17.0, *) {
            switch status {
            case .fullAccess: return .fullAccess
            case .writeOnly: return .writeOnly
            case .notDetermined: return .notDetermined
            case .denied: return .denied
            case .restricted: return .restricted
            @unknown default: return .unavailable
            }
        }
        switch status {
        case .authorized: return .fullAccess
        case .notDetermined: return .notDetermined
        case .denied: return .denied
        case .restricted: return .restricted
        case .fullAccess: return .fullAccess
        case .writeOnly: return .writeOnly
        @unknown default: return .unavailable
        }
    }

    private func isWriteOnly(_ status: EKAuthorizationStatus) -> Bool {
        if #available(iOS 17.0, *) { return status == .writeOnly }
        return false
    }

    @available(iOS 17.0, *)
    private func requestFullAccess() async -> AccessRequestResult {
        await withCheckedContinuation { continuation in
            store.requestFullAccessToEvents { granted, error in
                if let error = error {
                    continuation.resume(returning: .failed((error as NSError).code))
                } else {
                    continuation.resume(returning: granted ? .granted : .denied)
                }
            }
        }
    }

    private func requestLegacyAccess() async -> AccessRequestResult {
        await withCheckedContinuation { continuation in
            store.requestAccess(to: .event) { granted, error in
                if let error = error {
                    continuation.resume(returning: .failed((error as NSError).code))
                } else {
                    continuation.resume(returning: granted ? .granted : .denied)
                }
            }
        }
    }

}

private actor CalendarEventQuery {
    private let store = EKEventStore()

    func fetchEvents(ranges: [DateInterval], dayStart: Date, dayEnd: Date, calendar: Calendar) -> (events: [CalendarEventItem], markedDays: Set<Date>) {
        var matches: [EKEvent] = []
        var seen = Set<EventOccurrenceKey>()
        for range in ranges {
            let predicate = store.predicateForEvents(withStart: range.start, end: range.end, calendars: nil)
            for event in store.events(matching: predicate) {
                // Recurrences have different occurrence dates. If identity is unavailable,
                // preserve the event rather than collapse unrelated instances.
                if let id = event.eventIdentifier, !id.isEmpty {
                    let key = EventOccurrenceKey(identifier: id, occurrence: event.occurrenceDate ?? event.startDate)
                    if !seen.insert(key).inserted { continue }
                }
                matches.append(event)
            }
        }
        let selected = matches
            .filter { $0.startDate < dayEnd && $0.endDate > dayStart }
            .sorted { $0.startDate < $1.startDate }
            .map { event in
                CalendarEventItem(
                    title: event.title.flatMap { $0.isEmpty ? nil : $0 } ?? "未命名日程",
                    startDate: event.startDate,
                    endDate: event.endDate,
                    isAllDay: event.isAllDay
                )
            }
        var marked = Set<Date>()
        for range in ranges {
            marked.formUnion(markerDays(for: matches, start: range.start, end: range.end, calendar: calendar))
        }
        return (selected, marked)
    }

    private func markerDays(for events: [EKEvent], start: Date, end: Date, calendar: Calendar) -> Set<Date> {
        var days = Set<Date>()
        for event in events {
            days.formUnion(CalendarModel.markerDays(eventStart: event.startDate, eventEnd: event.endDate, range: DateInterval(start: start, end: end), calendar: calendar))
        }
        return days
    }
}
