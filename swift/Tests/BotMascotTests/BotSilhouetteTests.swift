import BotMascot
import CoreGraphics
import Foundation
import Testing

@Test(arguments: ["controller", "barbell", "mug", "lightbulb", "chat", "sprout", "watering-can"])
func describesEveryPreset(shape: String) throws {
    let silhouette = try BotSilhouette(shape: shape)
    let box = silhouette.outline.boundingBoxOfPath
    #expect(CGRect(x: 0, y: 0, width: 100, height: 100).contains(box))
    #expect(max(box.width, box.height) >= 40)
    #expect(silhouette.eyes.count == 2)
    for eye in silhouette.eyes {
        #expect(silhouette.outline.contains(CGPoint(x: eye.midX, y: eye.minY)))
        #expect(silhouette.outline.contains(CGPoint(x: eye.midX, y: eye.maxY)))
    }
}

@Test func keepsTheHoleInTheMugsHandle() throws {
    let mug = try BotSilhouette(shape: "mug").outline
    #expect(!mug.contains(CGPoint(x: 74, y: 53)))
    #expect(mug.contains(CGPoint(x: 84, y: 53)))
}

/// Strokes the outline and samples the middle of the cup's right wall, which the handle overlaps,
/// and of the barbell's bar, which the plates overlap.
@Test func strokesWithoutLinesInsideTheBody() throws {
    for (shape, inside) in [
        ("mug", [CGPoint(x: 68.5, y: 40), CGPoint(x: 69, y: 37), CGPoint(x: 68.5, y: 65)]),
        ("barbell", [CGPoint(x: 28, y: 50), CGPoint(x: 31, y: 45), CGPoint(x: 72, y: 50), CGPoint(x: 21, y: 50)]),
    ] {
        let outline = try BotSilhouette(shape: shape).outline
        let stroke = outline.copy(strokingWithWidth: 1, lineCap: .butt, lineJoin: .round, miterLimit: 10)
        for point in inside {
            #expect(outline.contains(point), "\(shape) \(point)")
            #expect(!stroke.contains(point), "\(shape) has a seam at \(point)")
        }
    }
}

@Test func describesACustomDefinition() async throws {
    let definition = """
        {"version":1,"id":"custom","name":"Box","body":{"path":"M20 30 L80 30 80 70 Q50 90 20 70 Z"},
        "eyes":{"x":50,"y":50,"spacing":30,"scale":1}}
        """
    // Off the main actor, and across one: the type is Sendable.
    let silhouette = try await Task.detached { try BotSilhouette(shape: definition) }.value
    #expect(silhouette.outline.boundingBoxOfPath == CGRect(x: 20, y: 30, width: 60, height: 50))
    #expect(silhouette.eyes == [
        CGRect(x: 33, y: 44.5, width: 4, height: 11), CGRect(x: 63, y: 44.5, width: 4, height: 11),
    ])
}

@Test(arguments: [("unicorn", "unknown shape: unicorn"), ("", "expected a shape"), ("{", "EOF")])
func rejectsWhatIsNotAShape(shape: String, message: String) {
    #expect { try BotSilhouette(shape: shape) } throws: { $0.localizedDescription.contains(message) }
}
