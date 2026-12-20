import KovaCore
import SwiftUI

private let maxZoom: CGFloat = 8
private let tapZoom: CGFloat = 3
private let detail: CGFloat = 2
private let closeAfter: CGFloat = 0.18

func fitted(_ picture: CGSize, in area: CGSize) -> CGRect {
    guard picture.width > 0, picture.height > 0 else { return CGRect(origin: .zero, size: area) }
    let scale = min(area.width / picture.width, area.height / picture.height)
    let size = CGSize(width: picture.width * scale, height: picture.height * scale)
    return CGRect(
        x: (area.width - size.width) / 2, y: (area.height - size.height) / 2,
        width: size.width, height: size.height
    )
}

private struct Placed: ViewModifier, Animatable {
    var frame: CGRect

    nonisolated var animatableData: CGRect.AnimatableData {
        get { frame.animatableData }
        set { frame.animatableData = newValue }
    }

    func body(content: Content) -> some View {
        content
            .frame(width: max(frame.width, 0), height: max(frame.height, 0))
            .clipped()
            .position(x: frame.midX, y: frame.midY)
    }
}

struct Zoomable: View {
    let state: AppState
    let media: MediaRef
    let preview: LoadedPicture?
    let area: CGRect
    let thumbnail: CGRect?
    let open: Bool
    let moving: Bool
    let current: Bool
    let pull: Pull
    let onTap: () -> Void
    let onClose: () -> Void
    @State private var zoom: CGFloat = 1
    @State private var shift = CGSize.zero
    @State private var pinchStart: CGFloat?
    @State private var dragStart: CGSize?
    @State private var sideways = false
    @Environment(\.displayScale) private var scale

    private var size: CGSize { area.size }

    var body: some View {
        ZStack {
            if !area.isEmpty {
                let pixels = Int(size.width * scale * detail)
                Loaded(store: state.pictures, media: media, variant: false, width: max(pixels, 1)) { slot in
                    if slot.failed {
                        KovaText("Couldn't load this image.")
                    } else if let picture = slot.picture ?? preview {
                        let full = fitted(picture.still.size, in: size)
                        PictureView(picture: picture)
                            .modifier(Placed(frame: open ? full : thumbnail ?? full))
                            .scaleEffect(open ? zoom : 1)
                            .offset(open ? shift : .zero)
                        if slot.picture == nil, !moving { Spinner() }
                    } else {
                        Spinner()
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contentShape(Rectangle())
        .onTapGesture(count: 2) {
            withAnimation(Motion.zoom) {
                zoom = zoom > 1 ? 1 : tapZoom
                shift = .zero
            }
        }
        .onTapGesture(perform: onTap)
        .gesture(pinch.simultaneously(with: drag))
        .onChange(of: current) {
            zoom = 1
            shift = .zero
        }
    }

    private var pinch: some Gesture {
        MagnifyGesture()
            .onChanged { change in
                let start = pinchStart ?? zoom
                pinchStart = start
                zoom = min(max(start * change.magnification, 1), maxZoom)
                shift = limit(shift)
            }
            .onEnded { _ in pinchStart = nil }
    }

    private var drag: some Gesture {
        DragGesture()
            .onChanged { change in
                if dragStart == nil {
                    sideways = zoom == 1 && abs(change.translation.width) > abs(change.translation.height)
                }
                let start = dragStart ?? shift
                dragStart = start
                guard !sideways else {
                    pull.moved(change.translation.width)
                    return
                }
                let wanted = CGSize(
                    width: start.width + change.translation.width,
                    height: start.height + change.translation.height
                )
                shift = zoom > 1 ? limit(wanted) : CGSize(width: 0, height: wanted.height)
            }
            .onEnded { change in
                dragStart = nil
                guard !sideways else {
                    pull.ended(change.predictedEndTranslation.width)
                    return
                }
                guard zoom == 1 else { return }
                if abs(shift.height) > size.height * closeAfter {
                    onClose()
                } else {
                    withAnimation(Motion.zoom) { shift = .zero }
                }
            }
    }

    private func limit(_ wanted: CGSize) -> CGSize {
        let room = CGSize(width: size.width * (zoom - 1) / 2, height: size.height * (zoom - 1) / 2)
        return CGSize(
            width: min(max(wanted.width, -room.width), room.width),
            height: min(max(wanted.height, -room.height), room.height)
        )
    }
}
