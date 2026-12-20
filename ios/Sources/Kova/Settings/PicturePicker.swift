import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

extension View {
    func picturePicker(
        _ shown: Binding<Bool>,
        toasts: Toasts,
        onPicked: @escaping (String) -> Void
    ) -> some View {
        modifier(PicturePicking(shown: shown, toasts: toasts, onPicked: onPicked))
    }

    func uploadImporter(
        _ shown: Binding<Bool>,
        types: [UTType] = [.item],
        several: Bool = false,
        onPicked: @escaping ([String]) -> Void
    ) -> some View {
        fileImporter(isPresented: shown, allowedContentTypes: types, allowsMultipleSelection: several) { result in
            guard case .success(let urls) = result, !urls.isEmpty else { return }
            Task {
                var paths: [String] = []
                for url in urls {
                    if let path = await copyForUpload(url) { paths.append(path) }
                }
                if !paths.isEmpty { onPicked(paths) }
            }
        }
    }
}

private struct PicturePicking: ViewModifier {
    @Binding var shown: Bool
    let toasts: Toasts
    let onPicked: (String) -> Void
    @State private var item: PhotosPickerItem?

    func body(content: Content) -> some View {
        content
            .photosPicker(isPresented: $shown, selection: $item, matching: .images)
            .onChange(of: item) { _, picked in
                guard let picked else { return }
                item = nil
                Task {
                    if let path = await copyForUpload(picked) {
                        onPicked(path)
                    } else {
                        toasts.error("Couldn't read that picture.")
                    }
                }
            }
    }
}
