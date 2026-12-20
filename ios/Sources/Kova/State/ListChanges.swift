import KovaCore

enum ListChange<Value> {
    case append([Value])
    case clear
    case pushFront(Value)
    case pushBack(Value)
    case popFront
    case popBack
    case insert(Int, Value)
    case set(Int, Value)
    case remove(Int)
    case truncate(Int)
    case reset([Value])

    fileprivate func fits(_ count: Int) -> Bool {
        switch self {
        case .popFront, .popBack: count > 0
        case .insert(let index, _): index <= count
        case .set(let index, _), .remove(let index): index < count
        case .truncate(let length): length <= count
        case .append, .clear, .pushFront, .pushBack, .reset: true
        }
    }
}

// Keeps a copy of a list of the core in step. An empty or broken copy takes nothing until
// the whole list comes, because changes of an older one can still be on the way.
struct FollowedList<Value> {
    private(set) var items: [Value] = []
    private var inStep = false
    private let onBroken: () -> Void

    init(onBroken: @escaping () -> Void) { self.onBroken = onBroken }

    mutating func restart() {
        items = []
        inStep = false
    }

    // Says whether the list took anything.
    mutating func apply(_ changes: [ListChange<Value>]) -> Bool {
        var changed = false
        for change in changes {
            if case .reset = change { inStep = true }
            guard inStep else { continue }
            if change.fits(items.count) {
                take(change)
                changed = true
            } else {
                inStep = false
                onBroken()
            }
        }
        return changed
    }

    private mutating func take(_ change: ListChange<Value>) {
        switch change {
        case .append(let values): items += values
        case .clear: items = []
        case .pushFront(let value): items.insert(value, at: 0)
        case .pushBack(let value): items.append(value)
        case .popFront: items.removeFirst()
        case .popBack: items.removeLast()
        case .insert(let index, let value): items.insert(value, at: index)
        case .set(let index, let value): items[index] = value
        case .remove(let index): items.remove(at: index)
        case .truncate(let length): items.removeLast(items.count - length)
        case .reset(let values): items = values
        }
    }
}

extension ListChange where Value == RoomSummary {
    init(_ change: RoomChange) {
        self = switch change {
        case .append(let values): .append(values)
        case .clear: .clear
        case .pushFront(let value): .pushFront(value)
        case .pushBack(let value): .pushBack(value)
        case .popFront: .popFront
        case .popBack: .popBack
        case .insert(let index, let value): .insert(Int(index), value)
        case .set(let index, let value): .set(Int(index), value)
        case .remove(let index): .remove(Int(index))
        case .truncate(let length): .truncate(Int(length))
        case .reset(let values): .reset(values)
        }
    }
}

extension ListChange {
    init(_ change: TimelineChange, _ row: (TimelineItem) -> Value) {
        self = switch change {
        case .append(let values): .append(values.map(row))
        case .clear: .clear
        case .pushFront(let value): .pushFront(row(value))
        case .pushBack(let value): .pushBack(row(value))
        case .popFront: .popFront
        case .popBack: .popBack
        case .insert(let index, let value): .insert(Int(index), row(value))
        case .set(let index, let value): .set(Int(index), row(value))
        case .remove(let index): .remove(Int(index))
        case .truncate(let length): .truncate(Int(length))
        case .reset(let values): .reset(values.map(row))
        }
    }
}
