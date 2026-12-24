# Using `bot-mascot` in SwiftUI (macOS & iOS)

`BotMascot` provides a native SwiftUI view backed by the Rust renderer. It requires Swift 6 / Xcode 16 or later and targets macOS 14+ and iOS 17+.

## Build the XCFramework

From the repository root, build the local binary package and run the macOS demo:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./swift/scripts/build-xcframework.sh
swift test
swift run --package-path swift/Examples BotMascotDemo
```

To include both macOS and iOS (device and simulator) in the same XCFramework:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
./swift/scripts/build-xcframework.sh --all
```

## Add to an Xcode project

In Xcode, use **File → Add Package Dependencies → Add Local**, select the repository root, and add the `BotMascot` library to your app target. The package expects `swift/BotMascotNative.xcframework` in that checkout. Build it as above or copy in a prebuilt XCFramework from matching source; app developers using a prebuilt artifact do not need Rust.

## SwiftUI usage

```swift
import BotMascot
import SwiftUI

struct AssistantStatus: View {
    let isWorking: Bool

    var body: some View {
        BotAvatar(
            shape: "mug",
            material: .fluffy,
            color: "#ff6a1a",
            state: isWorking ? .working : .idle,
            mood: .happy
        )
        .frame(width: 120, height: 120)
    }
}
```

To draw your own avatar, pass its [JSON definition](avatar-format.md) instead of a `shape`:

```swift
BotAvatar(definition: bearJSON, material: .fluffy, onError: { print($0) })
```

Without a `color`, it uses the definition's own. `detail: .simple` draws the body and eyes alone.

## Draw the silhouette yourself

`BotSilhouette` gives you a mascot's outline and resting eyes as plain geometry, in a 100 × 100 space with y down. It takes the same `shape` values as `BotAvatar` or version 2 definition JSON, needs no view or GPU, and throws for an unknown ID or an invalid definition. This strokes it into a template image for a menu bar item:

```swift
import AppKit
import BotMascot

func menuBarIcon(shape: String) throws -> NSImage {
    let silhouette = try BotSilhouette(shape: shape)
    let side: CGFloat = 18, line: CGFloat = 1.4
    let box = silhouette.outline.boundingBoxOfPath
    let scale = (side - line) / max(box.width, box.height)
    // Flipped, because the silhouette's y axis points down.
    let image = NSImage(size: NSSize(width: side, height: side), flipped: true) { _ in
        guard let context = NSGraphicsContext.current?.cgContext else { return false }
        context.translateBy(x: side / 2, y: side / 2)
        context.scaleBy(x: scale, y: scale)
        context.translateBy(x: -box.midX, y: -box.midY)
        context.setLineWidth(line / scale)
        context.setLineJoin(.round)
        context.addPath(silhouette.outline)
        context.strokePath()
        for eye in silhouette.eyes { context.fillEllipse(in: eye) }
        return true
    }
    image.isTemplate = true
    return image
}
```

The outline is already merged, so stroking it draws no lines inside the body. The eyes have the size the definition gives them; enlarge them if they get lost at small sizes.

## Behavior & platform notes

- The view updates in place as state and mood change. Rendering runs off the main thread and pauses when the view disappears or the scene becomes inactive.
- With Reduce Motion enabled, the view draws a still pose and updates it when inputs change.
- The avatar is decorative; use text or an accessible label to convey status.
- An optional `onError` callback receives render failures, and the view shows a placeholder.
- GPU materials use Metal through `wgpu` and read pixels back to CPU memory before display. The iOS simulator is useful for integration testing; verify GPU rendering and performance on a physical device.
