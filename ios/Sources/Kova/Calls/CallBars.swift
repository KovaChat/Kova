import KovaCore
import SwiftUI

struct CallStatus: View {
    let model: CallModel

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            Line(text(context.date), style: .label, color: Palette.live)
        }
    }

    private func text(_ now: Date) -> String {
        if model.state?.moving == true { return "Moving the call here" }
        return switch model.state?.connection {
        case .connecting: "Connecting"
        case .reconnecting: "Reconnecting"
        default: model.startedAt.map { callLength(Int(now.timeIntervalSince($0))) } ?? "Connected"
        }
    }
}

struct CallBar: View {
    let state: AppState

    var body: some View {
        let model = state.call
        if let call = model.state {
            if !model.open { running(call, model) }
        } else if let elsewhere = model.elsewhere {
            ElsewhereBar(state: state, call: elsewhere)
        }
    }

    private func running(_ call: CallState, _ model: CallModel) -> some View {
        HStack(spacing: Sizes.gap) {
            Glyph(Icons.volume, color: Palette.live)
            Line(state.placeName(call.roomId))
            CallStatus(model: model).frame(maxWidth: .infinity, alignment: .leading)
            IconButton(call.muted ? Icons.microphoneOff : Icons.microphone, call.muted ? "Unmute" : "Mute", color: call.muted ? Palette.error : Palette.text) {
                model.toggleMute()
            }
            IconButton(Icons.hangUp, "Disconnect", color: Palette.error) { state.client.leaveCall() }
        }
        .padding(.leading, Sizes.padding)
        .padding(.trailing, Sizes.gap / 2)
        .background(Palette.field.ignoresSafeArea(edges: .top))
        .contentShape(Rectangle())
        .onTapGesture { model.show(true) }
        .accessibilityAction(named: "Call view") { model.show(true) }
    }
}

struct IncomingBar: View {
    let state: AppState

    var body: some View {
        if let call = state.device?.incoming {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Sizes.gap) {
                    caller(call)
                    Spacer(minLength: Sizes.gap)
                    buttons(call)
                }
                VStack(alignment: .trailing, spacing: Sizes.gap) {
                    caller(call).frame(maxWidth: .infinity, alignment: .leading)
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: Sizes.gap) { buttons(call) }
                        VStack(alignment: .trailing, spacing: Sizes.gap) { buttons(call) }
                    }
                }
            }
            .padding(.horizontal, Sizes.padding)
            .padding(.vertical, Sizes.gap)
            .frame(maxWidth: .infinity)
            .background(Palette.field.ignoresSafeArea(edges: .top))
            .onChange(of: call.roomId, initial: true) {
                UIAccessibility.post(notification: .announcement, argument: "\(callLabel(call)), \(call.name)")
            }
        }
    }

    private func caller(_ call: IncomingCall) -> some View {
        HStack(spacing: Sizes.fieldPadding) {
            Avatar(call.userId, call.avatar, size: Sizes.avatarTimeline)
            VStack(alignment: .leading, spacing: 0) {
                Line(call.name, style: .strong)
                Line(callLabel(call), style: .label)
            }
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private func buttons(_ call: IncomingCall) -> some View {
        KovaButton("Decline", kind: .danger) { state.client.declineCall() }
        KovaButton("Answer", kind: .primary) {
            state.withMicrophone {
                state.client.answerCall()
                state.page = nil
                state.openRoom(call.roomId)
            }
        }
    }
}
