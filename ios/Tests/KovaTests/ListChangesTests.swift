import Testing
@testable import Kova

private struct Steps: RandomNumberGenerator {
    var state: UInt64 = 7

    mutating func next() -> UInt64 {
        state = state &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
        return state ^ (state >> 32)
    }
}

private final class Reports {
    var count = 0
}

private func followed(_ reports: Reports) -> FollowedList<Int> { FollowedList { reports.count += 1 } }

struct ListChangesTests {
    private let reports = Reports()

    @Test func nothingCountsBeforeTheWholeListCame() {
        var list = followed(reports)
        #expect(list.apply([.pushBack(1), .remove(5)]) == false)
        #expect(list.items.isEmpty)
        #expect(list.apply([.reset([1]), .pushBack(2)]) == true)
        #expect(list.items == [1, 2] && reports.count == 0)
    }

    @Test func anEmptiedListWaitsForTheWholeOneAgain() {
        var list = followed(reports)
        #expect(list.apply([.reset([1, 2])]) == true)
        list.restart()
        #expect(list.apply([.remove(1), .pushBack(3)]) == false)
        #expect(list.items.isEmpty && reports.count == 0)
    }

    @Test func aChangeThatDoesNotFitLeavesTheListAloneAndIsReportedOnce() {
        var list = followed(reports)
        let unfit: [ListChange<Int>] = [.insert(3, 0), .set(2, 0), .remove(2), .truncate(3)]
        for (index, change) in unfit.enumerated() {
            #expect(list.apply([.reset([1, 2])]) == true)
            #expect(list.apply([change, .popBack, change]) == false)
            #expect(list.items == [1, 2] && reports.count == index + 1)
        }
        for change in [ListChange<Int>.popFront, .popBack] {
            #expect(list.apply([.reset([])]) == true)
            #expect(list.apply([change]) == false)
        }
        #expect(reports.count == unfit.count + 2)
    }

    @Test func theLastFittingPlacesAreTaken() {
        var list = followed(reports)
        #expect(list.apply([.reset([1, 2]), .insert(2, 3), .set(2, 4), .truncate(3), .remove(2)]) == true)
        #expect(list.items == [1, 2] && reports.count == 0)
    }

    @Test func aCopyStaysLikeItsSource() {
        var random = Steps()
        var list = followed(reports)
        var source: [Int] = []
        _ = list.apply([.reset([])])
        for value in 0..<20_000 {
            let at = Int.random(in: 0...source.count, using: &random)
            let row = min(at, source.count - 1)
            let values = Array(0..<Int.random(in: 0..<4, using: &random))
            let change: ListChange<Int>
            switch Int.random(in: 0..<(source.isEmpty ? 6 : 11), using: &random) {
            case 0: (change, source) = (.append(values), source + values)
            case 1: (change, source) = (.pushFront(value), [value] + source)
            case 2: (change, source) = (.pushBack(value), source + [value])
            case 3: (change, source) = (.insert(at, value), source[..<at] + [value] + source[at...])
            case 4: (change, source) = (.clear, [])
            case 5: (change, source) = (.reset(values), values)
            case 6: (change, source) = (.popFront, Array(source.dropFirst()))
            case 7: (change, source) = (.popBack, Array(source.dropLast()))
            case 8: (change, source) = (.set(row, value), source[..<row] + [value] + source[(row + 1)...])
            case 9: (change, source) = (.remove(row), Array(source[..<row] + source[(row + 1)...]))
            default: (change, source) = (.truncate(at), Array(source[..<at]))
            }
            #expect(list.apply([change]) == true)
            #expect(list.items == source)
        }
        #expect(reports.count == 0)
    }
}
