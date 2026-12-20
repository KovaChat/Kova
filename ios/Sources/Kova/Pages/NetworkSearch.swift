import KovaCore
import SwiftUI

struct NetworkSearch: View {
    let state: AppState
    let network: Network
    let onDone: () -> Void
    @State private var rooms = true
    @State private var values: [String]

    init(state: AppState, network: Network, onDone: @escaping () -> Void) {
        self.state = state
        self.network = network
        self.onDone = onDone
        _values = State(initialValue: Self.preset(network, rooms: true))
    }

    private var fields: [NetworkField] { rooms ? network.roomFields : network.personFields }

    var body: some View {
        let directory = state.directory
        VStack(alignment: .leading, spacing: Sizes.gap) {
            ChoiceBar(labels: ["Find a room", "Find a person"], selected: rooms ? 0 : 1) { picked in
                rooms = picked == 0
                values = Self.preset(network, rooms: rooms)
            }
            ForEach(Array(fields.enumerated()), id: \.offset) { index, field in
                Field(text: value(index), hint(field), keyboard: .url, onDone: find)
            }
            KovaButton("Find", enabled: !fields.isEmpty, onClick: find)
            switch directory.onNetwork {
            case nil:
                if directory.searchingNetwork { Spinner() }
            case .failed(let problem):
                Note(problem.message, color: Palette.error)
            case .loaded(let found):
                if found.isEmpty { Note("Nobody and nothing found there.") }
                ForEach(found, id: \.self) { address in
                    let person = address.hasPrefix("@")
                    ListRow(address, trailing: {
                        KovaButton(person ? "Message" : "Open") {
                            onDone()
                            if person { state.join(address) } else { _ = state.lookAt(address) }
                        }
                    })
                }
            }
        }
    }

    private static func preset(_ network: Network, rooms: Bool) -> [String] {
        let given = Dictionary(network.preset.map { ($0.id, $0.name) }) { _, last in last }
        return (rooms ? network.roomFields : network.personFields).map { given[$0.key] ?? "" }
    }

    private func hint(_ field: NetworkField) -> String {
        field.placeholder.isEmpty ? field.key : "\(field.key), like \(field.placeholder)"
    }

    private func value(_ index: Int) -> Binding<String> {
        Binding(
            get: { values.indices.contains(index) ? values[index] : "" },
            set: { if values.indices.contains(index) { values[index] = $0 } }
        )
    }

    private func find() {
        let id = nextRequestId()
        state.directory.findOnNetwork(id)
        let filled = zip(fields, values).map { field, value in
            FieldValue(key: field.key, value: value.trimmingCharacters(in: .whitespacesAndNewlines))
        }
        state.client.explore(
            command: .findOnNetwork(
                id: id, protocol: network.protocol, rooms: rooms, fields: filled.filter { !$0.value.isEmpty }
            )
        )
    }
}
