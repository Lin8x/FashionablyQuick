// FashionablyQuick for iPhone and iPad: SwiftUI on the shared Rust core.
import SwiftUI

@main
struct FashionablyQuickApp: App {
    @StateObject private var core = Core.shared
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(core)
                .preferredColorScheme(.dark)
        }
        .onChange(of: phase) { _, now in
            // With Face ID lock on, leaving the app closes the closet.
            if now == .background && KeyStore.biometricLock { core.close() }
            if now == .active && core.isOpen { Task { try? await Sync.shared.syncNow() } }
        }
    }
}

struct RootView: View {
    @EnvironmentObject private var core: Core
    @State private var hasKey = KeyStore.hasKey
    @State private var error: String?

    var body: some View {
        Group {
            if core.isOpen {
                MainView()
            } else if hasKey {
                UnlockView(error: $error, unlock: unlock)
            } else {
                StartView { hasKey = true }
            }
        }
        .task { if hasKey && !core.isOpen && !KeyStore.biometricLock { unlock() } }
    }

    private func unlock() {
        do {
            guard let key = try KeyStore.load(reason: String(localized: "Unlock your closet")) else {
                hasKey = false
                return
            }
            try core.open(master: key)
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }
}

struct UnlockView: View {
    @Binding var error: String?
    let unlock: () -> Void

    var body: some View {
        VStack(spacing: 20) {
            Image(systemName: "lock.fill").font(.system(size: 44)).foregroundStyle(.secondary)
            Text("Your closet is locked").font(.title2.bold())
            if let error { Text(error).foregroundStyle(.red).multilineTextAlignment(.center) }
            Button("Unlock", action: unlock).buttonStyle(.borderedProminent)
        }
        .padding()
    }
}

struct StartView: View {
    @EnvironmentObject private var core: Core
    let created: () -> Void
    @State private var name = UIDevice.current.name
    @State private var faceID = false
    @State private var busy = false
    @State private var error: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("Your closet stays on this device, encrypted. No account needed.")
                        .foregroundStyle(.secondary)
                }
                Section("This device") {
                    TextField("Name for this device", text: $name)
                    if KeyStore.biometricAvailable {
                        Toggle("Unlock with Face ID or Touch ID", isOn: $faceID)
                    }
                }
                if let error { Section { Text(error).foregroundStyle(.red) } }
                Section {
                    Button(busy ? "Creating…" : "Start a new closet") { start() }
                        .disabled(busy || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
                Section {
                    NavigationLink("Add this iPhone to my closet") { PairView(joined: created) }
                } footer: {
                    Text("If your closet is already on another device that syncs through a FashionablyQuick server.")
                }
            }
            .navigationTitle("FashionablyQuick")
        }
    }

    private func start() {
        busy = true
        defer { busy = false }
        do {
            let master = try newMaster()
            try KeyStore.save(master, biometric: faceID)
            // Read it back before using it, so a Keychain that didn't keep it can't strand data.
            guard try KeyStore.load(reason: String(localized: "Finish creating your closet")) == master else {
                throw CoreError.unexpected(String(localized: "The Keychain didn't keep the key."))
            }
            try core.create(deviceName: name.trimmingCharacters(in: .whitespaces), master: master)
            created()
        } catch {
            self.error = error.localizedDescription
        }
    }
}

struct MainView: View {
    // Syncs every few minutes while the app is open.
    private let timer = Timer.publish(every: 180, on: .main, in: .common).autoconnect()

    var body: some View {
        TabView {
            TodayView().tabItem { Label("Today", systemImage: "sparkles") }
            ClosetView().tabItem { Label("Closet", systemImage: "square.grid.2x2") }
            SettingsView().tabItem { Label("Settings", systemImage: "gearshape") }
        }
        .task { try? await Sync.shared.syncNow() }
        .onReceive(timer) { _ in Task { try? await Sync.shared.syncNow() } }
    }
}
