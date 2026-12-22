import CryptoKit
import Foundation
import Security

struct WorkspaceError: LocalizedError {
    let errorDescription: String?
    let status: Int?

    init(_ message: String, status: Int? = nil) {
        errorDescription = message
        self.status = status
    }
}

private enum PairingKeychain {
    private static var query: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "ai.agentex.mocon.iphone.workspace",
            kSecAttrAccount as String: "household"
        ]
    }

    static func read() throws -> Data? {
        var request = query
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var value: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &value)
        if status == errSecItemNotFound { return nil }
        try check(status)
        guard let data = value as? Data else { throw WorkspaceError("配对凭据无法读取") }
        return data
    }

    static func save(_ data: Data) throws {
        let changed = SecItemUpdate(query as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if changed != errSecItemNotFound { return try check(changed) }
        var record = query
        record[kSecValueData as String] = data
        record[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        try check(SecItemAdd(record as CFDictionary, nil))
    }

    static func remove() throws {
        let status = SecItemDelete(query as CFDictionary)
        if status != errSecItemNotFound { try check(status) }
    }

    private static func check(_ status: OSStatus) throws {
        if status != errSecSuccess { throw WorkspaceError("无法访问系统钥匙串", status: Int(status)) }
    }
}

struct HouseholdCredential: Decodable, Sendable {
    let deviceId: String
    let viewID = UUID()

    private enum CodingKeys: String, CodingKey { case deviceId }
}

struct WorkspaceCursor: Sendable, Decodable {
    let generation: String
    let nextAfterSeq: Int64
}

struct WorkspaceChanges: Sendable, Decodable {
    let generation: String
    let nextAfterSeq: Int64
    let hasMore: Bool
    let changes: [Change]

    struct Change: Sendable, Decodable {
        let taskId: String
        let runId: String?
        let deleted: Bool
    }

    var cursor: WorkspaceCursor { WorkspaceCursor(generation: generation, nextAfterSeq: nextAfterSeq) }

    func affects(_ task: String?) -> Bool {
        changes.contains { change in
            if let task { return change.taskId == task }
            return change.runId == nil
        }
    }

    func removes(_ task: String?) -> Bool {
        guard let task else { return false }
        return changes.contains { $0.taskId == task && $0.runId == nil && $0.deleted }
    }
}

struct TaskChange: Encodable, Sendable {
    var title: String? = nil
    var pinned: Bool? = nil
    var archived: Bool? = nil
}

private struct TaskEditResult: Decodable, Sendable {
    let task: SharedTask
}

actor WorkspaceClient {
    private var handle: OpaquePointer?
    private var pairedDevice: String?
    private var personal = false
    private var savedRouteUpdate: SHA256.Digest?
    private var supportsPinnedFirst = true

    deinit {
        if let handle { mocon_workspace_close(handle) }
    }

    func restore() throws -> HouseholdCredential? {
        guard let data = try PairingKeychain.read() else { return nil }
        return try activate(data, saving: false)
    }

    func hasSavedPairing() throws -> Bool {
        try PairingKeychain.read() != nil
    }

    func openPersonal() throws -> HouseholdCredential {
        let identity = HouseholdCredential(deviceId: "personal")
        if personal && handle != nil { return identity }
        let root = try LocalModel.directory().appendingPathComponent("personal-workspace", isDirectory: true)
        guard let next = root.path.withCString({ mocon_workspace_open_local($0) }) else {
            throw WorkspaceError("无法打开本机工作区")
        }
        if let handle { mocon_workspace_close(handle) }
        handle = next
        personal = true
        pairedDevice = nil
        savedRouteUpdate = nil
        supportsPinnedFirst = true
        return identity
    }

    func attachPersonalModel(port: UInt16, bearer: String) throws {
        guard personal, let handle, bearer.withCString({ mocon_workspace_set_local_model(handle, port, $0) }) else {
            throw WorkspaceError("无法连接本机模型")
        }
    }

    func detachPersonalModel() {
        if personal, let handle { _ = mocon_workspace_set_local_model(handle, 0, nil) }
    }

    func pair(_ invitation: String, name: String) throws -> HouseholdCredential {
        let raw = invitation.withCString { invite in
            name.withCString { mocon_workspace_pair(invite, $0) }
        }
        let credential = try unpack(raw)
        clearPushRegistration()
        return try activate(credential, saving: true)
    }

    private func activate(_ data: Data, saving: Bool) throws -> HouseholdCredential {
        let identity = try Self.decode(HouseholdCredential.self, data)
        let json = String(decoding: data, as: UTF8.self)
        guard let next = json.withCString({ mocon_workspace_open($0) }) else {
            throw WorkspaceError("配对凭据无效。请重新扫码。")
        }
        do {
            if saving { try PairingKeychain.save(data) }
        } catch {
            mocon_workspace_close(next)
            throw error
        }
        if let handle { mocon_workspace_close(handle) }
        handle = next
        personal = false
        pairedDevice = identity.deviceId
        savedRouteUpdate = nil
        supportsPinnedFirst = true
        return identity
    }

    func disconnect() throws {
        clearPushRegistration()
        try PairingKeychain.remove()
        if let handle { mocon_workspace_close(handle) }
        handle = nil
        personal = false
        pairedDevice = nil
    }

    func setPushToken(_ token: String, for device: String) throws {
        try Task.checkCancellation()
        guard pairedDevice == device else { throw WorkspaceError("共享工作区已切换") }
        struct Receipt: Decodable, Sendable { let registered: Bool }
        let body = try JSONEncoder().encode(["token": token])
        let result = try post("v1/notifications/apns", body: body, key: UUID().uuidString, as: Receipt.self)
        guard result.registered == !token.isEmpty else { throw WorkspaceError("家庭节点未确认通知设置") }
    }

    private func clearPushRegistration() {
        guard let device = pairedDevice,
              UserDefaults.standard.string(forKey: "push_notification_device") == device else { return }
        // ponytail: if the old node is offline, the App also unregisters with Apple on disconnect.
        try? setPushToken("", for: device)
    }

    func get<T: Decodable & Sendable>(_ path: String, as type: T.Type) throws -> T {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = path.withCString { mocon_workspace_request(handle, $0, nil, nil) }
        return try Self.decode(type, unpack(raw))
    }

    func post<T: Decodable & Sendable>(_ path: String, body: Data, key: String, as type: T.Type) throws -> T {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let json = String(decoding: body, as: UTF8.self)
        let raw = path.withCString { endpoint in
            json.withCString { payload in
                key.withCString { mocon_workspace_request(handle, endpoint, payload, $0) }
            }
        }
        return try Self.decode(type, unpack(raw))
    }

    func changeSchedule<T: Decodable & Sendable>(_ command: ScheduleCommand, as type: T.Type) throws -> T {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let json = String(decoding: command.body, as: UTF8.self)
        let raw = command.operation.rawValue.withCString { operation in
            command.id.withCString { id in
                command.revision.withCString { revision in
                    command.key.withCString { key in
                        json.withCString { mocon_workspace_change_schedule(handle, operation, id, revision, key, $0) }
                    }
                }
            }
        }
        return try Self.decode(type, unpack(raw))
    }

    func saveMemory(run: String, line: Int, text: String, revision: Int64?) throws -> WorkflowMemory {
        struct Edit: Encodable {
            let text: String
            let revision: Int64?
        }
        let json = String(decoding: try JSONEncoder().encode(Edit(text: text, revision: revision)), as: UTF8.self)
        return try Self.decode(WorkflowMemory.self, changeMemory("v1/runs/\(run)/memory/\(line)", body: json))
    }

    func revokeMemory(_ memory: WorkflowMemory) throws {
        struct Receipt: Decodable { let revoked: Bool }
        let result = try Self.decode(Receipt.self, changeMemory("v1/memories/\(memory.id)/\(memory.revision)", body: nil))
        guard result.revoked else { throw WorkspaceError("家庭节点未确认撤销") }
    }

    private func changeMemory(_ path: String, body: String?) throws -> Data {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = path.withCString { path in
            if let body {
                return body.withCString { mocon_workspace_change_memory(handle, path, $0) }
            }
            return mocon_workspace_change_memory(handle, path, nil)
        }
        return try unpack(raw)
    }

    func searchKnowledge(_ query: String, before: Int64?, issuesOnly: Bool) throws -> KnowledgeResults {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = query.withCString { mocon_workspace_search_knowledge_filtered(handle, $0, before ?? 0, issuesOnly) }
        return try Self.decode(KnowledgeResults.self, unpack(raw))
    }

    func saveKnowledge(run: String) throws -> KnowledgePage {
        try changeKnowledge("v1/runs/\(run)/knowledge", body: nil)
    }

    func editKnowledge(_ id: Int64, edit: KnowledgeEdit) throws -> KnowledgePage {
        let json = String(decoding: try JSONEncoder().encode(edit), as: UTF8.self)
        return try changeKnowledge("v1/knowledge/\(id)", body: json)
    }

    func resolveKnowledge(_ id: Int64, revision: Int64, edit: KnowledgeResolutionEdit) throws -> KnowledgePage {
        let encoder = JSONEncoder()
        encoder.keyEncodingStrategy = .convertToSnakeCase
        let json = String(decoding: try encoder.encode(edit), as: UTF8.self)
        return try changeKnowledge("v1/knowledge/\(id)/\(revision)/resolution", body: json)
    }

    private func changeKnowledge(_ path: String, body: String?) throws -> KnowledgePage {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = path.withCString { path in
            if let body {
                return body.withCString { mocon_workspace_change_knowledge(handle, path, $0) }
            }
            return mocon_workspace_change_knowledge(handle, path, nil)
        }
        return try Self.decode(KnowledgePage.self, unpack(raw))
    }

    func taskPage(before: String?, filter: WorkspaceTaskFilter, query: String? = nil) throws -> SharedPage {
        var parameters: [String] = []
        if let before { parameters.append("before=\(before)") }
        if filter == .pinned { parameters.append("pinned=true") }
        if filter == .archived { parameters.append("archived=true") }
        if let query {
            var components = URLComponents()
            components.queryItems = [URLQueryItem(name: "q", value: query)]
            if let encoded = components.percentEncodedQuery {
                parameters.append(encoded.replacingOccurrences(of: "+", with: "%2B"))
            }
        }
        let path = parameters.isEmpty ? "v1/tasks" : "v1/tasks?" + parameters.joined(separator: "&")
        if filter == .current && supportsPinnedFirst {
            do {
                return try get(path + (parameters.isEmpty ? "?" : "&") + "pinned_first=true", as: SharedPage.self)
            } catch let error as WorkspaceError where error.status == 400 {
                supportsPinnedFirst = false
            }
        }
        return try get(path, as: SharedPage.self)
    }

    func sharedChanges(after cursor: WorkspaceCursor) throws -> WorkspaceChanges {
        try get("v1/sync?generation=\(cursor.generation)&after_seq=\(cursor.nextAfterSeq)", as: WorkspaceChanges.self)
    }

    func editTask(_ id: String, change: TaskChange) throws -> SharedTask {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let body = String(decoding: try JSONEncoder().encode(change), as: UTF8.self)
        let raw = id.withCString { task in
            body.withCString { mocon_workspace_edit_task(handle, task, $0) }
        }
        return try Self.decode(TaskEditResult.self, unpack(raw)).task
    }

    func uploadDocument(_ file: URL, library: Bool = false) throws -> String {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let access = file.startAccessingSecurityScopedResource()
        defer { if access { file.stopAccessingSecurityScopedResource() } }
        var coordinationError: NSError?
        var upload: Result<String, Error>?
        NSFileCoordinator().coordinate(readingItemAt: file, options: .withoutChanges, error: &coordinationError) { url in
            upload = Result {
                let raw = url.path.withCString {
                    if library { return mocon_workspace_upload_library_document(handle, $0) }
                    return mocon_workspace_upload_document(handle, $0)
                }
                return try Self.decode(String.self, unpack(raw))
            }
        }
        if let coordinationError { throw coordinationError }
        guard let upload else { throw WorkspaceError("无法读取所选文档") }
        return try upload.get()
    }

    func discardDocument(_ id: String) throws {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        _ = try unpack(id.withCString { mocon_workspace_discard_document(handle, $0) })
    }

    func source(_ citation: WorkspaceCitation) throws -> WorkspaceSourceData {
        try Self.decode(WorkspaceSourceData.self, sourceResponse(citation))
    }

    func sourcePDF(_ citation: WorkspaceCitation) throws -> Data {
        let file = try sourcePreview(citation, name: "Mocon.pdf", format: "pdf")
        defer { try? FileManager.default.removeItem(at: file.deletingLastPathComponent()) }
        return try Data(contentsOf: file, options: .mappedIfSafe)
    }

    func sourcePreview(_ citation: WorkspaceCitation, name: String, format: String) throws -> URL {
        try verifiedPreview(name: name, ext: format == "text" ? "txt" : format) { directory in
            try sourceResponse(citation, preview: (directory, format))
        }
    }

    func artifactPreview(_ run: String, number: UInt32, name: String, format: String) throws -> URL {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        return try verifiedPreview(name: name, ext: format) { directory in
            let raw = run.withCString { run in
                directory.withCString { directory in
                    if format == "mp4" {
                        return mocon_workspace_video_artifact(handle, run, number, directory)
                    }
                    return format.withCString { mocon_workspace_office_artifact(handle, run, number, $0, directory) }
                }
            }
            return try unpack(raw)
        }
    }

    func openProject(_ run: String, number: UInt32) throws -> URL {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = run.withCString { mocon_workspace_open_project(handle, $0, number) }
        let address = try Self.decode(String.self, unpack(raw))
        guard let url = URL(string: address) else { throw WorkspaceError("网页项目地址无效") }
        return url
    }

    func closeProject(_ address: URL) {
        guard let handle else { return }
        address.absoluteString.withCString { mocon_workspace_close_project(handle, $0) }
    }

    private func verifiedPreview(name: String, ext: String, download: (String) throws -> Data) throws -> URL {
        let files = FileManager.default
        let directory = files.temporaryDirectory.appendingPathComponent("mocon-preview-\(UUID())", isDirectory: true)
        try files.createDirectory(at: directory, withIntermediateDirectories: false)
        do {
            let path = try Self.decode(String.self, download(directory.path))
            try Task.checkCancellation()
            let source = URL(fileURLWithPath: path)
            let suffix: String
            if ext == "image" {
                let file = try FileHandle(forReadingFrom: source)
                defer { try? file.close() }
                let signature = try file.read(upToCount: 8) ?? Data()
                if signature == Data([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
                    suffix = "png"
                } else if signature.starts(with: [0xff, 0xd8, 0xff]) {
                    suffix = "jpg"
                } else {
                    throw WorkspaceError("图片格式无效")
                }
            } else {
                suffix = ext
            }
            let leaf = URL(fileURLWithPath: name).lastPathComponent
            let title = leaf.lowercased().hasSuffix(".\(suffix)") && leaf.utf8.count <= 120
                ? leaf : "Mocon.\(suffix)"
            let result = directory.appendingPathComponent(title, isDirectory: false)
            try files.moveItem(at: source, to: result)
            return result
        } catch {
            try? files.removeItem(at: directory)
            throw error
        }
    }

    private func sourceResponse(_ citation: WorkspaceCitation,
                                preview: (directory: String, format: String)? = nil) throws -> Data {
        guard let handle else { throw WorkspaceError("请先连接 Mocon") }
        defer { persistRelay(handle) }
        let raw = citation.reference.withCString { reference in
            if let run = citation.citingRun {
                return run.withCString { run in
                    guard let preview else {
                        return mocon_workspace_run_source(handle, run, reference, nil, nil)
                    }
                    return preview.directory.withCString { directory in
                        preview.format.withCString { mocon_workspace_run_source(handle, run, reference, $0, directory) }
                    }
                }
            }
            if let preview {
                return preview.directory.withCString { mocon_workspace_library_source(handle, reference, $0) }
            }
            return mocon_workspace_library_source(handle, reference, nil)
        }
        return try unpack(raw)
    }

    private func persistRelay(_ handle: OpaquePointer) {
        guard let raw = mocon_workspace_updated_pairing(handle) else { return }
        let update = SHA256.hash(data: Data(String(cString: raw).utf8))
        if update == savedRouteUpdate {
            mocon_workspace_free(raw)
            return
        }
        guard let data = try? unpack(raw) else { return }
        do {
            try PairingKeychain.save(data)
            savedRouteUpdate = update
        } catch {
            // The current connection can use the new route. Retry Keychain on the next request.
        }
    }

    private static func decode<T: Decodable>(_ type: T.Type, _ data: Data) throws -> T {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try decoder.decode(type, from: data)
    }

    private func unpack(_ raw: UnsafeMutablePointer<CChar>?) throws -> Data {
        guard let raw else { throw WorkspaceError("无法读取工作区响应") }
        defer { mocon_workspace_free(raw) }
        let bytes = Data(String(cString: raw).utf8)
        guard let envelope = try JSONSerialization.jsonObject(with: bytes) as? [String: Any] else {
            throw WorkspaceError("工作区响应无效")
        }
        if let error = envelope["error"] as? String {
            let status = envelope["status"] as? Int
            throw WorkspaceError(status == 401 ? "设备授权已失效，请重新配对" : error, status: status)
        }
        guard let value = envelope["data"] else { throw WorkspaceError("工作区响应缺少内容") }
        return try JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed)
    }
}

actor LocalModel {
    private var model: OpaquePointer?
    private var worker: OpaquePointer?
    private var alias: String?
    private var generation = 0

    fileprivate static func directory() throws -> URL {
        let root = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                               appropriateFor: nil, create: true)
        var directory = root.appendingPathComponent("Mocon", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        var resource = URLResourceValues()
        resource.isExcludedFromBackup = true
        try directory.setResourceValues(resource)
        return directory
    }

    func ready() -> Bool {
        if SystemModel.available { return true }
        guard let root = try? Self.directory() else { return false }
        return FileManager.default.fileExists(atPath: root.appendingPathComponent("model.gguf").path)
    }

    func install(_ url: URL) throws {
        stop()
        let access = url.startAccessingSecurityScopedResource()
        defer { if access { url.stopAccessingSecurityScopedResource() } }
        let root = try Self.directory()
        let target = root.appendingPathComponent("model.gguf")
        let temporary = root.appendingPathComponent(UUID().uuidString + ".import")
        let fs = FileManager.default
        guard fs.createFile(atPath: temporary.path, contents: nil) else {
            throw WorkspaceError("无法写入本地模型")
        }
        defer { try? fs.removeItem(at: temporary) }
        let source = try FileHandle(forReadingFrom: url)
        defer { try? source.close() }
        let destination = try FileHandle(forWritingTo: temporary)
        defer { try? destination.close() }
        let magic = try source.read(upToCount: 4)
        guard magic == Data("GGUF".utf8) else { throw WorkspaceError("请选择 GGUF 模型") }
        try destination.write(contentsOf: Data("GGUF".utf8))
        var size: Int64 = 4
        while let bytes = try source.read(upToCount: 1024 * 1024), !bytes.isEmpty {
            try Task.checkCancellation()
            size += Int64(bytes.count)
            guard size <= 6 * 1024 * 1024 * 1024 else { throw WorkspaceError("模型大小超过 6 GiB") }
            try destination.write(contentsOf: bytes)
        }
        try destination.synchronize()
        try destination.close()
        if fs.fileExists(atPath: target.path) {
            _ = try fs.replaceItemAt(target, withItemAt: temporary)
        } else {
            try fs.moveItem(at: temporary, to: target)
        }
    }

    func start(alias requestedAlias: String,
               attachPersonal: (@Sendable (UInt16, String) async throws -> Void)? = nil) async throws {
        if alias == requestedAlias {
            if attachPersonal != nil, model != nil, worker == nil { return }
            if let worker, mocon_worker_status(worker) == 0 { return }
        }
        stop()
        let ticket = generation
        let root = try Self.directory()
        let path = root.appendingPathComponent("model.gguf").path
        var bytes = [UInt8](repeating: 0, count: 32)
        let entropy = bytes.withUnsafeMutableBytes { SecRandomCopyBytes(kSecRandomDefault, $0.count, $0.baseAddress!) }
        guard entropy == errSecSuccess else { throw WorkspaceError("无法生成本机模型密钥") }
        let bearer = bytes.map { String(format: "%02x", $0) }.joined()
        let system = SystemModel.available
        let started: OpaquePointer?
        if system {
            started = SystemModel.start(bearer)
        } else {
            guard FileManager.default.fileExists(atPath: path) else {
                throw WorkspaceError(SystemModel.unavailableHint ?? "请重新尝试本机接管。")
            }
            started = path.withCString { path in bearer.withCString { mocon_model_start(path, $0) } }
        }
        guard let started else {
            throw WorkspaceError("无法启动本地模型")
        }
        model = started
        do {
            let clock = ContinuousClock()
            let deadline = clock.now.advanced(by: .seconds(90))
            while clock.now < deadline {
                try Task.checkCancellation()
                guard generation == ticket else { throw CancellationError() }
                let port = mocon_model_port(started)
                if port < 0 { throw WorkspaceError("本地模型启动失败") }
                if let port = UInt16(exactly: port), port > 0 {
                    if let attachPersonal {
                        try await attachPersonal(port, bearer)
                        guard generation == ticket else { throw CancellationError() }
                        alias = requestedAlias
                        return
                    }
                    guard let data = try PairingKeychain.read() else { throw WorkspaceError("请先配对") }
                    let json = String(decoding: data, as: UTF8.self)
                    guard let pairing = json.withCString({ mocon_workspace_open($0) }) else {
                        throw WorkspaceError("本机执行节点无法读取配对")
                    }
                    defer { mocon_workspace_close(pairing) }
                    worker = root.path.withCString { directory in
                        requestedAlias.withCString { name in
                            bearer.withCString { mocon_workspace_start_worker(pairing, directory, port, name, $0) }
                        }
                    }
                    guard worker != nil else { throw WorkspaceError("无法启动本机执行节点") }
                    alias = requestedAlias
                    return
                }
                try await Task.sleep(for: .milliseconds(150))
            }
            throw WorkspaceError("本地模型启动超时")
        } catch {
            if generation == ticket { stop() }
            throw error
        }
    }

    func checkWorker() throws {
        guard let worker, mocon_worker_status(worker) == 0 else {
            throw WorkspaceError("本机执行节点已停止。请检查配对和模型。")
        }
    }

    func stop() {
        generation += 1
        if let worker { mocon_worker_stop(worker) }
        if let model { mocon_model_stop(model) }
        if let worker { mocon_worker_destroy(worker) }
        if let model { mocon_model_destroy(model) }
        worker = nil
        model = nil
        alias = nil
    }
}
