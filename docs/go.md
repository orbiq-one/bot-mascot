# Using `bot-mascot` in Go (macOS)

The [Go module](../go) loads the native Rust renderer with `purego`. The [AppKit example](../go/examples/desktop) uses `github.com/tmc/apple` without cgo or a web view.

## Build and run the desktop example

On Apple Silicon, install Rust and Go 1.26 or later, then run from the repository root:

```sh
cargo build --release -p bot-mascot-ffi
export BOT_MASCOT_DYLIB="$PWD/target/release/libbot_mascot_ffi.dylib"
cd go
CGO_ENABLED=0 go test ./...
CGO_ENABLED=0 go run ./examples/desktop
```

## Render frames in Go

Import `mascot "github.com/orbiq-one/bot-mascot/go"` to render frames without AppKit:

```go
avatar, err := mascot.New(mascot.Options{Shape: "mug", Material: mascot.Fluffy, Size: 512})
if err != nil {
    return err
}
defer avatar.Close()
avatar.SetState(mascot.Working)
avatar.SetMood(mascot.Happy)
frame, err := avatar.Render(time.Now())
if err != nil {
    return err
}
return png.Encode(w, frame) // w is an io.Writer.
```

To draw your own avatar, pass its [JSON definition](avatar-format.md) instead of a `Shape`:

```go
bear, err := os.ReadFile("bear.json")
if err != nil {
    return err
}
avatar, err := mascot.New(mascot.Options{Definition: bear, Material: mascot.Fluffy, Size: 512})
```

An invalid definition returns an error that names each problem. `Detail: mascot.Simple` draws the body and eyes alone.

`Shape` also takes custom v1 definition JSON; `mascot.IsValidDefinition` checks it without creating an avatar.

`mascot.NewSilhouette(shape)` takes the same `Shape` values or version 2 definition JSON. It returns the avatar's merged outline as SVG path data and its two resting eyes, in a 100 × 100 space with y down, for drawing it yourself.

Keep the avatar open across frames to reuse the renderer. GPU materials read pixels back to CPU memory before display.

## Distributing a macOS app

Copy the matching `libbot_mascot_ffi.dylib` into the app bundle's `Contents/Frameworks` directory and sign the library before signing the app. Leave `BOT_MASCOT_DYLIB` unset to load the bundled library. End users do not need Rust.
