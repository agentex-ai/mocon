import Foundation
import SwiftUI

struct KnowledgeSummary: Decodable, Identifiable, Sendable {
    let id: Int64
    let title: String
    let revision: Int64
    let sourceRunId: String?
    let tags: [String]?
    let matchedText: String?
}

struct KnowledgeResults: Decodable, Sendable {
    let pages: [KnowledgeSummary]
    let nextBefore: Int64?
}

struct KnowledgePage: Decodable, Identifiable, Sendable {
    let page: KnowledgeSummary
    let notes: String
    let answer: String?
    let report: Report
    let links: [KnowledgeSummary]
    let backlinks: [KnowledgeSummary]
    let reviews: [Review]?
    let askAvailable: Bool?
    let resolutions: [Resolution]?
    let resolutionAvailable: Bool?

    var id: Int64 { page.id }

    struct Report: Decodable, Sendable {
        let findings: [Finding]
        let openQuestions: [String]
    }

    struct Finding: Decodable, Sendable {
        let claim: String
        let kind: String
        let evidence: [Evidence]
        let counterevidence: [Evidence]
    }

    struct Evidence: Decodable, Sendable {
        let name: String
        let quote: String
        let fromLine: Int
        let toLine: Int
        let reference: String?
        let url: String?
    }

    struct Resolution: Decodable, Sendable {
        let subjectClaim: String
        let candidateClaim: String
        let page: KnowledgeSummary
        let choice: String

        var conclusion: String { choice == "compared_page" ? candidateClaim : subjectClaim }
    }

    struct Review: Decodable, Identifiable, Sendable {
        let mode: String
        let checkedAt: Int64
        let sources: [Source]?
        let skipped: Int?
        let checked: Int?
        let findings: [Check]?

        var id: String { mode }

        struct Source: Decodable, Identifiable, Sendable {
            let url: String
            let bodyStatus: String
            let quotes: [Quote]

            var id: String { url }
        }

        struct Quote: Decodable, Identifiable, Sendable {
            let quote: String
            let status: String

            var id: String { quote }
        }

        struct Check: Decodable, Identifiable, Sendable {
            let page: KnowledgeSummary
            let relation: String
            let subjectClaim: String
            let candidateClaim: String

            var id: Int64 { page.id }
        }
    }
}

struct KnowledgeEdit: Encodable, Sendable {
    let revision: Int64
    let title: String
    let notes: String
    let links: [Int64]
    let tags: [String]?
}

struct KnowledgeResolutionEdit: Encodable, Sendable {
    let action: String
    var checkedAt: Int64? = nil
    var pageId: Int64? = nil
    var pageRevision: Int64? = nil
    var subjectClaim: String? = nil
    var candidateClaim: String? = nil
    var choice: String? = nil
    var index: Int? = nil
}

@MainActor struct WorkspaceKnowledge: View {
    let client: WorkspaceClient
    var visible = true
    var supportsReviewIssues = false
    var excluding: Set<Int64> = []
    var onSelect: ((KnowledgeSummary) -> Void)? = nil
    @State private var search = ""
    @State private var filter = Filter()
    @State private var results: KnowledgeResults?
    @State private var error: String?

    private struct Filter: Equatable {
        var query = ""
        var before: Int64?
        var issuesOnly = false
    }

    var body: some View {
        List {
            if supportsReviewIssues && onSelect == nil {
                Toggle("只看复核异常", isOn: Binding(
                    get: { filter.issuesOnly },
                    set: { show(Filter(query: search.trimmingCharacters(in: .whitespacesAndNewlines), issuesOnly: $0)) }
                ))
            }
            if filter.before != nil {
                Button("返回最新结果") { show(Filter(query: filter.query, issuesOnly: filter.issuesOnly)) }
            }
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重新读取") { Task { await load() } }
            } else if let results {
                let pages = results.pages.filter { !excluding.contains($0.id) }
                if pages.isEmpty {
                    Text(filter.issuesOnly ? "没有匹配的复核异常。关闭筛选可查看所有知识页。"
                         : filter.query.isEmpty && onSelect == nil ? "暂无知识页。" : "这页没有匹配的知识页。")
                        .foregroundStyle(.secondary)
                }
                ForEach(pages) { page in
                    let label = VStack(alignment: .leading, spacing: 4) {
                        Text(page.title)
                        if let matched = page.matchedText {
                            Text(matched).font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                    if let onSelect {
                        Button { onSelect(page) } label: { label }
                    } else {
                        NavigationLink(value: Destination.knowledgePage(page.id)) { label }
                    }
                }
                if let next = results.nextBefore {
                    Button("更早的知识页") { show(Filter(query: filter.query, before: next, issuesOnly: filter.issuesOnly)) }
                }
            } else {
                ProgressView("正在读取知识页")
            }
        }
        .navigationTitle(onSelect == nil ? "知识页" : "选择关联页")
        .searchable(text: $search, prompt: "搜索知识页")
        .onSubmit(of: .search) {
            let request = Filter(query: search.trimmingCharacters(in: .whitespacesAndNewlines), issuesOnly: filter.issuesOnly)
            if request == filter { Task { await load() } }
            else { show(request) }
        }
        .onChange(of: search) { _, value in
            if value.isEmpty && !filter.query.isEmpty { show(Filter(issuesOnly: filter.issuesOnly)) }
        }
        .onChange(of: supportsReviewIssues) { _, available in
            if !available && filter.issuesOnly { show(Filter(query: filter.query)) }
        }
        .task(id: visible ? filter : nil) {
            if visible { await load() }
        }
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
        do {
            let pages = try await client.searchKnowledge(request.query, before: request.before, issuesOnly: request.issuesOnly)
            if !Task.isCancelled && filter == request { results = pages }
        } catch {
            if !Task.isCancelled && filter == request {
                self.error = (error as? WorkspaceError)?.status == 404 ? "家庭节点上的知识页当前不可用。" : error.localizedDescription
            }
        }
    }
}

@MainActor struct WorkspaceKnowledgePage: View {
    @ObservedObject var model: WorkspaceModel
    let id: Int64
    private var client: WorkspaceClient { model.client }
    @State private var page: KnowledgePage?
    @State private var editing: KnowledgePage?
    @State private var error: String?
    @State private var questionRevision: Int64?
    @State private var question = ""
    @State private var choosingResolution = false
    @State private var comparison: Comparison?
    @State private var resolutionSaving = false
    @State private var resolutionError: String?

    private struct Comparison {
        let revision: Int64
        let checkedAt: Int64
        let item: KnowledgePage.Review.Check
    }

    var body: some View {
        List {
            if let error {
                Text(error).foregroundStyle(.secondary)
                Button("重新读取") { Task { await load() } }
            } else if let page {
                Section {
                    if let run = page.page.sourceRunId {
                        NavigationLink("查看原运行", value: Destination.run(run))
                    }
                    Button("编辑知识页") { editing = page }
                    if page.askAvailable == true {
                        if let questionRevision {
                            TextField("问题", text: $question, axis: .vertical)
                                .lineLimit(2...5)
                            if questionRevision != page.page.revision {
                                Text("页面已更新，请重新打开提问。").foregroundStyle(.secondary)
                            }
                            Button("发送问题") { Task { await ask(page) } }
                                .disabled(question.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                          || questionRevision != page.page.revision
                                          || model.activity != nil || model.retry != nil)
                            Button("取消提问") { self.questionRevision = nil }
                        } else {
                            Button("基于此页提问") { questionRevision = page.page.revision }
                        }
                    }
                }
                if !page.notes.isEmpty {
                    Section("备注") { Text(page.notes).textSelection(.enabled) }
                }
                if let tags = page.page.tags, !tags.isEmpty {
                    Section("标签") { Text(tags.joined(separator: " · ")) }
                }
                if let answer = page.answer {
                    Section("原答复") { Text(verbatim: answer).textSelection(.enabled) }
                } else {
                    Section("结论") {
                        ForEach(page.report.findings.indices, id: \.self) { index in
                            let finding = page.report.findings[index]
                            VStack(alignment: .leading, spacing: 8) {
                                Text(finding.claim).font(.headline).textSelection(.enabled)
                                if finding.kind == "inference" { Text("推断").font(.caption).foregroundStyle(.secondary) }
                                evidenceGroup("依据", entries: finding.evidence, run: page.page.sourceRunId)
                                evidenceGroup("反证", entries: finding.counterevidence, run: page.page.sourceRunId)
                            }
                        }
                    }
                }
                if let decisions = page.resolutions, !decisions.isEmpty {
                    Section("已复核结论") {
                        ForEach(decisions.indices, id: \.self) { index in
                            let item = decisions[index]
                            Text(item.conclusion).font(.headline).textSelection(.enabled)
                            Text("原结论 · \(item.subjectClaim)").foregroundStyle(.secondary).textSelection(.enabled)
                            NavigationLink("\(item.page.title) · 修订 \(item.page.revision)", value: Destination.knowledgePage(item.page.id))
                            if page.resolutionAvailable == true {
                                Button("撤销采用") {
                                    Task { await saveResolution(page.page.revision, KnowledgeResolutionEdit(action: "revoke", index: index)) }
                                }.disabled(resolutionSaving)
                            }
                        }
                    }
                }
                if let resolutionError { Text(resolutionError).foregroundStyle(.secondary) }
                if !page.report.openQuestions.isEmpty {
                    Section("待确认") {
                        ForEach(page.report.openQuestions.indices, id: \.self) { index in
                            Text(page.report.openQuestions[index]).textSelection(.enabled)
                        }
                    }
                }
                ForEach(page.reviews ?? []) { review in
                    DisclosureGroup(review.mode == "sources" ? "最近网页引文复核" : "最近结论对照") {
                        Text(Date(timeIntervalSince1970: Double(review.checkedAt)), format: .dateTime.year().month().day().hour().minute())
                            .font(.caption).foregroundStyle(.secondary)
                        if let sources = review.sources {
                            Text("检查了 \(sources.count) 个网页来源")
                            if let skipped = review.skipped, skipped > 0 { Text("还有 \(skipped) 个来源待复核") }
                            ForEach(sources) { source in
                                Text(verbatim: source.url).textSelection(.enabled)
                                Text(statusLabel(source.bodyStatus)).font(.caption)
                                ForEach(source.quotes) { quote in
                                    Text("\(statusLabel(quote.status)) · \(quote.quote)").textSelection(.enabled)
                                }
                            }
                        } else if let findings = review.findings {
                            Text("对照了 \(review.checked ?? 0) 个知识页")
                            if findings.isEmpty { Text("没有待处理的重复或冲突线索") }
                            ForEach(findings) { item in
                                NavigationLink(item.page.title, value: Destination.knowledgePage(item.page.id))
                                Text(item.relation == "conflict" ? "结论可能冲突" : "结论可能重复")
                                Text("本页 · \(item.subjectClaim)").textSelection(.enabled)
                                Text("对照页 · \(item.candidateClaim)").textSelection(.enabled)
                                if item.relation == "conflict", page.resolutionAvailable == true {
                                    Button("比较并选用结论") {
                                        comparison = Comparison(revision: page.page.revision, checkedAt: review.checkedAt, item: item)
                                        choosingResolution = true
                                    }.disabled(resolutionSaving)
                                }
                            }
                        }
                    }
                }
                related("关联页", pages: page.links)
                related("引用此页", pages: page.backlinks)
            } else {
                ProgressView("正在读取知识页")
            }
        }
        .navigationTitle(page?.page.title ?? "知识页")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: id) { await load() }
        .refreshable { await load() }
        .confirmationDialog("选用复核结论", isPresented: $choosingResolution, titleVisibility: .visible,
                            presenting: comparison) { preview in
            Button("采用本页结论") { Task { await adopt(preview, choice: "this_page") } }
            Button("采用对照页结论") { Task { await adopt(preview, choice: "compared_page") } }
            Button("取消", role: .cancel) { }
        } message: { preview in
            Text("本页 · \(preview.item.subjectClaim)\n\n\(preview.item.page.title) · \(preview.item.candidateClaim)")
        }
        .sheet(item: $editing, onDismiss: { Task { await load() } }) { original in
            KnowledgeEditor(client: client, page: original) { updated in
                page = updated
                editing = nil
            }
        }
    }

    private func adopt(_ preview: Comparison, choice: String) async {
        let item = preview.item
        await saveResolution(preview.revision, KnowledgeResolutionEdit(action: "adopt", checkedAt: preview.checkedAt,
            pageId: item.page.id, pageRevision: item.page.revision, subjectClaim: item.subjectClaim,
            candidateClaim: item.candidateClaim, choice: choice))
    }

    private func saveResolution(_ revision: Int64, _ edit: KnowledgeResolutionEdit) async {
        guard !resolutionSaving else { return }
        resolutionSaving = true
        resolutionError = nil
        defer { resolutionSaving = false }
        do {
            page = try await client.resolveKnowledge(id, revision: revision, edit: edit)
        } catch let failure as WorkspaceError where failure.status == 409 {
            await load()
            resolutionError = "知识页或冲突复核已变更，请核对最新结果。"
        } catch {
            resolutionError = error.localizedDescription
        }
    }

    private func ask(_ original: KnowledgePage) async {
        let text = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, let questionRevision, questionRevision == original.page.revision
                && questionRevision == page?.page.revision else { return }
        _ = await model.mutate("v1/knowledge/\(id)/ask", body: ["revision": questionRevision, "text": text]) { run in
            guard model.path.last == .knowledgePage(id) else { return }
            self.questionRevision = nil
            if question.trimmingCharacters(in: .whitespacesAndNewlines) == text { question = "" }
            model.path.append(.run(run.id))
        }
    }

    private func statusLabel(_ status: String) -> String {
        switch status {
        case "unchanged": "正文与存档一致"
        case "changed": "正文与存档有差异"
        case "present": "仍可找到原引文"
        case "missing": "完整正文中未找到原引文"
        case "unavailable": "网页不可读"
        default: "正文不完整，待人工确认"
        }
    }

    @ViewBuilder private func evidenceGroup(_ title: String, entries: [KnowledgePage.Evidence], run: String?) -> some View {
        if !entries.isEmpty {
            DisclosureGroup("\(title) \(entries.count)") {
                ForEach(entries.indices, id: \.self) { index in
                    let item = entries[index]
                    VStack(alignment: .leading, spacing: 6) {
                        let lines = item.fromLine == item.toLine ? "第 \(item.fromLine) 行" : "第 \(item.fromLine)–\(item.toLine) 行"
                        Text("\(item.name) · \(lines)").font(.footnote).foregroundStyle(.secondary)
                        Text(item.quote).textSelection(.enabled)
                        if let run, let ref = item.reference,
                           let url = URL(string: ref), let reference = WorkspaceCitation.link(url) {
                            NavigationLink("查看原文", value: Destination.source(
                                WorkspaceCitation(reference: reference, citingRun: run, originalRun: run)))
                                .accessibilityLabel("查看 \(item.name) 的原文")
                        } else if let raw = item.url, let url = URL(string: raw), url.host != nil,
                                  ["http", "https"].contains(url.scheme?.lowercased() ?? "") {
                            Link("打开网页", destination: url).accessibilityLabel("打开 \(item.name) 网页")
                        }
                    }
                    .padding(.vertical, 4)
                }
            }
        }
    }

    @ViewBuilder private func related(_ title: String, pages: [KnowledgeSummary]) -> some View {
        if !pages.isEmpty {
            Section(title) {
                ForEach(pages) { page in
                    NavigationLink(page.title, value: Destination.knowledgePage(page.id))
                }
            }
        }
    }

    private func load() async {
        error = nil
        do {
            let value = try await client.get("v1/knowledge/\(id)", as: KnowledgePage.self)
            if !Task.isCancelled { page = value }
        } catch {
            if !Task.isCancelled { self.error = error.localizedDescription }
        }
    }
}

@MainActor private struct KnowledgeEditor: View {
    let client: WorkspaceClient
    let page: KnowledgePage
    let saved: (KnowledgePage) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var title: String
    @State private var notes: String
    @State private var tags: String
    @State private var links: [KnowledgeSummary]
    @State private var adding = false
    @State private var saving = false
    @State private var error: String?

    init(client: WorkspaceClient, page: KnowledgePage, saved: @escaping (KnowledgePage) -> Void) {
        self.client = client
        self.page = page
        self.saved = saved
        _title = State(initialValue: page.page.title)
        _notes = State(initialValue: page.notes)
        _tags = State(initialValue: page.page.tags?.joined(separator: "，") ?? "")
        _links = State(initialValue: page.links)
    }

    private var titleText: String { title.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var titleValid: Bool { (1...96).contains(titleText.unicodeScalars.count) && !titleText.contains(where: \.isNewline) }

    var body: some View {
        NavigationStack {
            Form {
                Section("标题") {
                    TextField("知识页标题", text: $title)
                    if !titleValid {
                        Text("标题须为 1–96 个字符，且不能换行。").font(.footnote).foregroundStyle(.secondary)
                    }
                }
                .disabled(saving)
                Section("备注") {
                    TextField("填写备注", text: $notes, axis: .vertical).lineLimit(3...10)
                }
                .disabled(saving)
                if page.page.tags != nil {
                    Section("标签") { TextField("用逗号分隔", text: $tags) }
                        .disabled(saving)
                }
                Section("关联页") {
                    ForEach(links) { link in
                        HStack {
                            Text(link.title)
                            Spacer()
                            Button(role: .destructive) {
                                links.removeAll { $0.id == link.id }
                            } label: {
                                Image(systemName: "minus.circle")
                                    .frame(minWidth: 44, minHeight: 44)
                            }
                            .buttonStyle(.borderless)
                            .accessibilityLabel("移除关联 \(link.title)")
                        }
                    }
                    Button("添加关联页") { adding = true }
                }
                .disabled(saving)
                if saving { ProgressView("正在保存知识页") }
                else if let error { Text(error).foregroundStyle(.secondary) }
            }
            .navigationTitle("编辑知识页")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("关闭") { dismiss() }.disabled(saving) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("保存") { Task { await save() } }.disabled(saving || !titleValid)
                }
            }
            .sheet(isPresented: $adding) {
                NavigationStack {
                    WorkspaceKnowledge(client: client, excluding: Set(links.map(\.id) + [page.id])) { link in
                        links.append(link)
                        adding = false
                    }
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button("关闭") { adding = false } }
                    }
                }
            }
        }
        .interactiveDismissDisabled(saving)
    }

    private func save() async {
        guard !saving, titleValid else { return }
        let labels = tags.split(whereSeparator: { $0 == "," || $0 == "，" })
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
        let edit = KnowledgeEdit(revision: page.page.revision, title: titleText, notes: notes,
                                 links: links.map(\.id), tags: page.page.tags == nil ? nil : labels)
        saving = true
        error = nil
        defer { saving = false }
        do {
            saved(try await client.editKnowledge(page.id, edit: edit))
        } catch let failure as WorkspaceError where failure.status == 409 {
            // A lost response can leave the exact edit on the home node already.
            if let latest = try? await client.get("v1/knowledge/\(page.id)", as: KnowledgePage.self),
               latest.page.title == edit.title, latest.notes == edit.notes, latest.page.tags == edit.tags,
               Set(latest.links.map(\.id)) == Set(edit.links) {
                saved(latest)
            } else {
                error = "家庭节点上的页面已变更。可复制当前备注，重新打开最新页面后继续编辑。"
            }
        } catch {
            self.error = error.localizedDescription
        }
    }
}
