import AVFoundation
import KovaCore
import os

private let sampleRate = 48_000.0
private let chunkFrames = 480
private let speakerChannels = 2
private let wantedBuffer = 4 * chunkFrames
private let maxLatencyMs = 500.0
private let log = Logger(subsystem: "dev.alessiodam.kova", category: "call sound")

final class CallSound: @unchecked Sendable {
    private let engine = AVAudioEngine()
    private let ring = SampleRing()
    private var feeder: Thread?
    private var running = false
    private var microphone = false
    private var changed: NSObjectProtocol?
    private var pending: [Int16] = []
    private var converter: AVAudioConverter?

    func start(microphone: Bool) {
        guard !running else { return }
        self.microphone = microphone
        let output = AVAudioFormat(
            commonFormat: .pcmFormatInt16, sampleRate: sampleRate,
            channels: AVAudioChannelCount(speakerChannels), interleaved: true
        )
        guard let output else { return }
        if microphone {
            do {
                try engine.inputNode.setVoiceProcessingEnabled(true)
            } catch {
                log.error("no voice processing: \(error, privacy: .public)")
            }
        }
        let ring = ring
        let source = AVAudioSourceNode(format: output) { _, _, frames, list in
            let buffers = UnsafeMutableAudioBufferListPointer(list)
            guard let target = buffers.first?.mData?.assumingMemoryBound(to: Int16.self) else { return noErr }
            ring.read(into: target, count: Int(frames) * speakerChannels)
            return noErr
        }
        engine.attach(source)
        engine.connect(source, to: engine.mainMixerNode, format: output)
        running = true
        startEngine()
        changed = NotificationCenter.default.addObserver(
            forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main
        ) { [weak self] _ in self?.startEngine() }
        let thread = Thread { [weak self] in self?.feed() }
        thread.name = "speaker"
        thread.qualityOfService = .userInteractive
        feeder = thread
        thread.start()
    }

    private func startEngine() {
        guard running, !engine.isRunning else { return }
        if microphone {
            engine.inputNode.removeTap(onBus: 0)
            listen()
        }
        do {
            try engine.start()
        } catch {
            log.error("the engine did not start: \(error, privacy: .public)")
        }
    }

    func stop() {
        guard running else { return }
        running = false
        feeder?.cancel()
        changed.map(NotificationCenter.default.removeObserver)
        changed = nil
        if microphone { engine.inputNode.removeTap(onBus: 0) }
        engine.stop()
        engine.reset()
        for node in engine.attachedNodes where node is AVAudioSourceNode { engine.detach(node) }
        ring.clear()
        feeder = nil
        pending = []
    }

    private func feed() {
        while !Thread.current.isCancelled {
            let buffered = ring.count
            if buffered < wantedBuffer * speakerChannels {
                let latency = Double(buffered / speakerChannels) / sampleRate * 1000 + engine.outputNode.presentationLatency * 1000
                let samples = nextSound(latencyMs: UInt32(min(latency, maxLatencyMs)))
                samples.withUnsafeBytes { ring.write($0.bindMemory(to: Int16.self)) }
            } else {
                Thread.sleep(forTimeInterval: 0.004)
            }
        }
    }

    private func listen() {
        converter = nil
        let format = engine.inputNode.outputFormat(forBus: 0)
        log.info("microphone: \(format.sampleRate, privacy: .public) Hz, \(format.channelCount, privacy: .public) channels")
        engine.inputNode.installTap(onBus: 0, bufferSize: AVAudioFrameCount(chunkFrames * 4), format: nil) { [weak self] buffer, _ in
            self?.recorded(buffer)
        }
    }

    private func recorded(_ buffer: AVAudioPCMBuffer) {
        guard let voice = firstChannel(buffer),
              let wanted = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: sampleRate, channels: 1, interleaved: true)
        else { return }
        if converter?.inputFormat != voice.format { converter = AVAudioConverter(from: voice.format, to: wanted) }
        guard let converter else { return }
        let capacity = AVAudioFrameCount(Double(voice.frameLength) * sampleRate / voice.format.sampleRate) + 32
        guard let converted = AVAudioPCMBuffer(pcmFormat: wanted, frameCapacity: capacity) else { return }
        var given = false
        converter.convert(to: converted, error: nil) { _, status in
            if given {
                status.pointee = .noDataNow
                return nil
            }
            given = true
            status.pointee = .haveData
            return voice
        }
        guard let samples = converted.int16ChannelData?[0] else { return }
        pending.append(contentsOf: UnsafeBufferPointer(start: samples, count: Int(converted.frameLength)))
        let latency = UInt32(min(engine.inputNode.presentationLatency * 1000, maxLatencyMs))
        while pending.count >= chunkFrames {
            let chunk = pending.prefix(chunkFrames).withUnsafeBufferPointer { Data(buffer: $0) }
            pending.removeFirst(chunkFrames)
            KovaCore.recorded(samples: chunk, latencyMs: latency)
        }
    }
}

private func firstChannel(_ buffer: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
    guard let samples = buffer.floatChannelData,
          let mono = AVAudioFormat(standardFormatWithSampleRate: buffer.format.sampleRate, channels: 1),
          let voice = AVAudioPCMBuffer(pcmFormat: mono, frameCapacity: buffer.frameLength),
          let target = voice.floatChannelData?[0]
    else { return nil }
    voice.frameLength = buffer.frameLength
    for frame in 0..<Int(buffer.frameLength) { target[frame] = samples[0][frame * buffer.stride] }
    return voice
}

private final class SampleRing: @unchecked Sendable {
    private let capacity = 48_000 * 2
    private var storage: [Int16]
    private var start = 0
    private var filled = 0
    private let lock = OSAllocatedUnfairLock()

    init() { storage = Array(repeating: 0, count: capacity) }

    var count: Int { lock.withLock { filled } }

    func clear() { lock.withLock { start = 0; filled = 0 } }

    func write(_ samples: UnsafeBufferPointer<Int16>) {
        lock.lock()
        defer { lock.unlock() }
        for sample in samples where filled < capacity {
            storage[(start + filled) % capacity] = sample
            filled += 1
        }
    }

    func read(into target: UnsafeMutablePointer<Int16>, count: Int) {
        lock.lock()
        defer { lock.unlock() }
        for index in 0..<count {
            if filled > 0 {
                target[index] = storage[start]
                start = (start + 1) % capacity
                filled -= 1
            } else {
                target[index] = 0
            }
        }
    }
}
