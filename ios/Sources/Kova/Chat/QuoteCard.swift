import CoreImage
import KovaCore
import SwiftUI

private let size = CGSize(width: 1280, height: 720)
private let portraitSide: CGFloat = 520
private let portraitX: CGFloat = 40
private let textX: CGFloat = 630
private let textWidth: CGFloat = 560
private let longest = 600
private let mostLines = 7
private let lineHeight: CGFloat = 1.15
private let nameSize: CGFloat = 28
private let nameGap: CGFloat = 48
private let handleSize: CGFloat = 20
private let handleGap: CGFloat = 12
private let brightness: CGFloat = 0.86
private let fadeStart: CGFloat = 0.56
private let quoteSizes: [CGFloat] = [40, 32, 26]

@MainActor
func quote(_ row: TextRow, _ state: AppState, _ conversation: Conversation) {
    let message = row.message
    let name = state.people.name(message.senderId, message.senderName)
    let text = plainOf(message).trimmingCharacters(in: .whitespacesAndNewlines)
    let portrait = message.senderAvatar.flatMap {
        state.avatars.slot($0, Avatars.large, width: Int(Avatars.large)).picture?.still
            ?? state.avatars.slot($0, Avatars.small, width: Int(Avatars.small)).picture?.still
    }
    let userId = message.senderId
    let color = UIColor(Palette.sender(userId))
    Task {
        let file = await Task.detached {
            drawQuote(userId: userId, color: color, name: name, text: text, portrait: portrait)
        }.value
        if let file { conversation.composer.files.add(file) }
    }
}

private func drawQuote(userId: String, color: UIColor, name: String, text: String, portrait: UIImage?) -> URL? {
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    let picture = UIGraphicsImageRenderer(size: size, format: format).image { context in
        UIColor(Palette.background).setFill()
        context.fill(CGRect(origin: .zero, size: size))
        let place = CGRect(x: portraitX, y: (size.height - portraitSide) / 2, width: portraitSide, height: portraitSide)
        if let shaded = portrait.flatMap(shade) {
            shaded.draw(in: place)
        } else {
            color.setFill()
            context.fill(place)
        }
        drawWords(text: text, name: name, userId: userId)
    }
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("quotes", isDirectory: true)
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let file = folder.appendingPathComponent("quote-\(UUID().uuidString.prefix(8)).png")
    guard let data = picture.pngData(), (try? data.write(to: file)) != nil else { return nil }
    return file
}

private func shade(_ portrait: UIImage) -> UIImage? {
    guard let source = portrait.cgImage else { return nil }
    let side = CGFloat(min(source.width, source.height))
    let square = CIImage(cgImage: source).cropped(to: CGRect(
        x: (CGFloat(source.width) - side) / 2, y: (CGFloat(source.height) - side) / 2, width: side, height: side
    ))
    let gray = square.applyingFilter("CIColorControls", parameters: [
        kCIInputSaturationKey: 0, kCIInputBrightnessKey: 0,
    ])
    .applyingFilter("CIColorMatrix", parameters: [
        "inputRVector": CIVector(x: brightness, y: 0, z: 0, w: 0),
        "inputGVector": CIVector(x: 0, y: brightness, z: 0, w: 0),
        "inputBVector": CIVector(x: 0, y: 0, z: brightness, w: 0),
    ])
    let center = CIVector(x: square.extent.midX, y: square.extent.midY)
    let mask = CIFilter(name: "CIRadialGradient", parameters: [
        "inputCenter": center,
        "inputRadius0": side / 2 * fadeStart,
        "inputRadius1": side / 2,
        "inputColor0": CIColor.white,
        "inputColor1": CIColor.clear,
    ])?.outputImage?.cropped(to: square.extent)
    guard let mask else { return nil }
    let faded = gray.applyingFilter("CIBlendWithAlphaMask", parameters: [
        kCIInputBackgroundImageKey: CIImage(color: .clear).cropped(to: square.extent),
        kCIInputMaskImageKey: mask,
    ])
    guard let output = CIContext().createCGImage(faded, from: square.extent) else { return nil }
    return UIImage(cgImage: output)
}

private func drawWords(text: String, name: String, userId: String) {
    let short = text.count > longest
        ? String(text.prefix(longest)).trimmingCharacters(in: .whitespaces) + "\u{2026}"
        : text
    let quoted = "\u{201c}\(short)\u{201d}"
    let paragraph = NSMutableParagraphStyle()
    paragraph.alignment = .center
    paragraph.lineHeightMultiple = lineHeight
    paragraph.lineBreakMode = .byWordWrapping
    func words(_ string: String, _ face: TypeStyle.Face, _ fontSize: CGFloat, _ color: Color) -> NSAttributedString {
        NSAttributedString(string: string, attributes: [
            .font: UIFont(name: face.rawValue, size: fontSize) ?? .systemFont(ofSize: fontSize),
            .foregroundColor: UIColor(color),
            .paragraphStyle: paragraph,
        ])
    }
    func height(_ text: NSAttributedString, lines: Int) -> CGFloat {
        let bounds = text.boundingRect(
            with: CGSize(width: textWidth, height: .infinity), options: [.usesLineFragmentOrigin], context: nil
        )
        let line = (text.attribute(.font, at: 0, effectiveRange: nil) as? UIFont)?.lineHeight ?? 1
        return min(bounds.height, line * lineHeight * CGFloat(lines))
    }
    let quote = quoteSizes.lazy.map { words(quoted, .plain, $0, Palette.text) }.first { text in
        let line = (text.attribute(.font, at: 0, effectiveRange: nil) as? UIFont)?.lineHeight ?? 1
        let bounds = text.boundingRect(with: CGSize(width: textWidth, height: .infinity), options: [.usesLineFragmentOrigin], context: nil)
        return bounds.height <= line * lineHeight * CGFloat(mostLines) + 1
    } ?? words(quoted, .plain, quoteSizes[quoteSizes.count - 1], Palette.text)
    let sender = words(name, .semibold, nameSize, Palette.textBright)
    let handle = words(userId, .plain, handleSize, Palette.muted)
    let quoteHeight = height(quote, lines: mostLines)
    let senderHeight = height(sender, lines: 1)
    let handleHeight = height(handle, lines: 1)
    var y = (size.height - quoteHeight - nameGap - senderHeight - handleGap - handleHeight) / 2
    quote.draw(with: CGRect(x: textX, y: y, width: textWidth, height: quoteHeight), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine], context: nil)
    y += quoteHeight + nameGap
    sender.draw(with: CGRect(x: textX, y: y, width: textWidth, height: senderHeight), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine], context: nil)
    y += senderHeight + handleGap
    handle.draw(with: CGRect(x: textX, y: y, width: textWidth, height: handleHeight), options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine], context: nil)
}
