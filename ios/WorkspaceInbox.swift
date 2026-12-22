import Foundation
import SwiftUI
import UIKit
import UserNotifications

@MainActor final class WorkspacePush: NSObject, UIApplicationDelegate, ObservableObject, UNUserNotificationCenterDelegate {
    @Published var token: String?
    @Published var openInbox = false
    @Published var status: String?
    @Published var changing = false

    static var supported: Bool {
        #if MOCON_APNS
        true
        #else
        false
        #endif
    }

    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        if Self.supported { UNUserNotificationCenter.current().delegate = self }
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        token = deviceToken.map { String(format: "%02x", $0) }.joined()
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        status = "无法向 Apple 注册通知。\(error.localizedDescription)"
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        guard response.notification.request.content.userInfo["mocon_inbox"] as? Bool == true else { return }
        await MainActor.run { self.openInbox = true }
    }

    static func unregister() {
        guard UserDefaults.standard.string(forKey: "push_notification_device")?.isEmpty == false else { return }
        UserDefaults.standard.removeObject(forKey: "push_notification_device")
        if supported { UIApplication.shared.unregisterForRemoteNotifications() }
    }
}

private struct InboxPage: Decodable, Sendable {
    let notifications: [Notice]
    let nextBefore: String?

    struct Notice: Decodable, Sendable, Identifiable {
        let runId: String
        let title: String
        let questionId: Int64?
        let createdAt: Int64?
        let completedAt: Int64?
        let failedAt: Int64?

        var id: String {
            if let questionId { return "\(runId).\(questionId)" }
            return failedAt == nil ? runId : "\(runId).failed"
        }
        var kind: String { questionId != nil ? "请求补充" : failedAt != nil ? "运行失败" : "已完成" }
        var icon: String { questionId != nil ? "bubble.left" : failedAt != nil ? "exclamationmark.circle" : "checkmark.circle" }
        var time: Date? { (createdAt ?? failedAt ?? completedAt).map { Date(timeIntervalSince1970: TimeInterval($0)) } }
    }
}

@MainActor struct WorkspaceInbox: View {
    @ObservedObject var model: WorkspaceModel
    @EnvironmentObject private var push: WorkspacePush
    @Environment(\.scenePhase) private var phase
    @AppStorage("push_notification_device") private var pushDevice = ""
    @State private var page: InboxPage?
    @State private var before: String?
    @State private var pendingOnly = false
    @State private var error: String?

    private var visible: Bool { model.path.last == .inbox && phase == .active }
    private var canFilterPending: Bool { model.capabilities?.pendingNotificationInbox == true }
    private var showingPending: Bool { pendingOnly && canFilterPending }

    private var pagePath: String {
        var query: [URLQueryItem] = []
        if let before { query.append(URLQueryItem(name: "before", value: before)) }
        if model.capabilities?.failureNotifications == true {
            query.append(URLQueryItem(name: "include_failed", value: "true"))
        }
        if showingPending { query.append(URLQueryItem(name: "pending_only", value: "true")) }
        var path = URLComponents()
        path.path = "v1/notifications/inbox"
        path.queryItems = query.isEmpty ? nil : query
        return path.string ?? path.path
    }

    var body: some View {
        List {
            if WorkspacePush.supported, let device = model.identity?.deviceId,
               device == pushDevice || model.capabilities?.apnsNotifications == true {
                Section {
                    Button(device == pushDevice ? "关闭系统通知" : "开启系统通知") {
                        Task { await changePush(for: device) }
                    }
                    .disabled(push.changing)
                    if let status = push.status {
                        Text(status).font(.footnote).foregroundStyle(.secondary)
                    }
                }
            }
            if canFilterPending {
                Picker("通知范围", selection: $pendingOnly) {
                    Text("全部").tag(false)
                    Text("待处理").tag(true)
                }
                .pickerStyle(.segmented)
                .onChange(of: pendingOnly) { _, _ in show(nil) }
            }
            if before != nil { Button("返回最新通知") { show(nil) } }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重新读取") { Task { await load() } }
            } else if let page {
                if page.notifications.isEmpty {
                    Text(showingPending ? "没有待处理的任务。" : "暂无任务通知。").foregroundStyle(.secondary)
                }
                ForEach(page.notifications) { notice in
                    let status = showingPending ? "待处理" : notice.kind
                    NavigationLink(value: Destination.run(notice.runId)) {
                        Label {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(notice.title).lineLimit(2)
                                if let time = notice.time {
                                    Text("\(status) · \(time.formatted(date: .abbreviated, time: .shortened))")
                                        .font(.footnote).foregroundStyle(.secondary)
                                } else {
                                    Text(status).font(.footnote).foregroundStyle(.secondary)
                                }
                            }
                        } icon: {
                            Image(systemName: notice.icon)
                                .accessibilityHidden(true)
                        }
                    }
                }
                if let next = page.nextBefore { Button("更早的通知") { show(next) } }
            } else {
                ProgressView("正在读取通知")
            }
        }
        .navigationTitle("任务通知")
        .task(id: visible ? pagePath : nil) {
            if visible { await load() }
        }
        .refreshable { await load() }
    }

    private func changePush(for device: String) async {
        push.changing = true
        defer { push.changing = false }
        push.status = nil
        do {
            if pushDevice == device {
                try await model.client.setPushToken("", for: device)
                push.token = nil
                WorkspacePush.unregister()
            } else if try await UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) {
                guard model.identity?.deviceId == device else { return }
                push.token = nil
                push.status = "正在连接 Apple 通知服务"
                pushDevice = device
            } else {
                push.status = "系统通知权限未开启，可在 iPhone 设置中修改。"
            }
        } catch {
            push.status = error.localizedDescription
        }
    }

    private func show(_ cursor: String?) {
        page = nil
        error = nil
        before = cursor
    }

    private func load() async {
        let cursor = before
        let path = pagePath
        error = nil
        do {
            let next = try await model.client.get(path, as: InboxPage.self)
            if !Task.isCancelled && pagePath == path { page = next }
        } catch {
            guard !Task.isCancelled, pagePath == path else { return }
            if (error as? WorkspaceError)?.status == 404 {
                if cursor != nil { show(nil) }
                else { self.error = "家庭节点上的任务通知当前不可用。" }
            } else {
                self.error = error.localizedDescription
            }
        }
    }
}
