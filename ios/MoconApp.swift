import AVFoundation
import ContactsUI
import NaturalLanguage
import QuickLook
import SwiftUI
import UIKit
import UniformTypeIdentifiers
import UserNotifications
import VisionKit
import WebKit

struct SharedPage: Decodable, Sendable {
    let tasks: [SharedTask]
    let nextBefore: String?
    let syncCursor: WorkspaceCursor?
}

struct SharedTask: Decodable, Identifiable, Sendable {
    let id: String
    let title: String
    let pinned: Bool?
    let archived: Bool?
    let matchedRunId: String?
}

struct RunPageData: Decodable, Sendable {
    let task: SharedTask?
    let runs: [SharedRun]
    let nextBefore: String?
    let editable: Bool?
    let syncCursor: WorkspaceCursor?
    let branchDraft: ConversationBranchDraft?
    let failuresOnly: Bool?
    let conversationOutline: Bool?
}

struct ConversationBranchDraft: Decodable, Equatable, Sendable {
    let prompt: String
    let workflow: String?
    let attachments: [String]
}

private struct SharedFiles: Decodable, Sendable {
    let files: [File]

    struct File: Decodable, Identifiable, Sendable {
        let id: String
        let name: String
        let source: String
    }
}

struct SharedRun: Decodable, Identifiable, Sendable {
    let id: String
    let taskId: String
    let prompt: String
    let model: String
    let workflow: String?
    let status: String
    let revision: Int
    let executionId: String?
    let executor: Executor?
    let question: Question?
    let photoRequest: PhonePhotoRequest?
    let reply: String?
    let replyPreview: String?
    let draft: String?
    let attachments: [String]?
    let imageAttachments: [Int]?
    let documentAttachments: [DocumentAttachment]?
    let error: String?
    let imageGeneration: Bool?
    let imageResume: Bool?
    let videoGeneration: Bool?
    let videoResume: Bool?
    let retryAvailable: Bool?
    let branchAvailable: Bool?
    let regenerateAvailable: Bool?
    let replySelectAvailable: Bool?
    let replySelected: Bool?
    let pendingStep: String?
    let queueWait: QueueWait?
    let artifacts: [Artifact]?
    let activities: [Activity]?
    let artifactReview: Bool?
    let approvedArtifacts: [Int]?
    let startedAt: Int64?
    let durationMs: UInt64?
    let trigger: String?
    let memoryAvailable: Bool?
    let knowledgeAvailable: Bool?
    let persistencePending: Bool?
    let diagnosticsAvailable: Bool?
    let workflowRunHistory: Bool?

    struct QueueWait: Decodable, Sendable {
        let position: Int
        let blocked: String?

        var statusText: String {
            let state = switch blocked {
            case "paused": "队列已暂停"
            case "model_unavailable": "等待配置模型路由"
            case "pending_save": "等待保存上一条任务"
            default: "排队中"
            }
            return "\(state) · 第 \(position) 位"
        }
    }

    struct DocumentAttachment: Decodable, Sendable {
        let number: Int
        let format: String
    }

    struct Activity: Decodable, Sendable {
        let kind: Kind
        let attachmentRead: Int?
        let readGroupStart: Int?

        struct Kind: Decodable, Sendable {
            let tool: Tool?
            enum CodingKeys: String, CodingKey { case tool = "Tool" }
        }

        struct Tool: Decodable, Sendable {
            let title: String
            let ok: Bool
            let preview: Preview?
        }

        struct Preview: Decodable, Sendable {
            let text: String?
            let image: Int?
            let artifact: Int?
            let webSnapshot: WebSnapshot?

            enum CodingKeys: String, CodingKey {
                case text = "Text"
                case image = "Image"
                case artifact = "Artifact"
                case webSnapshot = "WebSnapshot"
            }
        }

        struct WebSnapshot: Decodable, Sendable {
            let text: String
        }
    }

    var toolGroups: [[Int]] {
        guard let activities else { return [] }
        var groups: [[Int]] = []
        for index in activities.indices {
            let activity = activities[index]
            guard let tool = activity.kind.tool else { continue }
            if tool.ok, let first = activity.readGroupStart, groups.last?.first == first,
               activities[first].readGroupStart == first {
                groups[groups.count - 1].append(index)
            } else {
                groups.append([index])
            }
        }
        return groups
    }

    struct Artifact: Decodable, Sendable {
        let name: String
        let content: String?
        let table: WorkspaceTable?
        let document: String?
        let video: Video?
        let sharedProject: Bool?

        struct Video: Decodable, Sendable {
            let mime: String
        }

        var previewFormat: String? {
            if video?.mime == "video/mp4" { return "mp4" }
            guard let document, ["pdf", "docx", "xlsx", "pptx"].contains(document) else { return nil }
            return document
        }

        var codeOutput: String? {
            let isCodeOutput = name.hasSuffix(".patch")
                || (name.hasPrefix("patch-test-") && name.hasSuffix(".txt"))
                || (name.hasPrefix("patch-writeback-") && name.hasSuffix(".json"))
            return isCodeOutput ? content : nil
        }
    }

    struct Executor: Decodable, Sendable {
        let deviceId: String
    }

    func handoffBody(to device: String) -> [String: Any] {
        var body: [String: Any] = ["target_device_id": device, "expected_rev": revision]
        if let executionId { body["expected_execution"] = executionId }
        return body
    }

    struct Question: Decodable, Sendable {
        let id: Int
        let text: String
        let options: [String]?
        let multiSelect: Bool?
        let plan: [String]?
        let fields: [Field]?
        let reviewArtifacts: [Int]?

        struct Field: Decodable, Identifiable, Sendable {
            let id: String
            let label: String
            let kind: String
            let required: Bool?
            let options: [String]?

            var title: String { self.required == true ? "\(label)（必填）" : label }
        }
    }

    var statusText: String {
        if status == "queued", let queueWait { return queueWait.statusText }
        return Self.statusText(status)
    }

    static func statusText(_ status: String) -> String {
        switch status {
        case "queued": return "排队中"
        case "running": return "运行中"
        case "complete": return "已完成"
        case "waiting_input": return "等待补充"
        case "interrupted": return "已中断"
        case "stopped": return "已暂停"
        case "failed": return "执行失败"
        default: return status
        }
    }
}

struct RegisteredWorkers: Decodable, Sendable {
    let workers: [Worker]

    struct Worker: Decodable, Sendable {
        let device: Device
        let models: [String: Bool]
        let workflows: [String: String]
    }

    struct Device: Decodable, Sendable {
        let id: String
        let name: String
    }
}

enum Destination: Hashable {
    case newTask
    case task(id: String, title: String)
    case conversationOutline(String)
    case run(String)
    case library(related: Bool)
    case artifacts
    case source(WorkspaceCitation)
    case schedules
    case schedule(String)
    case scheduleHistory(String)
    case workflowHistory(String, String)
    case skillReviewCandidates
    case memories
    case memoryCandidates
    case memory(WorkflowMemory)
    case knowledge
    case knowledgePage(Int64)
    case inbox
    case nodeHealth
}

private enum AppearanceMode: String, CaseIterable, Identifiable {
    case system, light, dark
    var id: String { rawValue }
    var label: String {
        switch self {
        case .system: "跟随系统"
        case .light: "浅色"
        case .dark: "深色"
        }
    }
    var colorScheme: ColorScheme? {
        switch self {
        case .system: nil
        case .light: .light
        case .dark: .dark
        }
    }
}

@MainActor private enum WorkspaceAppearance {
    static let accent = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.18, green: 0.78, blue: 0.59, alpha: 1) }
        return UIColor(red: 0.08, green: 0.35, blue: 0.27, alpha: 1)
    })

    static let online = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.13, green: 0.77, blue: 0.37, alpha: 1) }
        return UIColor(red: 0.09, green: 0.64, blue: 0.29, alpha: 1)
    })

    static let canvas = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.086, green: 0.094, blue: 0.090, alpha: 1) }
        return UIColor.white
    })

    static let surface = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.129, green: 0.145, blue: 0.137, alpha: 1) }
        return UIColor.white
    })

    static let surfaceAlt = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.157, green: 0.176, blue: 0.169, alpha: 1) }
        return UIColor(red: 0.949, green: 0.961, blue: 0.953, alpha: 1)
    })

    static let bubbleBg = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.153, green: 0.176, blue: 0.169, alpha: 1) }
        return UIColor(red: 0.933, green: 0.953, blue: 0.941, alpha: 1)
    })

    static let actionBg = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.957, green: 0.965, blue: 0.961, alpha: 1) }
        return UIColor(red: 0.078, green: 0.176, blue: 0.153, alpha: 1)
    })

    static let actionInk = Color(uiColor: UIColor { traits in
        if traits.userInterfaceStyle == .dark { return UIColor(red: 0.078, green: 0.098, blue: 0.090, alpha: 1) }
        return UIColor.white
    })

    static let hairline = Color.primary.opacity(0.09)

    static let gradient = LinearGradient(
        colors: [Color(red: 0.08, green: 0.35, blue: 0.27), Color(red: 0.13, green: 0.43, blue: 0.33)],
        startPoint: .topLeading, endPoint: .bottomTrailing
    )

    static var background: some View {
        canvas.ignoresSafeArea()
    }
}

@MainActor
final class WorkspaceModel: ObservableObject {
    let client = WorkspaceClient()
    let local = LocalModel()
    fileprivate let replySpeech = ReplySpeech()
    @Published var autoReadReplies = UserDefaults.standard.bool(forKey: "auto_read_replies") {
        didSet {
            UserDefaults.standard.set(autoReadReplies, forKey: "auto_read_replies")
            if !autoReadReplies {
                autoReadTarget = nil
                replySpeech.stop()
            }
        }
    }
    private var autoReadTarget: (task: String, run: String)?
    @Published var identity: HouseholdCredential?
    @Published var path: [Destination] = [] {
        didSet {
            guard let target = autoReadTarget else { return }
            if case let .task(id, _)? = path.last, id == target.task { return }
            autoReadTarget = nil
        }
    }
    @Published var activity: String?
    @Published var error: String?
    @Published var hasModel = false
    @Published private(set) var hasSavedPairing = false
    @Published var retry: Action?
    @Published var capabilities: WorkspaceCapabilities?
    private var restored = false
    private var active = false
    private var phase = 0
    private var backgroundTask: UIBackgroundTaskIdentifier = .invalid
    var personal: Bool { identity?.deviceId == "personal" }
    var workspaceTitle: String { personal ? "在这台 iPhone 上" : "共享工作区" }

    struct Action {
        let path: String
        let body: Data
        let key = UUID().uuidString
        let navigate: Bool
        var onSuccess: ((SharedRun) -> Void)? = nil
    }

    func restore() async {
        guard !restored else { return }
        restored = true
        do {
            if UserDefaults.standard.bool(forKey: "personal_workspace_selected") {
                hasSavedPairing = (try? await client.hasSavedPairing()) == true
            } else {
                identity = try await client.restore()
                hasSavedPairing = identity != nil
            }
            if identity == nil { identity = try await client.openPersonal() }
            hasModel = await local.ready()
        } catch {
            self.error = error.localizedDescription
        }
    }

    func openPersonal() async {
        guard activity == nil else { return }
        activity = "正在打开本机工作区"
        defer { activity = nil }
        do {
            await local.stop()
            identity = try await client.openPersonal()
            UserDefaults.standard.set(true, forKey: "personal_workspace_selected")
            path = []
            capabilities = nil
            retry = nil
            error = nil
        } catch { self.error = error.localizedDescription }
    }

    func openShared() async -> Bool {
        guard activity == nil else { return true }
        activity = "正在打开共享工作区"
        defer { activity = nil }
        do {
            guard let shared = try await client.restore() else {
                hasSavedPairing = false
                return false
            }
            identity = shared
            hasSavedPairing = true
            UserDefaults.standard.set(false, forKey: "personal_workspace_selected")
            path = []
            capabilities = nil
            retry = nil
            error = nil
            await local.stop()
        } catch { self.error = error.localizedDescription }
        return true
    }

    func pair(_ invitation: String) async -> Bool {
        guard activity == nil else { return false }
        let link = invitation.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: link), url.scheme == "mocon", url.host == "pair" else {
            error = "请选择 Mocon 配对码或邀请链接"
            return false
        }
        activity = "正在连接"
        defer { activity = nil }
        do {
            identity = try await client.pair(link, name: UIDevice.current.model)
            WorkspacePush.unregister()
            hasSavedPairing = true
            UserDefaults.standard.set(false, forKey: "personal_workspace_selected")
            capabilities = nil
            retry = nil
            error = nil
            path = []
            await local.stop()
            return true
        } catch {
            self.error = error.localizedDescription
            return false
        }
    }

    func disconnect() async {
        guard activity == nil else { return }
        activity = "正在断开"
        defer { activity = nil }
        do {
            await local.stop()
            try await client.disconnect()
            WorkspacePush.unregister()
            hasSavedPairing = false
            UserDefaults.standard.set(true, forKey: "personal_workspace_selected")
            identity = nil
            capabilities = nil
            retry = nil
            path = []
            identity = try await client.openPersonal()
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    func install(_ url: URL) async {
        guard activity == nil else { return }
        activity = "正在导入模型"
        defer { activity = nil }
        do {
            try await local.install(url)
            hasModel = true
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    func phaseChanged(_ new: ScenePhase) {
        active = new == .active
        if active {
            Task { hasModel = await local.ready() }
        } else {
            autoReadTarget = nil
            replySpeech.stop()
        }
        guard new == .background else { return }
        phase += 1
        let releasePhase = phase
        finishBackgroundTask()
        backgroundTask = UIApplication.shared.beginBackgroundTask(withName: "Release Mocon execution lease") { [weak self] in
            Task { @MainActor in
                if let self, self.phase == releasePhase { self.finishBackgroundTask() }
            }
        }
        let request = backgroundTask
        Task {
            await local.stop()
            if request == backgroundTask {
                await client.detachPersonalModel()
                finishBackgroundTask()
            }
        }
    }

    private func finishBackgroundTask() {
        guard backgroundTask != .invalid else { return }
        UIApplication.shared.endBackgroundTask(backgroundTask)
        backgroundTask = .invalid
    }

    func mutate(_ endpoint: String, body: [String: Any], navigate: Bool = false,
                onSuccess: ((SharedRun) -> Void)? = nil) async -> SharedRun? {
        guard activity == nil, retry == nil else { return nil }
        activity = "正在提交"
        defer { activity = nil }
        do {
            return try await send(Action(path: endpoint, body: JSONSerialization.data(withJSONObject: body),
                                         navigate: navigate, onSuccess: onSuccess))
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    func retryAction() async {
        guard activity == nil, let retry else { return }
        activity = "正在重试"
        defer { activity = nil }
        do {
            _ = try await send(retry)
        } catch {
            self.error = error.localizedDescription
        }
    }

    func uploadDocument(_ file: URL) async -> String? {
        guard activity == nil, retry == nil else { return nil }
        activity = "正在上传 \(file.lastPathComponent)"
        defer { activity = nil }
        do {
            let id = try await client.uploadDocument(file)
            error = nil
            return id
        } catch {
            self.error = error.localizedDescription
            return nil
        }
    }

    func discardDocument(_ id: String) async -> Bool {
        guard activity == nil, retry == nil else { return false }
        activity = "正在移除附件"
        defer { activity = nil }
        do {
            try await client.discardDocument(id)
            error = nil
            return true
        } catch let error as WorkspaceError where error.status == 404 {
            self.error = nil
            return true
        } catch {
            self.error = error.localizedDescription
            return false
        }
    }

    func submit(_ prompt: String, task: String?, source: String, consultation: String?,
                attachments: [[String: String]], branchAttachments: Bool = false,
                onSuccess: @escaping (SharedRun) -> Void) async {
        let origin = path.last
        let submissionPhase = phase
        let readReply = autoReadReplies && active
        var body: [String: Any] = ["prompt": prompt, "generic": source.isEmpty]
        if let task { body["task_id"] = task }
        if !attachments.isEmpty { body["attachments"] = attachments }
        if branchAttachments { body["branch_attachments"] = true }
        if !source.isEmpty {
            body["workflow"] = source
            if let consultation {
                body["consultation_model"] = consultation
                body["consultation_required"] = true
            }
        }
        _ = await mutate("v1/runs", body: body, onSuccess: { [weak self] run in
            onSuccess(run)
            guard let self else { return }
            let shouldRead = readReply && self.autoReadReplies && self.active
                && self.phase == submissionPhase && self.path.last == origin
            if task == nil, self.path.last == .newTask {
                self.path[self.path.count - 1] = .task(id: run.taskId, title: prompt)
            }
            if shouldRead { self.autoReadTarget = (run.taskId, run.id) }
        })
    }

    func branch(_ run: String, key: String) async -> Bool {
        guard active, activity == nil, retry == nil else { return false }
        struct Branch: Decodable, Sendable { let taskId: String }
        let origin = path.last
        let currentPhase = phase
        activity = "正在准备新任务"
        defer { activity = nil }
        do {
            let result = try await client.post("v1/runs/\(run)/branch", body: Data("{}".utf8),
                                               key: key, as: Branch.self)
            guard active, phase == currentPhase, path.last == origin else { return false }
            error = nil
            path.append(.task(id: result.taskId, title: "新任务"))
            return true
        } catch {
            if active && phase == currentPhase { self.error = error.localizedDescription }
            return false
        }
    }

    fileprivate func readCompletedReply(_ run: SharedRun) {
        guard active, autoReadTarget?.run == run.id, autoReadTarget?.task == run.taskId else { return }
        switch run.status {
        case "complete" where run.persistencePending != true:
            autoReadTarget = nil
            if autoReadReplies, replySpeech.activeRun == nil, let reply = run.reply {
                replySpeech.toggle(reply, run: run.id)
            }
        case "complete", "queued", "running", "waiting_input":
            break
        default:
            autoReadTarget = nil
        }
    }

    private func send(_ action: Action) async throws -> SharedRun {
        do {
            if personal && (action.path == "v1/runs" || ["resume", "retry", "answer", "regenerate"].contains(action.path.split(separator: "/").last.map(String.init) ?? "")) {
                activity = "正在准备系统端侧模型"
                try await local.start(alias: "local", attachPersonal: { [client] port, bearer in
                    try await client.attachPersonalModel(port: port, bearer: bearer)
                })
                guard active else { throw CancellationError() }
            }
            let run = try await client.post(action.path, body: action.body, key: action.key, as: SharedRun.self)
            error = nil
            retry = nil
            action.onSuccess?(run)
            if action.navigate { path.append(.run(run.id)) }
            return run
        } catch {
            let status = (error as? WorkspaceError)?.status
            retry = status.map { (400...499).contains($0) && $0 != 408 } == true ? nil : action
            throw error
        }
    }

    func takeover(_ run: SharedRun) async -> SharedRun? {
        guard activity == nil, retry == nil, active, let identity else { return nil }
        let leasePhase = phase
        activity = "正在加载本机模型"
        defer { activity = nil }
        do {
            try await local.start(alias: run.model)
            hasModel = true
            activity = "正在等待本机上线"
            let clock = ContinuousClock()
            let deadline = clock.now.advanced(by: .seconds(12))
            while clock.now < deadline && active && phase == leasePhase {
                try await local.checkWorker()
                let workers = try await client.get("v1/workers", as: RegisteredWorkers.self)
                if workers.workers.contains(where: { worker in
                    worker.device.id == identity.deviceId && worker.models[run.model] != nil
                        && (run.workflow == nil || worker.workflows[run.workflow ?? ""] != nil)
                }) {
                    let current: SharedRun
                    if run.executionId != nil {
                        current = run
                    } else {
                        current = try await client.get("v1/runs/\(run.id)", as: SharedRun.self)
                    }
                    guard active, phase == leasePhase else { return nil }
                    let data = try JSONSerialization.data(withJSONObject: current.handoffBody(to: identity.deviceId))
                    return try await send(Action(path: "v1/runs/\(run.id)/handoff", body: data, navigate: false))
                }
                try await Task.sleep(for: .milliseconds(350))
            }
            if active && phase == leasePhase {
                throw WorkspaceError("本机尚未就绪，请核对模型别名和工作流")
            }
        } catch is CancellationError {
            // A background transition already releases the local model and worker.
        } catch {
            if active && phase == leasePhase { self.error = error.localizedDescription }
        }
        return nil
    }
}

@main
@MainActor
struct MoconApp: App {
    @Environment(\.scenePhase) private var phase
    @UIApplicationDelegateAdaptor(WorkspacePush.self) private var push
    @AppStorage("push_notification_device") private var pushDevice = ""
    @AppStorage("appearance_mode") private var appearanceRaw = AppearanceMode.system.rawValue
    @StateObject private var model = WorkspaceModel()
    @State private var scanned = false
    @State private var externalInvite: String?
    @State private var importing = false
    @State private var joining = false
    @State private var loading = true
    @State private var showingSettings = false
    @State private var confirmingDisconnect = false
    @State private var showingManualPair = false
    @State private var manualInvite = ""

    private var pushRegistration: String? {
        guard WorkspacePush.supported, phase == .active, !model.personal, !push.changing,
              let identity = model.identity, identity.deviceId == pushDevice,
              model.capabilities?.apnsNotifications == true else { return nil }
        return "\(identity.viewID)/\(push.token ?? "")"
    }

    var body: some Scene {
        WindowGroup {
            NavigationStack(path: $model.path) {
                Group {
                    if loading {
                        ProgressView("正在打开工作区")
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                            .background { WorkspaceAppearance.background }
                    } else if model.identity != nil && !joining {
                        WorkspaceList(model: model, onSettings: { showingSettings = true }) { joining = true }
                            .id(model.identity?.viewID)
                    } else {
                        connect
                    }
                }
                .navigationTitle(joining || (!loading && model.identity == nil) ? "连接设备" : "Mocon")
                .toolbar {
                    if joining {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("返回") { joining = false }.disabled(model.activity != nil)
                        }
                    } else if model.identity != nil {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button { showingSettings = true } label: {
                                Label("工作区设置", systemImage: "gearshape")
                                    .labelStyle(.iconOnly)
                            }
                            .disabled(model.activity != nil)
                        }
                    }
                }
                .navigationDestination(for: Destination.self) { item in
                    switch item {
                    case .newTask: WorkspaceThread(model: model, id: nil, title: "Mocon")
                    case let .task(id, title): WorkspaceThread(model: model, id: id, title: title)
                    case let .conversationOutline(id): WorkspaceConversationOutline(client: model.client, id: id)
                    case let .run(id): WorkspaceRun(model: model, id: id)
                    case let .library(related):
                        WorkspaceLibrary(client: model.client, canSearchRelated: related, capabilities: model.capabilities)
                    case .artifacts: WorkspaceArtifacts(client: model.client)
                    case let .source(citation): WorkspaceSource(client: model.client, citation: citation)
                    case .schedules: WorkspaceSchedules(model: model)
                    case let .schedule(id): WorkspaceSchedule(model: model, id: id)
                    case let .scheduleHistory(id): WorkspaceScheduleHistory(client: model.client, id: id)
                    case let .workflowHistory(id, title):
                        WorkspaceWorkflowHistory(client: model.client, id: id, title: title)
                    case .skillReviewCandidates:
                        WorkspaceSkillReviewCandidates(client: model.client)
                    case .memories: WorkspaceMemories(model: model)
                    case .memoryCandidates: WorkspaceMemoryCandidates(model: model)
                    case let .memory(note): WorkspaceMemory(model: model, note: note)
                    case .knowledge:
                        WorkspaceKnowledge(client: model.client, visible: model.path.last == .knowledge,
                                           supportsReviewIssues: model.capabilities?.knowledgeReviewIssues == true)
                    case let .knowledgePage(id): WorkspaceKnowledgePage(model: model, id: id)
                    case .inbox: WorkspaceInbox(model: model)
                    case .nodeHealth: WorkspaceNodeHealth(client: model.client)
                    }
                }
            }
            .environmentObject(push)
            .tint(WorkspaceAppearance.accent)
            .preferredColorScheme((AppearanceMode(rawValue: appearanceRaw) ?? .system).colorScheme)
            .safeAreaInset(edge: .bottom) {
                if model.activity != nil || model.error != nil || model.retry != nil {
                    VStack(alignment: .leading, spacing: 8) {
                        if let activity = model.activity {
                            ProgressView(activity).controlSize(.small)
                        }
                        if let error = model.error { Text(error).font(.footnote).foregroundStyle(.red) }
                        if model.activity == nil {
                            HStack {
                                if model.retry != nil {
                                    Button("重试上次操作") { Task { await model.retryAction() } }
                                }
                                Button("关闭") { model.error = nil; model.retry = nil }
                            }
                            .font(.footnote.bold())
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding()
                    .background(.regularMaterial)
                }
            }
            .task {
                await model.restore()
                loading = false
            }
            .task(id: phase == .active ? model.identity?.viewID : nil) {
                guard phase == .active, let viewID = model.identity?.viewID else { return }
                let capabilities = try? await model.client.get("v1/capabilities", as: WorkspaceCapabilities.self)
                if !Task.isCancelled, viewID == model.identity?.viewID { model.capabilities = capabilities }
            }
            .task(id: pushRegistration) { await refreshPushRegistration() }
            .onChange(of: push.openInbox) { _, _ in showPushInbox() }
            .onChange(of: loading) { _, _ in showPushInbox() }
            .onChange(of: phase, initial: true) { _, new in model.phaseChanged(new) }
            .onOpenURL { url in
                if url.scheme == "mocon", url.host == "pair" { externalInvite = url.absoluteString }
            }
            .alert(model.hasSavedPairing ? "切换配对设备？" : "加入 Mocon 工作区？", isPresented: Binding(
                get: { externalInvite != nil },
                set: { if !$0 { externalInvite = nil } }
            ), presenting: externalInvite) { invite in
                Button("加入") {
                    Task { if await model.pair(invite) { joining = false } }
                    externalInvite = nil
                }
                .disabled(loading || model.activity != nil)
                Button("取消", role: .cancel) { externalInvite = nil }
            } message: { _ in
                Text("使用此邀请连接家庭节点。")
            }
            .sheet(isPresented: $scanned) {
                NavigationStack {
                    InviteScanner(found: { invite in
                        scanned = false
                        Task { if await model.pair(invite) { joining = false } }
                    }, failed: {
                        scanned = false
                        model.error = "相机暂不可用，可粘贴邀请链接。"
                    })
                    .navigationTitle("扫描 Mocon 配对码")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("取消") { scanned = false } } }
                }
            }
            .sheet(isPresented: $showingSettings) { settings }
        }
    }

    private func refreshPushRegistration() async {
        guard let registration = pushRegistration, let device = model.identity?.deviceId else { return }
        let settings = await UNUserNotificationCenter.current().notificationSettings()
        guard !Task.isCancelled, pushRegistration == registration else { return }
        do {
            if settings.authorizationStatus == .denied {
                try await model.client.setPushToken("", for: device)
                if pushRegistration == registration { WorkspacePush.unregister() }
            } else if let token = push.token {
                try await model.client.setPushToken(token, for: device)
                if pushRegistration == registration { push.status = nil }
            } else {
                UIApplication.shared.registerForRemoteNotifications()
            }
        } catch {
            if !Task.isCancelled && pushRegistration == registration { push.status = error.localizedDescription }
        }
    }

    private func showPushInbox() {
        guard push.openInbox, !loading else { return }
        push.openInbox = false
        guard !pushDevice.isEmpty else { return }
        Task {
            if model.personal { _ = await model.openShared() }
            guard model.identity?.deviceId == pushDevice else { return }
            joining = false
            model.path = [.inbox]
        }
    }

    private var connect: some View {
        VStack(spacing: 0) {
            // Codex-style inline mode pills
            HStack(spacing: 8) {
                Button {
                    joining = false
                    Task { await model.openPersonal() }
                } label: {
                    Label("本机", systemImage: "iphone")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                }
                .buttonStyle(.plain)

                Label("连接计算机", systemImage: "laptopcomputer")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.primary)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 8)
                    .background(WorkspaceAppearance.surfaceAlt, in: Capsule())

                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)

            Spacer(minLength: 24)

            // Centered minimalist Codex pairing hero
            VStack(spacing: 14) {
                Image(systemName: "laptopcomputer.and.iphone")
                    .font(.system(size: 38, weight: .regular))
                    .foregroundStyle(.primary)
                    .padding(.bottom, 2)

                Text(model.hasSavedPairing ? "切换配对的电脑" : "连接到你的电脑")
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(.primary)

                Text("打开 Mocon 桌面版应用并获取配对码，以便在这里继续处理你的项目。")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 280)
                    .padding(.bottom, 8)

                if DataScannerViewController.isSupported {
                    Button {
                        Task {
                            let allowed = await AVCaptureDevice.requestAccess(for: .video)
                            if allowed && DataScannerViewController.isAvailable { scanned = true }
                            else { model.error = "请允许相机访问，或手动填写配对码。" }
                        }
                    } label: {
                        Text("扫描二维码")
                            .font(.body.weight(.semibold))
                            .foregroundStyle(WorkspaceAppearance.actionInk)
                            .padding(.horizontal, 30)
                            .frame(minHeight: 46)
                            .background(WorkspaceAppearance.actionBg, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }

                Button("手动填写配对码") {
                    if let pasted = UIPasteboard.general.string?.trimmed, pasted.hasPrefix("mocon://pair?") {
                        Task { if await model.pair(pasted) { joining = false } }
                    } else {
                        manualInvite = ""
                        showingManualPair = true
                    }
                }
                .font(.subheadline.weight(.medium))
                .foregroundStyle(.primary)
                .padding(.top, 4)
            }
            .padding(.horizontal, 24)

            Spacer(minLength: 60)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { WorkspaceAppearance.background }
        .disabled(model.activity != nil)
        .alert("手动填写配对码", isPresented: $showingManualPair) {
            TextField("mocon://pair…", text: $manualInvite)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
            Button("连接") {
                let invite = manualInvite.trimmed
                guard !invite.isEmpty else { return }
                Task { if await model.pair(invite) { joining = false } }
            }
            Button("取消", role: .cancel) {}
        } message: {
            Text("粘贴从 Mocon 桌面端复制的配对链接。")
        }
    }

    private var settings: some View {
        NavigationStack {
            List {
                Section("外观主题") {
                    Picker("外观", selection: $appearanceRaw) {
                        ForEach(AppearanceMode.allCases) { mode in
                            Text(mode.label).tag(mode.rawValue)
                        }
                    }
                    .pickerStyle(.segmented)
                }
                Section("工作区") {
                    Label(model.workspaceTitle, systemImage: model.personal ? "iphone" : "desktopcomputer")
                    if !model.personal {
                        Button("断开此设备", role: .destructive) { confirmingDisconnect = true }
                    }
                }
                Section("端侧模型") {
                    Text("系统模型可用时，Mocon 优先使用 Apple Intelligence。")
                        .foregroundStyle(.secondary)
                    Button("导入备用 GGUF") { importing = true }
                }
                Section("语音") {
                    Toggle("自动朗读新回复", isOn: $model.autoReadReplies)
                }
            }
            .navigationTitle("工作区设置")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("完成") { showingSettings = false } }
            }
            .confirmationDialog("断开这台 iPhone？", isPresented: $confirmingDisconnect, titleVisibility: .visible) {
                Button("断开设备", role: .destructive) {
                    showingSettings = false
                    Task { await model.disconnect() }
                }
            } message: {
                Text("如需重新连接，可在电脑上创建新邀请。")
            }
            .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { result in
                showingSettings = false
                switch result {
                case let .success(file): Task { await model.install(file) }
                case let .failure(error): model.error = error.localizedDescription
                }
            }
        }
    }
}

enum WorkspaceTaskFilter: String, CaseIterable, Hashable, Sendable {
    case current, pinned, archived

    var label: String {
        switch self {
        case .current: return "当前任务"
        case .pinned: return "置顶任务"
        case .archived: return "归档任务"
        }
    }
}

private struct HistoryWatch {
    var cursor: WorkspaceCursor? = nil
    var loaded = false
    var updated = false
}

@MainActor private func followHistory(
    _ client: WorkspaceClient, task: String?, older: Bool, state: Binding<HistoryWatch>,
    isCurrent: @MainActor () -> Bool, load: @MainActor () async throws -> WorkspaceCursor?,
    reset: @MainActor () -> Void, report: @MainActor (Error?) -> Void
) async {
    while isCurrent() && !Task.isCancelled {
        do {
            let current = state.wrappedValue
            if !current.loaded || (!older && current.cursor == nil) {
                let cursor = try await load()
                guard isCurrent(), !Task.isCancelled else { return }
                if older {
                    state.wrappedValue.loaded = true
                } else {
                    state.wrappedValue = HistoryWatch(cursor: cursor, loaded: true)
                }
                report(nil)
            } else if let cursor = current.cursor {
                let page = try await client.sharedChanges(after: cursor)
                guard isCurrent(), !Task.isCancelled else { return }
                if page.removes(task) && older {
                    reset()
                    return
                }
                if page.affects(task) {
                    if !older {
                        state.wrappedValue.loaded = false
                        continue
                    }
                    // ponytail: keep the older page open until the user returns to recent history.
                    state.wrappedValue.updated = true
                }
                state.wrappedValue.cursor = page.cursor
                report(nil)
                if page.hasMore { continue }
            } else {
                return
            }
        } catch {
            if !isCurrent() || Task.isCancelled || error is CancellationError { return }
            let status = (error as? WorkspaceError)?.status
            if status == 409 {
                if older {
                    reset()
                    return
                }
                state.wrappedValue = HistoryWatch()
                continue
            }
            report(error)
            if status == 401 || status == 404 { return }
        }
        try? await Task.sleep(for: .seconds(5))
    }
}

@MainActor private struct WorkflowPicker: View {
    let client: WorkspaceClient
    @Binding var selection: String
    @Binding var consultation: String?
    @State private var sources: [Source] = []
    @State private var workflows: [Workflow] = []
    @State private var approvedConsultation: String?

    private struct Source: Decodable, Identifiable, Sendable {
        let id: String
        let title: String
        let searchByKeyword: Bool

        var label: String { searchByKeyword ? title : "\(title)（输入网址）" }
    }

    private struct Capabilities: Decodable, Sendable {
        let retrievalSources: [Source]?
        let pairedRetrievalConsultation: String?
        let workflows: [Workflow]?
        let videoModels: [String]?
    }

    private struct Workflow: Decodable, Identifiable, Sendable {
        let id: String
        let title: String
        let research: Bool?
        let videoGeneration: Bool?
        let pdfForm: Bool?
        let pdfReport: Bool?
        let webFormInspection: Bool?
        let webFormPrefill: Bool?
        let interactiveTable: Bool?
        let structuredForm: Bool?
        let artifactReview: Bool?
    }

    var body: some View {
        let research = workflows.filter { $0.research == true }
        let selected = workflows.first(where: { $0.id == selection })?.title
            ?? sources.first(where: { $0.id == selection })?.label
            ?? (selection.isEmpty ? "通用任务" : "工作流已不可用")
        VStack(alignment: .leading, spacing: 0) {
            if !sources.isEmpty || !workflows.isEmpty || !selection.isEmpty {
                LabeledContent("工作流") {
                    Menu {
                        choice("通用任务", id: "")
                        if !research.isEmpty {
                            Menu("研究") {
                                ForEach(research) { choice($0.title, id: $0.id) }
                            }
                        }
                        ForEach(workflows.filter { $0.research != true }) { choice($0.title, id: $0.id) }
                        ForEach(sources) { choice($0.label, id: $0.id) }
                    } label: {
                        Label(selected, systemImage: "chevron.up.chevron.down")
                    }
                    .accessibilityLabel("工作流")
                    .accessibilityValue(selected)
                }
            }
            if workflows.contains(where: { $0.id == selection && $0.videoGeneration == true }) {
                Text("可添加一张 PNG 或 JPEG 作为视频首帧。")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            if workflows.contains(where: { $0.id == selection && $0.pdfForm == true }) {
                Text("请添加一份可填写的 PDF 表单。")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            if workflows.contains(where: { $0.id == selection && $0.webFormPrefill == true }) {
                Text("输入公开网址，并添加一份 TOML 模板。")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            if sources.contains(where: { $0.id == selection }), let alias = approvedConsultation {
                Toggle("检索后使用 \(alias)", isOn: Binding(
                    get: { consultation == alias },
                    set: { consultation = $0 ? alias : nil }
                ))
                Text("家庭节点会向此模型发送本次问题和已核对的摘录。")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .onChange(of: selection) { _, _ in consultation = nil }
        .task {
            let capabilities = try? await client.get("v1/capabilities", as: Capabilities.self)
            if !Task.isCancelled {
                sources = capabilities?.retrievalSources ?? []
                workflows = (capabilities?.workflows ?? []).filter { workflow in
                    workflow.research == true || workflow.pdfForm == true || workflow.pdfReport == true
                        || workflow.webFormInspection == true
                        || workflow.webFormPrefill == true
                        || workflow.interactiveTable == true || workflow.structuredForm == true
                        || workflow.artifactReview == true
                        || (workflow.videoGeneration == true && capabilities?.videoModels?.isEmpty == false)
                }
                approvedConsultation = capabilities?.pairedRetrievalConsultation
                if consultation != approvedConsultation { consultation = nil }
            }
        }
    }

    private func choice(_ title: String, id: String) -> some View {
        Button { selection = id } label: {
            if selection == id {
                Label(title, systemImage: "checkmark")
            } else {
                Text(title)
            }
        }
    }
}

@MainActor private struct WorkspaceComposer: View {
    @ObservedObject var model: WorkspaceModel
    let task: String?
    let enabled: Bool
    let branch: ConversationBranchDraft?
    let onSend: (SharedRun) -> Void

    @State private var prompt = ""
    @State private var workflow = ""
    @State private var consultation: String?
    @State private var documents: [Document] = []
    @State private var choosingDocument = false
    @State private var sharedFiles: [SharedFiles.File] = []
    @State private var availableFiles: [SharedFiles.File] = []
    @State private var choosingSharedFile = false
    @State private var choosingContact = false
    @State private var showingTools = false
    @State private var seededBranch = false
    @State private var branchAttachments: [String] = []
    @FocusState private var editing: Bool

    private struct Document: Identifiable {
        let id: String
        let name: String
    }

    private var formats: [String] {
        guard model.capabilities?.pairedDocumentUploads == true else { return [] }
        return model.capabilities?.documentUploadFormats ?? []
    }

    private var canAttach: Bool {
        attachmentCount < (model.capabilities?.maxAttachments ?? 5)
    }

    private var attachmentCount: Int { documents.count + sharedFiles.count + branchAttachments.count }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if attachmentCount > 0 {
                Button {
                    editing = false
                    showingTools = true
                } label: {
                    Label("\(attachmentCount) 个附件", systemImage: "doc.on.doc")
                        .font(.footnote.weight(.medium))
                        .padding(.horizontal, 10)
                        .frame(minHeight: 44)
                }
                .buttonStyle(.plain)
                .foregroundStyle(WorkspaceAppearance.accent)
            }
            HStack(alignment: .bottom, spacing: 6) {
                Button {
                    editing = false
                    showingTools = true
                } label: {
                    Image(systemName: "plus")
                        .font(.system(size: 19, weight: .medium))
                        .frame(width: 40, height: 40)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
                .accessibilityLabel("附件与工作流")
                TextField("发消息给 Mocon…", text: $prompt, axis: .vertical)
                    .lineLimit(1...4)
                    .frame(minHeight: 40, alignment: .leading)
                    .focused($editing)
                sendButton
            }
            .padding(.horizontal, 6)
            .padding(.vertical, 5)
            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: 28, style: .continuous)
                    .strokeBorder(WorkspaceAppearance.hairline, lineWidth: 1)
                    .allowsHitTesting(false)
            }
            .shadow(color: .black.opacity(0.09), radius: 14, x: 0, y: 6)
        }
        .padding(.horizontal, 14)
        .padding(.top, 14)
        .padding(.bottom, 8)
        .frame(maxWidth: 660)
        .frame(maxWidth: .infinity)
        .background(
            LinearGradient(
                colors: [WorkspaceAppearance.canvas.opacity(0), WorkspaceAppearance.canvas.opacity(0.92), WorkspaceAppearance.canvas],
                startPoint: .top, endPoint: .bottom
            )
        )
        .disabled(!enabled || model.activity != nil || model.retry != nil)
        .sheet(isPresented: $showingTools) {
            NavigationStack {
                List {
                    if let activity = model.activity { ProgressView(activity) }
                    if let error = model.error {
                        Text(error).font(.footnote).foregroundStyle(.red)
                    }
                    Group { tools }.disabled(model.activity != nil || model.retry != nil)
                }
                .listStyle(.plain)
                .navigationTitle("附件与工作流")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) { Button("完成") { showingTools = false } }
                }
            }
            .presentationDetents([.medium, .large])
            .presentationDragIndicator(.visible)
        }
        .onChange(of: branch, initial: true) { _, draft in
            guard !seededBranch, let draft else { return }
            seededBranch = true
            if prompt.isEmpty {
                prompt = draft.prompt
                workflow = draft.workflow ?? ""
            }
            branchAttachments = draft.attachments
        }
    }

    @ViewBuilder private var tools: some View {
        if !branchAttachments.isEmpty {
            Text(branchAttachments.joined(separator: "、"))
                .font(.footnote)
            Button("移除原附件") { branchAttachments = [] }
        }
        ForEach(documents) { document in
            HStack {
                Label(document.name, systemImage: "doc").lineLimit(1)
                Spacer()
                Button {
                    Task {
                        if await model.discardDocument(document.id) {
                            documents.removeAll { $0.id == document.id }
                        }
                    }
                } label: {
                    Image(systemName: "xmark.circle").frame(width: 44, height: 44)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel("移除 \(document.name)")
            }
        }
        ForEach(sharedFiles) { file in
            HStack {
                Label(file.name, systemImage: "doc.on.doc").lineLimit(1)
                Spacer()
                Button {
                    sharedFiles.removeAll { $0.id == file.id }
                } label: {
                    Image(systemName: "xmark.circle").frame(width: 44, height: 44)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel("移除 \(file.name)")
            }
        }
        if !formats.isEmpty {
            Button { choosingDocument = true } label: {
                Label("添加文档", systemImage: "paperclip")
            }
            .disabled(!canAttach)
            .fileImporter(isPresented: $choosingDocument, allowedContentTypes: [.data], onCompletion: addDocument)
        }
        if !model.personal && model.capabilities?.deviceFileSharing == true {
            Button {
                Task { await chooseSharedFile() }
            } label: {
                Label("添加共享文件", systemImage: "doc.on.doc")
            }
            .disabled(!canAttach)
            .confirmationDialog("添加共享文件", isPresented: $choosingSharedFile, titleVisibility: .visible) {
                ForEach(availableFiles) { file in
                    Button("\(file.name) · \(file.source)") {
                        if canAttach { sharedFiles.append(file) }
                    }
                }
            } message: {
                if availableFiles.isEmpty { Text("目前没有可添加的共享文件。") }
            }
        }
        if model.capabilities?.contactPicker == true {
            Button { choosingContact = true } label: {
                Label("插入联系方式", systemImage: "person.crop.circle")
            }
            .sheet(isPresented: $choosingContact) {
                ContactFieldPicker { field in
                    choosingContact = false
                    if let field {
                        if !prompt.isEmpty && !prompt.hasSuffix("\n") { prompt += "\n" }
                        prompt += field
                    }
                }
            }
        }
        WorkflowPicker(client: model.client, selection: $workflow, consultation: $consultation)
    }

    private var sendButton: some View {
        Button {
            let draft = $prompt
            let selection = $documents
            let sharedSelection = $sharedFiles
            let chosenConsultation = $consultation
            let attachments = documents.map { ["upload_id": $0.id] }
                + sharedFiles.map { ["resource_id": $0.id] }
            Task {
                await model.submit(prompt.trimmed, task: task, source: workflow,
                                   consultation: consultation, attachments: attachments,
                                   branchAttachments: !branchAttachments.isEmpty) { run in
                    draft.wrappedValue = ""
                    selection.wrappedValue = []
                    sharedSelection.wrappedValue = []
                    chosenConsultation.wrappedValue = nil
                    branchAttachments = []
                    workflow = ""
                    showingTools = false
                    editing = false
                    onSend(run)
                }
            }
        } label: {
            Image(systemName: "arrow.up")
                .font(.system(size: 16, weight: .bold))
                .foregroundStyle(prompt.canSend ? WorkspaceAppearance.actionInk : Color.secondary)
                .frame(width: 36, height: 36)
                .background {
                    Circle().fill(prompt.canSend ? WorkspaceAppearance.actionBg : WorkspaceAppearance.surfaceAlt)
                }
                .frame(width: 40, height: 40)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("发送")
        .disabled(!prompt.canSend)
    }

    private func chooseSharedFile() async {
        guard canAttach, model.activity == nil, model.retry == nil else { return }
        model.activity = "正在读取共享文件"
        defer { model.activity = nil }
        do {
            let listing = try await model.client.get("v1/resources", as: SharedFiles.self)
            availableFiles = listing.files.filter { file in !sharedFiles.contains { $0.id == file.id } }
            model.error = nil
            choosingSharedFile = true
        } catch {
            model.error = error.localizedDescription
        }
    }

    private func addDocument(_ result: Result<URL, Error>) {
        do {
            guard canAttach else { return }
            let file = try result.get()
            guard formats.contains(file.pathExtension.lowercased()) else {
                model.error = "家庭节点当前支持 \(formats.joined(separator: "、")) 文档"
                return
            }
            Task {
                guard let id = await model.uploadDocument(file),
                      !documents.contains(where: { $0.id == id }) else { return }
                documents.append(Document(id: id, name: file.lastPathComponent))
            }
        } catch {
            model.error = error.localizedDescription
        }
    }
}

private struct ContactFieldPicker: UIViewControllerRepresentable {
    let picked: (String?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(picked: picked) }

    func makeUIViewController(context: Context) -> CNContactPickerViewController {
        let picker = CNContactPickerViewController()
        picker.delegate = context.coordinator
        picker.displayedPropertyKeys = [CNContactPhoneNumbersKey, CNContactEmailAddressesKey]
        picker.predicateForEnablingContact = NSPredicate(format: "phoneNumbers.@count > 0 OR emailAddresses.@count > 0")
        picker.predicateForSelectionOfContact = NSPredicate(value: false)
        picker.predicateForSelectionOfProperty = NSPredicate(
            format: "key == %@ OR key == %@", CNContactPhoneNumbersKey, CNContactEmailAddressesKey
        )
        return picker
    }

    func updateUIViewController(_ picker: CNContactPickerViewController, context: Context) {}

    final class Coordinator: NSObject, CNContactPickerDelegate {
        let picked: (String?) -> Void

        init(picked: @escaping (String?) -> Void) { self.picked = picked }

        func contactPickerDidCancel(_ picker: CNContactPickerViewController) { picked(nil) }

        func contactPicker(_ picker: CNContactPickerViewController, didSelect property: CNContactProperty) {
            let field: (label: String, value: String)
            switch property.key {
            case CNContactPhoneNumbersKey: field = ("电话", (property.value as? CNPhoneNumber)?.stringValue ?? "")
            case CNContactEmailAddressesKey: field = ("邮箱", property.value as? String ?? "")
            default:
                picked(nil)
                return
            }
            let value = field.value.trimmed
            guard !value.isEmpty, value.utf8.count <= 256,
                  !value.unicodeScalars.contains(where: CharacterSet.controlCharacters.contains) else {
                picked(nil)
                return
            }
            picked("\(field.label)：\(value)")
        }
    }
}

@MainActor private struct WorkspaceList: View {
    @ObservedObject var model: WorkspaceModel
    let onSettings: () -> Void
    let onJoin: () -> Void
    @Environment(\.scenePhase) var phase
    @State private var data: SharedPage?
    @State private var before: String?
    @State private var filter = WorkspaceTaskFilter.current
    @State private var history = HistoryWatch()
    @State private var refreshId = 0
    @State private var connectionError: String?
    @State private var photoRequests: [PhonePhotoRequest] = []
    @State private var searchText = ""
    @State private var query = ""

    private var watching: Bool { phase == .active && model.path.isEmpty }

    var body: some View {
        if model.capabilities?.taskSearch == true {
            taskList
                .searchable(text: $searchText, prompt: "搜索任务、回复或文件")
                .onSubmit(of: .search) {
                    let text = searchText.trimmingCharacters(in: .whitespacesAndNewlines)
                    if text.unicodeScalars.count > 128 {
                        connectionError = "搜索词最多 128 个字符。"
                        return
                    }
                    query = text
                    openPage(nil)
                }
                .onChange(of: searchText) { _, text in
                    if text.isEmpty && !query.isEmpty {
                        query = ""
                        openPage(nil)
                    }
                }
        } else {
            taskList
        }
    }

    private var taskList: some View {
        List {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) {
                    workspaceMenu.fixedSize(horizontal: true, vertical: false)
                    Spacer(minLength: 0)
                    newTask.fixedSize(horizontal: true, vertical: false)
                }
                VStack(alignment: .leading, spacing: 8) {
                    workspaceMenu
                    newTask
                }
            }
            .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 12, trailing: 16))
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            .disabled(model.activity != nil)
            if !photoRequests.isEmpty {
                Section("拍照请求") {
                    ForEach(photoRequests) { request in
                        NavigationLink(value: Destination.run(request.runId)) {
                            Label(request.title, systemImage: "camera")
                        }
                    }
                }
            }
            Section {
                if before != nil {
                    Button(query.isEmpty ? (history.updated ? "显示最近更新" : "返回最近会话") : "返回首批结果") { openPage(nil) }
                }
                if let connectionError { Text(connectionError).foregroundStyle(.secondary) }
                if let data {
                    if data.tasks.isEmpty {
                        Text(query.isEmpty ? "这里还没有会话。" : "没有匹配的会话。试试任务名或回复里的短语。")
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 22)
                            .listRowBackground(Color.clear)
                            .listRowSeparator(.hidden)
                    }
                    ForEach(data.tasks) { task in
                        taskRow(task)
                    }
                    if let next = data.nextBefore {
                        Button(query.isEmpty ? "更早的会话" : "更多结果") { openPage(next) }
                    }
                } else if connectionError == nil {
                    ProgressView(query.isEmpty ? "正在读取会话" : "正在搜索会话")
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                }
            } header: {
                historyHeader
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background { WorkspaceAppearance.background }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            mobileNavigation
        }
        .task(id: watching) {
            guard watching, !model.personal else { return }
            // ponytail: poll while the workspace is visible, as on Android.
            while !Task.isCancelled {
                if let next = try? await model.client.get("v1/camera/requests", as: PhonePhotoRequests.self),
                   !Task.isCancelled {
                    photoRequests = next.requests
                }
                try? await Task.sleep(for: .seconds(5))
            }
        }
        .task(id: "\(watching)-\(filter.rawValue)-\(before ?? "")-\(refreshId)") {
            guard watching else { return }
            let cursor = before
            let list = filter
            let revision = refreshId
            let isCurrent = { watching && refreshId == revision }
            if !query.isEmpty {
                guard data == nil else { return }
                do {
                    let page = try await model.client.taskPage(before: cursor, filter: list, query: query)
                    guard isCurrent(), !Task.isCancelled else { return }
                    data = page
                    connectionError = nil
                } catch {
                    if isCurrent() && !Task.isCancelled { connectionError = error.localizedDescription }
                }
                return
            }
            await followHistory(model.client, task: nil, older: cursor != nil, state: $history, isCurrent: isCurrent, load: {
                let page = try await model.client.taskPage(before: cursor, filter: list)
                guard isCurrent(), !Task.isCancelled else { throw CancellationError() }
                data = page
                return page.syncCursor
            }, reset: { openPage(nil) }, report: { connectionError = $0?.localizedDescription })
        }
        .refreshable {
            await MainActor.run {
                if !query.isEmpty { data = nil }
                history.loaded = false
                refreshId += 1
            }
        }
    }

    private var mobileNavigation: some View {
        HStack(spacing: 4) {
            mobileNavigationItem("任务", systemImage: "bubble.left.and.bubble.right.fill", selected: true) { }
            mobileNavigationItem("定时任务", systemImage: "alarm", selected: false) {
                model.path.append(.schedules)
            }
            mobileNavigationItem("发现", systemImage: "safari", selected: false) {
                if model.capabilities?.artifactLibrary == true {
                    model.path.append(.artifacts)
                } else if model.capabilities?.pairedLibrarySearch == true {
                    model.path.append(.library(related: model.capabilities?.canSearchRelated == true))
                }
            }
            mobileNavigationItem("我的", systemImage: "person", selected: false, action: onSettings)
        }
        .padding(.horizontal, 8)
        .padding(.top, 7)
        .padding(.bottom, 5)
        .background(WorkspaceAppearance.canvas.opacity(0.95))
        .overlay(alignment: .top) {
            Rectangle().fill(WorkspaceAppearance.hairline).frame(height: 0.5)
        }
    }

    private func mobileNavigationItem(_ title: String, systemImage: String, selected: Bool,
                                      action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 3) {
                Image(systemName: systemImage)
                    .font(.system(size: 19, weight: selected ? .semibold : .regular))
                Text(title)
                    .font(.caption2.weight(selected ? .semibold : .regular))
            }
            .foregroundStyle(selected ? Color.primary : Color.secondary)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 4)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title)
    }

    @ViewBuilder private var workspaceMenu: some View {
        HStack(spacing: 6) {
            Button {
                if !model.personal { Task { await model.openPersonal() } }
            } label: {
                Label("本机", systemImage: "iphone")
                    .font(.subheadline.weight(model.personal ? .semibold : .regular))
                    .foregroundStyle(model.personal ? Color.primary : Color.secondary)
                    .padding(.horizontal, 13)
                    .padding(.vertical, 8)
                    .background(model.personal ? WorkspaceAppearance.surfaceAlt : .clear, in: Capsule())
            }
            .buttonStyle(.plain)

            if model.hasSavedPairing && !model.personal {
                Menu {
                    Button("切换到本机", systemImage: "iphone") { Task { await model.openPersonal() } }
                    Button("配对其他电脑", systemImage: "qrcode.viewfinder", action: onJoin)
                } label: {
                    Label("共享电脑", systemImage: "laptopcomputer")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(.primary)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(WorkspaceAppearance.surfaceAlt, in: Capsule())
                }
                .buttonStyle(.plain)
            } else {
                Button {
                    if model.hasSavedPairing {
                        Task { if !(await model.openShared()) { onJoin() } }
                    } else {
                        onJoin()
                    }
                } label: {
                    Label(model.hasSavedPairing ? "共享电脑" : "连接计算机", systemImage: "laptopcomputer")
                        .font(.subheadline.weight(!model.personal ? .semibold : .regular))
                        .foregroundStyle(!model.personal ? Color.primary : Color.secondary)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(!model.personal ? WorkspaceAppearance.surfaceAlt : .clear, in: Capsule())
                }
                .buttonStyle(.plain)
            }
        }
    }

    private var newTask: some View {
        Button { model.path.append(.newTask) } label: {
            Label("新任务", systemImage: "square.and.pencil")
                .font(.subheadline.weight(.semibold))
                .padding(.horizontal, 14)
                .frame(minHeight: 38)
                .foregroundStyle(WorkspaceAppearance.actionInk)
                .background(WorkspaceAppearance.actionBg, in: Capsule())
        }
        .buttonStyle(.plain)
    }

    private var historyHeader: some View {
        let workflows = (model.capabilities?.workflows ?? []).filter {
            !$0.id.isEmpty && $0.id.utf8.count <= 48
                && $0.id.utf8.allSatisfy { ($0 >= 97 && $0 <= 122) || ($0 >= 48 && $0 <= 57) || $0 == 45 }
        }
        let hasWorkflowHistory = model.capabilities?.workflowRunHistory == true && !workflows.isEmpty
        HStack {
            Picker("任务历史", selection: Binding(get: { filter }, set: { choice in
                filter = choice
                openPage(nil)
            })) {
                ForEach(WorkspaceTaskFilter.allCases, id: \.self) { choice in
                    Text(choice.label).tag(choice)
                }
            }
            .pickerStyle(.menu)
            .labelsHidden()
            Spacer(minLength: 4)
            if let caps = model.capabilities,
               [caps.notificationInbox, caps.pairedSchedules, caps.pairedLibrarySearch,
                caps.pairedWorkflowMemory, caps.pairedKnowledgePages, caps.artifactLibrary,
                hasWorkflowHistory, caps.skillReviewCandidates,
                !model.personal && caps.nodeHealth == true].contains(true) {
                Menu {
                    if !model.personal && caps.nodeHealth == true {
                        Button("家庭节点状态", systemImage: "waveform.path") { model.path.append(.nodeHealth) }
                    }
                    if caps.notificationInbox == true {
                        Button("任务通知", systemImage: "bell") { model.path.append(.inbox) }
                    }
                    if caps.pairedSchedules == true {
                        Button("计划任务", systemImage: "calendar.badge.clock") { model.path.append(.schedules) }
                    }
                    if hasWorkflowHistory {
                        Menu("工作流运行历史", systemImage: "clock.arrow.circlepath") {
                            ForEach(workflows) { workflow in
                                Button(workflow.title) {
                                    model.path.append(.workflowHistory(workflow.id, workflow.title))
                                }
                            }
                        }
                    }
                    if caps.skillReviewCandidates == true {
                        Button("技能复盘候选", systemImage: "wand.and.stars") {
                            model.path.append(.skillReviewCandidates)
                        }
                    }
                    if caps.pairedLibrarySearch == true {
                        Button("本地资料库", systemImage: "books.vertical") {
                            model.path.append(.library(related: caps.canSearchRelated))
                        }
                    }
                    if caps.artifactLibrary == true {
                        Button("产物库", systemImage: "doc.on.doc") { model.path.append(.artifacts) }
                    }
                    if caps.pairedWorkflowMemory == true {
                        Button("工作流记忆", systemImage: "bookmark") { model.path.append(.memories) }
                    }
                    if caps.pairedKnowledgePages == true {
                        Button("知识页", systemImage: "doc.text") { model.path.append(.knowledge) }
                    }
                } label: {
                    Label("工作区工具", systemImage: "ellipsis")
                        .labelStyle(.iconOnly)
                        .frame(width: 44, height: 44)
                }
            }
        }
        .frame(minHeight: 44)
        .font(.subheadline.weight(.semibold))
        .textCase(nil)
    }

    private func taskRow(_ task: SharedTask) -> some View {
        let pinned = task.pinned == true && filter != .pinned
        let destination = task.matchedRunId.map { Destination.run($0) }
            ?? Destination.task(id: task.id, title: task.title)
        return NavigationLink(value: destination) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Image(systemName: pinned ? "pin" : "text.bubble")
                    .foregroundStyle(WorkspaceAppearance.accent)
                    .accessibilityHidden(true)
                Text(task.title).foregroundStyle(.primary)
            }
            .frame(minHeight: 44, alignment: .leading)
        }
        .accessibilityValue(pinned ? Text("已置顶") : Text(""))
        .accessibilityHint(Text(task.matchedRunId == nil ? "打开会话" : "打开命中的运行"))
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
    }

    private func openPage(_ cursor: String?) {
        before = cursor
        data = nil
        connectionError = nil
        if cursor == nil { history = HistoryWatch() }
        else { history.loaded = false }
        refreshId += 1
    }
}

@MainActor private struct WorkspaceNodeHealth: View {
    private struct Sample: Decodable, Sendable {
        let uptimeSeconds: Int64
        let processCpuPercent: Double?
        let processResidentBytes: UInt64?
    }

    private struct Snapshot: Decodable, Sendable {
        let uptimeSeconds: Int64
        let execution: String
        let queuedRuns: Int
        let queueLimit: Int?
        let defaultChatConfigured: Bool
        let dataAvailableBytes: UInt64?
        let processResidentBytes: UInt64?
        let recentSamples: [Sample]?

        var status: String {
            switch execution {
            case "idle": "可以接收新任务"
            case "running": "正在执行任务"
            case "pending_save": "等待保存上一条任务"
            default: "执行状态未知"
            }
        }
    }

    let client: WorkspaceClient
    @State private var snapshot: Snapshot?
    @State private var error: String?

    var body: some View {
        List {
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let snapshot {
                let seconds = snapshot.uptimeSeconds
                LabeledContent("执行状态", value: snapshot.status)
                LabeledContent("运行时间", value: String(format: "%02lld:%02lld:%02lld",
                    seconds / 3600, seconds / 60 % 60, seconds % 60))
                if let limit = snapshot.queueLimit {
                    LabeledContent("待执行任务", value: "\(snapshot.queuedRuns) / \(limit)")
                } else if snapshot.queuedRuns > 0 {
                    LabeledContent("队列已暂停", value: "\(snapshot.queuedRuns) 项待执行")
                }
                LabeledContent("默认对话模型", value: snapshot.defaultChatConfigured ? "已配置" : "请检查模型与凭据")
                if let bytes = snapshot.dataAvailableBytes {
                    LabeledContent("数据盘可用空间", value: ByteCountFormatter.string(
                        fromByteCount: Int64(clamping: bytes), countStyle: .file))
                }
                if let bytes = snapshot.processResidentBytes {
                    LabeledContent("节点进程内存", value: ByteCountFormatter.string(
                        fromByteCount: Int64(clamping: bytes), countStyle: .memory))
                }
                if let samples = snapshot.recentSamples {
                    DisclosureGroup("最近 10 分钟的进程资源") {
                        if samples.isEmpty {
                            Text("等待节点采样。稍后刷新查看。").foregroundStyle(.secondary)
                        }
                        ForEach(samples.reversed(), id: \.uptimeSeconds) { sample in
                            let age = max(0, seconds - sample.uptimeSeconds)
                            VStack(alignment: .leading, spacing: 4) {
                                Text(String(format: "%02lld:%02lld 前", age / 60, age % 60))
                                    .foregroundStyle(.secondary)
                                if let cpu = sample.processCpuPercent {
                                    Text(String(format: "CPU %.1f%%", cpu))
                                }
                                if let bytes = sample.processResidentBytes {
                                    Text("内存 " + ByteCountFormatter.string(
                                        fromByteCount: Int64(clamping: bytes), countStyle: .memory))
                                }
                            }
                        }
                        if samples.contains(where: { $0.processCpuPercent != nil }) {
                            Text("CPU 100% 相当于占用一个逻辑核心").foregroundStyle(.secondary)
                        }
                    }
                }
            } else {
                ProgressView("读取节点状态")
            }
        }
        .navigationTitle("家庭节点状态")
        .task { await load() }
        .refreshable { await load() }
    }

    private func load() async {
        do {
            let health = try await client.get("v1/node-health", as: Snapshot.self)
            guard !Task.isCancelled else { return }
            snapshot = health
            error = nil
        } catch {
            guard !Task.isCancelled else { return }
            self.error = "无法读取家庭节点状态。"
        }
    }
}

@MainActor private struct WorkspaceConversationOutline: View {
    struct Query: Equatable {
        var text = ""
        var before: String?
    }

    struct Page: Decodable, Sendable {
        struct Turn: Decodable, Identifiable, Sendable {
            let runId: String
            let preview: String
            var id: String { runId }
        }
        let turns: [Turn]
        let nextBefore: String?
    }

    let client: WorkspaceClient
    let id: String
    @State private var search = ""
    @State private var query = Query()
    @State private var page: Page?
    @State private var error: String?

    var body: some View {
        List {
            if query.before != nil {
                Button("返回最近的提问") { query.before = nil }
            }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let page {
                if page.turns.isEmpty { Text("没有匹配的提问。").foregroundStyle(.secondary) }
                ForEach(page.turns) { turn in
                    NavigationLink(value: Destination.run(turn.runId)) {
                        Text(turn.preview).lineLimit(3)
                    }
                }
                if let next = page.nextBefore {
                    Button("更早的提问") { query.before = next }
                }
            } else {
                ProgressView("正在查找提问")
            }
        }
        .navigationTitle("会话导航")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $search, prompt: "筛选本会话的提问")
        .onSubmit(of: .search) { query = Query(text: search.trimmed) }
        .onChange(of: search) { _, text in if text.isEmpty { query = Query() } }
        .task(id: query) { await load() }
    }

    private func load() async {
        let requested = query
        page = nil
        error = nil
        let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        let queryString = requested.text.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
        let cursor = requested.before.map { "&before=\($0)" } ?? ""
        do {
            let result = try await client.get("v1/tasks/\(id)/outline?q=\(queryString)\(cursor)", as: Page.self)
            if requested == query && !Task.isCancelled { page = result }
        } catch {
            if requested == query && !Task.isCancelled { self.error = error.localizedDescription }
        }
    }
}

@MainActor private struct WorkspaceThread: View {
    @ObservedObject var model: WorkspaceModel
    let id: String?
    let title: String
    @Environment(\.scenePhase) var phase
    @State private var data: RunPageData?
    @State private var earlier: [SharedRun] = []
    @State private var earlierPage: RunPageData?
    @State private var paging = false
    @State private var submitted: SharedRun?
    @State private var expandedRuns: Set<String> = []
    @State private var sent = 0
    @State private var history = HistoryWatch()
    @State private var refreshId = 0
    @State private var connectionError: String?
    @State private var taskOverride: SharedTask?
    @State private var editingTitle = false
    @State private var newTitle = ""
    @State private var saving = false

    private var task: SharedTask? { taskOverride ?? data?.task }
    private var latest: SharedRun? { submitted ?? data?.runs.first }
    private var messages: [SharedRun] {
        let recent = data?.runs ?? []
        let ids = Set(recent.map(\.id))
        return (recent + earlier.filter { !ids.contains($0.id) }).reversed().filter { $0.id != latest?.id }
    }
    private var before: String? {
        if let earlierPage { return earlierPage.nextBefore }
        return data?.nextBefore
    }
    private var watching: Bool {
        guard phase == .active, case let .task(selected, _)? = model.path.last else { return false }
        return selected == id
    }

    var body: some View {
        ScrollViewReader { scroll in
            GeometryReader { viewport in
                ScrollView {
                    if id == nil && latest == nil {
                        welcome.frame(minHeight: viewport.size.height)
                    } else {
                        timeline
                    }
                }
                .scrollDismissesKeyboard(.interactively)
            }
            .background { WorkspaceAppearance.background }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                WorkspaceComposer(model: model, task: id, enabled: id == nil || data != nil,
                                  branch: data?.branchDraft, onSend: didSend)
            }
            .onChange(of: latest?.id) { previous, current in
                if previous == nil, current != nil { scroll.scrollTo("latest-message", anchor: .bottom) }
            }
            .onChange(of: sent) { _, _ in
                scroll.scrollTo("latest-message", anchor: .bottom)
            }
        }
        .navigationTitle(task?.title ?? title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) {
                VStack(spacing: 2) {
                    Text(task?.title ?? title)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                    HStack(spacing: 5) {
                        Circle()
                            .fill(WorkspaceAppearance.online)
                            .frame(width: 6, height: 6)
                        Text(model.workspaceTitle)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                HStack(spacing: 2) {
                    Button {
                        model.path.append(.newTask)
                    } label: {
                        Image(systemName: "square.and.pencil")
                            .font(.system(size: 15, weight: .medium))
                            .frame(width: 32, height: 32)
                    }
                    .accessibilityLabel("新建任务")
                    if data?.editable == true, let task {
                        if saving {
                            ProgressView().accessibilityLabel("正在保存任务").frame(width: 32, height: 32)
                        } else {
                            Menu {
                                if data?.conversationOutline == true, let id {
                                    NavigationLink("会话导航", value: Destination.conversationOutline(id))
                                }
                                Button("重命名") {
                                    newTitle = task.title
                                    editingTitle = true
                                }
                                Button(task.pinned == true ? "取消置顶" : "置顶") {
                                    changeTask(TaskChange(pinned: task.pinned != true))
                                }
                                Button(task.archived == true ? "恢复到当前列表" : "归档") {
                                    changeTask(TaskChange(archived: task.archived != true))
                                }
                            } label: {
                                Image(systemName: "ellipsis")
                                    .font(.system(size: 15, weight: .medium))
                                    .frame(width: 32, height: 32)
                            }
                            .accessibilityLabel("任务选项")
                        }
                    }
                }
                .foregroundStyle(.primary)
                .padding(.horizontal, 4)
                .background(.ultraThinMaterial, in: Capsule())
                .overlay { Capsule().strokeBorder(WorkspaceAppearance.hairline, lineWidth: 1) }
            }
        }
        .alert("重命名任务", isPresented: $editingTitle) {
            TextField("任务名称", text: $newTitle)
            Button("保存") { changeTask(TaskChange(title: newTitle.trimmed)) }
                .disabled(!validTitle)
            Button("取消", role: .cancel) {}
        }
        .task(id: "\(watching)-\(refreshId)") {
            guard watching, let id else { return }
            let revision = refreshId
            let isCurrent = { watching && refreshId == revision }
            await followHistory(model.client, task: id, older: false, state: $history, isCurrent: isCurrent, load: {
                let page = try await model.client.get("v1/tasks/\(id)", as: RunPageData.self)
                guard isCurrent(), !Task.isCancelled else { throw CancellationError() }
                data = page
                if let submitted, page.runs.contains(where: { $0.id == submitted.id }) { self.submitted = nil }
                taskOverride = nil
                return page.syncCursor
            }, reset: {
                history = HistoryWatch()
                earlier = []
                earlierPage = nil
                refreshId += 1
            }, report: { error in
                connectionError = error?.localizedDescription
                if (error as? WorkspaceError)?.status == 404 {
                    data = nil
                    submitted = nil
                    earlier = []
                    earlierPage = nil
                    taskOverride = nil
                }
            })
        }
        .refreshable {
            await MainActor.run {
                history.loaded = false
                refreshId += 1
            }
        }
    }

    private var welcome: some View {
        VStack(spacing: 12) {
            Image("MoconBrand")
                .resizable()
                .scaledToFit()
                .frame(width: 64, height: 64)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .shadow(color: .black.opacity(0.14), radius: 10, x: 0, y: 4)
                .accessibilityHidden(true)
            Text("今天想做什么？")
                .font(.title.bold())
                .accessibilityAddTraits(.isHeader)
            HStack(spacing: 6) {
                Circle().fill(WorkspaceAppearance.online).frame(width: 7, height: 7)
                Text(model.workspaceTitle)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
        }
        .multilineTextAlignment(.center)
        .padding(20)
        .frame(maxWidth: .infinity)
    }

    private var timeline: some View {
        LazyVStack(alignment: .leading, spacing: 12) {
            if task?.archived == true {
                Label("已归档", systemImage: "archivebox").foregroundStyle(.secondary)
            }
            if let before {
                Button("更早的消息") { Task { await loadEarlier(before) } }
                    .disabled(paging)
            }
            if let connectionError { Text(connectionError).foregroundStyle(.secondary) }
            if id != nil && data == nil && connectionError == nil {
                ProgressView("正在读取会话")
            }
            ForEach(messages) { run in
                WorkspacePrompt(text: run.prompt)
                if let preview = run.replyPreview, !preview.isEmpty {
                    Text(preview).textSelection(.enabled)
                }
                DisclosureGroup(isExpanded: Binding(get: { expandedRuns.contains(run.id) }, set: { open in
                    if open { expandedRuns.insert(run.id) }
                    else { expandedRuns.remove(run.id) }
                })) {
                    if expandedRuns.contains(run.id) {
                        WorkspaceRun(model: model, id: run.id, thread: run.taskId, initial: run,
                                     earlierReply: run.replyPreview ?? "", onReplacement: didSend)
                    }
                } label: {
                    Text("运行详情").font(.footnote)
                }
            }
            if let latest {
                WorkspaceRun(model: model, id: latest.id, thread: latest.taskId, initial: latest,
                             onReplacement: didSend)
                    .id(latest.id)
            }
            Color.clear.frame(height: 1).id("latest-message")
        }
        .frame(maxWidth: 660, alignment: .leading)
        .padding(16)
        .frame(maxWidth: .infinity)
    }

    private var validTitle: Bool {
        let characters = newTitle.trimmed.unicodeScalars
        return (1...96).contains(characters.count) && !characters.contains { $0.properties.generalCategory == .control }
    }

    private func didSend(_ run: SharedRun) {
        submitted = run
        sent += 1
        history.loaded = false
        refreshId += 1
    }

    private func loadEarlier(_ before: String) async {
        guard let id, !paging else { return }
        paging = true
        defer { paging = false }
        do {
            let page = try await model.client.get("v1/tasks/\(id)?before=\(before)", as: RunPageData.self)
            guard watching else { return }
            earlier += page.runs
            earlierPage = page
            connectionError = nil
        } catch {
            connectionError = error.localizedDescription
        }
    }

    private func changeTask(_ change: TaskChange) {
        guard let id, !saving else { return }
        saving = true
        Task {
            defer { saving = false }
            do {
                taskOverride = try await model.client.editTask(id, change: change)
                history.loaded = false
                refreshId += 1
            } catch {
                model.error = error.localizedDescription
            }
        }
    }
}

private struct WorkspacePrompt: View {
    let text: String

    var body: some View {
        Text(text)
            .foregroundStyle(.primary)
            .textSelection(.enabled)
            .padding(.horizontal, 15)
            .padding(.vertical, 11)
            .background(WorkspaceAppearance.bubbleBg, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .strokeBorder(WorkspaceAppearance.hairline, lineWidth: 0.75)
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.leading, 32)
    }
}

@MainActor private final class ReplySpeech: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    @Published private(set) var activeRun: String?
    private var current: ObjectIdentifier?
    private lazy var synthesizer: AVSpeechSynthesizer = {
        let speech = AVSpeechSynthesizer()
        speech.usesApplicationAudioSession = false
        speech.delegate = self
        return speech
    }()

    func toggle(_ reply: String, run: String) {
        if activeRun == run {
            stop()
            return
        }
        let parsed = try? AttributedString(markdown: reply,
                                           options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))
        let text = (parsed.map { String($0.characters) } ?? reply)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        stop()
        let utterance = AVSpeechUtterance(string: text)
        if let language = NLLanguageRecognizer.dominantLanguage(for: String(text.prefix(1024))) {
            let locale = switch language.rawValue {
            case "zh-Hans": "zh-CN"
            case "zh-Hant": "zh-TW"
            default: language.rawValue
            }
            utterance.voice = AVSpeechSynthesisVoice(language: locale)
        }
        current = ObjectIdentifier(utterance)
        activeRun = run
        synthesizer.speak(utterance)
    }

    func stop(run: String? = nil) {
        guard let activeRun, run == nil || run == activeRun else { return }
        current = nil
        self.activeRun = nil
        synthesizer.stopSpeaking(at: .immediate)
    }

    private func finish(_ token: ObjectIdentifier) {
        guard current == token else { return }
        current = nil
        activeRun = nil
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        let token = ObjectIdentifier(utterance)
        Task { @MainActor [weak self] in self?.finish(token) }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        let token = ObjectIdentifier(utterance)
        Task { @MainActor [weak self] in self?.finish(token) }
    }
}

private enum RunPreview {
    case artifact(UInt32, name: String, format: String)
    case image(Int, name: String)
    case document(Int, name: String, format: String)

    var id: String {
        switch self {
        case .artifact(let number, _, _): "artifact-\(number)"
        case .image(let number, _): "image-\(number)"
        case .document(let number, _, _): "document-\(number)"
        }
    }
}

struct WorkspaceTable: Decodable, Identifiable, Sendable {
    let title: String
    let columns: [String]
    let rows: [[Cell]]
    var id: String { title }

    struct Cell: Decodable, Sendable {
        let text: String

        init(from decoder: Decoder) throws {
            let value = try decoder.singleValueContainer()
            if value.decodeNil() { text = "" }
            else if let string = try? value.decode(String.self) { text = string }
            else if let flag = try? value.decode(Bool.self) { text = flag ? "是" : "否" }
            else if let integer = try? value.decode(Int64.self) { text = String(integer) }
            else if let integer = try? value.decode(UInt64.self) { text = String(integer) }
            else if let decimal = try? value.decode(Decimal.self) { text = NSDecimalNumber(decimal: decimal).stringValue }
            else { text = String(try value.decode(Double.self)) }
        }
    }
}

private struct WorkspaceInlineTableCard: View {
    let table: WorkspaceTable
    let onExpand: () -> Void
    @State private var copied = false

    private var markdown: String {
        guard !table.columns.isEmpty else { return "" }
        var lines = [
            "| " + table.columns.joined(separator: " | ") + " |",
            "| " + table.columns.map { _ in "---" }.joined(separator: " | ") + " |"
        ]
        for row in table.rows {
            lines.append("| " + row.map { $0.text.isEmpty ? "—" : $0.text }.joined(separator: " | ") + " |")
        }
        return lines.joined(separator: "\n")
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(table.title.isEmpty ? "表格" : table.title)
                    .font(.caption.weight(.medium))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                Spacer(minLength: 4)
                Button {
                    UIPasteboard.general.string = markdown
                    copied = true
                    Task {
                        try? await Task.sleep(for: .seconds(1.5))
                        copied = false
                    }
                } label: {
                    Image(systemName: copied ? "checkmark" : "doc.on.doc")
                        .font(.caption)
                        .foregroundStyle(copied ? WorkspaceAppearance.accent : .secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("复制表格")
                Button(action: onExpand) {
                    Image(systemName: "arrow.up.left.and.arrow.down.right")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("全屏查看表格")
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(WorkspaceAppearance.surfaceAlt)

            Divider()

            ScrollView(.horizontal, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 0) {
                        ForEach(table.columns.indices, id: \.self) { col in
                            if col > 0 { Divider() }
                            Text(verbatim: table.columns[col])
                                .font(.caption.weight(.medium))
                                .foregroundStyle(.secondary)
                                .frame(minWidth: 96, alignment: .leading)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 9)
                        }
                    }
                    let previewRows = Array(table.rows.prefix(8))
                    ForEach(previewRows.indices, id: \.self) { rowIndex in
                        Divider()
                        let row = previewRows[rowIndex]
                        HStack(spacing: 0) {
                            ForEach(table.columns.indices, id: \.self) { col in
                                if col > 0 { Divider() }
                                let cell = col < row.count ? row[col].text : ""
                                Text(verbatim: cell.isEmpty ? "—" : cell)
                                    .font(.footnote.monospacedDigit())
                                    .foregroundStyle(.primary)
                                    .frame(minWidth: 96, alignment: .leading)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 9)
                            }
                        }
                    }
                }
            }

            if table.rows.count > 8 {
                Divider()
                Button(action: onExpand) {
                    Text("查看全部 \(table.rows.count) 行")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(WorkspaceAppearance.accent)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                }
                .buttonStyle(.plain)
            }
        }
        .background(WorkspaceAppearance.surface)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(WorkspaceAppearance.hairline, lineWidth: 1)
        }
    }
}

private struct WorkspaceTablePreview: View {
    let table: WorkspaceTable
    @Environment(\.dismiss) private var dismiss
    @State private var filter = ""

    var body: some View {
        let needle = filter.trimmingCharacters(in: .whitespacesAndNewlines)
        let matches = table.rows.indices.filter { index in
            let row = table.rows[index]
            return row.count == table.columns.count && (needle.isEmpty || row.contains {
                $0.text.localizedCaseInsensitiveContains(needle)
            })
        }
        NavigationStack {
            List {
                if matches.isEmpty { Text("没有匹配行。").foregroundStyle(.secondary) }
                ForEach(matches, id: \.self) { index in
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(table.columns.indices, id: \.self) { column in
                            let value = table.rows[index][column].text
                            LabeledContent {
                                Text(verbatim: value.isEmpty ? "—" : value).textSelection(.enabled)
                            } label: {
                                Text(verbatim: table.columns[column])
                            }
                        }
                    }
                }
            }
            .navigationTitle(table.title)
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $filter, prompt: "搜索单元格")
            .toolbar { Button("完成") { dismiss() } }
        }
    }
}

private struct SharedProjectPreview: Identifiable {
    let address: URL
    let name: String
    var id: URL { address }
}

private struct SharedProjectBrowser: UIViewRepresentable {
    let address: URL

    func makeCoordinator() -> Coordinator { Coordinator(address: address) }

    func makeUIView(context: Context) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = context.coordinator
        view.load(URLRequest(url: address))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        let address: URL

        init(address: URL) { self.address = address }

        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            let url = action.request.url
            let sameOrigin = url?.scheme == address.scheme && url?.host == address.host && url?.port == address.port
            decisionHandler(sameOrigin ? .allow : .cancel)
        }
    }
}

private struct WorkspaceRunDiagnostics: View {
    let client: WorkspaceClient
    let id: String
    @Environment(\.dismiss) private var dismiss
    @State private var report: Report?
    @State private var error: String?
    @State private var filter = Filter()

    private struct Filter: Equatable {
        var failuresOnly = false
        var before: Int?
        var attempt = 0
    }

    private struct Report: Decodable, Sendable {
        struct Counts: Decodable, Sendable {
            let modelAttempts: Int
            let modelWithoutHttp: Int
            let modelHttpErrors: Int
            let toolEvents: Int
            let toolErrors: Int
        }

        struct Checkpoint: Decodable, Sendable {
            let reportedTokens: UInt64?
        }

        struct Step: Decodable, Sendable, Identifiable {
            let number: Int
            let kind: String
            let provider: String?
            let model: String?
            let httpStatus: Int?
            let latencyMs: Int?
            let failure: String?
            let title: String?
            let ok: Bool?
            var id: Int { number }

            var failureLabel: String? {
                switch failure {
                case "context_too_long": "上下文超长"
                case "quota_exhausted": "额度耗尽"
                case "rate_limited": "上游请求受限"
                case "authentication": "凭据或访问权限异常"
                case "timeout": "上游超时"
                case "connection_failed": "连接失败"
                case "unavailable": "上游服务异常"
                default: nil
                }
            }
        }

        struct HomeRoute: Decodable, Sendable {
            let alias: String
            let issues: [Issue]
            let locations: [String?]?

            struct Issue: Decodable, Sendable, Identifiable {
                struct Circuit: Decodable, Sendable {
                    let state: String
                    let retryAfterMs: Int
                    let probing: Bool?
                }

                let position: Int
                let paused: Bool?
                let credentialsUnavailable: Bool
                let backoffMs: Int?
                let circuitBreaker: Circuit?
                var id: Int { position }

                var summary: String {
                    var parts: [String] = []
                    if paused == true { parts.append("维护暂停") }
                    if credentialsUnavailable { parts.append("凭据不可用") }
                    if let backoffMs, backoffMs > 0 {
                        parts.append("退避约 \(seconds(backoffMs)) 秒")
                    }
                    if let circuitBreaker {
                        switch circuitBreaker.state {
                        case "open": parts.append("熔断约 \(seconds(circuitBreaker.retryAfterMs)) 秒")
                        case "half_open":
                            parts.append(circuitBreaker.probing == true ? "恢复探测中" : "等待恢复探测")
                        default: break
                        }
                    }
                    return parts.joined(separator: " · ")
                }

                private func seconds(_ milliseconds: Int) -> Int {
                    1 + (max(1, milliseconds) - 1) / 1000
                }
            }
        }

        let counts: Counts
        let checkpoint: Checkpoint?
        let steps: [Step]
        let homeRoute: HomeRoute?
        let omittedSteps: Int
        let nextBefore: Int?
        let failuresOnly: Bool?
    }

    var body: some View {
        NavigationStack {
            List {
                if let report {
                    Section {
                        LabeledContent("模型请求", value: report.counts.modelAttempts.formatted())
                        LabeledContent("未收到响应", value: report.counts.modelWithoutHttp.formatted())
                        LabeledContent("HTTP 异常", value: report.counts.modelHttpErrors.formatted())
                        LabeledContent("工具记录", value: report.counts.toolEvents.formatted())
                        LabeledContent("工具失败", value: report.counts.toolErrors.formatted())
                        if let tokens = report.checkpoint?.reportedTokens {
                            LabeledContent("已上报 Token", value: tokens.formatted())
                        }
                    }
                    if let route = report.homeRoute {
                        let locations = route.locations ?? []
                        Section("家庭节点当前路由 · \(route.alias)") {
                            ForEach(locations.indices, id: \.self) { index in
                                if let location = locations[index], location == "local" || location == "cloud" {
                                    LabeledContent(index == 0 ? "主用" : "上游顺位 \(index + 1)",
                                                   value: location == "local" ? "本地推理" : "云端推理")
                                }
                            }
                            ForEach(route.issues) { issue in
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(issue.position == 1 ? "主用" : "上游顺位 \(issue.position)")
                                    Text(issue.summary).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                    Section(filter.before == nil ? "最近步骤" : "更早的步骤") {
                        if report.failuresOnly != nil {
                            Button(filter.failuresOnly ? "显示全部" : "只看失败") {
                                filter = Filter(failuresOnly: !filter.failuresOnly)
                            }
                        }
                        if filter.before != nil {
                            Button("回到最新") { filter.before = nil }
                        }
                        if report.steps.isEmpty {
                            Text(filter.failuresOnly ? "没有失败步骤" : "没有模型或工具记录").foregroundStyle(.secondary)
                        } else {
                            if report.omittedSteps > 0 {
                                Text("另有 \(report.omittedSteps) 条较早记录").foregroundStyle(.secondary)
                            }
                            ForEach(report.steps) { step in
                                if step.kind == "model_route" {
                                    VStack(alignment: .leading, spacing: 4) {
                                        LabeledContent(
                                            "\(step.number). \(step.provider ?? "模型") · \(step.model ?? "")",
                                            value: step.httpStatus.map { "HTTP \($0)" } ?? "未收到响应"
                                        )
                                        if let latency = step.latencyMs {
                                            Text("响应头 · \(latency) ms").font(.caption).foregroundStyle(.secondary)
                                        }
                                        if let failure = step.failureLabel {
                                            Text(failure).font(.caption).foregroundStyle(.secondary)
                                        }
                                    }
                                } else {
                                    LabeledContent("\(step.number). \(step.title ?? "工具")", value: step.ok == true ? "完成" : "失败")
                                }
                            }
                        }
                        if let before = report.nextBefore {
                            Button("更早的步骤") { filter.before = before }
                        }
                    }
                } else if let error {
                    Text(error).foregroundStyle(.secondary)
                    Button("重试") { filter.attempt += 1 }
                } else {
                    ProgressView("正在读取诊断")
                }
            }
            .navigationTitle("运行诊断")
            .refreshable { await MainActor.run { filter.attempt += 1 } }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("关闭") { dismiss() } } }
        }
        .task(id: filter) {
            let request = filter
            let cursor = request.before.map { "&before=\($0)" } ?? ""
            let path = "v1/runs/\(id)/diagnostics?failures_only=\(request.failuresOnly)\(cursor)"
            report = nil
            error = nil
            do {
                let page = try await client.get(path, as: Report.self)
                if !Task.isCancelled && filter == request { report = page }
            } catch {
                if !Task.isCancelled && filter == request { self.error = error.localizedDescription }
            }
        }
    }
}

@MainActor private struct WorkspaceRun: View {
    @ObservedObject var model: WorkspaceModel
    @ObservedObject private var speech: ReplySpeech
    let id: String
    let thread: String?
    let earlierReply: String?
    let onReplacement: ((SharedRun) -> Void)?
    @Environment(\.scenePhase) var phase
    @State private var run: SharedRun?
    @State private var answer = ""
    @State private var choices: Set<String> = []
    @State private var form: [String: String] = [:]
    @State private var requestedPreview: RunPreview?
    @State private var artifactPreview: URL?
    @State private var projectPreview: SharedProjectPreview?
    @State private var openingProject = false
    @State private var tablePreview: WorkspaceTable?
    @State private var previewError: String?
    @State private var remember: MemoryReply?
    @State private var savedMemory: WorkflowMemory?
    @State private var savingKnowledge = false
    @State private var knowledgeError: String?
    @State private var loadingTargets = false
    @State private var targets: HandoffTargets?
    @State private var showingDiagnostics = false
    @State private var branchKey = UUID().uuidString

    private struct HandoffTargets {
        let run: SharedRun
        let devices: [RegisteredWorkers.Device]

        var includesHome: Bool { run.status == "running" && run.executor?.deviceId != "home" }
    }

    init(model: WorkspaceModel, id: String, thread: String? = nil, initial: SharedRun? = nil,
         earlierReply: String? = nil,
         onReplacement: ((SharedRun) -> Void)? = nil) {
        self.model = model
        _speech = ObservedObject(wrappedValue: model.replySpeech)
        self.id = id
        self.thread = thread
        self.earlierReply = earlierReply
        self.onReplacement = onReplacement
        _run = State(initialValue: initial)
    }

    private var visible: Bool {
        if let thread, case let .task(selected, _)? = model.path.last { return thread == selected }
        return model.path.last == .run(id)
    }

    private func attachmentPreview(_ index: Int, in run: SharedRun) -> RunPreview? {
        guard let files = run.attachments, files.indices.contains(index) else { return nil }
        let number = index + 1
        if run.imageAttachments?.contains(number) == true {
            return .image(number, name: files[index])
        }
        if let document = run.documentAttachments?.first(where: { $0.number == number }) {
            return .document(number, name: files[index], format: document.format)
        }
        return nil
    }

    private func attachmentPreviewButton(_ preview: RunPreview) -> some View {
        let (name, icon) = switch preview {
        case .image(_, let name): (name, "photo")
        case .document(_, let name, _), .artifact(_, let name, _): (name, "doc")
        }
        return Button {
            previewError = nil
            requestedPreview = preview
        } label: {
            Label(name, systemImage: icon)
                .frame(minHeight: 44, alignment: .leading)
        }
        .accessibilityLabel("预览 \(name)")
        .disabled(requestedPreview != nil)
    }

    var body: some View {
        Group {
            if thread != nil {
                VStack(alignment: .leading, spacing: 8) { sections }
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                List { sections }
                    .navigationTitle("任务")
                    .navigationBarTitleDisplayMode(.inline)
            }
        }
        .confirmationDialog("交给设备", isPresented: Binding(get: { targets != nil }, set: { shown in
            if !shown { targets = nil }
        }), titleVisibility: .visible, presenting: targets) { selection in
            if selection.includesHome {
                action("家庭节点", route: "handoff", body: selection.run.handoffBody(to: "home"))
            }
            ForEach(selection.devices, id: \.id) { device in
                action(device.name, route: "handoff", body: selection.run.handoffBody(to: device.id))
            }
            Button("取消", role: .cancel) {}
        } message: { selection in
            if selection.devices.isEmpty && !selection.includesHome { Text("暂无符合本次任务要求的执行设备。") }
        }
        .onChange(of: phase) { _, phase in
            if phase != .active { targets = nil }
        }
        .sheet(item: $tablePreview) { table in WorkspaceTablePreview(table: table) }
        .sheet(isPresented: $showingDiagnostics) {
            WorkspaceRunDiagnostics(client: model.client, id: id)
        }
        .sheet(item: $projectPreview) { project in
            NavigationStack {
                SharedProjectBrowser(address: project.address)
                    .navigationTitle(project.name)
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("关闭") { projectPreview = nil }
                        }
                    }
            }
            .onDisappear { Task { await model.client.closeProject(project.address) } }
        }
        .sheet(item: $remember, onDismiss: {
            if let savedMemory, visible { model.path.append(.memory(savedMemory)) }
            savedMemory = nil
        }) { reply in
            MemoryLinePicker(client: model.client, reply: reply) { note in
                guard remember?.id == reply.id else { return }
                savedMemory = note
                remember = nil
            }
        }
        .modifier(WorkspaceFilePreview(file: $artifactPreview))
        .onDisappear { speech.stop(run: id) }
        .onChange(of: visible) { _, shown in
            if !shown { speech.stop(run: id) }
        }
        .onChange(of: run?.question?.id) { _, _ in
            answer = ""
            choices = []
            form = [:]
        }
        .onChange(of: artifactPreview) { previous, _ in
            if let previous {
                try? FileManager.default.removeItem(at: previous.deletingLastPathComponent())
            }
        }
        .task(id: requestedPreview?.id) {
            guard let preview = requestedPreview else { return }
            defer { requestedPreview = nil }
            do {
                let file: URL
                switch preview {
                case .artifact(let number, let name, let format):
                    file = try await model.client.artifactPreview(id, number: number, name: name, format: format)
                case .image(let number, let name):
                    let citation = WorkspaceCitation(reference: "mocon-attachment:\(number)/1", citingRun: id)
                    file = try await model.client.sourcePreview(citation, name: name, format: "image")
                case .document(let number, let name, let format):
                    let citation = WorkspaceCitation(reference: "mocon-attachment:\(number)/1", citingRun: id)
                    file = try await model.client.sourcePreview(citation, name: name, format: format)
                }
                if Task.isCancelled {
                    try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
                } else {
                    artifactPreview = file
                }
            } catch {
                if !Task.isCancelled { previewError = error.localizedDescription }
            }
        }
        .task(id: phase == .active && visible) {
            guard phase == .active, visible else { return }
            while !Task.isCancelled {
                do {
                    let next = try await model.client.get("v1/runs/\(id)", as: SharedRun.self)
                    if !Task.isCancelled && next.revision >= (run?.revision ?? 0) {
                        run = next
                        if visible && earlierReply == nil && thread != nil {
                            model.readCompletedReply(next)
                        }
                    }
                    if earlierReply != nil && next.status == "complete" { return }
                } catch {
                    if !Task.isCancelled { model.error = error.localizedDescription }
                }
                try? await Task.sleep(for: .seconds(2))
            }
        }
    }

    @ViewBuilder private func toolActivity(_ activity: SharedRun.Activity, in run: SharedRun) -> some View {
        if let tool = activity.kind.tool {
            DisclosureGroup {
                let attachment = tool.ok ? (tool.preview?.image ?? activity.attachmentRead) : nil
                let preview = attachment.flatMap { attachmentPreview($0, in: run) }
                if let preview {
                    attachmentPreviewButton(preview)
                }
                let artifact = tool.preview?.artifact.flatMap { number in
                    run.artifacts.flatMap { $0.indices.contains(number) ? $0[number].name : nil }
                }
                if let excerpt = tool.preview?.text ?? tool.preview?.webSnapshot?.text ?? artifact {
                    Text(excerpt).font(.callout).textSelection(.enabled)
                } else if preview == nil {
                    Text(tool.ok ? "工具已完成" : "工具执行失败").font(.callout)
                }
            } label: {
                Text(tool.title + (tool.ok ? "" : " · 失败")).font(.footnote)
                    .frame(minHeight: 44, alignment: .leading)
            }
        }
    }

    @ViewBuilder private var sections: some View {
        if let run {
            Section {
                if earlierReply == nil {
                    if thread != nil { WorkspacePrompt(text: run.prompt) }
                    else { Text(run.prompt).font(.headline).textSelection(.enabled) }
                }
                Text(run.statusText).font(.caption).foregroundStyle(.secondary)
                if run.status == "running", let step = run.pendingStep,
                   run.imageGeneration == true || run.videoGeneration == true {
                    ProgressView(step)
                }
                if let executor = run.executor {
                    if executor.deviceId == model.identity?.deviceId {
                        Label("本机执行", systemImage: "iphone")
                    } else {
                        Label(executor.deviceId == "home" ? "家庭节点执行" : "配对设备执行", systemImage: "desktopcomputer")
                    }
                }
                if let files = run.attachments, !files.isEmpty {
                    ForEach(files.indices, id: \.self) { index in
                        if let preview = attachmentPreview(index, in: run) {
                            attachmentPreviewButton(preview)
                        } else {
                            Label(files[index], systemImage: "paperclip")
                        }
                    }
                }
                if requestedPreview != nil { ProgressView("正在读取预览") }
                if let previewError { Text(previewError).foregroundStyle(.secondary) }
                if let error = run.error { Text(error).foregroundStyle(.red) }
                if thread == nil && run.diagnosticsAvailable == true {
                    Button("运行诊断") { showingDiagnostics = true }
                }
                if thread == nil, run.workflowRunHistory == true, let workflow = run.workflow {
                    let title = model.capabilities?.workflows?.first(where: { $0.id == workflow })?.title ?? workflow
                    NavigationLink("工作流运行历史", value: Destination.workflowHistory(workflow, title))
                }
            }
            if let activities = run.activities {
                ForEach(run.toolGroups, id: \.first) { group in
                    if group.count > 1 {
                        DisclosureGroup {
                            ForEach(group, id: \.self) { index in
                                toolActivity(activities[index], in: run)
                            }
                        } label: {
                            Text("读取了 \(group.count) 项资料").font(.footnote)
                                .frame(minHeight: 44, alignment: .leading)
                        }
                    } else if let index = group.first {
                        toolActivity(activities[index], in: run)
                    }
                }
            }
            Section {
                if let reply = run.reply, !reply.isEmpty {
                    if reply != earlierReply {
                        Text(replyText(reply))
                            .textSelection(.enabled)
                            .environment(\.openURL, OpenURLAction { url in
                                guard let reference = WorkspaceCitation.link(url) else {
                                    return isWebLink(url) ? .systemAction : .discarded
                                }
                                model.path.append(.source(WorkspaceCitation(reference: reference, citingRun: id)))
                                return .handled
                            })
                    }
                    let rememberAvailable = model.capabilities?.pairedWorkflowMemory == true && run.memoryAvailable == true
                    let knowledgeAvailable = model.capabilities?.pairedKnowledgePages == true && run.knowledgeAvailable == true
                    HStack {
                        Spacer()
                        let speaking = speech.activeRun == run.id
                        Button {
                            speech.toggle(reply, run: run.id)
                        } label: {
                            Label(speaking ? "停止朗读" : "朗读回复",
                                  systemImage: speaking ? "stop.fill" : "speaker.wave.2")
                                .labelStyle(.iconOnly)
                                .frame(minWidth: 44, minHeight: 44)
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel(speaking ? "停止朗读" : "朗读回复")
                        if rememberAvailable {
                            Button {
                                remember = MemoryReply(run: run.id, text: reply)
                            } label: {
                                Label("保存为工作流记忆", systemImage: "bookmark")
                                    .labelStyle(.iconOnly)
                                    .frame(minWidth: 44, minHeight: 44)
                            }
                            .buttonStyle(.borderless)
                            .accessibilityLabel("保存为工作流记忆")
                        }
                        if knowledgeAvailable {
                            if savingKnowledge {
                                ProgressView().accessibilityLabel("正在保存知识页")
                                    .frame(minWidth: 44, minHeight: 44)
                            } else {
                                Button {
                                    Task { await saveKnowledge() }
                                } label: {
                                    Label("保存为知识页", systemImage: "doc.badge.plus")
                                        .labelStyle(.iconOnly)
                                        .frame(minWidth: 44, minHeight: 44)
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("保存为知识页")
                            }
                        }
                    }
                    if let knowledgeError { Text(knowledgeError).foregroundStyle(.secondary) }
                }
                if let draft = run.draft, !draft.isEmpty { Text(draft).foregroundStyle(.secondary) }
            }
            let complete = run.status == "complete" && run.persistencePending != true
            let canOpenProject = complete && !model.personal
            let canShowText = complete || run.artifactReview == true || model.personal
            if let artifacts = run.artifacts,
               artifacts.contains(where: { $0.previewFormat != nil || $0.codeOutput != nil || $0.table != nil
                   || (canOpenProject && $0.sharedProject == true)
                   || (canShowText && $0.content?.isEmpty == false) }) {
                Section("产物") {
                    ForEach(artifacts.indices, id: \.self) { index in
                        let artifact = artifacts[index]
                        if let table = artifact.table {
                            WorkspaceInlineTableCard(table: table) { tablePreview = table }
                        } else if canOpenProject && artifact.sharedProject == true, let number = UInt32(exactly: index + 1) {
                            Button {
                                openingProject = true
                                previewError = nil
                                Task {
                                    defer { openingProject = false }
                                    do {
                                        let address = try await model.client.openProject(id, number: number)
                                        if visible {
                                            projectPreview = SharedProjectPreview(address: address, name: artifact.name)
                                        } else {
                                            await model.client.closeProject(address)
                                        }
                                    } catch {
                                        if visible { previewError = error.localizedDescription }
                                    }
                                }
                            } label: {
                                Label("打开项目 · \(artifact.name)", systemImage: "globe")
                            }.disabled(openingProject)
                        } else if let content = artifact.codeOutput {
                            DisclosureGroup(artifact.name) {
                                ScrollView(.horizontal) {
                                    Text(verbatim: content)
                                        .font(.system(.footnote, design: .monospaced))
                                        .textSelection(.enabled)
                                }
                            }
                        } else if let format = artifact.previewFormat, let number = UInt32(exactly: index + 1) {
                            Button {
                                previewError = nil
                                requestedPreview = .artifact(number, name: artifact.name, format: format)
                            } label: {
                                Label(artifact.name, systemImage: format == "mp4" ? "play.circle" : "doc")
                            }.disabled(requestedPreview != nil)
                        } else if canShowText, let content = artifact.content, !content.isEmpty {
                            let number = index + 1
                            let pending = run.question?.reviewArtifacts?.contains(number) == true
                            let approved = run.approvedArtifacts?.contains(number) == true
                            let label = pending ? "待审阅 · " : (approved ? "已确认 · " : "")
                            DisclosureGroup(label + artifact.name) {
                                Text(verbatim: content).textSelection(.enabled)
                            }
                        }
                    }
                }
            }
            if let question = run.question { questionView(question) }
            if let request = run.photoRequest {
                WorkspacePhoto(request: request, client: model.client) { updated in
                    if updated.revision >= (self.run?.revision ?? 0) { self.run = updated }
                }
                .id(request.id)
            } else {
                Section {
                    let paused = ["stopped", "interrupted", "failed"].contains(run.status)
                    let running = run.status == "running"
                    let generation = run.imageGeneration == true || run.videoGeneration == true
                    if (paused || running) && !generation && !model.personal {
                        if run.executor?.deviceId != model.identity?.deviceId {
                            Button("在本机接管") {
                                Task { if let updated = await model.takeover(run) { self.run = updated } }
                            }.disabled(model.activity != nil || model.retry != nil)
                            if !model.hasModel, let hint = SystemModel.unavailableHint {
                                Text(hint).font(.footnote)
                            }
                        }
                        Button {
                            Task { await chooseExecutor(run) }
                        } label: {
                            if loadingTargets { ProgressView("正在查找可接管的设备") }
                            else { Text("交给设备") }
                        }.disabled(loadingTargets || model.activity != nil || model.retry != nil)
                    }
                    if paused && (!generation || run.imageResume == true || run.videoResume == true) {
                        action(model.personal ? "在本机继续" : "在家庭节点继续", route: "resume")
                    }
                    if run.retryAvailable == true {
                        action(generation ? "重新生成" : "重新运行", route: "retry", navigate: true)
                    }
                    if run.regenerateAvailable == true {
                        action("重新回答", route: "regenerate", navigate: true)
                    }
                    if run.replySelectAvailable == true {
                        action("用此答复继续", route: "select_reply")
                    }
                    if run.replySelected == true {
                        Text("用于续问").font(.footnote).foregroundStyle(.secondary)
                    }
                    if run.branchAvailable == true {
                        Button("编辑为新任务") {
                            Task {
                                if await model.branch(run.id, key: branchKey) { branchKey = UUID().uuidString }
                            }
                        }
                        .disabled(model.activity != nil || model.retry != nil)
                    }
                    if running { action("停止", route: "cancel") }
                    if run.status == "queued" { action("取消排队", route: "cancel") }
                }
            }
        } else {
            ProgressView("正在读取运行")
        }
    }

    private func chooseExecutor(_ observed: SharedRun) async {
        guard !loadingTargets, phase == .active, let identity = model.identity else { return }
        loadingTargets = true
        defer { loadingTargets = false }
        do {
            let online = try await model.client.get("v1/workers", as: RegisteredWorkers.self)
            guard phase == .active, visible, model.identity?.deviceId == identity.deviceId else { return }
            let needsVision = !(observed.imageAttachments ?? []).isEmpty
            let choices = online.workers.compactMap { worker -> RegisteredWorkers.Device? in
                guard worker.device.id != identity.deviceId,
                      worker.device.id != observed.executor?.deviceId,
                      let vision = worker.models[observed.model],
                      vision || !needsVision else { return nil }
                if let workflow = observed.workflow, worker.workflows[workflow] == nil { return nil }
                return worker.device
            }
            // ponytail: keep the observed execution ID or revision, so the server can fence a stale choice.
            targets = HandoffTargets(run: observed, devices: choices)
        } catch {
            if phase == .active && visible { model.error = error.localizedDescription }
        }
    }

    private func saveKnowledge() async {
        guard !savingKnowledge else { return }
        savingKnowledge = true
        knowledgeError = nil
        defer { savingKnowledge = false }
        do {
            let page = try await model.client.saveKnowledge(run: id)
            if visible { model.path.append(.knowledgePage(page.page.id)) }
        } catch {
            knowledgeError = error.localizedDescription
        }
    }

    private func replyText(_ reply: String) -> AttributedString {
        // ponytail: use the system inline parser to keep paragraph breaks and citation labels.
        guard reply.contains("mocon-"),
              let parsed = try? AttributedString(markdown: reply,
                                                   options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)),
              parsed.runs.contains(where: { $0.link.flatMap(WorkspaceCitation.link) != nil }) else {
            return AttributedString(reply)
        }
        var text = AttributedString()
        for run in parsed.runs {
            var span = AttributedString(parsed[run.range])
            if let link = run.link, WorkspaceCitation.link(link) == nil, !isWebLink(link) { span.link = nil }
            text.append(span)
        }
        return text
    }

    private func isWebLink(_ url: URL) -> Bool {
        url.host != nil && (url.scheme == "https" || url.scheme == "http")
    }

    private func action(_ label: String, route: String, body: [String: Any] = [:], navigate: Bool = false) -> some View {
        Button(label) {
            Task {
                if let updated = await model.mutate("v1/runs/\(id)/\(route)", body: body,
                                                    navigate: navigate && onReplacement == nil,
                                                    onSuccess: navigate ? onReplacement : nil), !navigate,
                   updated.revision >= (run?.revision ?? 0) { run = updated }
            }
        }
        .disabled(model.activity != nil || model.retry != nil)
    }

    @ViewBuilder private func questionView(_ question: SharedRun.Question) -> some View {
        Section("等待补充") {
            Text(question.text)
            if let fields = question.fields, !fields.isEmpty {
                ForEach(fields) { field in formField(field) }
                let values = formValues(fields)
                action("提交表单", route: "answer",
                       body: ["id": question.id, "answer": ["fields": values ?? [:]]])
                    .disabled(values == nil)
            } else if (question.plan?.isEmpty == false) || (question.reviewArtifacts?.isEmpty == false) {
                let plan = question.plan ?? []
                ForEach(plan.indices, id: \.self) { Text(plan[$0]) }
                action(plan.isEmpty ? "确认交付" : "确认计划", route: "answer",
                       body: ["id": question.id, "answer": ["action": "approve"]])
                TextField("修改意见", text: $answer, axis: .vertical)
                action("提交修改意见", route: "answer",
                       body: ["id": question.id, "answer": ["action": "revise", "feedback": answer.trimmed]])
                    .disabled(!answer.canSend)
            } else if let options = question.options, !options.isEmpty {
                if question.multiSelect == true {
                    ForEach(options, id: \.self) { option in
                        Toggle(option, isOn: Binding(get: { choices.contains(option) }, set: {
                            if $0 { choices.insert(option) } else { choices.remove(option) }
                        }))
                    }
                    action("提交选项", route: "answer",
                           body: ["id": question.id, "answer": options.filter { choices.contains($0) }])
                        .disabled(choices.isEmpty)
                } else {
                    ForEach(options, id: \.self) { option in
                        action(option, route: "answer", body: ["id": question.id, "answer": option])
                    }
                }
            } else {
                TextField("补充信息", text: $answer, axis: .vertical)
                action("发送补充", route: "answer", body: ["id": question.id, "answer": answer.trimmed])
                    .disabled(!answer.canSend)
            }
        }
    }

    @ViewBuilder private func formField(_ field: SharedRun.Question.Field) -> some View {
        let input = Binding(get: { form[field.id, default: ""] }, set: { form[field.id] = $0 })
        switch field.kind {
        case "select", "boolean":
            Picker(field.title, selection: input) {
                Text("请选择").tag("")
                if field.kind == "boolean" {
                    Text("是").tag("true")
                    Text("否").tag("false")
                } else {
                    ForEach(field.options ?? [], id: \.self) { Text($0).tag($0) }
                }
            }
        default:
            VStack(alignment: .leading, spacing: 4) {
                Text(field.title).accessibilityHidden(true)
                TextField(field.kind == "integer" ? "输入整数" : "输入文字", text: input)
                    .accessibilityLabel(field.title)
                    .keyboardType(field.kind == "integer" ? .numbersAndPunctuation : .default)
                let value = input.wrappedValue.trimmed
                if field.kind == "integer" && !value.isEmpty && Int64(value) == nil {
                    Text("请输入有效整数").font(.footnote).foregroundStyle(.red)
                } else if field.kind == "text" && value.utf8.count > 512 {
                    Text("最多 512 字节").font(.footnote).foregroundStyle(.red)
                }
            }
        }
    }

    private func formValues(_ fields: [SharedRun.Question.Field]) -> [String: Any]? {
        var result: [String: Any] = [:]
        for field in fields {
            let value = form[field.id, default: ""].trimmed
            if value.isEmpty {
                if field.required == true { return nil }
                continue
            }
            switch field.kind {
            case "integer":
                guard let integer = Int64(value) else { return nil }
                result[field.id] = integer
            case "boolean":
                result[field.id] = value == "true"
            case "select":
                result[field.id] = value
            case "text":
                guard value.utf8.count <= 512 else { return nil }
                result[field.id] = value
            default: return nil
            }
        }
        return result
    }
}

private extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
    var canSend: Bool { (1...16 * 1024).contains(trimmed.utf8.count) }
}
