import KithCore
import SwiftUI

private let resistance: CGFloat = 0.25
private let videoControls: CGFloat = 120
private let smallestPull: CGFloat = 20

struct Pull {
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void
}

struct ViewerPage {
    let slide: AlbumMedia
    let title: String
    var time: String?
}

struct MediaViewer: View {
    let state: AppState
    let slides: [ViewerPage]
    let at: Int
    let spot: PictureSpot
    let onClosed: () -> Void

    var body: some View {
        Portal { Viewer(state: state, slides: slides, at: at, spot: spot, onClosed: onClosed) }
    }
}

private struct Viewer: View {
    let state: AppState
    let slides: [ViewerPage]
    let spot: PictureSpot
    let onClosed: () -> Void
    private let first: Int
    @State private var at: Int
    @State private var shift: CGFloat = 0
    @State private var bars = true
    @State private var area = CGRect.zero
    @State private var thumbnail: CGRect?
    @State private var open = false
    @State private var moving = true
    @State private var closing = false

    init(state: AppState, slides: [ViewerPage], at: Int, spot: PictureSpot, onClosed: @escaping () -> Void) {
        self.state = state
        self.slides = slides
        self.spot = spot
        self.onClosed = onClosed
        first = at
        _at = State(initialValue: at)
    }

    var body: some View {
        ZStack(alignment: .top) {
            Palette.background.opacity(open ? 1 : 0).ignoresSafeArea()
            pages
            if bars { controls.opacity(open ? 1 : 0) }
        }
        .ignoresSafeArea(.keyboard)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
        .onAppear { UIApplication.shared.hideKeyboard() }
        .onDisappear {
            spot.lent = nil
            spot.picture = nil
        }
    }

    private var pages: some View {
        ZStack {
            Color.clear
            if !area.isEmpty {
                ForEach(Array(max(at - 1, 0)...min(at + 1, slides.count - 1)), id: \.self) { index in
                    page(index)
                        .offset(x: CGFloat(index - at) * step + shift)
                        .accessibilityHidden(index != at)
                        .transition(.identity)
                }
            }
        }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { now in
            let opening = area.isEmpty
            area = now
            if opening && !now.isEmpty { grow() }
        }
    }

    @ViewBuilder private func page(_ index: Int) -> some View {
        let pull = Pull(moved: pulled, ended: released)
        switch slides[index].slide {
        case .picture(let image):
            Zoomable(
                state: state, media: image.media, preview: index == first ? spot.picture : nil, area: area,
                thumbnail: index == at ? thumbnail : nil, open: open || index != at, moving: moving && index == at,
                current: index == at, pull: pull, onTap: { bars.toggle() }, onClose: close
            )
        case .video(let video):
            VideoPage(state: state, video: video, size: area.size, current: index == at, bars: $bars)
                .simultaneousGesture(
                    DragGesture(minimumDistance: smallestPull)
                        .onChanged { if pages($0) { pulled($0.translation.width) } }
                        .onEnded { if pages($0) { released($0.predictedEndTranslation.width) } }
                )
        }
    }

    // The bottom of a video belongs to its own controls.
    private func pages(_ drag: DragGesture.Value) -> Bool {
        drag.startLocation.y < area.height - videoControls
            && (shift != 0 || abs(drag.translation.width) > abs(drag.translation.height))
    }

    // The picture also has to leave the space beside a notch.
    private var step: CGFloat { area.width + area.minX * 2 + Sizes.gap }

    private func pulled(_ distance: CGFloat) {
        let free = slides.indices.contains(at + (distance < 0 ? 1 : -1))
        shift = free ? distance : distance * resistance
    }

    private func released(_ heading: CGFloat) {
        go(to: nextSlide(at, of: slides.count, heading: heading, width: area.width))
    }

    private func go(to index: Int) {
        if index != at { bars = true }
        withAnimation(Motion.zoom) {
            at = index
            shift = 0
        }
    }

    private var controls: some View {
        let page = slides[at]
        let slide = page.slide
        return VStack(spacing: Sizes.gap) {
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    Line(page.title, style: .strong)
                    if let time = page.time { Line(time, style: .small, color: Palette.textSecondary) }
                }
                .accessibilityElement(children: .combine)
                .padding(.horizontal, Sizes.gap)
                .frame(maxWidth: .infinity, alignment: .leading)
                if case .picture(let image) = slide {
                    let favorite = state.gifs.isFavorite(image.media.key)
                    IconButton(
                        favorite ? Icons.star : Icons.starOutline,
                        favorite ? "Remove from favorites" : "Add to favorites",
                        color: Palette.textBright
                    ) { state.gifs.toggleFavorite(gifOf(image)) }
                }
                IconButton(Icons.download, "Save", color: Palette.textBright) {
                    state.files.use(slide.media, slide.name, .save)
                }
                IconButton(Icons.close, "Close", color: Palette.textBright, onClick: close)
            }
            .padding(.horizontal, Sizes.gap / 2)
            .background(Palette.scrim.ignoresSafeArea(edges: .top))
            if slides.count > 1 { steps }
        }
    }

    private var steps: some View {
        HStack(spacing: Sizes.gap) {
            IconButton(Icons.chevronLeft, "Previous", enabled: at > 0) { go(to: at - 1) }
                .opacity(at > 0 ? 1 : 0)
            Line("\(at + 1) / \(slides.count)")
            IconButton(Icons.chevronRight, "Next", enabled: at + 1 < slides.count) { go(to: at + 1) }
                .opacity(at + 1 < slides.count ? 1 : 0)
        }
        .background(Palette.surface, in: Shapes.panel)
    }

    private func place() -> CGRect? {
        guard Motion.on, spot.picture != nil, case .picture(let image) = slides[at].slide else { return nil }
        return spot.frame(of: image.media.key)?.offsetBy(dx: -area.minX, dy: -area.minY)
    }

    private func grow() {
        thumbnail = place()
        guard thumbnail != nil else {
            open = true
            moving = false
            return
        }
        DispatchQueue.main.async {
            spot.lent = slides[at].slide.media.key
            withAnimation(Motion.move(Motion.Time.open)) { open = true } completion: { moving = false }
        }
    }

    private func close() {
        guard !closing else { return }
        closing = true
        thumbnail = place()
        guard thumbnail != nil else {
            onClosed()
            return
        }
        spot.lent = slides[at].slide.media.key
        withAnimation(Motion.move(Motion.Time.close)) { open = false } completion: {
            spot.lent = nil
            DispatchQueue.main.async(execute: onClosed)
        }
    }
}
