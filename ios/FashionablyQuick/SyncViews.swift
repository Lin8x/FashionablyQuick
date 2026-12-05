import SwiftUI

/// Settings → Sync & devices.
struct SyncSection: View {
    @ObservedObject private var sync = Sync.shared
    @State private var server = ""
    @State private var invite = ""
    @State private var code = ""
    @State private var deviceName = ""
    @State private var busy = false
    @State private var message: String?

    var body: some View {
        Section {
            if sync.state.enabled {
                LabeledContent("Server", value: sync.state.server)
                if let last = sync.state.lastSync {
                    LabeledContent("Last synced", value: last.formatted(date: .abbreviated, time: .shortened))
                }
                if let error = sync.state.lastError { Text(error).foregroundStyle(.red).font(.footnote) }
                Button(busy ? "Syncing…" : "Sync now") { act { try await sync.syncNow() } }.disabled(busy)
                DisclosureGroup("Add another device") {
                    TextField("Name for the new device", text: $deviceName)
                    TextField("Pairing code it shows", text: $code, axis: .vertical)
                        .font(.footnote.monospaced()).textInputAutocapitalization(.never).autocorrectionDisabled()
                    Button("Add the device") {
                        act { try await sync.addDevice(code: code, name: deviceName.isEmpty ? String(localized: "Device") : deviceName)
                              code = ""; message = String(localized: "Added. Check that its fingerprint matches on that device.") }
                    }.disabled(busy || code.isEmpty)
                }
                Button("Stop syncing on this iPhone", role: .destructive) { sync.disconnect() }
            } else {
                TextField("Server address (https://…)", text: $server)
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                TextField("Invite code from the server's operator", text: $invite)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                Button(busy ? "Connecting…" : "Connect") {
                    act { try await sync.register(server: server, invite: invite); message = String(localized: "Connected and synced.") }
                }.disabled(busy || server.isEmpty || invite.isEmpty)
            }
            if let message { Text(message).font(.footnote) }
        } header: {
            Text("Sync & devices")
        } footer: {
            Text("Sync is end-to-end encrypted: the server stores only what your devices encrypted.")
        }
    }

    private func act(_ f: @escaping () async throws -> Void) {
        busy = true
        message = nil
        Task {
            do { try await f() } catch { message = error.localizedDescription }
            busy = false
        }
    }
}

/// Start → Add this iPhone to my closet: shows a pairing code for a device already in the closet.
struct PairView: View {
    @EnvironmentObject private var core: Core
    @ObservedObject private var sync = Sync.shared
    let joined: () -> Void
    @State private var server = ""
    @State private var name = UIDevice.current.name
    @State private var shown: (code: String, fingerprint: String)?
    @State private var master: Data?
    @State private var message: String?

    var body: some View {
        Form {
            if let shown {
                Section {
                    Text("On a device that's already in your closet, open Settings → Sync & devices → Add another device, and enter this code. Then check that it shows this fingerprint.")
                    Text(shown.code).font(.footnote.monospaced()).textSelection(.enabled)
                    ShareLink(item: shown.code) { Label("Share the code", systemImage: "square.and.arrow.up") }
                    LabeledContent("Fingerprint", value: shown.fingerprint).font(.footnote.monospaced())
                } header: { Text("Pairing code") }
                Section { ProgressView("Waiting for the other device…") }
            } else {
                Section {
                    TextField("Server address (https://…)", text: $server)
                        .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                    TextField("Name for this device", text: $name)
                    Button("Show a pairing code") { start() }.disabled(server.isEmpty || name.isEmpty)
                } footer: {
                    Text("Your closet's devices sync through this server, end-to-end encrypted.")
                }
            }
            if let message { Section { Text(message).foregroundStyle(.red) } }
        }
        .navigationTitle("Add this iPhone")
        .task(id: shown?.code) { await poll() }
    }

    private func start() {
        do {
            let m = try newMaster()
            try KeyStore.save(m, biometric: false)
            master = m
            shown = try sync.startPairing(server: server, deviceName: name, master: m)
        } catch {
            message = error.localizedDescription
        }
    }

    private func poll() async {
        guard shown != nil, let master else { return }
        while !Task.isCancelled {
            do {
                if try await sync.finishPairing(master: master) { joined(); return }
            } catch {
                message = error.localizedDescription
            }
            try? await Task.sleep(for: .seconds(3))
        }
    }
}
