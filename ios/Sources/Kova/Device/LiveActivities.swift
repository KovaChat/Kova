import ActivityKit
import KovaActivity
import KovaCore
import SwiftUI

@MainActor
final class LiveActivities {
    private var call: Activity<CallActivity>?
    private var upload: Activity<UploadActivity>?
    private var uploadRoom: String?

    private var allowed: Bool { ActivityAuthorizationInfo().areActivitiesEnabled }

    func call(_ state: CallState?, room: String, startedAt: Date?) {
        guard let state else {
            end(call)
            call = nil
            return
        }
        let content = CallActivity.ContentState(
            people: Set(state.participants.map(\.userId)).count,
            muted: state.muted,
            connecting: state.connection != .connected,
            startedAt: startedAt
        )
        if let call, call.attributes.room == room {
            Task { await call.update(ActivityContent(state: content, staleDate: nil)) }
        } else {
            end(call)
            call = start(CallActivity(room: room), content)
        }
    }

    func uploads(_ rows: [ChatRow], room: String) {
        let sending = rows.compactMap { $0.text?.message.uploadPercent }
        guard !sending.isEmpty else {
            if uploadRoom == room {
                end(upload)
                upload = nil
                uploadRoom = nil
            }
            return
        }
        let percent = sending.map(Int.init).reduce(0, +) / sending.count
        let content = UploadActivity.ContentState(files: sending.count, percent: percent)
        if let upload, uploadRoom == room {
            Task { await upload.update(ActivityContent(state: content, staleDate: nil)) }
        } else {
            end(upload)
            upload = start(UploadActivity(room: room), content)
            uploadRoom = room
        }
    }

    private func start<Kind: ActivityAttributes>(_ attributes: Kind, _ content: Kind.ContentState) -> Activity<Kind>? {
        guard allowed else { return nil }
        return try? Activity.request(attributes: attributes, content: ActivityContent(state: content, staleDate: nil))
    }

    private func end(_ activity: Activity<CallActivity>?) {
        guard let activity else { return }
        Task { await activity.end(nil, dismissalPolicy: .immediate) }
    }

    private func end(_ activity: Activity<UploadActivity>?) {
        guard let activity else { return }
        Task { await activity.end(nil, dismissalPolicy: .immediate) }
    }
}
