import KovaCore
import MetricKit
import UIKit

private let mostFrames = 60

final class ProblemReports: NSObject, MXMetricManagerSubscriber, Sendable {
    private let client: Client
    private let since: Date

    private init(_ client: Client, since: Date) {
        self.client = client
        self.since = since
    }

    @MainActor
    static func start(_ client: Client, since: Date?) -> ProblemReports? {
        #if DEBUG
        setCrashReports(allowed: false)
        return nil
        #else
        guard let since else {
            setCrashReports(allowed: false)
            return nil
        }
        setSystemDetails(system: "iOS \(UIDevice.current.systemVersion)", model: model())
        setCrashReports(allowed: true)
        client.sendCrashReports()
        let reports = ProblemReports(client, since: since)
        MXMetricManager.shared.add(reports)
        return reports
        #endif
    }

    func stop() { MXMetricManager.shared.remove(self) }

    func didReceive(_ payloads: [MXDiagnosticPayload]) {
        for payload in payloads where payload.timeStampBegin >= since {
            for crash in payload.crashDiagnostics ?? [] {
                let signal = crash.signal.map { "signal \($0)" } ?? "of unknown kind"
                report("native crash \(signal)", crash.callStackTree)
            }
            for hang in payload.hangDiagnostics ?? [] { report("freeze", hang.callStackTree) }
        }
        client.sendCrashReports()
    }

    func didReceive(_ payloads: [MXMetricPayload]) {
        for payload in payloads where payload.timeStampBegin >= since {
            let exits = payload.applicationExitMetrics?.foregroundExitData
            if let exits, exits.cumulativeMemoryResourceLimitExitCount > 0 {
                reportCrash(kind: "killed for memory", message: "", frames: [])
            }
        }
        client.sendCrashReports()
    }

    private func report(_ kind: String, _ tree: MXCallStackTree) {
        reportCrash(kind: kind, message: "", frames: StackTree.frames(tree.jsonRepresentation()))
    }
}

private struct StackTree: Decodable {
    struct Stack: Decodable {
        let threadAttributed: Bool?
        let callStackRootFrames: [Frame]
    }

    struct Frame: Decodable {
        let binaryName: String?
        let offsetIntoBinaryTextSegment: UInt64?
        let subFrames: [Frame]?
    }

    let callStacks: [Stack]

    static func frames(_ data: Data) -> [String] {
        guard let tree = try? JSONDecoder().decode(StackTree.self, from: data) else { return [] }
        let stack = tree.callStacks.first { $0.threadAttributed == true } ?? tree.callStacks.first
        var next = stack?.callStackRootFrames.first
        var frames: [String] = []
        while let frame = next, frames.count < mostFrames {
            let offset = String(frame.offsetIntoBinaryTextSegment ?? 0, radix: 16)
            frames.append("\(frame.binaryName ?? "?") + 0x\(offset)")
            next = frame.subFrames?.first
        }
        return frames
    }
}

private func model() -> String {
    var system = utsname()
    uname(&system)
    let letters = Mirror(reflecting: system.machine).children.compactMap { $0.value as? Int8 }
    return String(decoding: letters.prefix { $0 != 0 }.map(UInt8.init(bitPattern:)), as: UTF8.self)
}

func watchExceptions() {
    NSSetUncaughtExceptionHandler { exception in
        let frames = exception.callStackSymbols.prefix(mostFrames).compactMap { line -> String? in
            let parts = line.split(separator: " ", maxSplits: 3, omittingEmptySubsequences: true)
            return parts.count == 4 ? "\(parts[1]) \(parts[3])" : nil
        }
        reportCrash(kind: exception.name.rawValue, message: "", frames: frames)
    }
}
