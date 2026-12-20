import KithCore
import SwiftUI

struct Overlays: View {
    let state: AppState

    var body: some View {
        if let overlay = state.overlay {
            shown(overlay.kind) { if state.overlay?.id == overlay.id { state.overlay = nil } }
                .id(overlay.id)
        }
    }

    @ViewBuilder
    private func shown(_ kind: Overlay.Kind, close: @escaping () -> Void) -> some View {
        switch kind {
        case .menu, .selectText, .endPoll, .reason, .add, .newPoll, .picker, .personalData, .reactions,
             .readers, .copyEmoji, .source, .forward, .chatMenu, .transferMenu:
            messages(kind, close)
        case .room, .space, .category, .addMenu, .create, .delete, .leaveSpace, .leave, .roomCard, .peek:
            rooms(kind, close)
        default: others(kind, close)
        }
    }

    @ViewBuilder
    private func messages(_ kind: Overlay.Kind, _ close: @escaping () -> Void) -> some View {
        switch kind {
        case .menu(let row, let conversation):
            if let chat = state.chat {
                MessageMenu(
                    state: state, chat: chat, row: row, conversation: conversation, onClosed: close
                )
            }
        case .selectText(let text): SelectTextSheet(text: text, onClosed: close)
        case .endPoll(let id, let conversation):
            Prompt(
                "End this poll?",
                accept: "End poll",
                hint: "Nobody can vote anymore, and everyone sees the results.",
                onAccept: {
                    conversation.composer.poll(.end(value: id))
                    close()
                },
                onClose: close
            )
        case .reason(let ask): ReasonPrompt(state: state, ask: ask, onClosed: close)
        case .add(let composer): AddSheet(state: state, composer: composer, onClosed: close)
        case .newPoll(let composer, let question, let edited):
            PollSheet(composer: composer, question: question, edited: edited, onClosed: close)
        case .picker(let target): PickerSheet(state: state, target: target, onClosed: close)
        case .personalData(let question): PersonalSheet(state: state, question: question, onClosed: close)
        case .reactions(let message): ReactionsSheet(state: state, message: message, onClosed: close)
        case .readers(let users): ReadersSheet(state: state, users: users, onClosed: close)
        case .copyEmoji(let sources): CopyEmojiSheet(state: state, sources: sources, onClosed: close)
        case .source: SourceSheet(state: state, onClosed: close)
        case .forward(let id):
            RoomPickerSheet(
                state: state, title: "Forward to which room?", onPick: { state.forward(id, to: $0) }, onClosed: close
            )
        case .transferMenu(let transfer): TransferMenu(state: state, transfer: transfer, onClosed: close)
        case .chatMenu(let chat): ChatMenu(state: state, chat: chat, onClosed: close)
        default: EmptyView()
        }
    }

    @ViewBuilder
    private func rooms(_ kind: Overlay.Kind, _ close: @escaping () -> Void) -> some View {
        switch kind {
        case .room(let row): RoomMenu(state: state, row: row, onClosed: close)
        case .space(let id): SpaceMenu(state: state, id: id, onClosed: close)
        case .category(let id, let name):
            CategoryMenu(state: state, id: id, name: name, onClosed: close)
        case .addMenu: AddMenu(state: state, onClosed: close)
        case .create(let target): CreateSheet(state: state, target: target, onClosed: close)
        case .delete(let spaceId, let id, let name, let category):
            DeletePrompt(
                state: state, spaceId: spaceId, id: id, name: name, category: category, onClosed: close
            )
        case .leaveSpace(let id, let name):
            LeaveSpacePrompt(state: state, id: id, name: name, onClosed: close)
        case .leave(let id, let name, let direct):
            LeavePrompt(state: state, id: id, name: name, direct: direct, onClosed: close)
        case .roomCard(let address): RoomCard(state: state, address: address, onClosed: close)
        case .peek(let name, let model):
            PeekSheet(state: state, name: name, model: model, onClosed: close)
        default: EmptyView()
        }
    }

    @ViewBuilder
    private func others(_ kind: Overlay.Kind, _ close: @escaping () -> Void) -> some View {
        switch kind {
        case .confirm(let title, let accept, let hint, let danger, let onAccept):
            Prompt(
                title,
                accept: accept,
                hint: hint,
                danger: danger,
                onAccept: {
                    close()
                    onAccept()
                },
                onClose: close
            )
        case .jumpToDate(let jump): DatePrompt(state: state, jump: jump, onClosed: close)
        case .viewer(let slides, let index, let spot):
            MediaViewer(state: state, slides: slides, at: index, spot: spot, onClosed: close)
        case .status: StatusSheet(state: state, onClosed: close)
        case .unlock: UnlockPrompt(state: state, onClosed: close)
        case .unverified: UnverifiedPrompt(state: state, onClosed: close)
        case .scanToLink:
            QrScanPrompt(
                hint: "Choose to log in with a QR code on the new device, then scan the code it shows.",
                onCode: { state.client.qrLogin(command: .scan(value: $0)) },
                onClosed: close
            )
        case .scanToLogIn:
            QrScanPrompt(
                hint: "On a device where you are logged in, open its settings and choose to link a new device.",
                onCode: { state.client.loginByScanning(code: $0) },
                onClosed: close
            )
        case .asked(let form): FormPrompt(form: form, onClosed: close)
        case .joinCall(let roomId): JoinSheet(state: state, roomId: roomId, onClosed: close)
        case .soundMenu(let sound, let pack):
            SoundMenu(state: state, sound: sound, pack: pack, onClosed: close)
        case .soundPack(let pack): SoundPackMenu(state: state, pack: pack, onClosed: close)
        case .sound(let userId, let name):
            SoundSheet(state: state, userId: userId, name: name, onClosed: close)
        case .profile(let userId, let name, let avatar):
            ProfileSheet(
                state: state, userId: userId, name: name, avatar: avatar, onClosed: close
            )
        default: EmptyView()
        }
    }
}
