import KovaCore
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

struct AddSheet: View {
    private enum Step { case poll, location }

    let state: AppState
    let composer: ComposerModel
    let onClosed: () -> Void
    @State private var step: Step?
    @State private var photos = false
    @State private var files = false
    @State private var direct = false
    @State private var camera = false
    @State private var picked: [PhotosPickerItem] = []

    var body: some View {
        Sheet(title: title, onBack: step == nil ? nil : { step = nil }, onClosed: onClosed) { sheet in
            switch step {
            case .poll: PollForm(composer: composer) { sheet.close() }
            case .location: LocationForm(composer: composer) { sheet.close() }
            case nil: choices(sheet)
            }
        }
    }

    private var title: String? {
        switch step {
        case .poll: "New poll"
        case .location: "Share a location"
        case nil: nil
        }
    }

    @ViewBuilder private func choices(_ sheet: SheetScope) -> some View {
        if let person = state.chat?.room.partner {
            MenuRow(Icons.send, "Send directly") { direct = true }
                .sendsDirectly($direct, state, to: person) {
                    composer.sentElsewhere()
                    sheet.close()
                }
        }
        MenuRow(Icons.image, "Photos and videos") { photos = true }
        MenuRow(Icons.imagePlus, "Take a photo") { openCamera() }
        MenuRow(Icons.file, "Upload a file") { files = true }
        if state.chat?.room.may(\.sendPolls) != false {
            MenuRow(Icons.poll, createPoll, opens: true) { step = .poll }
        }
        MenuRow(Icons.mapMarker, "Share a location", opens: true) { step = .location }
        Color.clear.frame(height: 0)
            .photosPicker(isPresented: $photos, selection: $picked, matching: .any(of: [.images, .videos]))
            .fileImporter(isPresented: $files, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
                if case .success(let found) = result { composer.files.add(found) }
                sheet.close()
            }
            .fullScreenCover(isPresented: $camera) {
                CameraPicker { file in
                    camera = false
                    if let file { composer.files.add(file) }
                    sheet.close()
                }
                .ignoresSafeArea()
            }
            .onChange(of: picked) { _, items in
                guard !items.isEmpty else { return }
                picked = []
                Task {
                    for item in items {
                        if let file = try? await item.loadTransferable(type: PhotoCopy.self) {
                            composer.files.add(file.url)
                        }
                    }
                }
                sheet.close()
            }
            .onChange(of: photos) { _, open in if !open && picked.isEmpty { sheet.close() } }
    }

    private func openCamera() {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized, .notDetermined:
            if UIImagePickerController.isSourceTypeAvailable(.camera) {
                camera = true
            } else {
                state.toasts.error("There is no camera on this phone.")
            }
        default: state.toasts.error("Kova is not allowed to use the camera.")
        }
    }
}

struct PhotoCopy: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .item) { received in
            let place = FileManager.default.temporaryDirectory
                .appendingPathComponent("picked/\(UUID().uuidString)", isDirectory: true)
            try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true)
            let copy = place.appendingPathComponent(received.file.lastPathComponent)
            try FileManager.default.copyItem(at: received.file, to: copy)
            return PhotoCopy(url: copy)
        }
    }
}

private struct CameraPicker: UIViewControllerRepresentable {
    let onDone: (URL?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onDone) }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ picker: UIImagePickerController, context: Context) {}

    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let onDone: (URL?) -> Void

        init(_ onDone: @escaping (URL?) -> Void) { self.onDone = onDone }

        func imagePickerController(
            _ picker: UIImagePickerController,
            didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
        ) {
            let image = info[.originalImage] as? UIImage
            let formatter = DateFormatter()
            formatter.locale = Locale(identifier: "en_US_POSIX")
            formatter.dateFormat = "'photo-'yyyyMMdd-HHmmss'.jpg'"
            let file = FileManager.default.temporaryDirectory.appendingPathComponent(formatter.string(from: Date()))
            let written = image?.jpegData(compressionQuality: 0.9).map { (try? $0.write(to: file)) != nil } ?? false
            onDone(written ? file : nil)
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { onDone(nil) }
    }
}
