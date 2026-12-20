import SwiftUI

private let handle = CGSize(width: 32, height: 4)
private let sheetWidth: CGFloat = 560
private let topGap: CGFloat = 48
private let glowHeight: CGFloat = 128
private let glowOpacity = 0.35

@MainActor
final class SheetScope {
    fileprivate var leave: (@escaping () -> Void) -> Void = { $0() }

    func close(then act: @escaping () -> Void = {}) { leave(act) }
}

struct Sheet<Content: View>: View {
    var title: String?
    var scrolls = true
    var onBack: (() -> Void)?
    var glow: Color?
    var header: AnyView?
    let onClosed: () -> Void
    @ViewBuilder let content: (SheetScope) -> Content

    init(
        title: String? = nil,
        scrolls: Bool = true,
        onBack: (() -> Void)? = nil,
        glow: Color? = nil,
        header: AnyView? = nil,
        onClosed: @escaping () -> Void,
        @ViewBuilder content: @escaping (SheetScope) -> Content
    ) {
        self.title = title
        self.scrolls = scrolls
        self.onBack = onBack
        self.glow = glow
        self.header = header
        self.onClosed = onClosed
        self.content = content
    }

    var body: some View {
        Portal {
            SheetBody(
                title: title,
                scrolls: scrolls,
                onBack: onBack,
                glow: glow,
                header: header,
                onClosed: onClosed,
                content: content
            )
        }
    }
}

private struct SheetBody<Content: View>: View {
    let title: String?
    let scrolls: Bool
    let onBack: (() -> Void)?
    let glow: Color?
    let header: AnyView?
    let onClosed: () -> Void
    @ViewBuilder let content: (SheetScope) -> Content
    @State private var scope = SheetScope()
    @State private var away: CGFloat = 1
    @State private var height: CGFloat = 1
    @State private var contentHeight: CGFloat = 0
    @State private var atTop = true
    @State private var leaving = false

    var body: some View {
        let _ = scope.leave = leave
        ZStack(alignment: .bottom) {
            Palette.scrim
                .opacity(1 - away)
                .ignoresSafeArea()
                .onTapGesture { leave {} }
                .accessibilityLabel("Close")
                .accessibilityAddTraits(.isButton)
            panel
                .frame(maxWidth: sheetWidth)
                .padding(.top, topGap)
                .geometryGroup()
                .offset(y: away * (height + topGap))
                .opacity(contentHeight == 0 && scrolls ? 0 : 1)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { leave {} }
        .onAppear {
            UIApplication.shared.hideKeyboard()
            DispatchQueue.main.async { withAnimation(Motion.slide) { away = 0 } }
        }
    }

    private var panel: some View {
        VStack(spacing: 0) {
            if header == nil { grip }
            if let title {
                HStack(spacing: 0) {
                    if let onBack {
                        IconButton(Icons.chevronLeft, "Back") {
                            UIApplication.shared.hideKeyboard()
                            onBack()
                        }
                    }
                    KovaText(title, style: .title, lines: 2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.leading, onBack == nil ? Sizes.padding : 0)
                        .accessibilityAddTraits(.isHeader)
                }
                .padding(.horizontal, Sizes.gap)
            }
            if scrolls {
                ScrollView {
                    inner.onGeometryChange(for: CGFloat.self) { $0.size.height } action: {
                        contentHeight = $0
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
                .scrollDisabled(away > 0 && !leaving)
                .onScrollGeometryChange(for: Bool.self) {
                    $0.contentOffset.y + $0.contentInsets.top <= 0.5
                } action: { _, top in
                    atTop = top
                }
                .frame(maxHeight: contentHeight)
            } else {
                inner
            }
        }
        .background {
            Shapes.sheet
                .fill(Palette.surface)
                .overlay(alignment: .top) {
                    if let glow {
                        LinearGradient(
                            colors: [glow.opacity(glowOpacity), glow.opacity(0)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                        .frame(height: glowHeight)
                        .clipShape(Shapes.sheet)
                    }
                }
                .overlay {
                    Shapes.sheet.strokeBorder(Palette.popoverLine, lineWidth: Sizes.line)
                }
                .padding(.horizontal, -Sizes.line)
                .padding(.bottom, -Sizes.sidePane)
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = max($0, 1) }
        .gesture(
            Pan(
                axis: .vertical,
                allowed: { atTop && !leaving },
                onChanged: { away = min(max($0 / height, 0), 1) },
                onEnded: { velocity in
                    if Slide.leaves(away: away, velocity: velocity) {
                        leave {}
                    } else {
                        withAnimation(Motion.slide) { away = 0 }
                    }
                }
            )
        )
    }

    private var grip: some View {
        Shapes.small
            .fill(Palette.dim)
            .frame(width: handle.width, height: handle.height)
            .padding(.vertical, Sizes.gap)
    }

    private var inner: some View {
        VStack(spacing: 0) {
            if let header {
                header.overlay(alignment: .top) { grip }
            }
            VStack(alignment: .leading, spacing: 0) { content(scope) }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Sizes.gap)
                .padding(.bottom, Sizes.gap)
        }
    }

    private func leave(_ act: @escaping () -> Void) {
        guard !leaving else { return }
        leaving = true
        UIApplication.shared.hideKeyboard()
        withAnimation(Motion.slide) { away = 1 } completion: {
            onClosed()
            act()
        }
    }
}
