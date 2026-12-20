// swift-tools-version:6.0
import Foundation
import PackageDescription

// The Rust core, built by tools/build.sh. Linked by full path so the linker takes the static library, not the dylib.
let core = ProcessInfo.processInfo.environment["KIPASS_CORE"] ?? "../target/release"

let package = Package(
    name: "KiPass",
    platforms: [.macOS(.v13)],
    dependencies: [.package(path: "../apple/KiPassKit")],
    targets: [
        .executableTarget(
            name: "KiPass",
            dependencies: [.product(name: "KiPassKit", package: "KiPassKit")],
            path: "Sources/KiPass",
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["\(core)/libkipass_core.a"]),
                .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"),
                .linkedLibrary("c++"),
                .linkedLibrary("iconv"),
            ]
        ),
    ]
)
