import SwiftUI

extension EnvironmentValues {
    @Entry var avatars: Avatars? = nil
    @Entry var pictures: Pictures? = nil
    @Entry var emojiImages: Pictures? = nil
    @Entry var previews: PreviewsModel? = nil
    @Entry var preferences: Preferences? = nil
    @Entry var people: PeopleModel? = nil
    @Entry var blocks: Blocks? = nil
    @Entry var call: CallModel? = nil
}

extension View {
    @MainActor
    func kovaEnvironment(_ state: AppState) -> some View {
        environment(\.avatars, state.avatars)
            .environment(\.pictures, state.pictures)
            .environment(\.emojiImages, state.emoji.images)
            .environment(\.previews, state.previews)
            .environment(\.preferences, state.preferences)
            .environment(\.people, state.people)
            .environment(\.blocks, state.blocks)
            .environment(\.call, state.call)
            .environment(\.openURL, OpenURLAction { url in
                state.openLink(url.absoluteString)
                return .handled
            })
            .tint(Palette.accent)
    }
}
