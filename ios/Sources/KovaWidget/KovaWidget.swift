import ActivityKit
import KovaActivity
import SwiftUI
import WidgetKit

private let background = Color(red: 0.039, green: 0.039, blue: 0.039)
private let text = Color(red: 0.863, green: 0.863, blue: 0.863)
private let muted = Color(red: 0.431, green: 0.431, blue: 0.431)
private let live = Color(red: 0.435, green: 0.596, blue: 0.424)
private let error = Color(red: 0.639, green: 0.365, blue: 0.443)
private let accent = Color(red: 0.353, green: 0.478, blue: 0.659)

@main
struct KovaWidgets: WidgetBundle {
    var body: some Widget {
        CallWidget()
        UploadWidget()
    }
}

private func peopleText(_ count: Int) -> String {
    count == 1 ? "1 person" : "\(count) people"
}

private struct CallStatus: View {
    let state: CallActivity.ContentState

    var body: some View {
        if state.connecting {
            Text(verbatim: "Connecting")
        } else if let started = state.startedAt {
            Text(timerInterval: started...Date.distantFuture, countsDown: false)
        } else {
            Text(verbatim: "Connected")
        }
    }
}

struct CallWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: CallActivity.self) { context in
            HStack(spacing: 12) {
                Image(systemName: "phone.fill").foregroundStyle(live)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: context.attributes.room).font(.headline).foregroundStyle(text).lineLimit(1)
                    HStack(spacing: 6) {
                        CallStatus(state: context.state).foregroundStyle(live)
                        Text(verbatim: peopleText(context.state.people)).foregroundStyle(muted)
                    }
                    .font(.subheadline)
                }
                Spacer()
                if context.state.muted {
                    Image(systemName: "mic.slash.fill").foregroundStyle(error).accessibilityLabel("Muted")
                }
            }
            .padding(16)
            .activityBackgroundTint(background)
            .activitySystemActionForegroundColor(text)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Image(systemName: "phone.fill").foregroundStyle(live)
                }
                DynamicIslandExpandedRegion(.center) {
                    Text(verbatim: context.attributes.room).lineLimit(1).foregroundStyle(text)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    if context.state.muted {
                        Image(systemName: "mic.slash.fill").foregroundStyle(error).accessibilityLabel("Muted")
                    }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    HStack {
                        CallStatus(state: context.state).foregroundStyle(live)
                        Spacer()
                        Text(verbatim: peopleText(context.state.people)).foregroundStyle(muted)
                    }
                }
            } compactLeading: {
                Image(systemName: "phone.fill").foregroundStyle(live)
            } compactTrailing: {
                CallStatus(state: context.state).foregroundStyle(live).frame(maxWidth: 52)
            } minimal: {
                Image(systemName: context.state.muted ? "mic.slash.fill" : "phone.fill")
                    .foregroundStyle(context.state.muted ? error : live)
            }
        }
    }
}

struct UploadWidget: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: UploadActivity.self) { context in
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Image(systemName: "arrow.up.circle.fill").foregroundStyle(accent)
                    Text(verbatim: title(context.state)).font(.headline).foregroundStyle(text)
                    Spacer()
                    Text(verbatim: "\(context.state.percent)%").foregroundStyle(muted)
                }
                Text(verbatim: context.attributes.room).font(.subheadline).foregroundStyle(muted).lineLimit(1)
                ProgressView(value: Double(context.state.percent), total: 100).tint(accent)
            }
            .padding(16)
            .activityBackgroundTint(background)
            .activitySystemActionForegroundColor(text)
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Image(systemName: "arrow.up.circle.fill").foregroundStyle(accent)
                }
                DynamicIslandExpandedRegion(.center) {
                    Text(verbatim: title(context.state)).foregroundStyle(text)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    ProgressView(value: Double(context.state.percent), total: 100).tint(accent)
                }
            } compactLeading: {
                Image(systemName: "arrow.up.circle.fill").foregroundStyle(accent)
            } compactTrailing: {
                Text(verbatim: "\(context.state.percent)%").foregroundStyle(text)
            } minimal: {
                ProgressView(value: Double(context.state.percent), total: 100).progressViewStyle(.circular).tint(accent)
            }
        }
    }

    private func title(_ state: UploadActivity.ContentState) -> String {
        state.files == 1 ? "Sending 1 file" : "Sending \(state.files) files"
    }
}
