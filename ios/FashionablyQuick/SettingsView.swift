import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var core: Core
    @State private var biometric = KeyStore.biometricLock
    @State private var backup: URL?
    @State private var message: String?

    private var fingerprint: String {
        guard let url = Bundle.main.url(forResource: "release-key", withExtension: "fingerprint"),
              let text = try? String(contentsOf: url, encoding: .utf8) else { return "" }
        return text.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            Form {
                SyncSection()
                Section {
                    if KeyStore.biometricAvailable {
                        Toggle("Unlock with Face ID or Touch ID", isOn: $biometric)
                            .onChange(of: biometric) { _, on in setLock(on) }
                    }
                    Button("Lock now") { core.close() }
                } header: {
                    Text("Device lock")
                } footer: {
                    Text("The closet's key is in this iPhone's Keychain and never leaves it. With Face ID or Touch ID on, the Keychain only releases it after the check.")
                }
                Section {
                    Button("Make an encrypted backup") { makeBackup() }
                    if let backup {
                        ShareLink(item: backup) { Label("Save or send the backup", systemImage: "square.and.arrow.up") }
                    }
                } header: {
                    Text("Backups")
                } footer: {
                    Text("Backups open on your paired devices. Restore them in any FashionablyQuick app.")
                }
                Section("About") {
                    LabeledContent("Version", value: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")
                    LabeledContent("Core", value: version())
                    if !fingerprint.isEmpty {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Release key")
                            Text(fingerprint).font(.caption.monospaced()).foregroundStyle(.secondary).textSelection(.enabled)
                        }
                    }
                    Text("FashionablyQuick is open source under the Apache-2.0 license. No account, no tracking.")
                        .font(.footnote).foregroundStyle(.secondary)
                }
                if let message { Section { Text(message) } }
            }
            .navigationTitle("Settings")
        }
    }

    private func setLock(_ on: Bool) {
        do {
            guard let key = try KeyStore.load(reason: String(localized: "Change how your closet unlocks")) else { return }
            try KeyStore.save(key, biometric: on)
            message = on ? String(localized: "Unlocking now asks for Face ID or Touch ID.") : String(localized: "Unlocking no longer asks.")
        } catch {
            biometric = KeyStore.biometricLock
            message = error.localizedDescription
        }
    }

    private func makeBackup() {
        do {
            let bytes = try core.data("backup")
            let day = ISO8601DateFormatter.string(from: Date(), timeZone: .current, formatOptions: [.withFullDate])
            let url = FileManager.default.temporaryDirectory.appendingPathComponent("fashionablyquick-\(day).fqbackup")
            try bytes.write(to: url, options: .completeFileProtection)
            backup = url
            message = String(localized: "Backup ready.")
        } catch {
            message = error.localizedDescription
        }
    }
}
