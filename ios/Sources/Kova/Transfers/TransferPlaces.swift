import KovaCore

struct PlacedCard: Equatable {
    let transfer: Transfer
    let joined: Bool
}

struct PlacedRows {
    var rows: [ChatRow]
    var below: [String: [PlacedCard]] = [:]
    var first: [PlacedCard] = []

    func folded(except expandedRuns: Set<String>) -> PlacedRows {
        var placed = self
        placed.rows.removeAll { row in
            guard case .change(let change) = row, let run = change.run else { return false }
            return change.key != run.head && !expandedRuns.contains(run.head) && below[change.key] == nil
        }
        return placed
    }
}

// An album ends at a card, so the rows between two cards are folded on their own.
func placeTransfers(
    _ transfers: [Transfer], in rows: [ChatRow], own: String, reachedStart: Bool, atNewest: Bool
) -> PlacedRows {
    var first: [Transfer] = []
    var after: [Int: [Transfer]] = [:]
    for transfer in transfers {
        if let index = rows.lastIndex(where: { $0.timestampMs <= transfer.atMs }) {
            if index < rows.count - 1 || atNewest { after[index, default: []].append(transfer) }
        } else if reachedStart {
            first.append(transfer)
        }
    }
    var placed = PlacedRows(rows: [])
    var above: Author?
    func cards(_ transfers: [Transfer]) -> [PlacedCard] {
        transfers.map { transfer in
            let author = Author(id: transfer.sender(own), atMs: transfer.atMs)
            defer { above = author }
            return PlacedCard(transfer: transfer, joined: author.continues(above))
        }
    }
    placed.first = cards(first)
    var start = 0
    for end in Set(after.keys).union([rows.count - 1]).sorted() where end >= start {
        var part = Array(rows[start...end])
        if let above, case .text(var text) = part[0] {
            let joins = !text.unreadStart && text.message.reply == nil && Author(text.message).continues(above)
            text.start = joins ? .same : .group
            part[0] = .text(text)
        }
        placed.rows += foldAlbums(part)
        above = rows[end].text.map { Author($0.message) }
        if let sent = after[end], let last = placed.rows.last { placed.below[last.key] = cards(sent) }
        start = end + 1
    }
    return placed
}

extension Transfer {
    func sender(_ own: String) -> String { incoming ? userId : own }
}

extension RoomSummary {
    var partner: String? { isDirect ? directUser : nil }
}
