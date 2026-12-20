import KovaCore
import SwiftUI

private let partEnding = ".part"

@MainActor @Observable
final class TransfersModel {
    private struct Source {
        let userId: String
        let size: UInt64?
        let file: URL
    }

    @ObservationIgnored private let client: Client
    @ObservationIgnored private let toasts: Toasts
    private(set) var all: [Transfer] = []
    private(set) var done: [String: UInt64] = [:]
    private(set) var missing: Set<String> = []
    @ObservationIgnored private var unseen: Set<String> = []
    @ObservationIgnored private var offered: [Source] = []
    @ObservationIgnored private var sending: [String: URL] = [:]
    @ObservationIgnored private var targets: [String: String] = [:]

    init(_ client: Client, _ toasts: Toasts) {
        self.client = client
        self.toasts = toasts
    }

    var running: Bool { all.contains { $0.stage.running } }

    var waiting: Set<String> { Set(all.filter { unseen.contains($0.id) }.map(\.userId)) }

    func with(_ userId: String) -> [Transfer] { all.filter { $0.userId == userId } }

    func load(_ known: [Transfer]) {
        let ids = Set(known.map(\.id))
        all = (known + all.filter { !ids.contains($0.id) }).sorted { $0.atMs < $1.atMs }
    }

    func changed(_ next: Transfer, seen: Bool) {
        let index = all.firstIndex { $0.id == next.id }
        if index == nil, !next.incoming { claim(next) }
        if case .running(let bytes) = next.stage {
            done[next.id] = bytes
        } else if done[next.id] != nil {
            done[next.id] = nil
        }
        if next.stage.ended {
            sending.removeValue(forKey: next.id)?.stopAccessingSecurityScopedResource()
            targets[next.id] = nil
        }
        if next.incoming, next.stage == .offered, !seen {
            unseen.insert(next.id)
        } else {
            unseen.remove(next.id)
        }
        let row = next.withoutProgress
        let stays = next.stays(after: index.map { all[$0].stage })
        if let index {
            if !stays { all.remove(at: index) } else if all[index] != row { all[index] = row }
        } else if stays {
            all.insert(row, at: all.firstIndex { $0.atMs > row.atMs } ?? all.count)
        }
    }

    func seen(_ userId: String) { unseen.subtract(with(userId).map(\.id)) }

    func forget(_ id: String) {
        client.transfer(command: .forget(value: id))
        all.removeAll { $0.id == id }
    }

    func send(_ file: URL, to userId: String, personalData: PersonalDataChoice?) {
        if file.startAccessingSecurityScopedResource() {
            let size = try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize
            offered.append(Source(userId: userId, size: size.map(UInt64.init), file: file))
        }
        client.transfer(command: .send(userId: userId, path: file.path, personalData: personalData))
    }

    func accept(_ transfer: Transfer) {
        let manager = FileManager.default
        guard let folder = try? manager.url(
            for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        ) else {
            toasts.error("Couldn't save the file. Check the free space of your phone.")
            return
        }
        let exists = { (name: String) in manager.fileExists(atPath: folder.appendingPathComponent(name).path) }
        let name = freeName(safeName(transfer.name)) { name in
            targets.values.contains(name) || exists(name) || exists(name + partEnding)
        }
        targets[transfer.id] = name
        client.transfer(command: .accept(id: transfer.id, path: folder.appendingPathComponent(name).path))
    }

    func end(_ id: String) { client.transfer(command: .end(value: id)) }

    func open(_ transfer: Transfer) {
        guard case .finished(let path) = transfer.stage, let file = received(path) else {
            missing.insert(transfer.id)
            return
        }
        if !preview(file), !share(file) {
            toasts.error("There is no app on this phone that opens this file.")
        }
    }

    func reset() {
        for file in offered.map(\.file) + sending.values { file.stopAccessingSecurityScopedResource() }
        offered = []
        sending = [:]
        targets = [:]
        all = []
        done = [:]
        missing = []
        unseen = []
    }

    private func claim(_ transfer: Transfer) {
        guard let index = offered.firstIndex(where: {
            $0.userId == transfer.userId && ($0.size == nil || $0.size == transfer.size)
        }) else { return }
        for refused in offered[..<index] { refused.file.stopAccessingSecurityScopedResource() }
        sending[transfer.id] = offered[index].file
        offered.removeSubrange(...index)
    }
}

extension TransferStage {
    var running: Bool {
        switch self {
        case .connecting, .running: true
        default: false
        }
    }

    var ended: Bool { self != .offered && !running }
}

extension Transfer {
    func stays(after before: TransferStage?) -> Bool {
        switch stage {
        case .cancelled: before?.running == true
        case .expired: !incoming
        default: true
        }
    }

    var withoutProgress: Transfer {
        guard case .running = stage else { return self }
        var still = self
        still.stage = .running(done: 0)
        return still
    }

    func status(_ person: String?, done: UInt64, missing: Bool) -> String {
        let other = person ?? "your other device"
        return switch stage {
        case .offered where incoming: "\(sizeLabel(size)), sent directly"
        case .offered: "\(sizeLabel(size)), waiting for \(other)"
        case .connecting: "Connecting"
        case .running: "\(sizeLabel(done)) of \(sizeLabel(size))"
        case .finished where missing: "This file is no longer on this phone."
        case .finished: "\(sizeLabel(size)), \(incoming ? "saved" : "received")"
        case .declined: incoming ? "You declined this file" : "\(person ?? "Your other device") declined this file"
        case .cancelled: "Cancelled"
        case .expired: "No answer from \(other). Upload the file instead."
        case .failed(let reason): reason
        }
    }
}

private func received(_ path: String) -> URL? {
    let manager = FileManager.default
    let name = URL(fileURLWithPath: path).lastPathComponent
    guard let file = manager.urls(for: .documentDirectory, in: .userDomainMask).first?.appendingPathComponent(name),
          manager.fileExists(atPath: file.path)
    else { return nil }
    return file
}

func freeName(_ name: String, taken: (String) -> Bool) -> String {
    guard taken(name) else { return name }
    let stem = (name as NSString).deletingPathExtension
    let ending = (name as NSString).pathExtension
    var number = 2
    while true {
        let next = ending.isEmpty ? "\(stem) \(number)" : "\(stem) \(number).\(ending)"
        if !taken(next) { return next }
        number += 1
    }
}
