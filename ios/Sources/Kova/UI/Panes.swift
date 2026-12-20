import SwiftUI

private let wideFrom: CGFloat = 720
private let listWidth: CGFloat = 340
private let sideFrom: CGFloat = 840
private let dimmed = 0.5
private let drift: CGFloat = 0.25

struct Panes<Below: View, Empty: View, Above: View>: View {
    let open: Bool
    let onClose: () -> Void
    @ViewBuilder let below: () -> Below
    @ViewBuilder let empty: () -> Empty
    @ViewBuilder let above: () -> Above
    @State private var width: CGFloat = 0

    var body: some View {
        Group {
            if width >= wideFrom {
                HStack(spacing: 0) {
                    below().frame(width: listWidth)
                    Group { if open { above() } else { empty() } }.frame(maxWidth: .infinity)
                }
            } else {
                SlidingPane(open: open, onClose: onClose, below: below, above: above)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

struct SidePane<Below: View, Side: View>: View {
    let open: Bool
    let onClose: () -> Void
    @ViewBuilder let below: () -> Below
    @ViewBuilder let side: () -> Side
    @State private var width: CGFloat = 0

    var body: some View {
        Group {
            if width >= sideFrom {
                HStack(spacing: 0) {
                    below().frame(maxWidth: .infinity)
                    if open {
                        side().frame(width: Sizes.sidePane)
                    }
                }
            } else {
                SlidingPane(open: open, onClose: onClose, below: below, above: side)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

struct SlidingPane<Below: View, Above: View>: View {
    let open: Bool
    let onClose: () -> Void
    @ViewBuilder let below: () -> Below
    @ViewBuilder let above: () -> Above
    @State private var away: CGFloat = 1
    @State private var shown = false
    @State private var width: CGFloat = 1

    var body: some View {
        ZStack {
            below()
                .geometryGroup()
                .offset(x: shown ? -(1 - away) * width * drift : 0)
                .overlay {
                    if shown {
                        Palette.background.opacity((1 - away) * dimmed).ignoresSafeArea()
                    }
                }
                .allowsHitTesting(!open)
                .accessibilityHidden(open)
            if shown {
                above()
                    .background(Palette.background.ignoresSafeArea())
                    .geometryGroup()
                    .offset(x: away * width)
                    .gesture(
                        Pan(
                            axis: .horizontal,
                            allowed: { open },
                            onChanged: { away = min(max($0 / width, 0), 1) },
                            onEnded: settle
                        )
                    )
                    .accessibilityAction(.escape, onClose)
                    .zIndex(1)
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = max($0, 1) }
        .onChange(of: open, initial: true) { before, now in
            if now {
                shown = true
                away = before == now || !Motion.on ? 0 : 1
                DispatchQueue.main.async { withAnimation(Motion.slide) { away = 0 } }
            } else if shown {
                UIApplication.shared.hideKeyboard()
                withAnimation(Motion.slide) { away = 1 } completion: {
                    if !open && away == 1 { shown = false }
                }
            }
        }
    }

    private func settle(_ velocity: CGFloat) {
        if Slide.leaves(away: away, velocity: velocity) {
            onClose()
        } else {
            withAnimation(Motion.slide) { away = 0 }
        }
    }
}

extension UIApplication {
    func hideKeyboard() {
        sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }
}
