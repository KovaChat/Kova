import KovaCore
import SwiftUI

private let jumpTitle = "Jump to a date"
private let firstDay = Date(timeIntervalSince1970: 0)

func dayRange(of date: Date, in calendar: Calendar) -> Range<UInt64>? {
    guard let day = calendar.dateInterval(of: .day, for: date) else { return nil }
    let ms = { (moment: Date) in UInt64(max(moment.timeIntervalSince1970 * 1000, 0)) }
    return ms(day.start)..<ms(day.end)
}

@MainActor @Observable
final class DateJump {
    let roomId: String
    var day = Date()
    private(set) var looking = false
    private(set) var problem: String?

    init(roomId: String) { self.roomId = roomId }

    func look(_ client: Client) {
        guard !looking, let range = dayRange(of: day, in: .autoupdatingCurrent) else { return }
        looking = true
        problem = nil
        client.room(command: .findDate(roomId: roomId, fromMs: range.lowerBound, untilMs: range.upperBound))
    }

    func found(_ answer: DateAnswer) -> String? {
        guard looking else { return nil }
        looking = false
        switch answer {
        case .loaded(let eventId?): return eventId
        case .loaded(nil): problem = "Nothing was sent on that day."
        case .failed(let failure): problem = failure.message
        }
        return nil
    }
}

struct DatePrompt: View {
    let state: AppState
    @Bindable var jump: DateJump
    let onClosed: () -> Void

    var body: some View {
        Prompt(
            jumpTitle,
            accept: "Jump",
            hint: "Opens the first message of that day.",
            enabled: !jump.looking,
            error: jump.problem,
            onAccept: { jump.look(state.client) },
            onClose: onClosed
        ) {
            DatePicker("Day", selection: $jump.day, in: firstDay...Date(), displayedComponents: .date)
                .datePickerStyle(.graphical)
                .tint(Palette.accent)
                .disabled(jump.looking)
            if jump.looking {
                KovaText("Looking for the first message of that day", style: .label, color: Palette.muted)
            }
        }
    }
}

struct JumpToDateRow: View {
    let state: AppState
    let roomId: String
    let sheet: SheetScope

    var body: some View {
        if state.features.jumpToDate {
            MenuRow(Icons.calendar, jumpTitle) { sheet.close { state.show(.jumpToDate(DateJump(roomId: roomId))) } }
        }
    }
}
