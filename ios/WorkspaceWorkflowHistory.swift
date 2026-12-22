import Foundation
import SwiftUI

private struct WorkflowRunsPage: Decodable, Sendable {
    let workflow: String
    let runs: [WorkflowRun]
    let nextBefore: Int64?
}

private struct WorkflowRun: Decodable, Identifiable, Sendable {
    let runId: String
    let taskTitle: String
    let model: String
    let status: String
    let retry: Bool
    let trigger: String?
    let startedAt: Int64?
    let completedAt: Int64?
    let durationMs: UInt64?

    var id: String { runId }

    var statusText: String {
        switch status {
        case "running": return "运行中"
        case "interrupted": return "已中断"
        case "queued": return "排队中"
        case "complete": return "已完成"
        case "stopped": return "已停止"
        case "waiting_input": return "等待补充"
        case "failed": return "失败"
        default: return status
        }
    }

    var triggerText: String? {
        switch trigger {
        case "scheduled": return "定时"
        case "webhook": return "Webhook"
        case "file_change": return "文件"
        case "retry": return "重跑"
        case "manual": return "手动"
        default: return nil
        }
    }
}

@MainActor
struct WorkspaceWorkflowHistory: View {
    private struct Query: Equatable {
        var before: Int64?
        var failuresOnly = false
    }

    let client: WorkspaceClient
    let id: String
    let title: String
    @State private var page: WorkflowRunsPage?
    @State private var query = Query()
    @State private var error: String?

    var body: some View {
        List {
            Toggle("只看失败", isOn: Binding(
                get: { query.failuresOnly },
                set: { show(nil, failuresOnly: $0) }
            ))
            if query.before != nil {
                Button("返回最近运行") { show(nil) }
            }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let page {
                if page.runs.isEmpty {
                    Text(query.failuresOnly ? "没有失败的运行。" : "没有运行记录。")
                        .foregroundStyle(.secondary)
                }
                ForEach(page.runs) { run in
                    NavigationLink(value: Destination.run(run.runId)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(run.taskTitle).lineLimit(2)
                            let time = run.startedAt.map {
                                Date(timeIntervalSince1970: TimeInterval($0))
                                    .formatted(date: .abbreviated, time: .shortened)
                            }
                            let duration = run.durationMs.map { ms in
                                ms < 1000 ? "(ms) 毫秒" : "\((Double(ms) / 1000).formatted(.number.precision(.fractionLength(1)))) 秒"
                            }
                            Text([run.statusText, run.triggerText, time, duration, run.model, run.retry ? "重跑" : nil]
                                .compactMap { $0 }
                                .joined(separator: " · "))
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
                if let next = page.nextBefore {
                    Button("更早的运行") { show(next) }
                }
            } else {
                ProgressView("正在读取运行历史")
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .task(id: query) { await load() }
        .refreshable { await load() }
    }

    private func show(_ cursor: Int64?, failuresOnly: Bool? = nil) {
        page = nil
        error = nil
        query = Query(before: cursor, failuresOnly: failuresOnly ?? query.failuresOnly)
    }

    private func load() async {
        let requested = query
        error = nil
        var path = "v1/workflows/\(id)/runs"
        var parameters: [String] = []
        if let before = requested.before { parameters.append("before=\(before)") }
        if requested.failuresOnly { parameters.append("failures_only=true") }
        if !parameters.isEmpty { path += "?" + parameters.joined(separator: "&") }
        do {
            let next = try await client.get(path, as: WorkflowRunsPage.self)
            if !Task.isCancelled && query == requested { page = next }
        } catch {
            guard !Task.isCancelled, query == requested else { return }
            self.error = error.localizedDescription
        }
    }
}
