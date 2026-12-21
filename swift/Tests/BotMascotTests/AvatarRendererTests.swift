import CoreGraphics
import Foundation
import Testing
@testable import BotMascot

@Test func rendersTransparentFramesAtTheRequestedResolution() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(shape: "mug", material: .flat, color: "#ff6a1a", size: 96)
    let image = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)

    #expect(image.width == 96)
    #expect(image.height == 96)
    #expect(image.alphaInfo == .premultipliedLast)
    let pixels = try framePixels(image)
    #expect(pixels[3] == 0)  // Transparent corner, not an opaque backdrop.
    #expect(stride(from: 3, to: pixels.count, by: 4).contains { pixels[$0] == 255 })
}

@Test func rendersUpdatedMoodWithoutInvalidatingAnEarlierImage() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(shape: "mug", material: .flat, color: nil, size: 128)
    let neutral = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)
    let original = try framePixels(neutral)
    let happy = try await renderer.render(options, state: .idle, mood: .happy, reducedMotion: true)

    #expect(try framePixels(happy) != original)
    #expect(try framePixels(neutral) == original)
}

@Test func reportsInvalidShapesAndCanRenderAfterConfigurationChanges() async throws {
    let renderer = AvatarRenderer()
    let invalid = AvatarOptions(shape: "not-a-real-shape", material: .flat, color: nil, size: 96)
    do {
        _ = try await renderer.render(invalid, state: .idle, mood: .neutral, reducedMotion: true)
        Issue.record("Expected an unknown shape error")
    } catch let error as AvatarRenderError {
        #expect(error.message.contains("unknown shape: not-a-real-shape"))
    }

    let valid = AvatarOptions(shape: "mug", material: .flat, color: nil, size: 64)
    let image = try await renderer.render(valid, state: .done, mood: .happy, reducedMotion: true)
    #expect(image.width == 64)
}

private func framePixels(_ image: CGImage) throws -> Data {
    let bytes = try #require(image.dataProvider?.data)
    return bytes as Data
}
