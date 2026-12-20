import KovaCore
import SwiftUI

let kovaSource = "https://github.com/KovaChat/Kova"
let kovaNewBug = "\(kovaSource)/issues/new?template=bug.yml"
private let privacy = "https://kova.alessiodam.dev/privacy/"
private let unknown = "Unknown"

private struct Fact: Hashable {
    let label: String
    let value: String
}

@MainActor
private func facts(_ state: AppState) -> [Fact] {
    let info = Bundle.main.infoDictionary
    let version = info?["CFBundleShortVersionString"] as? String ?? unknown
    let build = info?["CFBundleVersion"] as? String ?? unknown
    #if DEBUG
    let kind = "debug"
    #else
    let kind = "release"
    #endif
    let details = state.settings.details
    let homeserver = details == nil ? "Asking your homeserver" : details?.serverSoftware ?? unknown
    return [
        Fact(label: "Version", value: "\(version) (\(build)), \(kind) build"),
        Fact(label: "Commit", value: buildCommit()),
        Fact(label: "System", value: "\(UIDevice.current.systemName) \(UIDevice.current.systemVersion)"),
        Fact(label: "Phone", value: "Apple \(modelIdentifier())"),
        Fact(label: "Push", value: "Not in this build"),
        Fact(label: "Homeserver", value: homeserver),
    ]
}

private func modelIdentifier() -> String {
    var system = utsname()
    uname(&system)
    let identifier = withUnsafeBytes(of: system.machine) { bytes in
        String(decoding: bytes.prefix { $0 != 0 }, as: UTF8.self)
    }
    return identifier.isEmpty ? unknown : identifier
}

private func report(_ facts: [Fact]) -> String {
    facts.map { "\($0.label): \($0.value)" }.joined(separator: "\n")
}

struct AboutPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        let found = facts(state)
        SettingsPage("About", hint: "What a bug report needs to know about your Kova.", onBack: back) {
            KovaButton("Copy all") {
                state.copy(report(found))
                state.toasts.info("Copied. Paste it into your bug report.")
            }
            KovaButton("Report a bug", kind: .quiet) { state.openLink(kovaNewBug) }
            KovaButton("Source code", kind: .quiet) { state.openLink(kovaSource) }
            KovaButton("Privacy policy", kind: .quiet) { state.openLink(privacy) }
            SettingsGroup("This Kova") {
                ForEach(found, id: \.self) { ListRow($0.label, detail: $0.value) }
            }
        }
    }
}
