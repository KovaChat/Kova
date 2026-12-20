import KovaCore
import SwiftUI

struct CodeBlock: View {
    let block: Block
    let passage: Passage
    let revealed: Set<Int>
    let open: Bool
    let onToggle: () -> Void
    let onCopy: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                Group {
                    if let language = block.language { KovaText(language, style: .small) }
                    ScrollView(.horizontal) {
                        PassageText(passage: passage, revealed: revealed, style: .code, wraps: false, folded: !open)
                    }
                    .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
                }
                .padding(.horizontal, Sizes.fieldPadding)
                if let fold = block.fold { foldRow(fold) }
            }
            .padding(.top, Sizes.fieldPadding)
            .padding(.bottom, block.fold == nil ? Sizes.fieldPadding : 0)
            .frame(maxWidth: .infinity, alignment: .leading)
            IconButton(Icons.copy, "Copy code", color: Palette.muted, onClick: onCopy)
        }
        .background(Palette.surface, in: Shapes.small)
        .padding(.vertical, Sizes.gap / 2)
    }

    private func foldRow(_ fold: Fold) -> some View {
        HStack(spacing: Sizes.gap / 2) {
            Glyph(open ? Icons.chevronUp : Icons.chevronDown, size: Sizes.padding)
            KovaText(open ? "Show less" : fold.label, style: .label)
        }
        .padding(.horizontal, Sizes.fieldPadding)
        .frame(maxWidth: .infinity, minHeight: Sizes.row, alignment: .leading)
        .contentShape(Rectangle())
        .pressable(action: onToggle)
    }
}
