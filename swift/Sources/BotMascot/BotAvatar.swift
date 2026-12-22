internal import BotMascotNative
import SwiftUI

/// An animated, decorative mascot rendered by the native bot-mascot engine.
/// Give the view a frame in points. The raster resolution follows the display
/// scale up to 512 pixels per side. For meaningful status, pair it with text
/// or an accessible label supplied by the surrounding view.
public struct BotAvatar: View {
    private let source: AvatarSource
    private let material: BotMaterial
    private let color: String?
    private let detail: BotDetail
    private let state: BotState
    private let mood: BotMood
    private let onError: (@MainActor (any Error) -> Void)?

    @Environment(\.accessibilityReduceMotion) private var reducedMotion
    @Environment(\.displayScale) private var displayScale
    @Environment(\.scenePhase) private var scenePhase
    @State private var renderer: AvatarRenderer?
    @State private var image: CGImage?
    @State private var failed = false

    /// Creates an avatar from a built-in `shape` ID or a v1 custom definition
    /// JSON string, and an optional hex `color`.
    /// A rendering failure shows a placeholder and calls `onError`, if set.
    public init(
        shape: String = "mug",
        material: BotMaterial = .flat,
        color: String? = nil,
        state: BotState = .idle,
        mood: BotMood = .neutral,
        onError: (@MainActor (any Error) -> Void)? = nil
    ) {
        self.init(
            source: .shape(shape), material: material, color: color, detail: .full,
            state: state, mood: mood, onError: onError
        )
    }

    /// Creates an avatar from a JSON `definition`, version 1 or 2, such as a file from the gallery
    /// or one exported by the studio. Without a `color` it uses the definition's own.
    /// An invalid definition shows a placeholder and calls `onError`, if set.
    public init(
        definition: String,
        material: BotMaterial = .flat,
        color: String? = nil,
        detail: BotDetail = .full,
        state: BotState = .idle,
        mood: BotMood = .neutral,
        onError: (@MainActor (any Error) -> Void)? = nil
    ) {
        self.init(
            source: .definition(definition), material: material, color: color, detail: detail,
            state: state, mood: mood, onError: onError
        )
    }

    private init(
        source: AvatarSource, material: BotMaterial, color: String?, detail: BotDetail,
        state: BotState, mood: BotMood, onError: (@MainActor (any Error) -> Void)?
    ) {
        self.source = source
        self.material = material
        self.color = color
        self.detail = detail
        self.state = state
        self.mood = mood
        self.onError = onError
    }

    /// Checks raw v1 custom definition JSON (`id: "custom"`) with the same
    /// native validation used during avatar creation, without rendering.
    public nonisolated static func isValidDefinition(_ json: String) -> Bool {
        var json = json
        return json.withUTF8 { bytes in
            mascot_v1_is_valid_definition(bytes.baseAddress, bytes.count) == 1
        }
    }

    public var body: some View {
        GeometryReader { geometry in
            let size = rasterSize(geometry.size)
            let request = Request(
                options: AvatarOptions(source: source, material: material, color: color, size: size, detail: detail),
                state: state,
                mood: mood,
                reducedMotion: reducedMotion,
                active: scenePhase == .active && size > 0
            )

            ZStack {
                if let image {
                    Image(decorative: image, scale: displayScale)
                        .resizable()
                        .scaledToFit()
                } else if failed {
                    Image(systemName: "exclamationmark.triangle")
                        .foregroundStyle(.secondary)
                        .accessibilityLabel("Avatar unavailable")
                }
            }
            .frame(width: geometry.size.width, height: geometry.size.height)
            .task(id: request) {
                await draw(request)
            }
        }
    }

    private func rasterSize(_ size: CGSize) -> Int {
        let pixels = min(size.width, size.height) * displayScale
        guard pixels.isFinite, pixels > 0 else { return 0 }
        // Avoid reinitializing Rust for every point of a live window resize.
        return Int((min(pixels, 512) / 16).rounded(.up)) * 16
    }

    private func draw(_ request: Request) async {
        guard request.active, !Task.isCancelled else { return }
        let session = renderer ?? AvatarRenderer()
        renderer = session
        failed = false
        let clock = ContinuousClock()

        do {
            repeat {
                let nextFrame = clock.now + .milliseconds(33)
                let frame = try await session.render(
                    request.options, state: request.state, mood: request.mood,
                    reducedMotion: request.reducedMotion
                )
                try Task.checkCancellation()
                image = frame
                // Reduce Motion renders a still pose; a prop change requests a new one.
                if request.reducedMotion { return }
                try await clock.sleep(until: nextFrame)
            } while !Task.isCancelled
        } catch {
            guard !Task.isCancelled else { return }
            image = nil
            failed = true
            onError?(error)
        }
    }

    private struct Request: Equatable, Sendable {
        let options: AvatarOptions
        let state: BotState
        let mood: BotMood
        let reducedMotion: Bool
        let active: Bool
    }
}
