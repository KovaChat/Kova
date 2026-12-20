import SwiftUI

struct PortalItem: Identifiable {
    let id: UUID
    let content: AnyView
}

private struct PortalKey: PreferenceKey {
    static let defaultValue: [PortalItem] = []

    static func reduce(value: inout [PortalItem], nextValue: () -> [PortalItem]) {
        value += nextValue()
    }
}

struct Portal<Content: View>: View {
    @State private var id = UUID()
    @ViewBuilder let content: () -> Content

    var body: some View {
        Color.clear
            .frame(width: 0, height: 0)
            .preference(
                key: PortalKey.self,
                value: [PortalItem(id: id, content: AnyView(content()))]
            )
    }
}

extension View {
    func portalHost() -> some View {
        overlayPreferenceValue(PortalKey.self) { items in
            ZStack {
                ForEach(items) { item in
                    AnyView(item.content.portalHost())
                }
            }
        }
        .transformPreference(PortalKey.self) { $0 = [] }
    }
}
