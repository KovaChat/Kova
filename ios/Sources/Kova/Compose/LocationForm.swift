import KovaCore
import SwiftUI

private let invalid = "That is not a place. Paste a map link, or coordinates like 52.5163, 13.3777."
private let maxLatitude = 90.0
private let maxLongitude = 180.0

struct LocationForm: View {
    let composer: ComposerModel
    let onDone: () -> Void
    @State private var source = ""
    @State private var name = ""
    @State private var error: String?

    var body: some View {
        SheetForm(
            "Share",
            hint: "Kova never reads where you are. Copy a link from any map.",
            error: error,
            onAccept: {
                guard let place = parsePlace(source.trimmingCharacters(in: .whitespacesAndNewlines)) else {
                    error = invalid
                    return
                }
                let given = name.trimmingCharacters(in: .whitespacesAndNewlines)
                composer.share(place, given.isEmpty ? "\(place.latitude), \(place.longitude)" : given)
                onDone()
            }
        ) {
            Field(text: $source, "Map link or coordinates", keyboard: .url, focused: true)
            Field(text: $name, "Name, if you want to give one")
        }
    }
}

func parsePlace(_ source: String) -> MapPlace? {
    func after(_ mark: String) -> String? {
        guard let range = source.range(of: mark) else { return nil }
        let rest = String(source[range.upperBound...])
        return rest.isEmpty ? nil : rest
    }
    let north: String
    let east: String
    if let latitude = after("mlat="), let longitude = after("mlon=") {
        (north, east) = (latitude, longitude)
    } else if let map = after("#map=") {
        let parts = map.split(separator: "/", omittingEmptySubsequences: false)
        guard parts.count > 2 else { return nil }
        (north, east) = (String(parts[1]), String(parts[2]))
    } else {
        let text = after("geo:") ?? after("/@") ?? source
        guard let comma = text.firstIndex(of: ",") else { return nil }
        (north, east) = (String(text[..<comma]), String(text[text.index(after: comma)...]))
    }
    guard let latitude = number(north), let longitude = number(east),
          (-maxLatitude...maxLatitude).contains(latitude),
          (-maxLongitude...maxLongitude).contains(longitude)
    else { return nil }
    return MapPlace(latitude: latitude, longitude: longitude)
}

private let leadingNumber = try? Regex(#"^\s*([-+]?\d*\.?\d+)"#)

private func number(_ text: String) -> Double? {
    guard let leadingNumber, let found = try? leadingNumber.prefixMatch(in: text),
          let digits = found.output[1].substring
    else { return nil }
    return Double(digits)
}
