internal import BotMascotNative
import CoreGraphics
import Foundation

/// The static silhouette of a mascot, for drawing it yourself, such as in a menu bar icon.
///
/// Coordinates are in the mascot's 100 × 100 space, y down. Creating one never renders or uses the
/// GPU, and is safe from any thread.
public struct BotSilhouette: Sendable {
    /// The body merged into closed subpaths that do not overlap, holes included.
    // Core Graphics doesn't annotate CGPath, but an immutable one is safe to share: this is a
    // private copy, never the mutable path it was built with.
    public nonisolated(unsafe) let outline: CGPath
    /// The left and right eye: open, neutral, and as the definition sizes them.
    /// ``BotAvatar`` draws them larger where the body has room.
    public let eyes: [CGRect]

    /// Describes a built-in `shape` ID or a v1 custom definition JSON string, the same values
    /// ``BotAvatar`` takes. Throws for an unknown ID or an invalid definition.
    public init(shape: String) throws {
        let data = try Self.describe(shape)
        let json = try JSONDecoder().decode(Description.self, from: data)
        outline = try Self.path(json.outline)
        eyes = json.eyes.map { CGRect(x: $0.x, y: $0.y, width: $0.width, height: $0.height) }
    }

    private struct Description: Decodable {
        struct Eye: Decodable {
            let x, y, width, height: Double
        }
        let outline: String
        let eyes: [Eye]
    }

    private static func describe(_ shape: String) throws -> Data {
        let shape = Array(shape.utf8)
        var out = [UInt8](repeating: 0, count: 4096)
        while true {
            var error = [UInt8](repeating: 0, count: 512)
            let length = Int(mascot_v1_silhouette(shape, shape.count, &out, out.count, &error))
            guard length != 0 else { throw AvatarRenderError(buffer: error) }
            if length <= out.count { return Data(out[..<length]) }
            out = [UInt8](repeating: 0, count: length)
        }
    }

    /// Reads the native library's own path data: a letter before every group of points.
    private static func path(_ source: String) throws -> CGPath {
        let path = CGMutablePath()
        let scanner = Scanner(string: source)
        func point() throws -> CGPoint {
            guard let x = scanner.scanDouble(), let y = scanner.scanDouble() else {
                throw AvatarRenderError("The native silhouette is malformed.")
            }
            return CGPoint(x: x, y: y)
        }
        while let command = scanner.scanCharacter() {
            switch command {
            case "M": path.move(to: try point())
            case "L": path.addLine(to: try point())
            case "Q":
                let control = try point()
                path.addQuadCurve(to: try point(), control: control)
            case "C":
                let (control1, control2) = (try point(), try point())
                path.addCurve(to: try point(), control1: control1, control2: control2)
            case "Z": path.closeSubpath()
            default: throw AvatarRenderError("The native silhouette is malformed.")
            }
        }
        guard let outline = path.copy() else {
            throw AvatarRenderError("Could not create a path from the native silhouette.")
        }
        return outline
    }
}
