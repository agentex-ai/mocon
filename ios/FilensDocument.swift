import QuickLook
import SwiftUI

private let officeFormats = ["pdf", "docx", "xlsx", "pptx"]

struct WorkspaceFilePreview: ViewModifier {
    @Binding var file: URL?

    func body(content: Content) -> some View {
        #if MOCON_FILENS
        content
            .fullScreenCover(isPresented: Binding(get: { document != nil }, set: { open in
                if !open && document != nil { file = nil }
            })) {
                if let document {
                    NavigationStack {
                        FilensDocument(file: document)
                            .navigationTitle(document.lastPathComponent)
                            .navigationBarTitleDisplayMode(.inline)
                            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("关闭") { file = nil } } }
                    }
                }
            }
            .quickLookPreview(Binding(get: { document == nil ? file : nil }, set: { next in
                if document == nil { file = next }
            }))
        #else
        content.quickLookPreview($file)
        #endif
    }

    private var document: URL? {
        guard let file, officeFormats.contains(file.pathExtension.lowercased()) else { return nil }
        return file
    }
}

#if MOCON_FILENS
// ponytail: CMake compiles the upstream Swift sources into the app and copies their resources into its bundle.
extension Bundle {
    static var module: Bundle { .main }
}

private struct FilensDocument: View {
    let file: URL
    @State private var loading = true
    @State private var error: String?

    var body: some View {
        Preview(file: file, rendered: { loading = false }, failed: { message in
            loading = false
            error = message
        })
        .overlay(alignment: .top) {
            if loading || error != nil {
                Group {
                    if let error { Text(error) }
                    else { ProgressView("正在读取 FiLens 预览") }
                }
                .padding(12)
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
                .padding()
            }
        }
    }

    private struct Preview: UIViewRepresentable {
        let file: URL
        let rendered: () -> Void
        let failed: (String) -> Void

        func makeUIView(context: Context) -> FilensPreviewView {
            let view = FilensPreviewView(frame: .zero)
            view.onRendered = rendered
            view.onError = { error in failed(error.message) }
            view.open(fileURL: file, options: .init(toolbar: false))
            return view
        }

        func updateUIView(_ view: FilensPreviewView, context: Context) {}

        static func dismantleUIView(_ view: FilensPreviewView, coordinator: ()) {
            view.destroy()
        }
    }
}
#endif
