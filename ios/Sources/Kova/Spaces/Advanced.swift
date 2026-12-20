import KovaCore
import SwiftUI

private let shownVersions = 5

@MainActor @Observable
final class Advanced {
    @ObservationIgnored private let standard: String
    let versions: [RoomVersion]
    var chosen: Int
    var creators = ""

    init(standard: String, available: [RoomVersion]) {
        self.standard = standard
        let stable = available.filter(\.stable).enumerated().sorted { one, two in
            (Int(one.element.id) ?? Int.max, one.offset) < (Int(two.element.id) ?? Int.max, two.offset)
        }
        versions = stable.suffix(shownVersions).map(\.element)
        chosen = versions.firstIndex { $0.id == standard } ?? -1
    }

    private var picked: RoomVersion? { versions.indices.contains(chosen) ? versions[chosen] : nil }

    var extraCreators: Bool { picked?.extraCreators == true }

    var version: String? { picked.map(\.id).flatMap { $0 == standard ? nil : $0 } }

    var users: [String] {
        guard extraCreators else { return [] }
        return creators.trimmingCharacters(in: .whitespacesAndNewlines)
            .split { $0 == "," || $0 == " " }
            .map(String.init)
            .filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
    }

    var problem: String? {
        users.first { !isUserId($0) }.map { "\($0) is not a Matrix ID like @name:example.org." }
    }
}

func isUserId(_ text: String) -> Bool {
    guard text.hasPrefix("@"), let colon = text.firstIndex(of: ":") else { return false }
    let name = text[text.index(after: text.startIndex)..<colon]
    let server = text[text.index(after: colon)...]
    return !name.isEmpty && !server.isEmpty
}

struct AdvancedFields: View {
    @Bindable var model: Advanced

    var body: some View {
        Labeled("Room version") {
            ChoiceBar(labels: model.versions.map(\.id), selected: model.chosen) { model.chosen = $0 }
        }
        if model.extraCreators {
            Labeled("Other creators") {
                Field(text: $model.creators, "@name:example.org, @other:example.org", keyboard: .url)
            }
            Note("They get the same rank as you, above every admin, and nobody can take it away.")
        }
    }
}
