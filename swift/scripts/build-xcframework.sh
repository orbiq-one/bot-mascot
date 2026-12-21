#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'USAGE'
Usage: swift/scripts/build-xcframework.sh [--ios | --all]

Build swift/BotMascotNative.xcframework with the requested static slices:
  (default)  macOS 14+: arm64 and x86_64
  --ios      iOS 17+: arm64 device, arm64 and x86_64 simulator
  --all      Both platforms

Requires Xcode and the Rust standard libraries for the requested targets.
USAGE
}

macos=0
ios=0
case "$#:${1:-}" in
    0:) macos=1 ;;
    1:--ios) ios=1 ;;
    1:--all) macos=1; ios=1 ;;
    1:-h|1:--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
target_dir="$repo_root/target"
output="$repo_root/swift/BotMascotNative.xcframework"
headers="$repo_root/crates/bot-mascot-ffi/include"
archive=libbot_mascot_ffi.a

targets=()
if ((macos)); then
    targets+=(aarch64-apple-darwin x86_64-apple-darwin)
fi
if ((ios)); then
    targets+=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
fi

for target in "${targets[@]}"; do
    libdir="$(rustc --print target-libdir --target "$target")"
    if ! compgen -G "$libdir/libstd-*.rlib" >/dev/null; then
        printf 'Missing Rust target %s in the active toolchain. Install it with: rustup target add %s\n' "$target" "$target" >&2
        exit 1
    fi
done

mkdir -p "$target_dir"
staging="$(mktemp -d "$target_dir/bot-mascot-xcframework.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

build() {
    local sdk="$1" target="$2" sdkroot
    sdkroot="$(xcrun --sdk "$sdk" --show-sdk-path)"
    SDKROOT="$sdkroot" MACOSX_DEPLOYMENT_TARGET=14.0 IPHONEOS_DEPLOYMENT_TARGET=17.0 \
        cargo rustc --locked --release -p bot-mascot-ffi --lib --crate-type staticlib \
        --target-dir "$target_dir" --target "$target"
}

universal_library() {
    local platform="$1" arm64_target="$2" x86_64_target="$3"
    mkdir -p "$staging/$platform"
    xcrun lipo -create \
        "$target_dir/$arm64_target/release/$archive" \
        "$target_dir/$x86_64_target/release/$archive" \
        -output "$staging/$platform/$archive"
}

libraries=()
if ((macos)); then
    build macosx aarch64-apple-darwin
    build macosx x86_64-apple-darwin
    universal_library macos aarch64-apple-darwin x86_64-apple-darwin
    libraries+=(-library "$staging/macos/$archive" -headers "$headers")
fi
if ((ios)); then
    build iphoneos aarch64-apple-ios
    build iphonesimulator aarch64-apple-ios-sim
    build iphonesimulator x86_64-apple-ios
    universal_library ios-simulator aarch64-apple-ios-sim x86_64-apple-ios
    libraries+=(-library "$target_dir/aarch64-apple-ios/release/$archive" -headers "$headers")
    libraries+=(-library "$staging/ios-simulator/$archive" -headers "$headers")
fi

xcodebuild -create-xcframework "${libraries[@]}" -output "$staging/BotMascotNative.xcframework"
# Keep any existing artifact in place until the new package has built successfully.
rm -rf "$output"
mv "$staging/BotMascotNative.xcframework" "$output"
printf 'Built %s\n' "$output"
