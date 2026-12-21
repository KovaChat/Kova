import KovaCore
import SwiftUI

struct OpenBridge: Equatable {
    let bridge: Bridge
    var step: BridgeStep?
}

@MainActor @Observable
final class BridgesModel {
    @ObservationIgnored private let client: Client
    private(set) var known: [Bridge]?
    private(set) var opened: OpenBridge?

    init(_ client: Client) { self.client = client }

    func handle(_ event: BridgeEvent) -> Problem? {
        switch event {
        case .bridges(let value): known = value
        case .state(let network, let state):
            if let index = known?.firstIndex(where: { $0.network == network }) { known?[index].state = state }
        case .step(let network, let step):
            if let opened, opened.step != nil, opened.bridge.network == network { self.opened?.step = step }
        case .failed(let problem): return problem
        }
        return nil
    }

    func open(_ bridge: Bridge) { opened = OpenBridge(bridge: bridge) }

    func connect(_ method: String) {
        guard let opened else { return }
        client.bridges(command: .connect(network: opened.bridge.network, method: method))
        self.opened?.step = .working
    }

    func answer(_ text: String) {
        guard !text.trimmed.isEmpty else { return }
        client.bridges(command: .answer(value: text.trimmed))
        opened?.step = .working
    }

    func close() {
        client.bridges(command: .cancel)
        opened = nil
    }
}
