import KovaCore
import SwiftUI

struct SpaceProfileForm: View {
    let state: AppState
    let id: String
    let onDone: () -> Void
    @State private var nickname = ""
    @State private var picture = AvatarChange.keep

    var body: some View {
        SheetForm(
            "Save",
            hint: "Used in this space and its rooms. Leave the nickname empty to use your global name. Changing your global name later replaces it.",
            onAccept: save
        ) {
            HStack(spacing: Sizes.fieldPadding) {
                PictureTile(path: chosen, label: "Change picture", toasts: state.toasts) {
                    picture = .set(value: $0)
                }
                Field(text: $nickname, "Nickname", onDone: save)
            }
            SwitchRow(
                "Use global picture",
                on: picture == .remove,
                detail: chosen != nil ? nil
                    : picture == .remove ? "Uses your global picture." : "Keeps your current picture in this space."
            ) { picture = $0 ? .remove : .keep }
        }
    }

    private var chosen: String? {
        if case .set(let path) = picture { path } else { nil }
    }

    private func save() {
        state.client.profile(
            command: .setServerProfile(
                spaceId: id,
                name: nickname.trimmed.isEmpty ? nil : nickname.trimmed,
                avatar: picture
            )
        )
        onDone()
    }
}
