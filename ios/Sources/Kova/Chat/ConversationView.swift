import KovaCore
import SwiftUI

private let fadeHeight: CGFloat = 20

struct ConversationView: View {
    let state: AppState
    let chat: ChatModel
    let conversation: Conversation
    let placeholder: String
    @State private var actions: ChatActions?
    @State private var scroll = TimelineScroll()
    @State private var highlighted: String?
    @State private var unreadSeen: String?
    @Environment(\.people) private var people

    var body: some View {
        let composer = conversation.composer
        let allowed = chat.room.may(\.sendMessages)
        VStack(spacing: 0) {
            ZStack(alignment: .bottom) {
                timeline
                overlays
            }
            .frame(maxHeight: .infinity)
            .overlay(alignment: .top) {
                LinearGradient(colors: [Palette.background, Palette.background.opacity(0)], startPoint: .top, endPoint: .bottom)
                    .frame(height: fadeHeight)
                    .allowsHitTesting(false)
            }
            if conversation.rootId == nil, let typing = typingText(chat.typing.map { people?.name($0.id, $0.name) ?? $0.name }) {
                Line(typing, style: .small)
                    .padding(.horizontal, Sizes.padding)
                    .padding(.vertical, Sizes.gap / 2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else if conversation.rootId == nil,
                      let excluded = excludedSentence(names: chat.excluded.map { people?.name($0.id, $0.name) ?? $0.name }) {
                KovaText(excluded, style: .small)
                    .padding(.horizontal, Sizes.padding)
                    .padding(.vertical, Sizes.gap / 2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if allowed, let completion = composer.completion {
                CompletionList(completion: completion) { composer.accept($0) }
            }
            if allowed, let error = composer.error {
                KovaText(error, style: .label, color: Palette.error)
                    .padding(.horizontal, Sizes.padding)
                    .padding(.vertical, Sizes.gap / 2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if conversation.rootId == nil, chat.room.replacedBy != nil {
                ReplacedBanner(state: state, room: chat.room)
            } else if !allowed {
                Note("You don't have permission to send messages in this room.")
                    .frame(maxWidth: .infinity, minHeight: Sizes.row)
            } else if let recorder = composer.recorder {
                VoiceBar(recorder: recorder, onDiscard: { composer.discardVoice() }, onSend: { composer.sendVoice() })
            } else {
                Composer(
                    composer: composer,
                    placeholder: placeholder,
                    task: task,
                    onAdd: { state.show(.add(composer)) },
                    onEmoji: openPicker,
                    onRecord: { startRecording(composer, state) }
                )
            }
        }
        .animation(
            conversation.focus == nil && scroll.atNewest ? Motion.move(Motion.Time.bar) : nil,
            value: composer.taskChanges
        )
        .onChange(of: allowed) { _, now in if !now { composer.recorder?.pause() } }
        .onAppear { if actions == nil { actions = ChatActions(state, chat, conversation) } }
        .onChange(of: conversation.target) { _, _ in land() }
        .onChange(of: conversation.rows) { _, rows in
            land()
            state.device?.calls.activities.uploads(rows, room: chat.room.name)
        }
        .onChange(of: composer.sent) { _, _ in scroll.toNewest() }
    }

    private var transfers: [Transfer] {
        conversation.rootId == nil ? chat.room.partner.map { state.transfers.with($0) } ?? [] : []
    }

    private var placed: PlacedRows {
        let transfers = transfers
        guard !transfers.isEmpty else {
            return PlacedRows(rows: conversation.folded).folded(except: conversation.expandedRuns)
        }
        return placeTransfers(
            transfers,
            in: conversation.rows,
            own: state.people.userId,
            reachedStart: conversation.reachedStart,
            atNewest: conversation.focus == nil
        )
        .folded(except: conversation.expandedRuns)
    }

    @ViewBuilder private var timeline: some View {
        let empty = conversation.rootId == nil && conversation.reachedStart && transfers.isEmpty
            && !conversation.rows.contains { $0.text != nil }
        if empty {
            RoomStart(state: state, room: chat.room)
        } else if conversation.loaded, let actions {
            TimelineTable(
                state: state,
                actions: actions,
                placed: placed,
                opened: conversation.opened,
                expandedRuns: conversation.expandedRuns,
                histories: chat.histories,
                highlighted: highlighted,
                reachedStart: conversation.reachedStart,
                showThread: conversation.rootId == nil,
                scroll: scroll,
                cameFrom: conversation.cameFrom,
                focused: conversation.focus != nil,
                onArrived: { conversation.arrived() },
                onNearStart: { conversation.loadOlder() },
                onNearEnd: { if conversation.focus != nil { conversation.loadNewer() } },
                onReading: { last in
                    if conversation.rootId == nil && conversation.focus == nil { chat.scrolledTo(last) }
                }
            )
        } else {
            MessageSkeleton().frame(maxHeight: .infinity, alignment: .top)
        }
    }

    @ViewBuilder private var overlays: some View {
        let newestFirst = Array(placed.rows.reversed())
        let unread = newestFirst.firstIndex { $0.text?.unreadStart == true }
        VStack(spacing: 0) {
            if let unread, let row = newestFirst[unread].text, unreadSeen != row.key {
                if scroll.lastVisible < unread {
                    UnreadBar(time: row.time) { conversation.jumpToUnread() }
                } else {
                    Color.clear.frame(height: 0).onAppear { unreadSeen = row.key }
                }
            }
            Spacer(minLength: 0)
            if scroll.firstVisible > 3 || conversation.focus != nil {
                HStack {
                    Spacer()
                    IconButton(Icons.arrowDown, "Jump to present", selected: true) {
                        if conversation.focus != nil { conversation.toNewest() } else { scroll.toNewest(moving: true) }
                    }
                    .background(Palette.selected, in: Shapes.small)
                    .padding(Sizes.padding)
                }
            }
        }
    }

    private var task: ComposerTask? {
        switch conversation.composer.target {
        case .new: return nil
        case .edit: return ComposerTask(icon: Icons.edit, title: "Editing message", text: "")
        case .reply(let id):
            let message = conversation.message(id.value)?.message
            let text = message.map(previewText) ?? ""
            return ComposerTask(icon: Icons.reply, title: "Replying to \(message?.senderName ?? "a message")", text: text)
        }
    }

    private func openPicker() {
        let composer = conversation.composer
        state.show(
            .picker(
                PickerTarget(
                    emoji: {
                        composer.insert(insertedText($0))
                        composer.focus()
                    },
                    gif: { gif, view in state.sendGif(gif, view, chat.room, conversation) },
                    sticker: chat.room.may(\.sendStickers) ? { composer.sticker($0) } : nil
                )
            )
        )
    }

    private func land() {
        guard let target = conversation.target,
              let row = conversation.rows.lazy.compactMap(\.text).first(where: { $0.message.id.value == target })
        else { return }
        highlighted = row.key
        conversation.landed()
        Task {
            try? await Task.sleep(for: .seconds(Motion.on ? Motion.Time.mark : Motion.Time.mark + Motion.Time.markFade))
            if highlighted == row.key { highlighted = nil }
        }
    }
}
