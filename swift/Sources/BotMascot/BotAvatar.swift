internal import BotMascotNative
import IOSurface
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit
#elseif os(iOS)
import UIKit
#endif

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
    @State private var controller = AvatarDisplayController()
    @State private var isWindowVisible = true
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

    /// ViewBox units of transparent overscan on each side of 0..100 so ribbons, bounce, marks, and
    /// fluffy fur bleed naturally outside the layout box without clipping.
    private static let canvasBleed: CGFloat = 40
    private static let canvasSpan: CGFloat = 100 + 2 * canvasBleed

    public var body: some View {
        GeometryReader { geometry in
            let size = rasterSize(geometry.size)
            let side = min(geometry.size.width, geometry.size.height)
            let surfaceSide = side * (Self.canvasSpan / 100)
            let request = Request(
                options: AvatarOptions(
                    source: source,
                    material: material,
                    color: color,
                    size: size,
                    detail: detail,
                    bleed: Double(Self.canvasBleed)
                ),
                state: state,
                mood: mood,
                reducedMotion: reducedMotion,
                active: scenePhase == .active && isWindowVisible && size > 0
            )

            ZStack {
                AvatarSurfaceView(
                    controller: controller,
                    displayScale: displayScale,
                    onVisibilityChange: { visible in
                        if isWindowVisible != visible {
                            isWindowVisible = visible
                        }
                    }
                )
                .frame(width: surfaceSide, height: surfaceSide)
                .allowsHitTesting(false)
                .opacity(failed ? 0 : 1)

                if failed {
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
        let basePixels = min(size.width, size.height) * displayScale
        guard basePixels.isFinite, basePixels > 0 else { return 0 }
        let pixels = min(basePixels, 512) * (Self.canvasSpan / 100)
        // Avoid reinitializing Rust for every point of a live window resize.
        return Int((pixels / 16).rounded(.up)) * 16
    }

    private func draw(_ request: Request) async {
        guard request.active, !Task.isCancelled else { return }
        let session = controller.renderer
        failed = false
        let clock = ContinuousClock()
        let interval = Self.frameInterval(state: request.state, mood: request.mood)

        do {
            repeat {
                let nextFrame = clock.now + interval
                let frame = try await session.renderSurface(
                    request.options, state: request.state, mood: request.mood,
                    reducedMotion: request.reducedMotion
                )
                try Task.checkCancellation()
                controller.present(frame.surface)
                // Reduce Motion and `.blocked` are still poses; a prop change requests a new one.
                if request.reducedMotion || request.state == .blocked { return }
                try await clock.sleep(until: nextFrame, tolerance: .milliseconds(10))
            } while !Task.isCancelled
        } catch {
            guard !Task.isCancelled else { return }
            controller.clear()
            failed = true
            onError?(error)
        }
    }

    private static func frameInterval(state: BotState, mood: BotMood) -> Duration {
        switch state {
        case .idle where mood == .neutral || mood == .curious, .thinking, .waiting, .question, .sleeping, .blocked:
            // Slow breathing/sway states stay smooth at 15 FPS with half the CPU.
            return .milliseconds(66)
        case .idle, .listening, .working, .speaking, .error, .done:
            // Active bounces, darting, speech, recoil, and celebration spins run at 24 FPS.
            return .milliseconds(42)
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

/// Holds the off-main-thread renderer and updates the backing `CALayer` directly
/// so each animation frame never triggers a SwiftUI view diff or layout pass.
@MainActor
private final class AvatarDisplayController {
    let renderer = AvatarRenderer()
    weak var layer: CALayer? {
        didSet {
            if let layer, let pendingSurface {
                apply(pendingSurface, to: layer)
            }
        }
    }
    private var pendingSurface: IOSurface?

    func present(_ surface: IOSurface) {
        pendingSurface = surface
        if let layer {
            apply(surface, to: layer)
        }
    }

    func clear() {
        pendingSurface = nil
        if let layer {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            layer.contents = nil
            CATransaction.commit()
        }
    }

    private func apply(_ surface: IOSurface, to layer: CALayer) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.contents = surface
        CATransaction.commit()
    }
}

#if os(macOS)
private struct AvatarSurfaceView: NSViewRepresentable {
    let controller: AvatarDisplayController
    let displayScale: CGFloat
    let onVisibilityChange: (Bool) -> Void

    func makeNSView(context: Context) -> AvatarHostView {
        let view = AvatarHostView()
        view.onVisibilityChange = onVisibilityChange
        view.updateDisplayScale(displayScale)
        controller.layer = view.layer
        return view
    }

    func updateNSView(_ nsView: AvatarHostView, context: Context) {
        nsView.onVisibilityChange = onVisibilityChange
        nsView.updateDisplayScale(displayScale)
        controller.layer = nsView.layer
    }
}

private final class AvatarHostView: NSView {
    var onVisibilityChange: ((Bool) -> Void)?
    private weak var observedWindow: NSWindow?

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer?.contentsGravity = .resizeAspect
        layer?.isOpaque = false
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    func updateDisplayScale(_ scale: CGFloat) {
        layer?.contentsScale = scale
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let previous = observedWindow {
            NotificationCenter.default.removeObserver(
                self, name: NSWindow.didChangeOcclusionStateNotification, object: previous
            )
            observedWindow = nil
        }
        guard let window else {
            onVisibilityChange?(false)
            return
        }
        observedWindow = window
        onVisibilityChange?(window.occlusionState.contains(.visible))
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(windowOcclusionChanged),
            name: NSWindow.didChangeOcclusionStateNotification,
            object: window
        )
    }

    @objc private func windowOcclusionChanged(_ notification: Notification) {
        guard let window else { return }
        onVisibilityChange?(window.occlusionState.contains(.visible))
    }
}
#elseif os(iOS)
private struct AvatarSurfaceView: UIViewRepresentable {
    let controller: AvatarDisplayController
    let displayScale: CGFloat
    let onVisibilityChange: (Bool) -> Void

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        view.isOpaque = false
        view.backgroundColor = .clear
        view.layer.contentsGravity = .resizeAspect
        view.layer.contentsScale = displayScale
        view.layer.isOpaque = false
        controller.layer = view.layer
        return view
    }

    func updateUIView(_ uiView: UIView, context: Context) {
        uiView.layer.contentsScale = displayScale
        controller.layer = uiView.layer
    }
}
#endif
