import Foundation

/// The surface of a bot mascot.
public enum BotMaterial: String, CaseIterable, Encodable, Sendable {
    case flat, fluffy, glass, metal
}

/// The activity the mascot should express.
public enum BotState: String, CaseIterable, Encodable, Sendable {
    case idle, listening, thinking, working, speaking, waiting, question, blocked, error, sleeping, done
}

/// The mascot's expression, independent of its activity.
public enum BotMood: String, CaseIterable, Encodable, Sendable {
    case neutral, happy, excited, curious, surprised
}

/// How much of an avatar with features is drawn.
public enum BotDetail: String, CaseIterable, Encodable, Sendable {
    /// Everything in the definition.
    case full
    /// The body and eyes alone.
    case simple
}

/// Which avatar to draw.
enum AvatarSource: Equatable, Sendable {
    /// The ID of a built-in avatar.
    case shape(String)
    /// An avatar definition in JSON, version 1 or 2.
    case definition(String)
}

struct AvatarOptions: Equatable, Sendable {
    let source: AvatarSource
    let material: BotMaterial
    let color: String?
    let size: Int
    var detail: BotDetail = .full
    var bleed: Double = 0

    /// The options as the native library reads them.
    func json() throws -> Data {
        var fields: [String: Any] = [
            "material": material.rawValue, "size": size, "detail": detail.rawValue,
        ]
        if bleed > 0 {
            fields["bleed"] = bleed
        }
        fields["color"] = color
        switch source {
        case .shape(let id):
            fields["shape"] = id
        case .definition(let text):
            do {
                fields["definition"] = try JSONSerialization.jsonObject(with: Data(text.utf8))
            } catch {
                throw AvatarRenderError("invalid definition: not valid JSON")
            }
        }
        return try JSONSerialization.data(withJSONObject: fields)
    }
}
