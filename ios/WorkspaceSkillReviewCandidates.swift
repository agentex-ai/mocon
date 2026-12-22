import SwiftUI

private struct SkillReviewCandidatePage: Decodable, Sendable {
    let candidates: [Candidate]
    let nextBefore: Int64?

    struct Candidate: Decodable, Identifiable, Sendable {
        let skill: String
        let revision: String
        let source: Run?
        let comparison: Run?

        var id: String { "\(skill):\(revision):\(source?.turn ?? 0)" }

        struct Run: Decodable, Sendable {
            let runId: String?
            let taskTitle: String
            let turn: Int64
        }
    }
}

@MainActor
struct WorkspaceSkillReviewCandidates: View {
    let client: WorkspaceClient
    @State private var page: SkillReviewCandidatePage?
    @State private var before: Int64?
    @State private var error: String?

    var body: some View {
        List {
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重试") { Task { await load() } }
            } else if let page {
                if page.candidates.isEmpty {
                    Text("暂无可复盘候选。").foregroundStyle(.secondary)
                }
                ForEach(page.candidates) { candidate in
                    Section {
                        Text(candidate.skill)
                            .font(.headline)
                        Text(candidate.revision.prefix(12))
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                        runLink(candidate.source, label: "打开失败运行")
                        runLink(candidate.comparison, label: "打开完成对照")
                    }
                }
                if let next = page.nextBefore {
                    Button("更早的候选") {
                        before = next
                        self.page = nil
                    }
                }
            } else {
                ProgressView("正在读取复盘候选")
            }
        }
        .navigationTitle("技能复盘候选")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: before) { await load() }
        .refreshable { await load() }
    }

    @ViewBuilder
    private func runLink(_ run: SkillReviewCandidatePage.Candidate.Run?, label: String) -> some View {
        if let run, let id = run.runId {
            NavigationLink(label, value: Destination.run(id))
        }
    }

    private func load() async {
        var path = "v1/skill-review/candidates"
        if let before { path += "?before=\(before)" }
        do {
            let page = try await client.get(path, as: SkillReviewCandidatePage.self)
            if !Task.isCancelled { self.page = page; error = nil }
        } catch {
            if !Task.isCancelled { self.error = error.localizedDescription }
        }
    }
}
