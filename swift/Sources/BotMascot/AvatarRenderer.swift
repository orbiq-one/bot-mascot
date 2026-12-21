internal import BotMascotNative
import CoreGraphics
import Dispatch
import Foundation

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
        return try current.render(Frame(
            state: state,
            mood: mood,
            time: started.duration(to: now).seconds,
            stateAge: (stateChanged ?? now).duration(to: now).seconds,
            reducedMotion: reducedMotion
        ))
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

private struct Frame: Encodable {
    let state: BotState
    let mood: BotMood
    let time: Double
    let stateAge: Double
    let reducedMotion: Bool

    enum CodingKeys: String, CodingKey {
        case state, mood, time
        case stateAge = "state_age"
        case reducedMotion = "reduced_motion"
    }
}

private final class NativeAvatar {
    let options: AvatarOptions
    private let handle: UInt
    private let encoder = JSONEncoder()

    init(_ options: AvatarOptions) throws {
        self.options = options
        let json = try encoder.encode(options)
        var error = [UInt8](repeating: 0, count: 512)
        let handle = json.withUnsafeBytes { bytes in
            mascot_v1_new(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &error)
        }
        guard handle != 0 else { throw AvatarRenderError(buffer: error) }
        self.handle = handle
    }

    deinit { mascot_v1_close(handle) }

    func render(_ frame: Frame) throws -> CGImage {
        let json = try encoder.encode(frame)
        let size = options.size
        let stride = size * 4
        // The image provider retains this frame's bytes, never the Rust scratch buffer.
        var pixels = Data(count: size * stride)
        var error = [UInt8](repeating: 0, count: 512)
        let result = pixels.withUnsafeMutableBytes { output in
            json.withUnsafeBytes { input in
                mascot_v1_render(
                    handle, input.bindMemory(to: UInt8.self).baseAddress, input.count,
                    output.bindMemory(to: UInt8.self).baseAddress, output.count, &error
                )
            }
        }
        guard result == 1 else { throw AvatarRenderError(buffer: error) }
        let bitmapInfo = CGBitmapInfo.byteOrder32Big.union(
            CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue)
        )
        guard let provider = CGDataProvider(data: pixels as CFData),
              let image = CGImage(
                width: size, height: size, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: stride, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: bitmapInfo,
                provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
              ) else {
            throw AvatarRenderError("Could not create an image from the avatar frame.")
        }
        return image
    }
}

private extension Duration {
    var seconds: Double {
        let parts = components
        return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
    }
}
