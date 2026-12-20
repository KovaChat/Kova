import AVFoundation
import CoreImage
import SwiftUI

private let cameraQueue = DispatchQueue(label: "dev.alessiodam.kova.scanner")

struct Scanner: View {
    let onFound: (Data) -> Void
    @State private var allowed = AVCaptureDevice.authorizationStatus(for: .video) == .authorized
    @State private var problem: String?
    @State private var done = false

    var body: some View {
        VStack(spacing: Sizes.gap) {
            if let problem { Note(problem, color: Palette.error) }
            if allowed && problem == nil {
                CameraView(
                    onFound: { code in
                        guard !done else { return }
                        done = true
                        onFound(code)
                    },
                    onFailed: { problem = "Couldn't open the camera. Another app may be using it." }
                )
                .aspectRatio(1, contentMode: .fit)
                .frame(maxWidth: .infinity)
                .clipShape(Shapes.small)
                .accessibilityLabel("Camera")
            }
        }
        .task {
            switch AVCaptureDevice.authorizationStatus(for: .video) {
            case .authorized: allowed = true
            case .notDetermined:
                allowed = await AVCaptureDevice.requestAccess(for: .video)
                if !allowed { problem = "Kova is not allowed to use the camera." }
            default: problem = "Kova is not allowed to use the camera."
            }
        }
    }
}

private struct CameraView: UIViewRepresentable {
    let onFound: (Data) -> Void
    let onFailed: () -> Void

    func makeCoordinator() -> CodeReader { CodeReader() }

    func makeUIView(context: Context) -> PreviewView {
        let view = PreviewView()
        let reader = context.coordinator
        reader.onFound = onFound
        reader.onFailed = onFailed
        view.preview.session = reader.session
        view.preview.videoGravity = .resizeAspectFill
        reader.start()
        return view
    }

    func updateUIView(_ view: PreviewView, context: Context) {
        context.coordinator.onFound = onFound
        context.coordinator.onFailed = onFailed
    }

    static func dismantleUIView(_ view: PreviewView, coordinator: CodeReader) { coordinator.stop() }
}

private final class PreviewView: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

    var preview: AVCaptureVideoPreviewLayer {
        guard let layer = layer as? AVCaptureVideoPreviewLayer else {
            preconditionFailure("PreviewView uses AVCaptureVideoPreviewLayer as its layer class")
        }
        return layer
    }
}

private final class CodeReader: NSObject, AVCaptureMetadataOutputObjectsDelegate {
    let session = AVCaptureSession()
    var onFound: (Data) -> Void = { _ in }
    var onFailed: () -> Void = {}
    private var found = false

    func start() {
        let session = session
        cameraQueue.async { [weak self] in
            guard let self else { return }
            guard self.configure() else {
                DispatchQueue.main.async { self.onFailed() }
                return
            }
            session.startRunning()
        }
    }

    func stop() {
        let session = session
        cameraQueue.async { if session.isRunning { session.stopRunning() } }
    }

    private func configure() -> Bool {
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera),
              session.canAddInput(input)
        else { return false }
        let output = AVCaptureMetadataOutput()
        session.beginConfiguration()
        session.addInput(input)
        guard session.canAddOutput(output) else {
            session.commitConfiguration()
            return false
        }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(self, queue: .main)
        guard output.availableMetadataObjectTypes.contains(.qr) else {
            session.commitConfiguration()
            return false
        }
        output.metadataObjectTypes = [.qr]
        session.commitConfiguration()
        return true
    }

    func metadataOutput(
        _ output: AVCaptureMetadataOutput,
        didOutput objects: [AVMetadataObject],
        from connection: AVCaptureConnection
    ) {
        guard !found else { return }
        for object in objects {
            guard let code = object as? AVMetadataMachineReadableCodeObject,
                  let descriptor = code.descriptor as? CIQRCodeDescriptor,
                  let payload = qrPayload(descriptor.errorCorrectedPayload, version: descriptor.symbolVersion),
                  !payload.isEmpty
            else { continue }
            found = true
            stop()
            onFound(payload)
            return
        }
    }
}
