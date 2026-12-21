#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
screenshots=${1:-screenshots}
kova=dist/Kova.app/Contents/MacOS/kova
errors=$screenshots/errors.txt
mkdir -p "$screenshots"
export KOVA_LOG=warn

cat > "$screenshots/windows.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let process = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
let sizes = windows
    .filter { $0[kCGWindowOwnerPID as String] as? Int == process && $0[kCGWindowLayer as String] as? Int == 0 }
    .compactMap { $0[kCGWindowBounds as String] as? [String: Double] }
    .map { "\(Int($0["Width"]!))x\(Int($0["Height"]!))" + ($0["Y"]! < 0 ? " outside" : "") }
print(sizes.joined(separator: " "))
SWIFT
swiftc -o "$screenshots/windows" "$screenshots/windows.swift"
rm "$screenshots/windows.swift"

cat > "$screenshots/letters.swift" <<'SWIFT'
import CoreGraphics
import Foundation
import ImageIO

let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: CommandLine.arguments[1]) as CFURL, nil)!
let image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
let (width, height) = (image.width, image.height)
var pixels = [UInt8](repeating: 0, count: width * height * 4)
let context = CGContext(
    data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
let (cardColor, tolerance, widestLetter, brightSum) = (18, 5, 40, 500)
var bright = 0
for row in 0..<height {
    let colors = (0..<width).map { column in (0..<3).map { Int(pixels[(row * width + column) * 4 + $0]) } }
    let card = colors.indices.filter { index in colors[index].allSatisfy { abs($0 - cardColor) < tolerance } }
    guard card.count > width / 8 else { continue }
    for (left, right) in zip(card, card.dropFirst()) where right - left <= widestLetter {
        bright += colors[left...right].filter { $0.reduce(0, +) > brightSum }.count
    }
}
print(bright)
SWIFT
swiftc -o "$screenshots/letters" "$screenshots/letters.swift"
rm "$screenshots/letters.swift"

fail() {
    echo "$1" >&2
    cat "$errors" >&2
    exit 1
}

running() {
    kill -0 "$app" 2>/dev/null || fail "kova exited"
}

wait_for_window() {
    local attempt sizes
    for attempt in $(seq 30); do
        sleep 1
        running
        sizes=$("$screenshots/windows" "$app")
        if [ -n "$sizes" ]; then
            echo "window: $sizes after $attempt seconds"
            case $sizes in *outside*) fail "the window is not inside the screen" ;; esac
            return
        fi
    done
    sample "$app" 3 -file "$screenshots/stack.txt" > /dev/null || true
    screencapture -x "$screenshots/no-window.png" || true
    fail "kova runs but has no window"
}

capture() {
    sleep 5
    if ! screencapture -x "$screenshots/$1.png"; then
        echo "::warning::no screenshot $1"
        return
    fi
    bright=$("$screenshots/letters" "$screenshots/$1.png")
    echo "$bright bright pixels on the cards"
    if [ "$bright" -lt 20 ]; then
        fail "the cards have no text"
    fi
}

stop() {
    kill "$app"
    wait "$app" || true
}

settings="$HOME/Library/Application Support/kova/settings.toml"
if [ ! -f "$settings" ]; then
    mkdir -p "$(dirname "$settings")"
    echo "problem_reports = false" > "$settings"
fi

"$kova" 2> "$errors" &
app=$!
wait_for_window
capture started
running
stop

"$kova" --background 2> "$errors" &
app=$!
sleep 10
running
if [ -n "$("$screenshots/windows" "$app")" ]; then
    fail "kova opened a window in the background"
fi
"$kova" &
second=$!
for _ in $(seq 20); do
    kill -0 "$second" 2>/dev/null || break
    sleep 1
done
if kill -0 "$second" 2>/dev/null; then
    kill "$second"
    fail "the second launch does not exit"
fi
wait "$second" || fail "the second launch exited with $?"
wait_for_window
capture second-launch
running
stop
rm "$screenshots/windows" "$screenshots/letters"
cat "$errors"
