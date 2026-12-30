import Accelerate
internal import BotMascotNative
import CoreGraphics
import Dispatch
import Foundation
import IOSurface

/// An IOSurface frame safe to hand from the render actor to the main actor for `CALayer.contents`.
/// The triple-buffered ring in `NativeAvatar` ensures the renderer never writes to a surface
/// currently presented on screen.
struct RenderedSurface: @unchecked Sendable {
    let surface: IOSurface
}

/// Serialize access to Rust and keep blocking GPU readback off the main actor.
actor AvatarRenderer {
    private nonisolated let queue = DispatchSerialQueue(label: "BotMascot.render", qos: .userInitiated)
    nonisolated var unownedExecutor: UnownedSerialExecutor { queue.asUnownedSerialExecutor() }

    private let clock = ContinuousClock()
    private var avatar: NativeAvatar?
    private var state: BotState?
    private var start: ContinuousClock.Instant?
    private var stateChanged: ContinuousClock.Instant?

    func render(
        _ options: AvatarOptions, state: BotState, mood: BotMood, reducedMotion: Bool
    ) throws -> CGImage {
        let (current, frame) = try prepare(options, state: state, mood: mood, reducedMotion: reducedMotion)
        return try current.renderImage(frame)
    }

    func renderSurface(
        _ options: AvatarOptions, state: BotState, mood: BotMood, reducedMotion: Bool
    ) throws -> RenderedSurface {
        let (current, frame) = try prepare(options, state: state, mood: mood, reducedMotion: reducedMotion)
        return try current.renderSurface(frame)
    }

    private func prepare(
        _ options: AvatarOptions, state: BotState, mood: BotMood, reducedMotion: Bool
    ) throws -> (NativeAvatar, Frame) {
        try Task.checkCancellation()
        let current: NativeAvatar
        if let avatar, avatar.options == options {
            current = avatar
        } else {
            current = try NativeAvatar(options)
            avatar = current
        }

        let now = clock.now
        let started = start ?? now
        start = started
        if self.state != state {
            self.state = state
            stateChanged = now
        }
        let frame = Frame(
            state: state,
            mood: mood,
            time: started.duration(to: now).seconds,
            stateAge: (stateChanged ?? now).duration(to: now).seconds,
            reducedMotion: reducedMotion
        )
        return (current, frame)
    }
}

struct AvatarRenderError: LocalizedError {
    let message: String
    var errorDescription: String? { message }

    init(_ message: String) { self.message = message }

    init(buffer: [UInt8]) {
        let message = String(decoding: buffer.prefix { $0 != 0 }, as: UTF8.self)
        self.init(message.isEmpty ? "The native avatar renderer failed." : message)
    }
}

private struct Frame {
    let state: BotState
    let mood: BotMood
    let time: Double
    let stateAge: Double
    let reducedMotion: Bool

    /// Formats the tiny frame payload directly to avoid per-frame Foundation `JSONEncoder` overhead.
    func withUTF8Bytes<R>(_ body: (UnsafeBufferPointer<UInt8>) throws -> R) rethrows -> R {
        var json = "{\"state\":\"\(state.rawValue)\",\"mood\":\"\(mood.rawValue)\",\"time\":\(time),\"state_age\":\(stateAge),\"reduced_motion\":\(reducedMotion ? "true" : "false")}"
        return try json.withUTF8(body)
    }
}

private final class NativeAvatar {
    private static let sRGBColorSpace = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()
    private static let surfacePoolCount = 3
    // 'BGRA' (kCVPixelFormatType_32BGRA) is CoreAnimation/Metal's native 8-bit format on Apple platforms.
    private static let bgraPixelFormat: UInt32 = 0x42475241

    let options: AvatarOptions
    private let handle: UInt
    private var errorBuffer = [UInt8](repeating: 0, count: 512)
    private var surfaces: [IOSurface] = []
    private var nextSurfaceIndex = 0
    private var scratchRGBA: [UInt8] = []

    init(_ options: AvatarOptions) throws {
        self.options = options
        let json = try options.json()
        var error = [UInt8](repeating: 0, count: 512)
        let handle = json.withUnsafeBytes { bytes in
            mascot_v1_new(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &error)
        }
        guard handle != 0 else { throw AvatarRenderError(buffer: error) }
        self.handle = handle
    }

    deinit { mascot_v1_close(handle) }

    func renderImage(_ frame: Frame) throws -> CGImage {
        let size = options.size
        let stride = size * 4
        // The image provider retains this frame's bytes, never the Rust scratch buffer.
        var pixels = Data(count: size * stride)
        let result = pixels.withUnsafeMutableBytes { output in
            renderBytes(frame, into: output.bindMemory(to: UInt8.self).baseAddress, count: output.count)
        }
        guard result == 1 else { throw AvatarRenderError(buffer: errorBuffer) }
        let bitmapInfo = CGBitmapInfo.byteOrder32Big.union(
            CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue)
        )
        guard let provider = CGDataProvider(data: pixels as CFData),
              let image = CGImage(
                width: size, height: size, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: stride, space: Self.sRGBColorSpace, bitmapInfo: bitmapInfo,
                provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
              ) else {
            throw AvatarRenderError("Could not create an image from the avatar frame.")
        }
        return image
    }

    /// Renders into a cached RAM scratch buffer (avoiding slow CPU read-modify-write on IOSurface
    /// memory) and performs a single write-only SIMD RGBA->BGRA copy into a pooled sRGB `IOSurface`.
    func renderSurface(_ frame: Frame) throws -> RenderedSurface {
        let size = options.size
        let tightRowBytes = size * 4
        let byteCount = size * tightRowBytes
        if scratchRGBA.count != byteCount {
            scratchRGBA = [UInt8](repeating: 0, count: byteCount)
        }
        let result = scratchRGBA.withUnsafeMutableBufferPointer { buf in
            renderBytes(frame, into: buf.baseAddress, count: buf.count)
        }
        guard result == 1 else { throw AvatarRenderError(buffer: errorBuffer) }

        let surface = acquireSurface(size: size)
        IOSurfaceLock(surface, [], nil)
        defer { IOSurfaceUnlock(surface, [], nil) }

        let dstRowBytes = IOSurfaceGetBytesPerRow(surface)
        let dstBase = IOSurfaceGetBaseAddress(surface)
        scratchRGBA.withUnsafeMutableBytes { srcPtr in
            var src = vImage_Buffer(
                data: srcPtr.baseAddress!,
                height: vImagePixelCount(size),
                width: vImagePixelCount(size),
                rowBytes: tightRowBytes
            )
            var dst = vImage_Buffer(
                data: dstBase,
                height: vImagePixelCount(size),
                width: vImagePixelCount(size),
                rowBytes: dstRowBytes
            )
            let map: [UInt8] = [2, 1, 0, 3]
            vImagePermuteChannels_ARGB8888(&src, &dst, map, vImage_Flags(kvImageNoFlags))
        }
        return RenderedSurface(surface: surface)
    }

    private func renderBytes(_ frame: Frame, into output: UnsafeMutablePointer<UInt8>?, count: Int) -> UInt {
        errorBuffer[0] = 0
        return frame.withUTF8Bytes { input in
            mascot_v1_render(handle, input.baseAddress, input.count, output, count, &errorBuffer)
        }
    }

    private func acquireSurface(size: Int) -> IOSurface {
        if surfaces.isEmpty {
            for _ in 0..<Self.surfacePoolCount {
                if let surface = makeSurface(size: size) {
                    surfaces.append(surface)
                }
            }
        }
        // Pick the next ring slot that isn't actively held by the compositor.
        for offset in 0..<surfaces.count {
            let idx = (nextSurfaceIndex + offset) % surfaces.count
            let candidate = surfaces[idx]
            if !IOSurfaceIsInUse(candidate) {
                nextSurfaceIndex = (idx + 1) % surfaces.count
                return candidate
            }
        }
        if let extra = makeSurface(size: size) {
            surfaces.append(extra)
            nextSurfaceIndex = 0
            return extra
        }
        let fallback = surfaces[nextSurfaceIndex % surfaces.count]
        nextSurfaceIndex = (nextSurfaceIndex + 1) % surfaces.count
        return fallback
    }

    private func makeSurface(size: Int) -> IOSurface? {
        let bytesPerRow = IOSurfaceAlignProperty(kIOSurfaceBytesPerRow, size * 4)
        let properties: [IOSurfacePropertyKey: NSNumber] = [
            .width: NSNumber(value: size),
            .height: NSNumber(value: size),
            .bytesPerElement: NSNumber(value: 4),
            .bytesPerRow: NSNumber(value: bytesPerRow),
            .allocSize: NSNumber(value: bytesPerRow * size),
            .pixelFormat: NSNumber(value: Self.bgraPixelFormat),
        ]
        guard let surface = IOSurface(properties: properties) else { return nil }
        IOSurfaceSetValue(surface, kIOSurfaceColorSpace, CGColorSpace.sRGB)
        return surface
    }
}

private extension Duration {
    var seconds: Double {
        let parts = components
        return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
    }
}
