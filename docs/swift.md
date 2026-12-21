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

## Behavior & platform notes

- The view updates in place as state and mood change. Rendering runs off the main thread and pauses when the view disappears or the scene becomes inactive.
- With Reduce Motion enabled, the view draws a still pose and updates it when inputs change.
- The avatar is decorative; use text or an accessible label to convey status.
- An optional `onError` callback receives render failures, and the view shows a placeholder.
- GPU materials use Metal through `wgpu` and read pixels back to CPU memory before display. The iOS simulator is useful for integration testing; verify GPU rendering and performance on a physical device.
