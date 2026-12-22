import Foundation
import PDFKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

struct WorkspaceCapabilities: Decodable, Sendable {
    let taskSearch: Bool?
    let pairedLibrarySearch: Bool?
    let artifactLibrary: Bool?
    let nodeHealth: Bool?
    let pairedDocumentUploads: Bool?
    let deviceFileSharing: Bool?
    let contactPicker: Bool?
    let documentUploadFormats: [String]?
    let libraryUploadFormats: [String]?
    let maxAttachments: Int?
    let maxLibraryFiles: Int?
    let workflows: [Workflow]?
    let pairedSchedules: Bool?
    let scheduleRuns: Bool?
    let scheduleReminders: Bool?
    let calendarSchedules: Bool?
    let calendarSchedulePreview: Bool?
    let monthlySchedules: Bool?
    let pairedWorkflowMemory: Bool?
    let workflowMemoryCandidates: Bool?
    let pairedKnowledgePages: Bool?
    let knowledgeReviewIssues: Bool?
    let notificationInbox: Bool?
    let pendingNotificationInbox: Bool?
    let apnsNotifications: Bool?
    let failureNotifications: Bool?
    let workflowRunHistory: Bool?
    let skillReviewCandidates: Bool?

    struct Workflow: Decodable, Identifiable, Sendable {
        let id: String
        let title: String
        let librarySemantic: Bool?
    }

    var canSearchRelated: Bool {
        workflows?.contains { $0.librarySemantic == true } ?? false
    }
}

private struct LibraryMatches: Decodable, Sendable {
    let hits: [Hit]
    let semantic: String?
    let truncated: Bool

    struct Hit: Decodable, Sendable, Identifiable {
        let file: String
        let citation: String
        let sourceRunId: String?
        let excerpt: Excerpt
        var id: String { citation }
    }

    struct Excerpt: Decodable, Sendable {
        let text: String
    }
}

@MainActor
struct WorkspaceLibrary: View {
    let client: WorkspaceClient
    let canSearchRelated: Bool
    let capabilities: WorkspaceCapabilities?
    @State private var keyword = ""
    @State private var related = false
    @State private var request: Search?
    @State private var matches: LibraryMatches?
    @State private var searching = false
    @State private var error: String?
    @State private var creating = false
    @State private var task: String?
    @State private var libraryTitle: String?
    @State private var importCount: Int?
    @FocusState private var editing: Bool

    private struct Search: Equatable, Encodable {
        let keyword: String
        let semantic: Bool
        let id = UUID()

        enum CodingKeys: String, CodingKey { case keyword, semantic }
    }

    var body: some View {
        List {
            Section {
                if task != nil {
                    Button("检索全部资料") {
                        task = nil
                        libraryTitle = nil
                        importCount = nil
                        request = nil
                        matches = nil
                        searching = false
                        error = nil
                    }
                } else if capabilities?.pairedDocumentUploads == true,
                          capabilities?.libraryUploadFormats?.isEmpty == false,
                          (capabilities?.maxLibraryFiles ?? 0) > 0 {
                    Button("创建知识库") { creating = true }
                }
                TextField("搜索已授权附件", text: $keyword)
                    .focused($editing)
                    .submitLabel(.search)
                    .onSubmit(submit)
                if canSearchRelated {
                    Toggle("包含语义相关片段", isOn: $related)
                }
                Button("搜索", action: submit)
                    .disabled(searching || keyword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            if let importCount { Text("已导入 \(importCount) 份资料").foregroundStyle(.secondary) }
            if searching {
                ProgressView("正在检索")
            } else if let error {
                Text(error).foregroundStyle(.secondary)
            } else if let matches {
                if matches.semantic == "indexing" {
                    Text("仍有资料在建立索引，可再次搜索获取更多结果。").foregroundStyle(.secondary)
                } else if matches.semantic == "unavailable" {
                    Text("语义检索暂不可用，已显示原文匹配。").foregroundStyle(.secondary)
                }
                if matches.hits.isEmpty {
                    Text("没有匹配结果，试试更短的词句。").foregroundStyle(.secondary)
                }
                ForEach(matches.hits) { hit in
                    NavigationLink(value: Destination.source(WorkspaceCitation(reference: hit.citation, originalRun: hit.sourceRunId))) {
                        VStack(alignment: .leading, spacing: 5) {
                            Text(hit.file).font(.headline)
                            Text(hit.excerpt.text).foregroundStyle(.secondary).lineLimit(3)
                        }
                    }
                }
                if matches.truncated {
                    Text("还有更多匹配，可缩小检索范围。").foregroundStyle(.secondary)
                }
            }
        }
        .navigationTitle(libraryTitle ?? "本地资料库")
        .sheet(isPresented: $creating) {
            if let formats = capabilities?.libraryUploadFormats, let maximum = capabilities?.maxLibraryFiles {
                LibraryImportForm(client: client, formats: Set(formats), maximum: maximum) { id, name, count in
                    keyword = ""
                    matches = nil
                    request = nil
                    searching = false
                    error = nil
                    task = id
                    libraryTitle = name
                    importCount = count
                    creating = false
                }
            }
        }
        .task(id: request) {
            guard let request, matches == nil else { return }
            searching = true
            error = nil
            defer { if self.request == request { searching = false } }
            do {
                let path = task.map { "v1/library/search?task_id=\($0)" } ?? "v1/library/search"
                let result = try await client.post(path, body: JSONEncoder().encode(request),
                                                   key: request.id.uuidString, as: LibraryMatches.self)
                if !Task.isCancelled { matches = result }
            } catch {
                if !Task.isCancelled { self.error = error.localizedDescription }
            }
        }
    }

    private func submit() {
        let term = keyword.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !searching, !term.isEmpty else { return }
        editing = false
        searching = true
        matches = nil
        error = nil
        request = Search(keyword: term, semantic: canSearchRelated && related)
    }
}

@MainActor
private struct LibraryImportForm: View {
    let client: WorkspaceClient
    let formats: Set<String>
    let maximum: Int
    let didImport: (String, String, Int) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var files: [URL] = []
    @State private var uploads: [String] = []
    @State private var choosing = false
    @State private var busy = false
    @State private var error: String?
    @State private var key = UUID().uuidString

    var body: some View {
        NavigationStack {
            Form {
                TextField("知识库名称", text: $name)
                    .disabled(busy || !uploads.isEmpty)
                Section {
                    Button(files.isEmpty ? "选择资料" : "更换资料") { choosing = true }
                        .disabled(busy || !uploads.isEmpty)
                    ForEach(files, id: \.self) { file in Text(file.lastPathComponent) }
                } footer: {
                    Text("一次最多选择 \(maximum) 份资料。")
                }
                if busy {
                    ProgressView("正在导入 \(uploads.count)/\(files.count)")
                }
                if let error { Text(error).foregroundStyle(.secondary) }
                Button(uploads.isEmpty ? "创建并打开" : "重试导入") {
                    busy = true
                    Task { await create() }
                }
                .disabled(busy || files.isEmpty || candidateName.isEmpty)
            }
            .navigationTitle("创建知识库")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("取消") { dismiss() }.disabled(busy)
                }
            }
            .interactiveDismissDisabled(busy)
        }
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.data], allowsMultipleSelection: true) { result in
            do {
                let selection = try result.get()
                var seen: Set<URL> = []
                let unique = selection.filter { seen.insert($0).inserted }
                guard unique.count <= maximum else { throw WorkspaceError("一次最多导入 \(maximum) 份资料") }
                if let unsupported = unique.first(where: { !formats.contains($0.pathExtension.lowercased()) }) {
                    throw WorkspaceError("家庭节点无法导入「\(unsupported.lastPathComponent)」")
                }
                files = unique
                error = nil
            } catch {
                self.error = error.localizedDescription
            }
        }
        .onDisappear {
            let abandoned = uploads
            Task { await discard(abandoned) }
        }
    }

    private var candidateName: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func create() async {
        defer { busy = false }
        let title = candidateName
        guard (1...96).contains(title.unicodeScalars.count),
              title.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) }) else {
            error = "请输入 1–96 个字符的单行名称"
            return
        }
        error = nil
        if uploads.isEmpty {
            do {
                for file in files {
                    uploads.append(try await client.uploadDocument(file, library: true))
                }
            } catch {
                await discard(uploads)
                uploads = []
                self.error = error.localizedDescription
                return
            }
        }
        do {
            let body = try JSONSerialization.data(withJSONObject: [
                "prompt": "创建知识库：\(title)",
                "attachments": uploads.map { ["upload_id": $0] }
            ])
            let run = try await client.post("v1/runs", body: body, key: key, as: SharedRun.self)
            guard run.status == "complete", run.attachments?.count == files.count else {
                throw WorkspaceError("家庭节点尚未确认整批导入")
            }
            uploads = []
            didImport(run.taskId, title, files.count)
        } catch {
            if let status = (error as? WorkspaceError)?.status, status == 400 || status == 404 {
                await discard(uploads)
                uploads = []
                key = UUID().uuidString
            }
            self.error = error.localizedDescription
        }
    }

    private func discard(_ uploads: [String]) async {
        for id in Set(uploads) { try? await client.discardDocument(id) }
    }
}

struct WorkspaceCitation: Hashable, Sendable {
    let reference: String
    var citingRun: String? = nil
    var originalRun: String? = nil

    static func link(_ url: URL) -> String? {
        guard let scheme = url.scheme, [
            "mocon-attachment", "mocon-library", "mocon-context", "mocon-memory", "mocon-conversation", "mocon-wiki", "mocon-web"
        ].contains(scheme), url.absoluteString.utf8.count <= 128 else { return nil }
        return url.absoluteString
    }
}

struct WorkspaceSourceData: Decodable, Sendable {
    let name: String
    let line: Int
    let text: String
    let truncated: Bool
    let format: String?
    let location: Location?
    let preview: Bool
    let sourceRunId: String?

    struct Location: Decodable, Sendable {
        let kind: String
        let page: Int?
        let slide: Int?
        let sheet: String?
        let cell: String?
    }

    var position: String {
        if let page = location?.page { return "第 \(page) 页" }
        if let slide = location?.slide { return "第 \(slide) 张幻灯片" }
        if let sheet = location?.sheet, let cell = location?.cell { return "\(sheet) · \(cell)" }
        return "第 \(line) 行"
    }

    var pdfPage: Int? {
        guard preview, format == "pdf", location?.kind == "page", let page = location?.page, page > 0 else { return nil }
        return page
    }
}

@MainActor
struct WorkspaceSource: View {
    let client: WorkspaceClient
    let citation: WorkspaceCitation
    @State private var source: WorkspaceSourceData?
    @State private var sourceError: String?
    @State private var previewError: String?
    @State private var opening = false
    @State private var pdf: PDFPreview?
    @State private var filePreview: URL?

    private struct PDFPreview: Identifiable {
        let document: PDFDocument
        let page: PDFPage
        let id: Int
    }

    var body: some View {
        List {
            if let source {
                Section(source.position) {
                    Text(source.text + (source.truncated ? "…" : "")).textSelection(.enabled)
                }
                if previewFormat(source) != nil {
                    Section {
                        if opening {
                            ProgressView("正在打开预览")
                        } else {
                            Button(source.pdfPage.map { "预览第 \($0) 页" } ?? "预览原件") {
                                previewError = nil
                                opening = true
                            }
                        }
                        if let previewError { Text(previewError).foregroundStyle(.secondary) }
                    }
                }
                if let run = source.sourceRunId ?? citation.originalRun,
                   run != citation.citingRun || citation.originalRun == run {
                    NavigationLink("查看原运行", value: Destination.run(run))
                }
            } else if let sourceError {
                Text(sourceError).foregroundStyle(.secondary)
                Button("重新读取") { Task { await loadSource() } }
            } else {
                ProgressView("正在读取原文")
            }
        }
        .navigationTitle(source?.name ?? "原文")
        .navigationBarTitleDisplayMode(.inline)
        .task { await loadSource() }
        .task(id: opening) {
            guard opening, let source, let format = previewFormat(source) else { return }
            defer { opening = false }
            do {
                if let number = source.pdfPage {
                    let bytes = try await client.sourcePDF(citation)
                    try Task.checkCancellation()
                    guard let document = PDFDocument(data: bytes), let page = document.page(at: number - 1) else {
                        throw WorkspaceError("PDF 中找不到引用页")
                    }
                    pdf = PDFPreview(document: document, page: page, id: number)
                } else {
                    let file = try await client.sourcePreview(citation, name: source.name, format: format)
                    if Task.isCancelled {
                        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
                    } else {
                        filePreview = file
                    }
                }
            } catch {
                if !Task.isCancelled { previewError = sourceMessage(error) }
            }
        }
        .modifier(WorkspaceFilePreview(file: $filePreview))
        .onChange(of: filePreview) { previous, _ in
            if let previous {
                try? FileManager.default.removeItem(at: previous.deletingLastPathComponent())
            }
        }
        .sheet(item: $pdf) { preview in
            NavigationStack {
                SourcePDFPage(document: preview.document, page: preview.page)
                    .navigationTitle("第 \(preview.id) 页")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("关闭") { pdf = nil } } }
            }
        }
    }

    private func previewFormat(_ source: WorkspaceSourceData) -> String? {
        guard source.preview, let format = source.format else { return nil }
        if citation.citingRun == nil {
            return source.pdfPage == nil ? nil : "pdf"
        }
        return ["pdf", "docx", "xlsx", "pptx", "text"].contains(format) ? format : nil
    }

    private func loadSource() async {
        source = nil
        sourceError = nil
        do {
            let value = try await client.source(citation)
            if !Task.isCancelled { source = value }
        } catch {
            if !Task.isCancelled { sourceError = sourceMessage(error) }
        }
    }

    private func sourceMessage(_ error: Error) -> String {
        (error as? WorkspaceError)?.status == 404
            ? "此原文已不可用或授权已撤回。"
            : error.localizedDescription
    }
}

@MainActor
private struct SourcePDFPage: UIViewRepresentable {
    let document: PDFDocument
    let page: PDFPage

    func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.displayMode = .singlePage
        view.autoScales = true
        view.document = document
        view.go(to: page)
        return view
    }

    func updateUIView(_ view: PDFView, context: Context) {}
}
