/// The surface of a bot mascot.
public enum BotMaterial: String, CaseIterable, Encodable, Sendable {
    case flat, fluffy, glass, matte, metal, soft
}

/// The activity the mascot should express.
public enum BotState: String, CaseIterable, Encodable, Sendable {
    case idle, thinking, working, waiting, blocked, done
}

/// The mascot's expression, independent of its activity.
public enum BotMood: String, CaseIterable, Encodable, Sendable {
    case neutral, happy
}

struct AvatarOptions: Encodable, Equatable, Sendable {
    let shape: String
    let material: BotMaterial
    let color: String?
    let size: Int
}
