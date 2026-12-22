import Foundation
import SwiftUI

struct WorkflowMemory: Decodable, Hashable, Identifiable, Sendable {
    let id: Int64
    let revision: Int64
    let sourceRunId: String
    let sourceTask: String
    let workflow: String
    let line: Int
    let text: String
}

struct MemoryReply: Identifiable {
    let id = UUID()
    let run: String
    let text: String
}

private struct MemoryPage: Decodable, Sendable {
    let memories: [WorkflowMemory]
    let nextBefore: Int64?
}

private struct MemorySourceLine: Hashable, Identifiable {
    let id: Int
    let text: String

    static func lines(in reply: String) -> [Self] {
        // ponytail: count LF separators like the host. Blank lines keep their positions.
        reply.utf8.split(separator: 10, omittingEmptySubsequences: false).enumerated().compactMap { index, bytes in
            var text = String(decoding: bytes, as: UTF8.self)
            while text.last == "\r" { text.removeLast() }
            return text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : Self(id: index + 1, text: text)
        }
    }
}

@MainActor struct WorkspaceMemories: View {
    @ObservedObject var model: WorkspaceModel
    @Environment(\.scenePhase) private var phase
    @State private var page: MemoryPage?
    @State private var before: Int64?
    @State private var error: String?

    private var visible: Bool { model.path.last == .memories && phase == .active }

    var body: some View {
        List {
            if model.capabilities?.workflowMemoryCandidates == true {
                NavigationLink("从历史查找记忆", value: Destination.memoryCandidates)
            }
            if before != nil { Button("返回最新记忆") { show(nil) } }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重新读取") { Task { await load() } }
            } else if let page {
                if page.memories.isEmpty {
                    Text("可从已完成的工作流回复中保存记忆。").foregroundStyle(.secondary)
                }
                ForEach(page.memories) { note in
                    NavigationLink(value: Destination.memory(note)) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(note.text).lineLimit(2)
                            Text(note.sourceTask).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                }
                if let next = page.nextBefore { Button("更早的记忆") { show(next) } }
            } else {
                ProgressView("正在读取记忆")
            }
        }
        .navigationTitle("工作流记忆")
        .task(id: visible ? before ?? 0 : nil) {
            if visible { await load() }
        }
        .refreshable { await load() }
    }

    private func show(_ cursor: Int64?) {
        page = nil
        error = nil
        before = cursor
    }

    private func load() async {
        let cursor = before
        let path = cursor.map { "v1/memories?before=\($0)" } ?? "v1/memories"
        error = nil
        do {
            let data = try await model.client.get(path, as: MemoryPage.self)
            if !Task.isCancelled && before == cursor { page = data }
        } catch {
            if !Task.isCancelled && before == cursor {
                self.error = (error as? WorkspaceError)?.status == 404 ? "家庭节点上的工作流记忆当前不可用。" : error.localizedDescription
            }
        }
    }
}

@MainActor struct WorkspaceMemoryCandidates: View {
    @ObservedObject var model: WorkspaceModel
    @State private var search = ""
    @State private var request: Search?
    @State private var results: CandidatePage?
    @State private var error: String?
    @State private var opening: String?
    @State private var sourceError: (id: String, message: String)?
    @State private var editing: Draft?

    private struct Search: Equatable {
        let phrase: String
        let before: Int64?
        let id = UUID()
    }

    private struct CandidatePage: Decodable, Sendable {
        let candidates: [Candidate]
        let nextBefore: Int64?
    }

    private struct Candidate: Decodable, Identifiable, Sendable {
        let sourceRunId: String
        let sourceTask: String
        let line: Int
        let excerpt: String
        var id: String { "\(sourceRunId)/\(line)" }
    }

    private struct Draft: Identifiable {
        let candidate: Candidate
        let line: MemorySourceLine
        var id: String { candidate.id }
    }

    var body: some View {
        List {
            if let error {
                Text(error).foregroundStyle(.secondary)
                if let request { Button("重试") { show(request.phrase, before: request.before) } }
            } else if let request {
                if request.before != nil { Button("返回最新回复") { show(request.phrase) } }
                if let results {
                    if results.candidates.isEmpty {
                        Text(results.nextBefore == nil ? "没有匹配的回复。可以试试更短的原文短语。"
                            : "这一页没有匹配。可以继续查找更早的回复。").foregroundStyle(.secondary)
                    }
                    ForEach(results.candidates) { note in
                        VStack(alignment: .leading, spacing: 4) {
                            Text("\(note.sourceTask) · 第 \(note.line) 行").font(.footnote).foregroundStyle(.secondary)
                            Text(note.excerpt).textSelection(.enabled)
                            HStack(spacing: 16) {
                                NavigationLink("查看原回复", value: Destination.run(note.sourceRunId))
                                    .frame(minHeight: 44)
                                Button("保存为记忆…") { Task { await open(note, request: request) } }
                                    .frame(minHeight: 44)
                                    .disabled(opening != nil)
                            }
                            .buttonStyle(.borderless)
                            if opening == note.id { ProgressView("正在读取原文") }
                            if let sourceError, sourceError.id == note.id {
                                Text(sourceError.message).foregroundStyle(.secondary)
                            }
                        }
                    }
                    if let next = results.nextBefore {
                        Button("查找更早的回复") { show(request.phrase, before: next) }
                    }
                } else {
                    ProgressView("正在查找回复")
                }
            } else {
                Text("输入回复中的原文短语，例如「验收规则」。").foregroundStyle(.secondary)
            }
        }
        .navigationTitle("从历史查找记忆")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $search, prompt: "回复中的原文短语")
        .onSubmit(of: .search) {
            show(search.trimmingCharacters(in: .whitespacesAndNewlines))
        }
        .onChange(of: search) { _, value in
            if value.isEmpty { show("") }
        }
        .task(id: request) {
            if let request { await load(request) }
        }
        .sheet(item: $editing) { draft in
            NavigationStack {
                MemoryEditor(client: model.client, run: draft.candidate.sourceRunId, line: draft.line,
                             note: nil, suggestedText: draft.candidate.excerpt, onCancel: { editing = nil }) { saved in
                    editing = nil
                    if let request { show(request.phrase, before: request.before) }
                    model.path.append(.memory(saved))
                }
            }
        }
    }

    private func show(_ phrase: String, before: Int64? = nil) {
        results = nil
        sourceError = nil
        error = nil
        request = nil
        if phrase.isEmpty { return }
        guard phrase.unicodeScalars.count <= 96,
              !phrase.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }) else {
            error = "请输入 1–96 个字符的原文短语。"
            return
        }
        request = Search(phrase: phrase, before: before)
    }

    private func load(_ request: Search) async {
        let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        let phrase = request.phrase.addingPercentEncoding(withAllowedCharacters: unreserved) ?? ""
        let cursor = request.before.map { "&before=\($0)" } ?? ""
        do {
            let page = try await model.client.get("v1/memories/candidates?q=\(phrase)\(cursor)", as: CandidatePage.self)
            if !Task.isCancelled && self.request == request { results = page }
        } catch {
            if !Task.isCancelled && self.request == request {
                self.error = (error as? WorkspaceError)?.status == 404
                    ? "家庭节点上的历史记忆查找当前不可用。" : error.localizedDescription
            }
        }
    }

    private func open(_ candidate: Candidate, request: Search) async {
        guard opening == nil else { return }
        opening = candidate.id
        sourceError = nil
        defer { opening = nil }
        do {
            let run = try await model.client.get("v1/runs/\(candidate.sourceRunId)", as: SharedRun.self)
            guard self.request == request, model.path.last == .memoryCandidates else { return }
            let excerpt = candidate.excerpt.trimmingCharacters(in: .whitespacesAndNewlines)
            guard let line = MemorySourceLine.lines(in: run.reply ?? "").first(where: { $0.id == candidate.line }),
                  !excerpt.isEmpty, line.text.contains(excerpt) else {
                throw WorkspaceError("原文行已变化，请重新查找。")
            }
            editing = Draft(candidate: candidate, line: line)
        } catch {
            if self.request == request && model.path.last == .memoryCandidates {
                sourceError = (candidate.id, error.localizedDescription)
            }
        }
    }
}

@MainActor struct WorkspaceMemory: View {
    @ObservedObject var model: WorkspaceModel
    @State private var note: WorkflowMemory
    @State private var original: MemorySourceLine?
    @State private var sourceError: String?
    @State private var revokeError: String?
    @State private var revoking = false
    @State private var confirming = false
    @State private var editing: MemorySourceLine?

    init(model: WorkspaceModel, note: WorkflowMemory) {
        self.model = model
        _note = State(initialValue: note)
    }

    var body: some View {
        List {
            Section {
                Text(note.text).textSelection(.enabled)
                LabeledContent("工作流", value: note.workflow)
            }
            Section("原回复第 \(note.line) 行") {
                if let original {
                    Text(original.text).textSelection(.enabled)
                } else if let sourceError {
                    Text(sourceError).foregroundStyle(.secondary)
                    Button("重新读取原文") { Task { await loadSource() } }
                } else {
                    ProgressView("正在读取原文")
                }
                NavigationLink(note.sourceTask, value: Destination.run(note.sourceRunId)).disabled(revoking)
            }
            Section {
                Button("修订记忆") { editing = original }.disabled(original == nil || revoking)
                Button("撤销记忆", role: .destructive) { confirming = true }.disabled(revoking)
                if revoking { ProgressView("正在撤销") }
                if let revokeError { Text(revokeError).foregroundStyle(.secondary) }
            }
        }
        .navigationTitle("工作流记忆")
        .navigationBarTitleDisplayMode(.inline)
        .task { if original == nil { await loadSource() } }
        .sheet(item: $editing) { line in
            NavigationStack {
                MemoryEditor(client: model.client, run: note.sourceRunId, line: line, note: note,
                             onCancel: { editing = nil }) { updated in
                    note = updated
                    editing = nil
                }
            }
        }
        .confirmationDialog("撤销这条记忆？", isPresented: $confirming, titleVisibility: .visible) {
            Button("撤销记忆", role: .destructive) { Task { await revoke() } }
        } message: {
            Text("撤销后，工作流将停止召回这条记忆。")
        }
    }

    private func loadSource() async {
        sourceError = nil
        do {
            let run = try await model.client.get("v1/runs/\(note.sourceRunId)", as: SharedRun.self)
            guard let line = MemorySourceLine.lines(in: run.reply ?? "").first(where: { $0.id == note.line }) else {
                throw WorkspaceError("原文行已不可用")
            }
            if !Task.isCancelled { original = line }
        } catch {
            if !Task.isCancelled { sourceError = error.localizedDescription }
        }
    }

    private func revoke() async {
        guard !revoking else { return }
        revoking = true
        revokeError = nil
        defer { revoking = false }
        do {
            try await model.client.revokeMemory(note)
            if case let .memory(current)? = model.path.last, current.id == note.id { model.path.removeLast() }
        } catch {
            revokeError = error.localizedDescription
        }
    }
}

@MainActor struct MemoryLinePicker: View {
    let client: WorkspaceClient
    let reply: MemoryReply
    private let lines: [MemorySourceLine]
    let saved: (WorkflowMemory) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var selected: MemorySourceLine?

    init(client: WorkspaceClient, reply: MemoryReply, saved: @escaping (WorkflowMemory) -> Void) {
        self.client = client
        self.reply = reply
        self.lines = MemorySourceLine.lines(in: reply.text)
        self.saved = saved
    }

    var body: some View {
        NavigationStack {
            if let selected {
                MemoryEditor(client: client, run: reply.run, line: selected, note: nil,
                             onCancel: { self.selected = nil }, onSave: saved)
            } else {
                List {
                    if lines.isEmpty { Text("这里没有可保存的原文行。").foregroundStyle(.secondary) }
                    ForEach(lines) { line in
                        Button { selected = line } label: {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("第 \(line.id) 行").font(.caption).foregroundStyle(.secondary)
                                Text(line.text).lineLimit(3)
                            }
                        }
                        .foregroundStyle(.primary)
                    }
                }
                .navigationTitle("选择原文行")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("关闭") { dismiss() } }
                }
            }
        }
    }
}

@MainActor private struct MemoryEditor: View {
    let client: WorkspaceClient
    let run: String
    let line: MemorySourceLine
    let note: WorkflowMemory?
    let onCancel: () -> Void
    let onSave: (WorkflowMemory) -> Void
    @State private var text: String
    @State private var saving = false
    @State private var error: String?

    init(client: WorkspaceClient, run: String, line: MemorySourceLine, note: WorkflowMemory?, suggestedText: String? = nil,
         onCancel: @escaping () -> Void, onSave: @escaping (WorkflowMemory) -> Void) {
        self.client = client
        self.run = run
        self.line = line
        self.note = note
        self.onCancel = onCancel
        self.onSave = onSave
        let excerpt = (suggestedText ?? line.text).trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.prefix(500)
        _text = State(initialValue: note?.text ?? String(String.UnicodeScalarView(excerpt)))
    }

    private var content: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var valid: Bool { (1...500).contains(content.unicodeScalars.count) }

    var body: some View {
        Form {
            Section("原回复第 \(line.id) 行") {
                Text(line.text).textSelection(.enabled)
            }
            Section("记忆内容") {
                TextField("输入记忆内容", text: $text, axis: .vertical).lineLimit(3...8).disabled(saving)
                if saving { ProgressView("正在保存") }
                else if !valid && !content.isEmpty { Text("记忆最多 500 个字符。").foregroundStyle(.secondary) }
                else if let error { Text(error).foregroundStyle(.secondary) }
            }
        }
        .navigationTitle(note == nil ? "确认记忆" : "修订记忆")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("返回", action: onCancel).disabled(saving) }
            ToolbarItem(placement: .confirmationAction) {
                Button("保存") { Task { await save() } }.disabled(saving || !valid)
            }
        }
        .interactiveDismissDisabled(saving)
    }

    private func save() async {
        guard !saving, valid else { return }
        let text = content
        saving = true
        error = nil
        defer { saving = false }
        do {
            onSave(try await client.saveMemory(run: run, line: line.id, text: text, revision: note?.revision))
        } catch {
            self.error = error.localizedDescription
        }
    }
}
