import KovaCore
import Network
import SwiftUI
import UserNotifications

private final class Listener: EventListener, @unchecked Sendable {
    private let deliver: @MainActor ([Event]) -> Void

    init(_ deliver: @escaping @MainActor ([Event]) -> Void) { self.deliver = deliver }

    func onEvents(events: [Event]) {
        DispatchQueue.main.async { MainActor.assumeIsolated { self.deliver(events) } }
    }
}

@MainActor @Observable
final class Launch {
    private(set) var state: AppState?
    private(set) var device: DeviceEvents?
    private(set) var problem: String?
    @ObservationIgnored private var early: [Event] = []
    @ObservationIgnored private var starting = false
    @ObservationIgnored private var visible = false
    @ObservationIgnored private var falling = UIBackgroundTaskIdentifier.invalid
    @ObservationIgnored private let network = NWPathMonitor()
    @ObservationIgnored private var path: NWInterface?

    func start() {
        guard state == nil, problem == nil, !starting else { return }
        starting = true
        watchForCrashes()
        watchExceptions()
        let listener = Listener { [weak self] in self?.deliver($0) }
        Task {
            let opened = await Task.detached { () -> Result<Client, Error> in
                Result { try Client.open(folders: try Self.folders(), secrets: KeychainSecrets(), listener: listener) }
            }.value
            switch opened {
            case .success(let client): started(client)
            case .failure(StartError.Failed(let reason)): problem = reason
            case .failure(let error): problem = error.localizedDescription
            }
        }
    }

    private func started(_ client: Client) {
        let opened = AppState(client)
        opened.startReports()
        let events = DeviceEvents(opened)
        device = events
        opened.device = events
        state = opened
        client.setAwake(awake: visible)
        if visible { shown() }
        let waiting = early
        early = []
        deliver(waiting)
        watchNetwork(client)
    }

    func shown() {
        visible = true
        endGrace()
        guard let state else { return }
        state.client.setAwake(awake: true)
        state.resume()
        device?.appShown()
    }

    func hidden() {
        visible = false
        guard let state else { return }
        state.pause()
        if state.call.state != nil { return }
        falling = UIApplication.shared.beginBackgroundTask { [weak self] in self?.fallAsleep() }
        if falling == .invalid { fallAsleep() }
    }

    func browserReturned(_ url: String) {
        guard let state else { return }
        if !state.client.browserReturned(url: url) {
            state.toasts.error("That login is not waiting any more. Start it again.")
        }
    }

    func notificationOpened(_ response: UNNotificationResponse) {
        guard let state, let place = MessageNotifications.place(response) else { return }
        if let body = MessageNotifications.answered(response) {
            state.client.room(command: .answer(roomId: place.roomId, threadId: place.threadId, body: body))
            state.client.changeMembership(change: .markRead(value: [place.roomId]))
        } else if MessageNotifications.markedRead(response) {
            state.client.changeMembership(change: .markRead(value: [place.roomId]))
            MessageNotifications.clear(place.roomId)
        } else if place.roomId == invitesPlace {
            state.page = .invites
        } else if place.roomId == state.people.userId {
            state.page = .myDevices
        } else {
            state.page = nil
            state.openWhenJoined(place.roomId)
            if let thread = place.threadId { state.chatOf(place.roomId)?.openThread(thread) }
        }
    }

    private func deliver(_ events: [Event]) {
        guard let state else {
            early += events
            return
        }
        for event in events {
            state.events.handle(event)
            if state.mayNotify(event) { device?.handle(event, visible: visible) }
        }
    }

    private func fallAsleep() {
        if !visible { state?.client.setAwake(awake: false) }
        endGrace()
    }

    private func endGrace() {
        guard falling != .invalid else { return }
        UIApplication.shared.endBackgroundTask(falling)
        falling = .invalid
    }

    nonisolated private static func folders() throws -> Folders {
        let manager = FileManager.default
        var data = try manager.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try data.setResourceValues(values)
        let cache = try manager.url(
            for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )
        return Folders(data: data.path, cache: cache.path)
    }

    private func watchNetwork(_ client: Client) {
        network.pathUpdateHandler = { [weak self] path in
            Task { @MainActor in
                guard let self else { return }
                let next = path.status == .satisfied ? path.availableInterfaces.first : nil
                if let next, next != self.path { client.reconnect() }
                self.path = next
            }
        }
        network.start(queue: .global(qos: .utility))
    }
}
