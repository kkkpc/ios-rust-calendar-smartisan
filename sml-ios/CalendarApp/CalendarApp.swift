import SwiftUI
import UIKit

@main struct CalendarApp: App {
    @Environment(\.scenePhase) private var scenePhase
    @State private var model = CalendarModel()

    var body: some Scene {
        WindowGroup {
            CalendarView(model: $model)
                .onChange(of: scenePhase) { phase in
                    if phase == .active { model.refresh() }
                }
                .onReceive(NotificationCenter.default.publisher(for: UIApplication.significantTimeChangeNotification)) { _ in
                    model.refresh()
                }
                .onReceive(NotificationCenter.default.publisher(for: .NSCalendarDayChanged)) { _ in
                    model.refresh()
                }
                .onReceive(NotificationCenter.default.publisher(for: NSNotification.Name.NSSystemTimeZoneDidChange)) { _ in
                    model.refresh()
                }
        }
    }
}

private enum CalendarDisplayMode: String, CaseIterable, Identifiable {
    case day = "日"
    case week = "周"
    case month = "月"

    var id: String { rawValue }
}

private enum PaperPalette {
    static let paper = Color(red: 0.925, green: 0.929, blue: 0.918)
    static let paperLight = Color(red: 0.965, green: 0.965, blue: 0.951)
    static let card = Color(red: 0.988, green: 0.988, blue: 0.976)
    static let ink = Color(red: 0.16, green: 0.18, blue: 0.20)
    static let muted = Color(red: 0.56, green: 0.58, blue: 0.59)
    static let accent = Color(red: 0.12, green: 0.39, blue: 0.76)
    static let hairline = Color(red: 0.78, green: 0.79, blue: 0.77)
}

struct CalendarView: View {
    @Binding var model: CalendarModel
    @Environment(\.scenePhase) private var scenePhase
    @StateObject private var eventReader = CalendarEventReader()
    @State private var displayMode: CalendarDisplayMode = .month
    @State private var settingsPresented = false
    @State private var readOnlyAlertPresented = false

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 3), count: 7)
    private let weekdays = ["一", "二", "三", "四", "五", "六", "日"]

    var body: some View {
        ZStack {
            LinearGradient(colors: [PaperPalette.paperLight, PaperPalette.paper], startPoint: .topLeading, endPoint: .bottomTrailing)
                .ignoresSafeArea()
            VStack(spacing: 9) {
                header
                calendarContent
                agendaSection
                bottomBar
            }
            .padding(.horizontal, 12)
            .padding(.top, 5)
            .padding(.bottom, 4)
        }
        .foregroundColor(PaperPalette.ink)
        .preferredColorScheme(.light)
        .task {
            await eventReader.requestAccessAndRefresh(selectedDate: model.selected, month: model.month, visibleDays: model.monthGridDays, calendar: model.calendar)
        }
        .onChange(of: model.selected) { _ in refreshEvents() }
        .onChange(of: model.month) { _ in refreshEvents() }
        .onChange(of: model.today) { _ in refreshEvents() }
        .onChange(of: scenePhase) { phase in
            if phase == .active {
                model.refresh()
                refreshEvents()
            }
        }
        .sheet(isPresented: $settingsPresented) { settingsSheet }
        .alert("当前为只读日历", isPresented: $readOnlyAlertPresented) {
            Button("知道了", role: .cancel) { }
        } message: {
            Text("此版本只显示系统日历事件，不会新建、修改或删除日程。")
        }
    }

    private var header: some View {
        HStack(spacing: 7) {
            iconButton("gearshape", label: "日历设置") { settingsPresented = true }
            iconButton("chevron.left", label: "上个月") {
                model.move(-1)
                displayMode = .month
            }
            Spacer(minLength: 0)
            Text(verbatim: model.monthTitle)
                .font(.system(size: 18, weight: .semibold, design: .rounded))
                .lineLimit(1)
                .minimumScaleFactor(0.75)
                .fixedSize(horizontal: true, vertical: false)
            Spacer(minLength: 0)
            iconButton("chevron.right", label: "下个月") {
                model.move(1)
                displayMode = .month
            }
            Menu {
                Button("回到今天") { goToToday() }
                Button("只读权限说明") { settingsPresented = true }
            } label: {
                Image(systemName: "line.3.horizontal")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundColor(PaperPalette.accent)
                    .frame(width: 34, height: 34)
            }
            .accessibilityLabel("更多")
        }
        .padding(.horizontal, 2)
        .padding(.vertical, 3)
    }

    @ViewBuilder private var calendarContent: some View {
        switch displayMode {
        case .month:
            monthGrid
        case .week:
            weekGrid
        case .day:
            dayCard
        }
    }

    private var monthGrid: some View {
        VStack(spacing: 4) {
            weekdayHeader
            LazyVGrid(columns: columns, spacing: 3) {
                ForEach(Array(model.monthGridDays.enumerated()), id: \.offset) { _, date in
                    dateCell(date, height: 47)
                }
            }
        }
        .padding(.horizontal, 7)
        .padding(.vertical, 8)
    }

    private var weekGrid: some View {
        VStack(spacing: 5) {
            weekdayHeader
            LazyVGrid(columns: columns, spacing: 3) {
                ForEach(Array(model.selectedWeekDays.enumerated()), id: \.offset) { _, date in
                    dateCell(date, height: 58)
                }
            }
        }
        .padding(.horizontal, 7)
        .padding(.vertical, 8)
    }

    private var dayCard: some View {
        HStack(spacing: 18) {
            VStack(alignment: .leading, spacing: 5) {
                Text(verbatim: selectedDateTitle)
                    .font(.system(size: 17, weight: .semibold, design: .rounded))
                Text(verbatim: lunarLabel(for: model.selected))
                    .font(.system(size: 13, weight: .regular, design: .rounded))
                    .foregroundColor(PaperPalette.muted)
            }
            Spacer()
            Text(verbatim: String(model.calendar.component(.day, from: model.selected)))
                .font(.system(size: 38, weight: .medium, design: .rounded))
                .foregroundColor(PaperPalette.accent)
            eventDot(for: model.selected)
        }
        .padding(.horizontal, 17)
        .padding(.vertical, 16)
    }

    private var weekdayHeader: some View {
        HStack(spacing: 3) {
            ForEach(Array(weekdays.enumerated()), id: \.offset) { index, weekday in
                Text(verbatim: weekday)
                    .font(.system(size: 11, weight: .medium, design: .rounded))
                    .foregroundColor(index == 6 ? PaperPalette.accent : PaperPalette.muted)
                    .frame(maxWidth: .infinity, minHeight: 18)
            }
        }
    }

    @ViewBuilder private func dateCell(_ value: Date?, height: CGFloat) -> some View {
        if let date = value {
            let inDisplayedMonth = model.isInDisplayedMonth(date)
            let selected = model.sameDay(date, model.selected)
            let today = model.sameDay(date, model.today)
            Button {
                model.select(date)
            } label: {
                VStack(spacing: 1) {
                    Text(verbatim: String(model.calendar.component(.day, from: date)))
                        .font(.system(size: 15, weight: selected ? .semibold : .regular, design: .rounded))
                    Text(verbatim: lunarLabel(for: date))
                        .font(.system(size: 8.5, weight: .regular, design: .rounded))
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                    eventDot(for: date)
                }
                .frame(maxWidth: .infinity, minHeight: height)
                .background(RoundedRectangle(cornerRadius: 10).fill(selected ? PaperPalette.accent : PaperPalette.card.opacity(inDisplayedMonth ? 0.76 : 0.35)))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(today && !selected ? PaperPalette.accent.opacity(0.6) : .clear, lineWidth: 1.3))
            }
            .buttonStyle(.plain)
            .foregroundColor(selected ? .white : (inDisplayedMonth ? PaperPalette.ink : PaperPalette.muted))
            .opacity(inDisplayedMonth || selected ? 1 : 0.66)
            .accessibilityLabel(Text(verbatim: accessibilityDateLabel(for: date)))
        } else {
            Color.clear.frame(height: height)
        }
    }

    private func eventDot(for date: Date) -> some View {
        Circle()
            .fill(eventReader.hasEvents(on: date, calendar: model.calendar) ? PaperPalette.accent : .clear)
            .frame(width: 4, height: 4)
            .accessibilityHidden(true)
    }

    private var agendaSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                Text("日程")
                    .font(.system(size: 16, weight: .semibold, design: .rounded))
                Text(verbatim: selectedDateTitle)
                    .font(.system(size: 11, weight: .regular, design: .rounded))
                    .foregroundColor(PaperPalette.muted)
                Spacer()
                if eventReader.accessState == .fullAccess {
                    Text("只读")
                        .font(.system(size: 10, weight: .medium, design: .rounded))
                        .foregroundColor(PaperPalette.accent)
                }
            }

            switch eventReader.contentState {
            case .loading:
                ProgressView().frame(maxWidth: .infinity, minHeight: 54)
            case .empty:
                emptyAgenda("当天暂无日程")
            case .events:
                ScrollView {
                    LazyVStack(spacing: 7) {
                        ForEach(eventReader.selectedEvents) { event in
                            eventRow(event)
                        }
                    }
                    .padding(.vertical, 1)
                }
            case .permissionRequired, .writeOnly, .denied, .restricted, .requestFailed, .unavailable:
                permissionAgenda
            }
        }
        .padding(.horizontal, 13)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    @ViewBuilder private var permissionAgenda: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: eventReader.accessMessage)
                .font(.system(size: 12, weight: .regular, design: .rounded))
                .foregroundColor(PaperPalette.muted)
            if eventReader.canRequestAccess {
                Button("申请只读访问") { requestCalendarAccess() }
                    .font(.system(size: 12, weight: .medium, design: .rounded))
                    .foregroundColor(PaperPalette.accent)
            } else if eventReader.shouldOpenSettings {
                Button("前往系统设置") { openAppSettings() }
                    .font(.system(size: 12, weight: .medium, design: .rounded))
                    .foregroundColor(PaperPalette.accent)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
    }

    private func emptyAgenda(_ text: String) -> some View {
        Text(verbatim: text)
            .font(.system(size: 12, weight: .regular, design: .rounded))
            .foregroundColor(PaperPalette.muted)
            .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
    }

    private func eventRow(_ event: CalendarEventItem) -> some View {
        HStack(alignment: .top, spacing: 10) {
            RoundedRectangle(cornerRadius: 2)
                .fill(PaperPalette.accent.opacity(0.8))
                .frame(width: 3)
            VStack(alignment: .leading, spacing: 4) {
                Text(verbatim: event.title)
                    .font(.system(size: 13, weight: .medium, design: .rounded))
                    .lineLimit(2)
                Text(verbatim: event.timeLabel)
                    .font(.system(size: 10, weight: .regular, design: .rounded))
                    .foregroundColor(PaperPalette.muted)
            }
            Spacer(minLength: 0)
        }
        .padding(.vertical, 7)
        .padding(.horizontal, 9)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var bottomBar: some View {
        HStack(spacing: 4) {
            Button { readOnlyAlertPresented = true } label: {
                Label("新建", systemImage: "plus")
                    .font(.system(size: 12, weight: .medium, design: .rounded))
                    .foregroundColor(PaperPalette.accent)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 7)
            }
            .buttonStyle(.plain)
            .accessibilityHint("当前版本只读，不会创建日程")

            Spacer(minLength: 2)
            ForEach(CalendarDisplayMode.allCases) { mode in
                Button { displayMode = mode } label: {
                    Text(verbatim: mode.rawValue)
                        .font(.system(size: 12, weight: displayMode == mode ? .semibold : .regular, design: .rounded))
                        .foregroundColor(displayMode == mode ? PaperPalette.accent : PaperPalette.muted)
                        .frame(minWidth: 31)
                        .padding(.vertical, 7)
                        .background(Capsule().fill(displayMode == mode ? PaperPalette.accent.opacity(0.12) : .clear))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(displayMode == mode ? .isSelected : [])
            }
            Spacer(minLength: 2)
            Button { goToToday() } label: {
                Text("今天")
                    .font(.system(size: 12, weight: .medium, design: .rounded))
                    .foregroundColor(PaperPalette.accent)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 7)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 7)
        .padding(.vertical, 5)
    }

    private var settingsSheet: some View {
        VStack(alignment: .leading, spacing: 15) {
            HStack {
                Text("日历设置")
                    .font(.system(size: 19, weight: .semibold, design: .rounded))
                Spacer()
                Button("完成") { settingsPresented = false }
                    .foregroundColor(PaperPalette.accent)
            }
            Label("系统日历", systemImage: "calendar")
                .font(.system(size: 15, weight: .medium, design: .rounded))
            Text(verbatim: eventReader.accessMessage)
                .font(.system(size: 13, weight: .regular, design: .rounded))
                .foregroundColor(PaperPalette.muted)
            Text("仅在获得系统授权后读取日程用于显示；本应用不会创建、修改或删除任何事件。")
                .font(.system(size: 12, weight: .regular, design: .rounded))
                .foregroundColor(PaperPalette.muted)
            if eventReader.canRequestAccess {
                Button("申请完整读取权限") { requestCalendarAccess() }
                    .buttonStyle(.borderedProminent)
                    .tint(PaperPalette.accent)
            } else if eventReader.shouldOpenSettings {
                Button("前往系统设置") { openAppSettings() }
                    .buttonStyle(.borderedProminent)
                    .tint(PaperPalette.accent)
            }
            Spacer(minLength: 0)
        }
        .padding(22)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(LinearGradient(colors: [PaperPalette.paperLight, PaperPalette.paper], startPoint: .topLeading, endPoint: .bottomTrailing).ignoresSafeArea())
        .preferredColorScheme(.light)
    }

    private func iconButton(_ symbol: String, label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .medium))
                .foregroundColor(PaperPalette.accent)
                .frame(width: 34, height: 34)
                .background(Circle().fill(PaperPalette.card.opacity(0.75)))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }

    private func lunarLabel(for date: Date) -> String {
        let components = model.calendar.dateComponents([.year, .month, .day], from: date)
        guard let year = components.year, let month = components.month, let day = components.day else { return "农历不可用" }
        return LunarLabel.text(year: year, month: month, day: day) { year, month, day in
            let lunar = try SmlLunar.LunarDate(year: Int32(year), month: UInt32(month), day: UInt32(day))
            return (Int(lunar.month), Int(lunar.day), lunar.isLeapMonth)
        }
    }

    private var selectedDateTitle: String {
        let components = model.calendar.dateComponents([.year, .month, .day], from: model.selected)
        guard let year = components.year, let month = components.month, let day = components.day else { return "所选日期" }
        return "\(year)年\(month)月\(day)日"
    }

    private func accessibilityDateLabel(for date: Date) -> String {
        let title = model.calendar.dateComponents([.year, .month, .day], from: date)
        guard let year = title.year, let month = title.month, let day = title.day else { return "日期" }
        let marker = eventReader.hasEvents(on: date, calendar: model.calendar) ? "，有日程" : ""
        return "\(year)年\(month)月\(day)日，\(lunarLabel(for: date))\(marker)"
    }

    private func refreshEvents() {
        eventReader.refresh(selectedDate: model.selected, month: model.month, visibleDays: model.monthGridDays, calendar: model.calendar)
    }

    private func requestCalendarAccess() {
        Task {
            await eventReader.requestAccessAndRefresh(selectedDate: model.selected, month: model.month, visibleDays: model.monthGridDays, calendar: model.calendar)
        }
    }

    private func goToToday() {
        model.goToday()
        displayMode = .month
    }

    private func openAppSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }
}
