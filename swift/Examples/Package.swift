// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "BotMascotExamples",
    platforms: [.macOS(.v14)],
    dependencies: [.package(name: "BotMascot", path: "../..")],
    targets: [
        .executableTarget(
            name: "BotMascotDemo",
            dependencies: [.product(name: "BotMascot", package: "BotMascot")],
            path: "BotMascotDemo"
        ),
    ]
)
