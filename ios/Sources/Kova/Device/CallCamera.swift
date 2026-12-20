import AVFoundation
import KovaCore

private let wanted = AVCaptureSession.Preset.hd1280x720

final class CallCamera: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    private let queue = DispatchQueue(label: "camera")
    private var session: AVCaptureSession?
    private var rotation: AVCaptureDevice.RotationCoordinator?
    private var turned: NSKeyValueObservation?
    private let failed: () -> Void

    init(failed: @escaping () -> Void) { self.failed = failed }

    func start(front: Bool) {
        queue.async { [weak self] in self?.open(front) }
    }

    func stop() {
        queue.async { [weak self] in
            self?.close()
        }
    }

    private func close() {
        turned?.invalidate()
        turned = nil
        rotation = nil
        session?.stopRunning()
        session = nil
    }

    private func open(_ front: Bool) {
        close()
        let session = AVCaptureSession()
        session.beginConfiguration()
        if session.canSetSessionPreset(wanted) { session.sessionPreset = wanted }
        let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: front ? .front : .back)
        guard let device, let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else {
            failed()
            return
        }
        session.addInput(input)
        let output = AVCaptureVideoDataOutput()
        output.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarFullRange]
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: queue)
        guard session.canAddOutput(output) else {
            failed()
            return
        }
        session.addOutput(output)
        session.commitConfiguration()
        if let connection = output.connection(with: .video) { keepUpright(connection, device) }
        session.startRunning()
        self.session = session
    }

    private func keepUpright(_ connection: AVCaptureConnection, _ device: AVCaptureDevice) {
        let rotation = AVCaptureDevice.RotationCoordinator(device: device, previewLayer: nil)
        self.rotation = rotation
        turn(connection, rotation.videoRotationAngleForHorizonLevelCapture)
        turned = rotation.observe(\.videoRotationAngleForHorizonLevelCapture, options: .new) { [weak self] _, change in
            guard let angle = change.newValue else { return }
            self?.queue.async { self?.turn(connection, angle) }
        }
    }

    private func turn(_ connection: AVCaptureConnection, _ angle: CGFloat) {
        if connection.isVideoRotationAngleSupported(angle) { connection.videoRotationAngle = angle }
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput buffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard let pixels = CMSampleBufferGetImageBuffer(buffer) else { return }
        CVPixelBufferLockBaseAddress(pixels, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pixels, .readOnly) }
        let width = CVPixelBufferGetWidth(pixels)
        let height = CVPixelBufferGetHeight(pixels)
        var nv12 = Data(capacity: width * height * 3 / 2)
        for plane in 0..<2 {
            guard let base = CVPixelBufferGetBaseAddressOfPlane(pixels, plane) else { return }
            let rows = CVPixelBufferGetHeightOfPlane(pixels, plane)
            let stride = CVPixelBufferGetBytesPerRowOfPlane(pixels, plane)
            let rowBytes = plane == 0 ? width : (width + 1) / 2 * 2
            for row in 0..<rows {
                nv12.append(base.advanced(by: row * stride).assumingMemoryBound(to: UInt8.self), count: rowBytes)
            }
        }
        cameraFrame(nv12: nv12, width: UInt32(width), height: UInt32(height), degrees: 0)
    }
}
