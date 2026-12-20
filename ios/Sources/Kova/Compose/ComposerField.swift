import SwiftUI
import UIKit

private let maxLines: CGFloat = 8

struct ComposerField: UIViewRepresentable {
    let composer: ComposerModel
    let placeholder: String
    let onPasteFiles: ([URL]) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> PastingTextView {
        let view = PastingTextView()
        view.backgroundColor = .clear
        view.font = TypeStyle.body.uiFont()
        view.adjustsFontForContentSizeCategory = true
        view.textColor = UIColor(Palette.text)
        view.tintColor = UIColor(Palette.text)
        view.textContainerInset = UIEdgeInsets(top: Sizes.fieldPadding, left: 0, bottom: Sizes.fieldPadding, right: 0)
        view.textContainer.lineFragmentPadding = 0
        view.isScrollEnabled = false
        view.autocapitalizationType = .sentences
        view.delegate = context.coordinator
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.accessibilityLabel = placeholder
        view.onPasteFiles = onPasteFiles
        view.text = composer.text
        context.coordinator.applied = composer.revision
        context.coordinator.focused = composer.focusRequests
        return view
    }

    func updateUIView(_ view: PastingTextView, context: Context) {
        context.coordinator.shown = self
        view.placeholder = placeholder
        view.accessibilityLabel = placeholder
        view.onPasteFiles = onPasteFiles
        if context.coordinator.applied != composer.revision {
            context.coordinator.applied = composer.revision
            view.text = composer.text
            view.selectedRange = composer.selection
        }
        if context.coordinator.focused != composer.focusRequests {
            context.coordinator.focused = composer.focusRequests
            DispatchQueue.main.async { view.becomeFirstResponder() }
        }
        view.setNeedsDisplay()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: PastingTextView, context: Context) -> CGSize? {
        let width = proposal.width ?? UIScreen.main.bounds.width
        let lineHeight = uiView.font?.lineHeight ?? Sizes.row
        let limit = lineHeight * maxLines + Sizes.fieldPadding * 2
        let fitted = uiView.sizeThatFits(CGSize(width: width, height: .infinity)).height
        uiView.isScrollEnabled = fitted > limit
        return CGSize(width: width, height: max(min(fitted, limit), Sizes.row))
    }

    final class Coordinator: NSObject, UITextViewDelegate {
        var shown: ComposerField
        var applied = 0
        var focused = 0

        init(_ shown: ComposerField) { self.shown = shown }

        @MainActor func textViewDidChange(_ view: UITextView) {
            shown.composer.typed(view.text, view.selectedRange)
            view.setNeedsDisplay()
            view.invalidateIntrinsicContentSize()
        }

        @MainActor func textViewDidChangeSelection(_ view: UITextView) {
            guard view.text == shown.composer.text, view.selectedRange != shown.composer.selection else { return }
            shown.composer.typed(view.text, view.selectedRange)
        }
    }
}

final class PastingTextView: UITextView {
    var placeholder = "" { didSet { setNeedsDisplay() } }
    var onPasteFiles: ([URL]) -> Void = { _ in }

    override func draw(_ rect: CGRect) {
        super.draw(rect)
        guard text.isEmpty else { return }
        let origin = CGPoint(x: textContainerInset.left, y: textContainerInset.top)
        (placeholder as NSString).draw(
            at: origin,
            withAttributes: [.font: font ?? UIFont.systemFont(ofSize: 16), .foregroundColor: UIColor(Palette.dim)]
        )
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)), UIPasteboard.general.hasImages { return true }
        return super.canPerformAction(action, withSender: sender)
    }

    override func paste(_ sender: Any?) {
        let board = UIPasteboard.general
        guard !board.hasStrings, board.hasImages else {
            super.paste(sender)
            return
        }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("pasted", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let files = (board.images ?? []).enumerated().compactMap { index, image -> URL? in
            guard let data = image.pngData() else { return nil }
            let file = folder.appendingPathComponent("pasted-\(UUID().uuidString.prefix(8))-\(index).png")
            return (try? data.write(to: file)) == nil ? nil : file
        }
        if !files.isEmpty { onPasteFiles(files) }
    }
}
