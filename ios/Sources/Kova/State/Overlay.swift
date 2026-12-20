import KovaCore
import SwiftUI

struct Overlay: Identifiable {
    let id = UUID()
    let kind: Kind

    enum Kind {
        case menu(TextRow, Conversation)
        case selectText(String)
        case endPoll(MessageId, Conversation)
        case reason(Ask)
        case add(ComposerModel)
        case newPoll(ComposerModel, question: String = "", edited: (id: MessageId, poll: Poll)? = nil)
        case picker(PickerTarget)
        case personalData(PersonalQuestion)
        case leave(id: String, name: String, direct: Bool)
        case roomCard(address: String)
        case chatMenu(ChatModel)
        case reactions(Message)
        case readers([String])
        case copyEmoji([CopySource])
        case peek(name: String, PeekModel)
        case source(MessageId)
        case forward(MessageId)
        case confirm(
            title: String, accept: String, hint: String, danger: Bool = false,
            onAccept: () -> Void
        )
        case room(RoomRow)
        case space(String)
        case category(id: String, name: String)
        case addMenu
        case create(CreateTarget?)
        case delete(spaceId: String, id: String, name: String, category: Bool)
        case leaveSpace(id: String, name: String)
        case status
        case unlock
        case unverified
        case scanToLink
        case scanToLogIn
        case asked(AskedForm)
        case joinCall(roomId: String)
        case soundMenu(Sound, SoundPack)
        case soundPack(SoundPack)
        case transferMenu(Transfer)
        case sound(userId: String, name: String)
        case jumpToDate(DateJump)
        case viewer([ViewerPage], at: Int, PictureSpot)
        case profile(userId: String, name: String, avatar: MediaRef?)
    }
}

enum Ask {
    case moderate(roomId: String, userId: String, name: String, moderation: Moderation)
    case delete(MessageId)
    case report(ReportTarget, name: String)
}

indirect enum Page: Equatable {
    case find
    case explore
    case inbox
    case myDevices
    case invites
    case settings
    case roomSettings(id: String, back: Page? = nil)
    case invite(id: String, back: Page? = nil)
}
