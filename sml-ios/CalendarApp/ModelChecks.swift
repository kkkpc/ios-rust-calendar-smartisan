import Foundation
@main struct ModelChecks {
    static func main() {
        let zone = TimeZone(secondsFromGMT: 8 * 3600)!
        var cal = Calendar(identifier: .gregorian); cal.timeZone = zone
        func date(_ y: Int, _ m: Int, _ d: Int) -> Date { cal.date(from: DateComponents(year: y, month: m, day: d, hour: 12))! }
        var count = 0
        func check(_ condition: @autoclosure () -> Bool, _ label: String) { precondition(condition(), label); count += 1 }
        var model = CalendarModel(now: date(2024, 2, 29), timeZone: zone)
        let decemberModel = CalendarModel(now: date(2026, 12, 6), timeZone: zone)
        let januaryModel = CalendarModel(now: date(2026, 1, 6), timeZone: zone)
        check(decemberModel.monthTitle == "2026 年 12 月", "month title keeps year ungrouped")
        check(januaryModel.monthTitle == "2026 年 1 月", "month title formats single-digit month")
        let decemberGrid = decemberModel.monthGridDays
        check(decemberGrid.count == 42, "month grid always contains six weeks")
        let priorSelection = date(2026, 11, 15)
        let queryRanges = CalendarModel.eventQueryRanges(visibleDays: decemberGrid, selectedDate: priorSelection, month: decemberModel.month, calendar: decemberModel.calendar)
        let priorSelectionStart = decemberModel.calendar.startOfDay(for: priorSelection)
        let priorSelectionEnd = decemberModel.calendar.date(byAdding: .day, value: 1, to: priorSelectionStart)
        check(queryRanges?.contains { $0.start <= priorSelectionStart && $0.end >= (priorSelectionEnd ?? priorSelectionStart) } == true, "event query range includes selection outside displayed grid")
        let distant = date(2010, 1, 1)
        let separated = CalendarModel.eventQueryRanges(visibleDays: decemberGrid, selectedDate: distant, month: decemberModel.month, calendar: cal)!
        check(separated.count == 2 && separated.allSatisfy { $0.duration < 4 * 365 * 86400 }, "distant selection uses two short predicates")
        check(separated.contains { $0.start <= distant && $0.end > distant }, "separate predicate includes selected day")
        let key = EventOccurrenceKey(identifier: "series", occurrence: date(2026, 12, 6))
        check(Set([key, key, EventOccurrenceKey(identifier: "series", occurrence: date(2026, 12, 7))]).count == 2, "deduplicate instances without merging recurrences")
        var requestState = CalendarRequestState()
        requestState.update(CalendarEventRequest(selectedDate: priorSelection, month: decemberModel.month, visibleDays: decemberGrid, calendar: cal))
        requestState.begin()
        requestState.update(CalendarEventRequest(selectedDate: distant, month: decemberModel.month, visibleDays: decemberGrid, calendar: cal))
        check(requestState.latest?.selectedDate == distant, "permission completion reads latest selected date")
        requestState.fail("error")
        requestState.observedFullAccess()
        check(requestState.error == nil, "full access clears previous request error")
        requestState.fail("error")
        requestState.begin()
        check(requestState.error == nil, "retry clears previous request error")
        check(!CalendarRequestState.canRequest(isInProgress: true, isUndetermined: true, isWriteOnly: false) && !CalendarRequestState.canRequest(isInProgress: true, isUndetermined: false, isWriteOnly: true), "pending permission request cannot be requested twice")
        check(CalendarRequestState.canRequest(isInProgress: false, isUndetermined: true, isWriteOnly: false), "undetermined permission can be requested when idle")
        let dayStart = cal.startOfDay(for: date(2026, 12, 6))
        let nextStart = cal.date(byAdding: .day, value: 1, to: dayStart)!
        check(decemberModel.overlapsDay(start: dayStart, end: nextStart, day: date(2026, 12, 6)), "all-day event belongs to its day")
        check(!decemberModel.overlapsDay(start: dayStart, end: nextStart, day: date(2026, 12, 7)), "exclusive midnight does not spill into next day")
        let gridStart = decemberGrid.first.flatMap { $0 }.map { cal.dateComponents([.year, .month, .day], from: $0) }
        let gridEnd = decemberGrid.last.flatMap { $0 }.map { cal.dateComponents([.year, .month, .day], from: $0) }
        check(gridStart?.year == 2026 && gridStart?.month == 11 && gridStart?.day == 30 && gridEnd?.year == 2027 && gridEnd?.month == 1 && gridEnd?.day == 10, "month grid pads adjacent months")
        var adjacentSelection = decemberModel
        let previousMonthDay = decemberGrid.first.flatMap { $0 }
        if let previousMonthDay = previousMonthDay { adjacentSelection.select(previousMonthDay) }
        let selectedAdjacentMonth = previousMonthDay.map {
            adjacentSelection.calendar.component(.month, from: adjacentSelection.month) == 11 && adjacentSelection.sameDay(adjacentSelection.selected, $0)
        } ?? false
        check(selectedAdjacentMonth, "selecting adjacent date changes displayed month")
        let selectedWeek = decemberModel.selectedWeekDays
        let weekStart = selectedWeek.first.flatMap { $0 }.map { cal.component(.weekday, from: $0) }
        check(selectedWeek.count == 7 && weekStart == 2, "week mode is Monday-first with seven days")
        let beforeMidnight = cal.date(from: DateComponents(year: 2026, month: 12, day: 6, hour: 23, minute: 30))!
        let afterMidnight = cal.date(from: DateComponents(year: 2026, month: 12, day: 7, hour: 0, minute: 30))!
        check(decemberModel.overlapsDay(start: beforeMidnight, end: afterMidnight, day: date(2026, 12, 6)), "cross-midnight event overlaps first day")
        check(decemberModel.overlapsDay(start: beforeMidnight, end: afterMidnight, day: date(2026, 12, 7)), "cross-midnight event overlaps second day")
        let markerRange = DateInterval(start: cal.startOfDay(for: date(2026, 12, 6)), end: cal.startOfDay(for: date(2026, 12, 8)))
        let firstDay = cal.startOfDay(for: date(2026, 12, 6)), secondDay = cal.startOfDay(for: date(2026, 12, 7))
        check(CalendarModel.markerDays(eventStart: beforeMidnight, eventEnd: afterMidnight, range: markerRange, calendar: cal) == Set([firstDay, secondDay]), "cross-midnight markers cover two days")
        check(CalendarModel.markerDays(eventStart: beforeMidnight, eventEnd: secondDay, range: markerRange, calendar: cal) == Set([firstDay]), "exclusive midnight marker stays on prior day")
        check(CalendarModel.markerDays(eventStart: firstDay, eventEnd: secondDay, range: markerRange, calendar: cal) == Set([firstDay]), "all-day marker covers only its day")
        let dstZone = TimeZone(identifier: "America/Los_Angeles")!
        var dstCalendar = Calendar(identifier: .gregorian)
        dstCalendar.timeZone = dstZone
        let springDay = dstCalendar.date(from: DateComponents(year: 2024, month: 3, day: 10, hour: 12))!
        let fallDay = dstCalendar.date(from: DateComponents(year: 2024, month: 11, day: 3, hour: 12))!
        let dstModel = CalendarModel(now: springDay, timeZone: dstZone)
        let springDuration = dstModel.dayInterval(for: springDay)?.duration
        let fallDuration = dstModel.dayInterval(for: fallDay)?.duration
        check(springDuration == 23 * 60 * 60, "DST spring day is 23 hours")
        check(fallDuration == 25 * 60 * 60, "DST fall day is 25 hours")
        let emptyState = CalendarAgendaContentState.resolve(isLoading: false, isChecking: false, hasFullAccess: true, needsPermission: false, writeOnly: false, denied: false, restricted: false, requestFailed: false, eventCount: 0)
        let deniedState = CalendarAgendaContentState.resolve(isLoading: false, isChecking: false, hasFullAccess: false, needsPermission: false, writeOnly: false, denied: true, restricted: false, requestFailed: false, eventCount: 0)
        let failedRequestState = CalendarAgendaContentState.resolve(isLoading: false, isChecking: false, hasFullAccess: false, needsPermission: true, writeOnly: false, denied: false, restricted: false, requestFailed: true, eventCount: 0)
        check(emptyState == .empty, "empty state requires full calendar read access")
        check(deniedState == .denied, "permission denial is distinct from an empty calendar")
        check(failedRequestState == .requestFailed, "permission request error is represented explicitly")
        check(model.days.compactMap { $0 }.count == 29, "February leap year")
        check(model.days.prefix(3).allSatisfy { $0 == nil }, "Monday alignment")
        model = CalendarModel(now: date(2023, 12, 31), timeZone: zone); model.move(1)
        check(cal.component(.year, from: model.month) == 2024 && cal.component(.month, from: model.month) == 1, "year rollover")
        model.move(-8); model.goToday(date(2024, 2, 29), timeZone: zone)
        check(cal.component(.month, from: model.month) == 2 && model.sameDay(model.selected, date(2024, 2, 29)), "return today")
        model = CalendarModel(now: date(2024, 2, 29), timeZone: zone)
        model.move(1)
        let west = TimeZone(secondsFromGMT: -8 * 3600)!
        model.refresh(date(2024, 3, 2), timeZone: west)
        let selected = model.calendar.dateComponents([.year, .month, .day], from: model.selected)
        check(selected.year == 2024 && selected.month == 2 && selected.day == 29, "timezone preserves selected date")
        check(model.calendar.component(.month, from: model.month) == 3, "timezone preserves displayed month")
        check(model.sameDay(model.today, date(2024, 3, 2)), "injected time refreshes today")
        model.refresh(date(2024, 3, 3), timeZone: west)
        check(model.sameDay(model.today, date(2024, 3, 3)), "injected next day refreshes today")
        check(LunarLabel.text(year: 2023, month: 3, day: 22) { _, _, _ in (2, 1, true) } == "闰二月", "leap formatting")
        check(LunarLabel.text(year: 1899, month: 1, day: 1) { _, _, _ in fatalError() } == "超出范围", "out of range")
        enum Failure: Error { case conversion }
        check(LunarLabel.text(year: 1900, month: 1, day: 1) { _, _, _ in throw Failure.conversion } == "农历不可用", "conversion failure")
        let apia = TimeZone(identifier: "Pacific/Apia")!
        let adjacent = TimeZone(secondsFromGMT: -10 * 3600)!
        var adjacentCal = Calendar(identifier: .gregorian); adjacentCal.timeZone = adjacent
        let skipped = adjacentCal.date(from: DateComponents(year: 2011, month: 12, day: 30, hour: 12))!
        model = CalendarModel(now: skipped, timeZone: adjacent)
        model.refresh(skipped, timeZone: apia)
        let chosen = model.calendar.dateComponents([.year, .month, .day], from: model.selected)
        check(chosen.year == 2011 && chosen.month == 12 && chosen.day == 29, "missing selection chooses nearest earlier day")
        check(model.calendar.timeZone.identifier == apia.identifier, "refresh adopts Apia timezone")
        let todayParts = model.calendar.dateComponents([.year, .month, .day], from: model.today)
        check(todayParts.year == 2011 && todayParts.month == 12 && todayParts.day == 31, "absolute instant is December 31 in Apia")
        check(model.days.count == 34 && model.days[32] == nil, "Apia December 30 is empty")
        let last = model.days[33].map { model.calendar.dateComponents([.year, .month, .day, .weekday], from: $0) }
        check(last?.year == 2011 && last?.month == 12 && last?.day == 31 && last?.weekday == 7 && 33 % 7 == 5, "Apia December 31 nominal Saturday column")
        print("Model checks: \(count) passed")
    }
}
