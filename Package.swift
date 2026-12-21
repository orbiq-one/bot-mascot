// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "BotMascot",
    platforms: [.macOS(.v14), .iOS(.v17)],
    products: [
        .library(name: "BotMascot", targets: ["BotMascot"]),
    ],
    targets: [
        .binaryTarget(name: "BotMascotNative", path: "swift/BotMascotNative.xcframework"),
        .target(name: "BotMascot", dependencies: ["BotMascotNative"], path: "swift/Sources/BotMascot"),
        .testTarget(name: "BotMascotTests", dependencies: ["BotMascot"], path: "swift/Tests/BotMascotTests"),
    ]
)
