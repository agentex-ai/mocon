import AVFoundation
import SwiftUI
import UIKit

struct PhonePhotoRequests: Decodable, Sendable {
    let requests: [PhonePhotoRequest]
}

struct PhonePhotoRequest: Decodable, Identifiable, Sendable {
    let id: String
    let runId: String
    let title: String
    let purpose: String
}

@MainActor struct WorkspacePhoto: View {
    let request: PhonePhotoRequest
    let client: WorkspaceClient
    let finished: (SharedRun) -> Void
    @State private var camera = false
    @State private var jpeg: Data?
    @State private var sending = false
    @State private var error: String?

    var body: some View {
        Section("拍照请求") {
            Text(verbatim: request.purpose)
            if let jpeg, let image = UIImage(data: jpeg) {
                Image(uiImage: image)
                    .resizable().scaledToFit()
                    .frame(maxHeight: 240)
                    .accessibilityLabel("待发送照片预览")
                Button("发送照片") { Task { await resolve(photo: jpeg) } }
            }
            Button(jpeg == nil ? "打开相机" : "重拍") { Task { await openCamera() } }
            Button("拒绝拍照", role: .destructive) { Task { await resolve(photo: nil) } }
            if sending { ProgressView("正在提交") }
            if let error { Text(error).foregroundStyle(.secondary) }
        }
        .disabled(sending)
        .fullScreenCover(isPresented: $camera) {
            PhotoCamera { image in
                camera = false
                if let image {
                    if let encoded = Self.encode(image) { jpeg = encoded }
                    else { error = "无法处理照片，请重拍。" }
                }
            }
            .ignoresSafeArea()
        }
    }

    private func openCamera() async {
        guard !sending, !camera else { return }
        error = nil
        guard UIImagePickerController.isSourceTypeAvailable(.camera) else {
            error = "这台设备的相机当前不可用。"
            return
        }
        guard await AVCaptureDevice.requestAccess(for: .video) else {
            error = "请在系统设置中允许 Mocon 使用相机。"
            return
        }
        camera = true
    }

    private func resolve(photo: Data?) async {
        guard !sending else { return }
        sending = true
        error = nil
        defer { sending = false }
        do {
            let action = photo == nil ? "cancel" : "photo"
            let fields = photo.map { ["jpeg_base64": $0.base64EncodedString()] } ?? [:]
            let path = "v1/runs/\(request.runId)/camera/\(request.id)/\(action)"
            let run = try await client.post(path, body: JSONEncoder().encode(fields),
                                            key: "iphone-\(action)-\(request.id)", as: SharedRun.self)
            finished(run)
        } catch {
            self.error = error.localizedDescription
        }
    }

    private static func encode(_ image: UIImage) -> Data? {
        let size = image.size
        let longest = max(size.width, size.height)
        guard longest.isFinite, size.width > 0, size.height > 0 else { return nil }
        // ponytail: size once and try two JPEG qualities within the capture API's 1 MiB cap.
        let scale = min(1, 1440 / longest)
        let target = CGSize(width: max(1, (size.width * scale).rounded()),
                            height: max(1, (size.height * scale).rounded()))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        let normalized = UIGraphicsImageRenderer(size: target, format: format).image { _ in
            image.draw(in: CGRect(origin: .zero, size: target))
        }
        for quality in [CGFloat(0.75), CGFloat(0.5)] {
            if let bytes = normalized.jpegData(compressionQuality: quality), bytes.count <= 1024 * 1024 {
                return bytes
            }
        }
        return nil
    }
}

private struct PhotoCamera: UIViewControllerRepresentable {
    let finished: (UIImage?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(finished: finished) }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ picker: UIImagePickerController, context: Context) {}

    @MainActor final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let finished: (UIImage?) -> Void

        init(finished: @escaping (UIImage?) -> Void) { self.finished = finished }

        func imagePickerController(_ picker: UIImagePickerController,
                                   didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            finished(info[.originalImage] as? UIImage)
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { finished(nil) }
    }
}
