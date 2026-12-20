import KovaCore
import SwiftUI

private let mappedPrefix = "::ffff:"

func shownAddress(_ ip: String?) -> String? {
    guard let ip else { return nil }
    return ip.hasPrefix(mappedPrefix) ? String(ip.dropFirst(mappedPrefix.count)) : ip
}

struct SessionsPage: View {
    let state: AppState
    let back: () -> Void

    var body: some View {
        let model = state.settings
        SettingsPage(
            "Sessions",
            hint: "The devices and apps where you are logged in. Log out the ones you don't know.",
            onBack: back
        ) {
            let codes = state.features.loginCodes || model.loginCode != nil
            if model.qrOffered || codes {
                SettingsGroup("Another device") {
                    if model.qrOffered {
                        ListRow(
                            "Log in with a QR code",
                            detail: "Scan it with Kova or Element X on a new device. It is logged in and verified in one go."
                        )
                        HStack(spacing: Sizes.gap) {
                            KovaButton("Show the code") { state.client.qrLogin(command: .showCode) }
                            KovaButton("Scan their code") { state.show(.scanToLink) }
                        }
                        .padding(Sizes.fieldPadding)
                    }
                    if codes { LoginCodeRows(state: state) }
                }
            }
            SettingsGroup("Logged in") {
                if let devices = model.devices {
                    if devices.isEmpty {
                        Note("No sessions found.")
                    }
                    ForEach(devices.filter(\.current) + devices.filter { !$0.current }, id: \.id) {
                        Session(state: state, device: $0)
                    }
                } else {
                    Note("Loading your sessions")
                }
            }
        }
        .onDisappear { model.forgetLoginCode() }
    }
}

private struct Session: View {
    let state: AppState
    let device: Device
    @State private var open = false
    @State private var name: String?

    var body: some View {
        let seen = device.lastSeenMs.map { "last seen " + ago($0, nowMs()) } ?? "never seen online"
        let address = shownAddress(device.lastSeenIp).map { " from \($0)" } ?? ""
        ListRow(
            device.current ? "\(device.name) (this device)" : device.name,
            detail: "\(seen)\(address), \(device.id)",
            onClick: { open.toggle() },
            leading: {
            Glyph(
                device.verified ? Icons.shieldCheck : Icons.shieldAlert,
                color: device.verified ? Palette.textSecondary : Palette.error,
                label: device.verified ? "Verified" : "Not verified"
            )
            }
        )
        if open {
            if name == nil { actions } else { rename }
        }
    }

    private var rename: some View {
        VStack(alignment: .leading, spacing: Sizes.gap) {
            Field(text: Binding(get: { name ?? "" }, set: { name = $0 }), "Session name", focused: true, onDone: save)
            KovaText("People you talk to can see session names, so leave private details out.", style: .label)
            HStack(spacing: Sizes.gap) {
                KovaButton("Rename", kind: .primary, enabled: name?.trimmed.isEmpty == false, onClick: save)
                KovaButton("Cancel", kind: .quiet) { name = nil }
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .padding(.bottom, Sizes.gap)
    }

    private func save() {
        guard let typed = name?.trimmed, !typed.isEmpty else { return }
        name = nil
        state.client.security(command: .renameDevice(deviceId: device.id, name: typed))
        state.client.security(command: .loadDevices)
    }

    private var actions: some View {
        HStack(spacing: Sizes.gap) {
            KovaButton("Rename", kind: .quiet) { name = device.name }
            if !device.current {
                if !device.verified {
                    KovaButton("Verify") {
                        state.client.security(command: .verifyOwnDevice(value: device.id))
                    }
                }
                KovaButton("Log out", kind: .danger) {
                    state.show(
                        .confirm(
                            title: "Log out \(device.name)?",
                            accept: "Log out",
                            hint: "That device needs to log in again to see your messages.",
                            danger: true,
                            onAccept: {
                                state.client.security(
                                    command: .signOut(deviceId: device.id, password: nil)
                                )
                            }
                        )
                    )
                }
            }
        }
        .padding(.horizontal, Sizes.fieldPadding)
    }
}

func nowMs() -> UInt64 { UInt64(max(Date().timeIntervalSince1970 * 1000, 0)) }
