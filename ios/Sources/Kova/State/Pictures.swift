import KovaCore
import SwiftUI

private let retryAfter: TimeInterval = 30

@MainActor @Observable
final class PictureSlot {
    enum State {
        case loading
        case ready(LoadedPicture)
        case failed
    }

    fileprivate(set) var state = State.loading {
        didSet { if failed { failedAt = .now } }
    }
    @ObservationIgnored fileprivate let media: MediaRef
    @ObservationIgnored fileprivate var viewers = 0
    @ObservationIgnored fileprivate var lastUse = 0
    @ObservationIgnored private var failedAt = Date.distantPast

    fileprivate init(_ media: MediaRef) { self.media = media }

    var picture: LoadedPicture? {
        if case .ready(let picture) = state { picture } else { nil }
    }

    var failed: Bool {
        if case .failed = state { true } else { false }
    }

    fileprivate var mayRetry: Bool { failed && Date.now.timeIntervalSince(failedAt) > retryAfter }
}

@MainActor
final class PictureStore<Variant: Hashable & Sendable> {
    private struct Wanted: Hashable {
        let key: String
        let variant: Variant
    }

    private struct Place: Hashable {
        let wanted: Wanted
        let width: Int
    }

    private let capacity: Int
    private let request: (MediaRef, Variant) -> Void
    private let decoder: @Sendable (Data, Int) -> LoadedPicture?
    private var slots: [Place: PictureSlot] = [:]
    private var asked: Set<Wanted> = []
    private var held = 0
    private var uses = 0

    init(
        capacity: Int,
        decoder: @escaping @Sendable (Data, Int) -> LoadedPicture? = { decode($0, width: $1) },
        request: @escaping (MediaRef, Variant) -> Void
    ) {
        self.capacity = capacity
        self.decoder = decoder
        self.request = request
    }

    func slot(_ media: MediaRef, _ variant: Variant, width: Int) -> PictureSlot {
        let place = Place(wanted: Wanted(key: media.key, variant: variant), width: width)
        if let slot = slots[place] { return slot }
        let slot = PictureSlot(media)
        slots[place] = slot
        return slot
    }

    func appeared(_ media: MediaRef, _ variant: Variant, width: Int) {
        let slot = slot(media, variant, width: width)
        uses += 1
        slot.viewers += 1
        slot.lastUse = uses
        if slot.mayRetry { slot.state = .loading }
        load(media, variant, slot)
    }

    func disappeared(_ media: MediaRef, _ variant: Variant, width: Int) {
        let place = Place(wanted: Wanted(key: media.key, variant: variant), width: width)
        guard let slot = slots[place] else { return }
        slot.viewers = max(slot.viewers - 1, 0)
    }

    func retry(_ media: MediaRef, _ variant: Variant, width: Int) {
        let slot = slot(media, variant, width: width)
        slot.state = .loading
        load(media, variant, slot)
    }

    func finished(_ key: String, _ variant: Variant, _ bytes: Data?) {
        let wanted = Wanted(key: key, variant: variant)
        asked.remove(wanted)
        for (place, slot) in slots where place.wanted == wanted && slot.picture == nil {
            guard let bytes else {
                slot.state = .failed
                continue
            }
            let (decoder, width) = (decoder, place.width)
            Task {
                let picture = await Task.detached(priority: .userInitiated) {
                    decoder(bytes, width)
                }.value
                self.settle(slot, picture)
            }
        }
    }

    func forgetFailed() {
        asked.removeAll()
        for (place, slot) in slots where slot.failed || (slot.picture == nil && slot.viewers > 0) {
            slot.state = .loading
            if slot.viewers > 0 { load(slot.media, place.wanted.variant, slot) }
        }
    }

    private func load(_ media: MediaRef, _ variant: Variant, _ slot: PictureSlot) {
        guard case .loading = slot.state else { return }
        if asked.insert(Wanted(key: media.key, variant: variant)).inserted {
            request(media, variant)
        }
    }

    private func settle(_ slot: PictureSlot, _ picture: LoadedPicture?) {
        guard let picture else {
            slot.state = .failed
            return
        }
        guard slot.picture == nil else { return }
        slot.state = .ready(picture)
        held += picture.cost
        if held > capacity { trim() }
    }

    private func trim() {
        let unused = slots
            .filter { $0.value.viewers == 0 && $0.value.picture != nil }
            .sorted { $0.value.lastUse < $1.value.lastUse }
        for (place, slot) in unused {
            guard held > capacity / 2 else { return }
            held -= slot.picture?.cost ?? 0
            slots[place] = nil
        }
    }
}

typealias Pictures = PictureStore<Bool>
typealias Avatars = PictureStore<UInt32>

extension PictureStore where Variant == Bool {
    convenience init(request: @escaping (MediaRef, Bool) -> Void) {
        self.init(capacity: 96 * 1024 * 1024, request: request)
    }
}

extension PictureStore where Variant == UInt32 {
    static var small: UInt32 { 96 }
    static var large: UInt32 { 256 }

    convenience init(avatars request: @escaping (MediaRef, UInt32) -> Void) {
        self.init(
            capacity: 24 * 1024 * 1024,
            decoder: { decodeSmall($0, size: $1) },
            request: request
        )
    }

    static func thumbnail(_ pixels: CGFloat) -> UInt32 {
        pixels <= CGFloat(small) * 1.5 ? small : large
    }
}

struct Loaded<Variant: Hashable & Sendable, Content: View>: View {
    let store: PictureStore<Variant>
    let media: MediaRef
    let variant: Variant
    let width: Int
    @ViewBuilder let content: (PictureSlot) -> Content

    private var id: String { "\(media.key)|\(variant)|\(width)" }

    var body: some View {
        ZStack {
            Color.clear.frame(width: 0, height: 0)
            content(store.slot(media, variant, width: width))
        }
        .onAppear { store.appeared(media, variant, width: width) }
        .onDisappear { store.disappeared(media, variant, width: width) }
        .id(id)
    }
}
