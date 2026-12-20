let longestSound: Int64 = 15_000
let shortestSound: Int64 = 200
private let longestWindow: Int64 = 30_000

enum CutPart { case start, end, whole }

struct SoundCut: Equatable {
    let duration: Int64
    let span: Int64
    private(set) var window: Int64 = 0
    private(set) var start: Int64
    private(set) var end: Int64

    init(duration: UInt64) {
        self.duration = Int64(clamping: duration)
        span = min(self.duration, longestWindow)
        start = 0
        end = min(self.duration, longestSound)
    }

    var length: Int64 { end - start }
    var windowed: Bool { duration > span }
    private var windowEnd: Int64 { window + span }

    func moved(_ part: CutPart, by change: Int64) -> SoundCut {
        var next = self
        switch part {
        case .start:
            next.start = min(max(start + change, end - longestSound, window), max(end - shortestSound, window))
        case .end:
            next.end = max(min(end + change, start + longestSound, windowEnd), min(start + shortestSound, windowEnd))
        case .whole:
            let shift = min(max(change, window - start), windowEnd - end)
            next.start += shift
            next.end += shift
        }
        return next
    }

    func looking(at middle: Int64) -> SoundCut {
        var next = self
        next.window = min(max(middle - span / 2, 0), duration - span)
        next.start += next.window - window
        next.end += next.window - window
        return next
    }
}

func grouped(_ peaks: ArraySlice<Float>, into bars: Int) -> [Float] {
    let count = min(bars, peaks.count)
    return (0..<max(count, 0)).map { bar in
        let first = peaks.startIndex + bar * peaks.count / count
        let last = peaks.startIndex + (bar + 1) * peaks.count / count
        return peaks[first..<last].max() ?? 0
    }
}

func cutPart(at x: Double, start: Double, end: Double, touch: Double) -> CutPart {
    let inner = min(touch / 4, (end - start) / 3)
    if x >= start + inner - touch, x < start + inner { return .start }
    if x > end - inner, x <= end - inner + touch { return .end }
    return .whole
}

func soundLength(_ ms: Int64) -> String {
    let tenths = (ms + 50) / 100
    return "\(tenths / 10).\(tenths % 10) s"
}
