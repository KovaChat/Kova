import SwiftUI

struct Header<Actions: View>: View {
    let title: String
    var detail: String?
    var background = Palette.background
    var back: (() -> Void)?
    var backIcon = Icons.chevronLeft
    var backLabel = "Back"
    var onTitle: (() -> Void)?
    var titleFills = true
    var picture: Avatar?
    let actions: Actions

    init(
        _ title: String,
        detail: String? = nil,
        background: Color = Palette.background,
        back: (() -> Void)? = nil,
        backIcon: Icon = Icons.chevronLeft,
        backLabel: String = "Back",
        onTitle: (() -> Void)? = nil,
        titleFills: Bool = true,
        picture: Avatar? = nil,
        @ViewBuilder actions: () -> Actions = { EmptyView() }
    ) {
        self.title = title
        self.detail = detail
        self.background = background
        self.back = back
        self.backIcon = backIcon
        self.backLabel = backLabel
        self.onTitle = onTitle
        self.titleFills = titleFills
        self.picture = picture
        self.actions = actions()
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                if let back { IconButton(backIcon, backLabel, onClick: back) }
                picture
                if let onTitle {
                    titles.pressable(action: onTitle)
                } else {
                    titles
                }
                actions
            }
            .padding(.horizontal, Sizes.gap / 2)
            .frame(minHeight: Sizes.header)
        }
        .background(background.ignoresSafeArea(edges: .top))
    }

    private var titles: some View {
        VStack(alignment: .leading, spacing: 0) {
            Line(title, style: .title)
            if let detail, !detail.isEmpty { Line(detail, style: .small) }
        }
        .padding(.horizontal, Sizes.gap)
        .frame(maxWidth: titleFills ? .infinity : nil, minHeight: Sizes.header, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

struct ListPane<Actions: View, Top: View, Content: View>: View {
    let title: String
    let detail: String?
    let onBack: () -> Void
    let actions: Actions
    let top: Top
    @ViewBuilder let content: () -> Content

    init(
        _ title: String,
        detail: String? = nil,
        onBack: @escaping () -> Void,
        @ViewBuilder actions: () -> Actions = { EmptyView() },
        @ViewBuilder top: () -> Top = { EmptyView() },
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.title = title
        self.detail = detail
        self.onBack = onBack
        self.actions = actions()
        self.top = top()
        self.content = content
    }

    var body: some View {
        VStack(spacing: 0) {
            Header(title, detail: detail, background: Palette.surface, back: onBack, actions: { actions })
            top
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0, content: content)
                    .padding(Sizes.gap)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Palette.surface.ignoresSafeArea())
    }
}
