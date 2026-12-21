import AppKit
import BotMascot
import SwiftUI

@main
struct BotMascotDemo: App {
    @NSApplicationDelegateAdaptor private var delegate: DemoAppDelegate

    var body: some Scene {
        Window("Bot Mascot Demo", id: "demo") {
            DemoView()
        }
        .defaultSize(width: 660, height: 384)
        .windowResizability(.contentMinSize)
    }
}

private final class DemoAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        // A SwiftPM executable launches without an app bundle.
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

private struct DemoView: View {
    @State private var state: BotState = .idle
    @State private var mood: BotMood = .neutral
    @State private var material: BotMaterial = .flat

    var body: some View {
        HStack(spacing: 28) {
            preview

            VStack(alignment: .leading, spacing: 20) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("Meet Mug")
                        .font(.largeTitle.weight(.semibold))
                        .accessibilityAddTraits(.isHeader)
                    Text("Try a different state, mood, or material.")
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }

                Divider()

                Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 12) {
                    option("State", selection: $state)
                    option("Mood", selection: $mood)
                    option("Material", selection: $material)
                }
            }
            .frame(maxWidth: 260)
        }
        .padding(24)
        .frame(minWidth: 600, maxWidth: .infinity, minHeight: 352, maxHeight: .infinity)
    }

    private var preview: some View {
        BotAvatar(shape: "mug", material: material, state: state, mood: mood)
            .frame(width: 256, height: 256)
            .accessibilityLabel("Mug mascot")
            .frame(width: 304, height: 304)
            .background {
                RoundedRectangle(cornerRadius: 24)
                    .fill(.primary.opacity(0.04))
            }
    }

    private func option<Value>(_ title: LocalizedStringKey, selection: Binding<Value>) -> some View
    where Value: CaseIterable & Hashable & RawRepresentable, Value.RawValue == String {
        GridRow {
            Text(title)
                .accessibilityHidden(true)
            Picker(title, selection: selection) {
                ForEach(Array(Value.allCases), id: \.self) { value in
                    Text(value.rawValue.capitalized)
                        .tag(value)
                }
            }
            .pickerStyle(.menu)
            .labelsHidden()
        }
    }
}
