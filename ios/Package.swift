// swift-tools-version: 6.0

import PackageDescription

let frameworks = [
    "AudioToolbox", "AVFoundation", "CoreAudio", "CoreGraphics", "CoreMedia", "CoreVideo",
    "GLKit", "Metal", "MetalKit", "Network", "QuartzCore", "Security", "SystemConfiguration",
    "UIKit", "VideoToolbox",
]

let package = Package(
    name: "Kova",
    platforms: [.iOS(.v18)],
    products: [
        .library(name: "Kova", targets: ["Kova"]),
        .library(name: "KovaWidget", targets: ["KovaWidget"]),
    ],
    targets: [
        .target(name: "kovaFFI"),
        .target(
            name: "KovaCore",
            dependencies: ["kovaFFI"],
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["-L\(Context.packageDirectory)/.library", "-Xlinker", "-ObjC"]),
                .linkedLibrary("kova"),
                .linkedLibrary("c++"),
                .linkedLibrary("sqlite3"),
            ] + frameworks.map { .linkedFramework($0) }
        ),
        .target(name: "KovaActivity"),
        .target(
            name: "KovaWidget",
            dependencies: ["KovaActivity"],
            linkerSettings: [.unsafeFlags(["-Xlinker", "-u", "-Xlinker", "_main"])]
        ),
        .target(
            name: "Kova",
            dependencies: ["KovaCore", "KovaActivity"],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .testTarget(
            name: "KovaTests",
            dependencies: ["Kova"],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
