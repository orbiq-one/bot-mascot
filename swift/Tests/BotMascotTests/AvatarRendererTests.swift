import CoreGraphics
import Foundation
import IOSurface
import Testing
@testable import BotMascot

@Test func rendersTransparentFramesAtTheRequestedResolution() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(source: .shape("mug"), material: .flat, color: "#ff6a1a", size: 96)
    let image = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)

    #expect(image.width == 96)
    #expect(image.height == 96)
    #expect(image.alphaInfo == .premultipliedLast)
    let pixels = try framePixels(image)
    #expect(pixels[3] == 0)  // Transparent corner, not an opaque backdrop.
    #expect(stride(from: 3, to: pixels.count, by: 4).contains { pixels[$0] == 255 })
}

@Test func rendersPooledBgraSurfaceForDisplay() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(source: .shape("mug"), material: .flat, color: "#ff6a1a", size: 96)
    let rendered = try await renderer.renderSurface(options, state: .idle, mood: .neutral, reducedMotion: true)
    let surface = rendered.surface

    #expect(IOSurfaceGetWidth(surface) == 96)
    #expect(IOSurfaceGetHeight(surface) == 96)
    #expect(IOSurfaceGetPixelFormat(surface) == 0x42475241)  // 'BGRA'

    IOSurfaceLock(surface, .readOnly, nil)
    defer { IOSurfaceUnlock(surface, .readOnly, nil) }
    let base = IOSurfaceGetBaseAddress(surface).assumingMemoryBound(to: UInt8.self)
    let rowBytes = IOSurfaceGetBytesPerRow(surface)
    #expect(base[3] == 0)  // Transparent corner.
    let centerOffset = 48 * rowBytes + 48 * 4
    #expect(base[centerOffset + 3] == 255)  // Opaque body center.
    // Orange #ff6a1a in BGRA: R (byte 2) > G (byte 1) > B (byte 0).
    #expect(base[centerOffset + 2] > base[centerOffset + 1])
    #expect(base[centerOffset + 1] > base[centerOffset])
}

@Test func rendersUpdatedMoodWithoutInvalidatingAnEarlierImage() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(source: .shape("mug"), material: .flat, color: nil, size: 128)
    let neutral = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)
    let original = try framePixels(neutral)
    let happy = try await renderer.render(options, state: .idle, mood: .happy, reducedMotion: true)

    #expect(try framePixels(happy) != original)
    #expect(try framePixels(neutral) == original)
}

@Test func reportsInvalidShapesAndCanRenderAfterConfigurationChanges() async throws {
    let renderer = AvatarRenderer()
    let invalid = AvatarOptions(source: .shape("not-a-real-shape"), material: .flat, color: nil, size: 96)
    do {
        _ = try await renderer.render(invalid, state: .idle, mood: .neutral, reducedMotion: true)
        Issue.record("Expected an unknown shape error")
    } catch let error as AvatarRenderError {
        #expect(error.message.contains("unknown shape: not-a-real-shape"))
    }

    let valid = AvatarOptions(source: .shape("mug"), material: .flat, color: nil, size: 64)
    let image = try await renderer.render(valid, state: .done, mood: .happy, reducedMotion: true)
    #expect(image.width == 64)
}

@Test func rendersWithBleedOverscan() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(source: .shape("mug"), material: .flat, color: "#ff6a1a", size: 180, bleed: 40)
    let image = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)
    #expect(image.width == 180)
    #expect(image.height == 180)
    let pixels = try framePixels(image)
    #expect(pixels[3] == 0)
    #expect(pixels[(90 * 180 + 90) * 4 + 3] == 255)
}

private let customDefinition = """
    {"version":1,"id":"custom","name":"Nimbus",
    "body":{"path":"M20 60 Q5 30 35 25 Q50 8 70 25 Q94 25 90 60 Q85 90 50 85 Q15 90 20 60 Z"},
    "eyes":{"x":50,"y":45,"spacing":18,"scale":1.1}}
    """

@Test func validatesCustomDefinitionWithoutRendering() {
    #expect(BotAvatar.isValidDefinition(customDefinition))
    #expect(!BotAvatar.isValidDefinition("mug"))
    #expect(!BotAvatar.isValidDefinition(""))
    #expect(!BotAvatar.isValidDefinition(customDefinition.replacingOccurrences(of: "\"y\":45", with: "\"y\":90")))
}

@Test func rendersCustomSilhouetteAndEyePlacementThroughSwift() async throws {
    let renderer = AvatarRenderer()
    let options = AvatarOptions(source: .shape(customDefinition), material: .flat, color: "#8b5cf6", size: 96)
    let image = try await renderer.render(options, state: .idle, mood: .neutral, reducedMotion: true)
    #expect(image.width == 96)
    #expect(image.height == 96)
    let pixels = try framePixels(image)
    #expect(pixels[3] == 0)
    #expect(pixels[(48 * 96 + 48) * 4 + 3] == 255)

    let revised = AvatarOptions(
        source: .shape(customDefinition.replacingOccurrences(of: "\"x\":50", with: "\"x\":57")),
        material: .flat, color: "#8b5cf6", size: 96
    )
    let updated = try await renderer.render(revised, state: .idle, mood: .neutral, reducedMotion: true)
    #expect(try framePixels(updated) != pixels)
    #expect(try framePixels(image) == pixels)
}

@Test(arguments: BotMaterial.allCases)
func rendersFeaturesOfADefinition(material: BotMaterial) async throws {
    let gallery = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../gallery/bear.json")
    let bear = AvatarSource.definition(try String(contentsOf: gallery, encoding: .utf8))
    let renderer = AvatarRenderer()
    let full = AvatarOptions(source: bear, material: material, color: nil, size: 96)
    let simple = AvatarOptions(source: bear, material: material, color: nil, size: 96, detail: .simple)

    let detailed = try await renderer.render(full, state: .idle, mood: .neutral, reducedMotion: true)
    let plain = try await renderer.render(simple, state: .idle, mood: .neutral, reducedMotion: true)
    #expect(try framePixels(detailed) != framePixels(plain))
}

@Test(arguments: ["{", #"{"version": 2}"#])
func reportsInvalidDefinitions(json: String) async throws {
    let options = AvatarOptions(source: .definition(json), material: .flat, color: nil, size: 96)
    do {
        _ = try await AvatarRenderer().render(options, state: .idle, mood: .neutral, reducedMotion: true)
        Issue.record("Expected an invalid definition error")
    } catch let error as AvatarRenderError {
        #expect(error.message.hasPrefix("invalid definition"))
    }
}

private func framePixels(_ image: CGImage) throws -> Data {
    let bytes = try #require(image.dataProvider?.data)
    return bytes as Data
}
