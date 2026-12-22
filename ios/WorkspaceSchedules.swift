import Foundation
import SwiftUI

struct ScheduleCommand: Sendable {
    enum Operation: String, Sendable { case create, edit, run, delete }

    let operation: Operation
    var id = ""
    var revision = ""
    var body = Data()
    let key = UUID().uuidString
}

private struct ScheduleCalendar: Codable, Sendable {
    let time: String
    let timezone: String
    let weekdays: [Int]?
    let monthDay: Int?
}

private struct SharedSchedule: Decodable, Identifiable, Sendable {
    struct ReviewTarget: Decodable, Sendable {
        let pageId: Int64
    }

    let id: String
    let prompt: String
    let name: String?
    let workflow: String?
    let model: String?
    let sourceRunId: String?
    let dueAt: Int64?
    let intervalSeconds: Int64
    let reminder: Bool?
    let allowPairedRun: Bool?
    let calendar: ScheduleCalendar?
    let groupRuns: Bool?
    let lastTaskId: String?
    let knowledgeReview: ReviewTarget?
    let enabled: Bool
    let revision: String
    let error: String?

    var due: Date? { dueAt.map { Date(timeIntervalSince1970: TimeInterval($0)) } }
    var status: String { due == nil ? "已完成" : enabled ? "已启用" : "已暂停" }
    var title: String { name ?? prompt.split(whereSeparator: \.isNewline).first.map(String.init) ?? prompt }

    var recurrence: String {
        if let calendar {
            let days = calendar.monthDay.map { "每月第 \($0) 日" } ??
                (calendar.weekdays ?? []).map(weekdayName).joined(separator: "、")
            return [days, calendar.time, calendar.timezone].joined(separator: " · ")
        }
        return intervalSeconds > 0 ? "每隔 \(intervalSeconds) 秒" : "仅一次"
    }
}

private struct SchedulePage: Decodable, Sendable {
    struct Upcoming: Decodable, Sendable {
        let id: String
        let title: String
        let dueAt: Int64
    }

    let schedules: [SharedSchedule]
    let nextBefore: String?
    let upcoming: Upcoming?
}

private struct ScheduleDeletion: Decodable, Sendable {
    let deleted: Bool
}

@MainActor struct WorkspaceSchedules: View {
    @ObservedObject var model: WorkspaceModel
    @Environment(\.scenePhase) private var phase
    @State private var page: SchedulePage?
    @State private var before: String?
    @State private var error: String?
    @State private var adding = false

    private var visible: Bool { model.path.last == .schedules && phase == .active }

    var body: some View {
        List {
            if before != nil { Button("返回最新计划") { show(nil) } }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let page {
                if let plan = page.upcoming {
                    let due = Date(timeIntervalSince1970: TimeInterval(plan.dueAt))
                    NavigationLink(value: Destination.schedule(plan.id)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("下一项 · \(plan.title)").lineLimit(2)
                            Text(due.formatted(date: .abbreviated, time: .shortened))
                                .font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                }
                if page.schedules.isEmpty { Text("暂无计划任务").foregroundStyle(.secondary) }
                ForEach(page.schedules.filter { $0.id != page.upcoming?.id }) { plan in
                    NavigationLink(value: Destination.schedule(plan.id)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(plan.title).lineLimit(2)
                            if let due = plan.due, plan.enabled {
                                Text("下次 \(due.formatted(date: .abbreviated, time: .shortened))")
                                    .font(.footnote).foregroundStyle(.secondary)
                            } else {
                                Text(plan.status).font(.footnote).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                if let next = page.nextBefore { Button("更早的计划") { show(next) } }
            } else {
                ProgressView("正在读取计划")
            }
        }
        .navigationTitle("计划任务")
        .toolbar {
            if model.capabilities?.scheduleReminders == true {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("新建提醒") { adding = true }
                }
            }
        }
        .sheet(isPresented: $adding, onDismiss: { Task { await load() } }) {
            ReminderEditor(client: model.client, capabilities: model.capabilities, plan: nil) {
                if before != nil { show(nil) }
            }
        }
        .task(id: visible ? before ?? "" : nil) {
            if visible { await load() }
        }
        .refreshable { await load() }
    }

    private func show(_ cursor: String?) {
        page = nil
        error = nil
        before = cursor
    }

    private func load() async {
        let cursor = before
        error = nil
        do {
            let next = try await model.client.get(schedulePage("v1/schedules", cursor), as: SchedulePage.self)
            if !Task.isCancelled && before == cursor { page = next }
        } catch {
            guard !Task.isCancelled, before == cursor else { return }
            if (error as? WorkspaceError)?.status == 404 && cursor != nil { show(nil) }
            else { self.error = scheduleError(error) }
        }
    }
}

@MainActor struct WorkspaceSchedule: View {
    @ObservedObject var model: WorkspaceModel
    @Environment(\.scenePhase) private var phase
    let id: String
    @State private var plan: SharedSchedule?
    @State private var editing: SharedSchedule?
    @State private var error: String?
    @State private var pending: ScheduleCommand?
    @State private var saving = false
    @State private var deleting = false

    private var canRemind: Bool { model.capabilities?.scheduleReminders == true }
    private var canRun: Bool { model.capabilities?.scheduleRuns == true }

    var body: some View {
        List {
            if let plan {
                Section {
                    if let name = plan.name { Text(name).font(.headline) }
                    Text(plan.prompt).textSelection(.enabled)
                    LabeledContent("状态", value: plan.status)
                    if let due = plan.due {
                        LabeledContent("下次触发", value: due.formatted(date: .abbreviated, time: .shortened))
                    }
                    LabeledContent("重复", value: plan.recurrence)
                    if let error = plan.error { Text(error).foregroundStyle(.secondary) }
                    if let model = plan.model { LabeledContent("模型", value: model) }
                    if let workflow = plan.workflow { LabeledContent("工作流", value: workflow) }
                    if let source = plan.sourceRunId {
                        NavigationLink("查看附件的原运行", value: Destination.run(source))
                    }
                    if let review = plan.knowledgeReview, model.capabilities?.pairedKnowledgePages == true {
                        NavigationLink("查看知识页复核", value: Destination.knowledgePage(review.pageId))
                    }
                    if canRun {
                        NavigationLink("运行历史", value: Destination.scheduleHistory(id))
                    }
                    if plan.groupRuns == true, let task = plan.lastTaskId {
                        NavigationLink("打开结果会话", value: Destination.task(id: task, title: plan.title))
                    }
                }
                if plan.reminder == true || (canRun && plan.allowPairedRun == true) {
                    Section {
                        let reminder = plan.reminder == true
                        if reminder && canRemind {
                            Button("编辑提醒") { editing = plan }
                        }
                        if canRun && (reminder ? canRemind : plan.allowPairedRun == true) {
                            Button(reminder ? "立即提醒" : "立即运行") { perform(.run, plan) }
                        }
                        if reminder {
                            if plan.enabled || (canRemind && plan.due != nil) {
                                Button(plan.enabled ? "暂停" : "启用") {
                                    perform(.edit, plan, body: plan.enabled ? #"{"action":"pause"}"# : #"{"action":"enable"}"#)
                                }
                            }
                            Button("删除提醒", role: .destructive) { deleting = true }
                        }
                    }
                    .disabled(saving || pending != nil)
                    .confirmationDialog("删除这条提醒？", isPresented: $deleting, titleVisibility: .visible) {
                        Button("删除提醒", role: .destructive) { perform(.delete, plan) }
                    } message: {
                        Text("已收到的提醒保留在运行历史中。")
                    }
                }
            }
            if saving {
                ProgressView("正在提交计划操作")
            } else if let error {
                Section {
                    Text(error).foregroundStyle(.secondary)
                    if let pending {
                        Button("重试上次操作") { Task { await send(pending) } }
                    } else if plan == nil {
                        Button("重新读取") { Task { await load() } }
                    }
                }
            } else if plan == nil {
                ProgressView("正在读取计划")
            }
        }
        .navigationTitle(plan?.reminder == true ? "提醒" : "计划")
        .navigationBarTitleDisplayMode(.inline)
        .sheet(item: $editing, onDismiss: { Task { await load() } }) { plan in
            ReminderEditor(client: model.client, capabilities: model.capabilities, plan: plan)
        }
        .task(id: model.path.last == .schedule(id) && phase == .active) {
            if model.path.last == .schedule(id) && phase == .active { await load() }
        }
        .refreshable { await load() }
    }

    private func load() async {
        guard pending == nil, !saving else { return }
        do {
            let latest = try await model.client.get("v1/schedules/\(id)", as: SharedSchedule.self)
            if !Task.isCancelled { plan = latest; error = nil }
        } catch {
            guard !Task.isCancelled else { return }
            if (error as? WorkspaceError)?.status == 404 { plan = nil }
            self.error = scheduleError(error)
        }
    }

    private func perform(_ operation: ScheduleCommand.Operation, _ plan: SharedSchedule, body: String = "") {
        let command = ScheduleCommand(operation: operation, id: id, revision: plan.revision, body: Data(body.utf8))
        Task { await send(command) }
    }

    private func send(_ command: ScheduleCommand) async {
        guard !saving else { return }
        saving = true
        error = nil
        do {
            switch command.operation {
            case .edit:
                plan = try await model.client.changeSchedule(command, as: SharedSchedule.self)
            case .run:
                let run = try await model.client.changeSchedule(command, as: SharedRun.self)
                if model.path.last == .schedule(id) { model.path.append(.run(run.id)) }
            case .delete:
                let reply = try await model.client.changeSchedule(command, as: ScheduleDeletion.self)
                guard reply.deleted else { throw WorkspaceError("家庭节点未确认删除") }
                if model.path.last == .schedule(id) { model.path.removeLast() }
            case .create:
                break
            }
            pending = nil
            saving = false
        } catch {
            saving = false
            pending = retryableSchedule(error) ? command : nil
            if (error as? WorkspaceError)?.status == 412 { await load() }
            self.error = scheduleError(error)
        }
    }
}

@MainActor struct WorkspaceScheduleHistory: View {
    private struct Query: Equatable {
        var before: String?
        var failuresOnly = false
    }

    let client: WorkspaceClient
    let id: String
    @State private var page: RunPageData?
    @State private var query = Query()
    @State private var filterAvailable = false
    @State private var error: String?

    var body: some View {
        List {
            if filterAvailable {
                Toggle("只看失败", isOn: Binding(get: { query.failuresOnly }, set: { show(nil, failuresOnly: $0) }))
            }
            if query.before != nil { Button("返回最近运行") { show(nil) } }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let page {
                if page.runs.isEmpty {
                    Text(query.failuresOnly ? "此页没有失败的运行。" : "此页没有运行记录。").foregroundStyle(.secondary)
                }
                ForEach(page.runs) { run in
                    NavigationLink(value: Destination.run(run.id)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(run.prompt).lineLimit(2)
                            let trigger: String? = switch run.trigger {
                            case "manual": "手动"
                            case "scheduled": "定时"
                            case "retry": "重试"
                            default: nil
                            }
                            let time = run.startedAt.map {
                                Date(timeIntervalSince1970: TimeInterval($0)).formatted(date: .abbreviated, time: .shortened)
                            }
                            let duration = run.durationMs.map { ms in
                                ms < 1000 ? "\(ms) 毫秒" : "\((Double(ms) / 1000).formatted(.number.precision(.fractionLength(1)))) 秒"
                            }
                            Text([trigger, run.statusText, time, duration].compactMap { $0 }.joined(separator: " · "))
                                .font(.footnote).foregroundStyle(.secondary)
                            if let error = run.error, !error.isEmpty {
                                Text(error).font(.footnote).foregroundStyle(.secondary).lineLimit(2)
                            }
                        }
                    }
                }
                if let next = page.nextBefore { Button("更早的运行") { show(next) } }
            } else {
                ProgressView("正在读取运行")
            }
        }
        .navigationTitle("运行历史")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: query) { await load() }
        .refreshable { await load() }
    }

    private func show(_ cursor: String?, failuresOnly: Bool? = nil) {
        page = nil
        error = nil
        query = Query(before: cursor, failuresOnly: failuresOnly ?? query.failuresOnly)
    }

    private func load() async {
        let requested = query
        error = nil
        do {
            var path = schedulePage("v1/schedules/\(id)/runs", requested.before)
            if requested.failuresOnly { path += requested.before == nil ? "?failures_only=true" : "&failures_only=true" }
            let next = try await client.get(path, as: RunPageData.self)
            if !Task.isCancelled && query == requested {
                page = next
                filterAvailable = next.failuresOnly != nil
            }
        } catch {
            guard !Task.isCancelled, query == requested else { return }
            if (error as? WorkspaceError)?.status == 404 && requested.before != nil { show(nil) }
            else { self.error = scheduleError(error) }
        }
    }
}

private enum ReminderRepeat: String, CaseIterable {
    case once = "仅一次", interval = "固定间隔", weekly = "每周", monthly = "每月"

    var calendar: Bool { self == .weekly || self == .monthly }
}

private struct ReminderSettings: Encodable {
    let reminder = true
    let prompt: String
    let dueAt: Int64?
    let intervalSeconds: Int64
    let calendar: ScheduleCalendar?

    struct Replacement: Encodable {
        let action = "replace"
        let settings: ReminderSettings
    }
}

@MainActor private struct ReminderEditor: View {
    let client: WorkspaceClient
    let capabilities: WorkspaceCapabilities?
    let plan: SharedSchedule?
    let onSave: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var prompt: String
    @State private var repeatRule: ReminderRepeat
    @State private var date: Date
    @State private var clock: Date
    @State private var zone: String
    @State private var weekdays: Set<Int>
    @State private var monthDay: Int
    @State private var interval: String
    @State private var error: String?
    @State private var saving = false
    @State private var previewing = false
    @State private var preview = [String]()
    @State private var stale = false
    @State private var pending: ScheduleCommand?

    init(client: WorkspaceClient, capabilities: WorkspaceCapabilities?, plan: SharedSchedule?, onSave: @escaping () -> Void = {}) {
        self.client = client
        self.capabilities = capabilities
        self.plan = plan
        self.onSave = onSave
        let initial = plan?.due ?? Date.now.addingTimeInterval(3600)
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        let civil = calendar.dateComponents([.hour, .minute, .weekday, .day], from: initial)
        let localMinutes = (civil.hour ?? 9) * 60 + (civil.minute ?? 0)
        let rule = plan?.calendar
        let parts = rule?.time.split(separator: ":").compactMap { Int($0) } ?? []
        let minutes = parts.count == 2 ? parts[0] * 60 + parts[1] : localMinutes
        _prompt = State(initialValue: plan?.prompt ?? "")
        _repeatRule = State(initialValue: rule != nil ? (rule?.monthDay != nil ? .monthly : .weekly) :
            ((plan?.intervalSeconds ?? 0) > 0 ? .interval : .once))
        _date = State(initialValue: initial)
        // ponytail: use a UTC date to edit a civil time. The home node resolves it in the chosen zone.
        _clock = State(initialValue: Date(timeIntervalSinceReferenceDate: Double(minutes * 60)))
        _zone = State(initialValue: rule?.timezone ?? TimeZone.current.identifier)
        _weekdays = State(initialValue: Set(rule?.weekdays ?? [((civil.weekday ?? 2) + 5) % 7 + 1]))
        _monthDay = State(initialValue: rule?.monthDay ?? civil.day ?? 1)
        _interval = State(initialValue: (plan?.intervalSeconds ?? 0) > 0 ? String(plan?.intervalSeconds ?? 3600) : "3600")
    }

    var body: some View {
        NavigationStack {
            Form {
                Group {
                    Section("提醒内容") {
                        TextField("输入提醒内容", text: $prompt, axis: .vertical).lineLimit(2...5)
                    }
                    Section("触发时间") {
                        Picker("重复", selection: $repeatRule) {
                            ForEach(ReminderRepeat.allCases.filter { supports($0) }, id: \.self) { rule in
                                Text(rule.rawValue).tag(rule)
                            }
                        }
                        if repeatRule.calendar {
                            DatePicker("时间", selection: $clock, displayedComponents: .hourAndMinute)
                                .environment(\.timeZone, .gmt)
                            LabeledContent("时区") {
                                TextField("Asia/Shanghai", text: $zone)
                                    .accessibilityLabel("时区").textInputAutocapitalization(.never).autocorrectionDisabled()
                            }
                            if repeatRule == .monthly {
                                Stepper("每月第 \(monthDay) 日", value: $monthDay, in: 1...31)
                                Text("月份天数不足时，在月末触发。").font(.footnote).foregroundStyle(.secondary)
                            }
                        } else {
                            DatePicker(plan == nil ? "首次时间" : "下次触发", selection: $date)
                            if repeatRule == .interval {
                                LabeledContent("间隔秒数") {
                                    TextField("3600", text: $interval)
                                        .keyboardType(.numberPad).accessibilityLabel("间隔秒数")
                                }
                            }
                        }
                    }
                    if repeatRule == .weekly {
                        Section("星期") {
                            ForEach(1...7, id: \.self) { day in
                                Toggle(weekdayName(day), isOn: Binding(get: { weekdays.contains(day) }, set: { selected in
                                    if selected { weekdays.insert(day) } else { weekdays.remove(day) }
                                }))
                            }
                        }
                    }
                    if repeatRule.calendar && capabilities?.calendarSchedulePreview == true {
                        Button("预览触发时间") { Task { await previewTimes() } }
                    }
                }
                .disabled(saving || previewing || pending != nil || stale)
                if saving {
                    ProgressView("正在保存提醒")
                } else if previewing {
                    ProgressView("正在计算触发时间")
                } else if let error {
                    Text(error).foregroundStyle(.secondary)
                }
            }
            .navigationTitle(plan == nil ? "新建提醒" : "编辑提醒")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(stale ? "查看最新计划" : "关闭") { dismiss() }.disabled(saving)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(pending == nil ? "保存" : "重试保存") { Task { await save() } }
                        .disabled(saving || previewing || stale)
                }
            }
        }
        .interactiveDismissDisabled(saving)
        .alert("接下来三次触发", isPresented: Binding(get: { !preview.isEmpty }, set: { if !$0 { preview = [] } })) {
            Button("好", role: .cancel) { }
        } message: {
            Text(preview.joined(separator: "\n"))
        }
    }

    private func supports(_ rule: ReminderRepeat) -> Bool {
        switch rule {
        case .weekly: return capabilities?.calendarSchedules == true || plan?.calendar?.weekdays != nil
        case .monthly: return capabilities?.monthlySchedules == true || plan?.calendar?.monthDay != nil
        default: return true
        }
    }

    private func calendarSettings() throws -> ScheduleCalendar {
        let zone = zone.trimmingCharacters(in: .whitespacesAndNewlines)
        guard TimeZone(identifier: zone) != nil else { throw WorkspaceError("请填写有效时区，例如 Asia/Shanghai") }
        if repeatRule == .weekly && weekdays.isEmpty { throw WorkspaceError("请至少选择一天") }
        let minutes = Int(clock.timeIntervalSinceReferenceDate / 60)
        let hhmm = String(format: "%02d:%02d", ((minutes % 1440 + 1440) % 1440) / 60, (minutes % 60 + 60) % 60)
        return ScheduleCalendar(time: hhmm, timezone: zone, weekdays: repeatRule == .weekly ? weekdays.sorted() : nil,
                                monthDay: repeatRule == .monthly ? monthDay : nil)
    }

    private func previewTimes() async {
        struct Result: Decodable, Sendable {
            struct Occurrence: Decodable, Sendable { let localTime: String }
            let occurrences: [Occurrence]
        }
        guard !saving, !previewing else { return }
        previewing = true
        defer { previewing = false }
        error = nil
        do {
            let encoder = JSONEncoder()
            encoder.keyEncodingStrategy = .convertToSnakeCase
            let result = try await client.post("v1/schedules/preview", body: encoder.encode(calendarSettings()),
                                               key: UUID().uuidString, as: Result.self)
            preview = result.occurrences.map(\.localTime)
        } catch {
            self.error = scheduleError(error)
        }
    }

    private func settings() throws -> ReminderSettings {
        let prompt = prompt.trimmingCharacters(in: .whitespacesAndNewlines)
        guard (1...16 * 1024).contains(prompt.utf8.count) else { throw WorkspaceError("请填写 16 KiB 以内的提醒内容") }
        if repeatRule.calendar {
            return ReminderSettings(prompt: prompt, dueAt: nil, intervalSeconds: 0, calendar: try calendarSettings())
        }
        let due = Int64(date.timeIntervalSince1970)
        guard due > Int64(Date.now.timeIntervalSince1970) else { throw WorkspaceError("请选择未来的首次时间") }
        let seconds = repeatRule == .interval ? Int64(interval.trimmingCharacters(in: .whitespacesAndNewlines)) : 0
        guard let seconds, repeatRule != .interval || seconds > 0 else { throw WorkspaceError("固定间隔须为正整数秒") }
        return ReminderSettings(prompt: prompt, dueAt: due, intervalSeconds: seconds, calendar: nil)
    }

    private func save() async {
        guard !saving, !stale else { return }
        saving = true
        defer { saving = false }
        error = nil
        do {
            let command: ScheduleCommand
            if let pending {
                command = pending
            } else {
                let settings = try settings()
                let encoder = JSONEncoder()
                encoder.keyEncodingStrategy = .convertToSnakeCase
                if let plan {
                    command = ScheduleCommand(operation: .edit, id: plan.id, revision: plan.revision,
                                              body: try encoder.encode(ReminderSettings.Replacement(settings: settings)))
                } else {
                    command = ScheduleCommand(operation: .create, body: try encoder.encode(settings))
                }
            }
            // ponytail: keep the exact unfinished request for retry while this editor is open.
            pending = command
            _ = try await client.changeSchedule(command, as: SharedSchedule.self)
            pending = nil
            onSave()
            dismiss()
        } catch {
            stale = (error as? WorkspaceError)?.status == 412
            if !retryableSchedule(error) { pending = nil }
            self.error = scheduleError(error)
        }
    }
}

private func schedulePage(_ path: String, _ cursor: String?) -> String {
    cursor.map { "\(path)?before=\($0)" } ?? path
}

private func weekdayName(_ day: Int) -> String {
    let names = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
    return (1...7).contains(day) ? names[day - 1] : ""
}

private func retryableSchedule(_ error: Error) -> Bool {
    guard let status = (error as? WorkspaceError)?.status else { return true }
    return status == 408 || status == 429 || status >= 500
}

private func scheduleError(_ error: Error) -> String {
    switch (error as? WorkspaceError)?.status {
    case 400: return "家庭节点无法接受计划设置，请检查时间和重复规则。"
    case 403: return "家庭节点未授权这项计划操作。"
    case 404: return "这条计划已不可用。"
    case 412: return "计划已在家庭节点更新，请查看最新版本后重试。"
    default: return error.localizedDescription
    }
}
