import KovaCore
import SwiftUI

let picturesAndVideos = "Pictures and videos"
let standardPreviews = MediaPreviewSettings(media: .everywhere, invitePictures: true, rooms: [:])
private let choices: [(MediaPreviews, String)] = [
    (.everywhere, "In all rooms"), (.privateRooms, "Only in private rooms"), (.never, "Never"),
]
private let roomChoices: [(RoomMediaPreviews, String, Icon)] = [
    (.likeOthers, "Like my other rooms", Icons.image), (.show, "Show", Icons.eye), (.hide, "Don't show", Icons.eyeOff),
]

struct PreviewsGroup: View {
    let state: AppState

    var body: some View {
        let client = state.client
        SettingsGroup(picturesAndVideos) {
            ListRow("Show pictures and videos", detail: "Hidden ones are only loaded when you choose to see them.")
            ForEach(choices, id: \.1) { choice, label in
                RadioRow(label, selected: state.mediaPreviews.media == choice) {
                    client.mediaPreviews(command: .setMedia(value: choice))
                }
            }
            SwitchRow(
                "Show pictures of invites",
                on: state.mediaPreviews.invitePictures,
                detail: "The picture of the room or of the person who invites you."
            ) { client.mediaPreviews(command: .setInvitePictures(value: $0)) }
        }
    }
}

struct PreviewRows: View {
    let state: AppState
    let id: String
    let sheet: SheetScope

    var body: some View {
        let current = state.mediaPreviews.rooms[id] ?? .likeOthers
        ForEach(roomChoices, id: \.1) { choice, label, icon in
            MenuRow(icon, label, checked: choice == current) {
                sheet.close { state.client.mediaPreviews(command: .setRoom(roomId: id, previews: choice)) }
            }
        }
    }
}
