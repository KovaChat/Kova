import Foundation

private let filters: Set<String> = ["from", "in", "has", "before", "after"]

struct Day: Equatable {
    let year: Int
    let month: Int
    let day: Int

    init?(_ text: String) {
        let parts = text.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
              parts.allSatisfy({ $0.allSatisfy(\.isASCII) && $0.allSatisfy(\.isNumber) }),
              let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2])
        else { return nil }
        self.init(year: year, month: month, day: day)
    }

    init?(year: Int, month: Int, day: Int) {
        let parts = DateComponents(year: year, month: month, day: day)
        guard parts.isValidDate(in: Calendar(identifier: .gregorian)) else { return nil }
        self.year = year
        self.month = month
        self.day = day
    }

    func startMs(daysLater: Int = 0) -> UInt64? {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        guard let start = calendar.date(from: DateComponents(year: year, month: month, day: day)),
              let shifted = calendar.date(byAdding: .day, value: daysLater, to: start)
        else { return nil }
        return UInt64(max(shifted.timeIntervalSince1970 * 1000, 0))
    }
}

struct Query: Equatable {
    var terms: [String] = []
    var from: [String] = []
    var rooms: [String] = []
    var hasImage = false
    var hasFile = false
    var hasLink = false
    var before: Day?
    var after: Day?

    var isEmpty: Bool { self == Query() }
}

func parseQuery(_ input: String) -> Query {
    words(input).reduce(into: Query()) { query, word in
        if let filtered = query.filtered(by: word) {
            query = filtered
        } else {
            query.terms.append(word.lowercased())
        }
    }
}

private extension Query {
    func filtered(by word: String) -> Query? {
        guard let colon = word.firstIndex(of: ":") else { return nil }
        let key = word[..<colon].lowercased()
        let value = String(word[word.index(after: colon)...])
        guard filters.contains(key) else { return nil }
        if value.isEmpty { return self }
        var next = self
        switch key {
        case "from": next.from.append(String(value.drop { $0 == "@" }))
        case "in": next.rooms.append(String(value.drop { $0 == "#" }))
        case "before":
            guard let day = Day(value) else { return nil }
            next.before = day
        case "after":
            guard let day = Day(value) else { return nil }
            next.after = day
        default:
            switch value.lowercased() {
            case "image": next.hasImage = true
            case "file": next.hasFile = true
            case "link": next.hasLink = true
            default: return nil
            }
        }
        return next
    }
}

private func words(_ input: String) -> [String] {
    var found: [String] = []
    var word = ""
    var quoted = false
    for letter in input {
        if letter == "\"" {
            quoted.toggle()
        } else if letter.isWhitespace && !quoted {
            found.append(word)
            word = ""
        } else {
            word.append(letter)
        }
    }
    found.append(word)
    return found.filter { !$0.isEmpty }
}
