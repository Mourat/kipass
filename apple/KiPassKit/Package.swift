// swift-tools-version:6.0
import PackageDescription

// Everything the Mac and iPhone apps share: the core wrapper, models, saving, icons, strings, updates, quick unlock.
// The app that uses it links the Rust core itself (the static library), see macos/Package.swift.
let package = Package(
    name: "KiPassKit",
    platforms: [.macOS(.v13), .iOS(.v16)],
    products: [.library(name: "KiPassKit", targets: ["KiPassKit"])],
    targets: [
        // Header and module map written by UniFFI (apple/tools/bindings.sh puts them here).
        .systemLibrary(name: "kipass_coreFFI", path: "Sources/kipass_coreFFI"),
        .target(
            name: "KiPassKit",
            dependencies: ["kipass_coreFFI"],
            path: "Sources/KiPassKit",
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
    ]
)
