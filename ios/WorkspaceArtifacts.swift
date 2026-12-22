import Foundation
import SwiftUI

@MainActor
struct WorkspaceArtifacts: View {
    let client: WorkspaceClient
    @State private var search = ""
    @State private var filter = Filter()
    @State private var results: Results?
    @State private var error: String?

    private struct Filter: Equatable {
        var query = ""
        var before: String?
    }

    private struct Results: Decodable, Sendable {
        let artifacts: [File]
        let nextBefore: String?

        struct File: Decodable, Sendable, Identifiable {
            let runId: String
            let number: Int
            let name: String
            let taskTitle: String
            let archived: Bool

            var id: String { "\(runId).\(number)" }
        }
    }

    var body: some View {
        List {
            if filter.before != nil { Button("回到第一页") { show(Filter(query: filter.query)) } }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重新读取") { Task { await load() } }
            } else if let results {
                if results.artifacts.isEmpty {
                    Text(filter.query.isEmpty ? "任务交付文件后会显示在这里。" : "没有匹配的产物。试试文件名中的一部分。")
                        .foregroundStyle(.secondary)
                }
                ForEach(results.artifacts) { file in
                    NavigationLink(value: Destination.run(file.runId)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(file.name)
                            Text(file.archived ? "\(file.taskTitle) · 已归档" : file.taskTitle)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .accessibilityHint("打开原运行和文件预览")
                }
                if let next = results.nextBefore {
                    Button("更多产物") { show(Filter(query: filter.query, before: next)) }
                }
            } else {
                ProgressView("正在读取产物")
            }
        }
        .navigationTitle("产物库")
        .searchable(text: $search, prompt: "文件名或任务标题")
        .onSubmit(of: .search) {
            let request = Filter(query: search.trimmingCharacters(in: .whitespacesAndNewlines))
            if request == filter { Task { await load() } }
            else { show(request) }
        }
        .onChange(of: search) { _, value in
            if value.isEmpty && !filter.query.isEmpty { show(Filter()) }
        }
        .task(id: filter) { await load() }
        .refreshable { await load() }
    }

    private func show(_ request: Filter) {
        results = nil
        error = nil
        filter = request
    }

    private func load() async {
        let request = filter
        error = nil
        let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        let query = request.query.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
        let cursor = request.before.map { "&before=\($0)" } ?? ""
        do {
            let page = try await client.get("v1/artifacts?q=\(query)\(cursor)", as: Results.self)
            if !Task.isCancelled && filter == request { results = page }
        } catch {
            if !Task.isCancelled && filter == request {
                self.error = (error as? WorkspaceError)?.status == 404 ? "产物库当前不可用。请返回工作区刷新。" : error.localizedDescription
            }
        }
    }
}
