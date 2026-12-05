// The closet engine: the Rust core (fq-core, through the fq-ffi UniFFI bindings), stored
// encrypted in the app's Application Support folder. The same operations as the web and
// desktop apps, by name (`Closet.call`).
import Foundation

enum CoreError: LocalizedError {
    case notOpen
    case unexpected(String)
    var errorDescription: String? {
        switch self {
        case .notOpen: return String(localized: "The closet isn't open.")
        case .unexpected(let what): return what
        }
    }
}

@MainActor
final class Core: ObservableObject {
    static let shared = Core()

    @Published private(set) var isOpen = false
    private var closet: Closet?

    /// `Application Support/closets/<name>`, excluded from iCloud backup (the closet has its own
    /// encrypted backups, and the key stays on this device).
    nonisolated static func folder(_ name: String = "closet") throws -> URL {
        var base = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
            .appendingPathComponent("closets", isDirectory: true)
        try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? base.setResourceValues(values)
        return base.appendingPathComponent(name, isDirectory: true)
    }

    func create(deviceName: String, master: Data) throws {
        closet = try Closet.create(path: try Core.folder().path, master: master, deviceName: deviceName)
        isOpen = true
    }

    func open(master: Data) throws {
        closet = try Closet.open(path: try Core.folder().path, master: master)
        isOpen = true
    }

    /// Joins an existing closet from another device's invitation (pairing).
    func join(master: Data, sealed: Data, inviterPublic: Data, invitation: Data) throws {
        try? FileManager.default.removeItem(at: try Core.folder())
        closet = try Closet.join(path: try Core.folder().path, master: master, sealedIdentity: sealed,
                                 inviterPublic: inviterPublic, invitation: invitation)
        isOpen = true
    }

    func close() {
        closet = nil
        isOpen = false
    }

    /// A call that answers with text (usually JSON).
    func text(_ method: String, _ a: String? = nil, _ b: String? = nil, _ c: String? = nil, bytes: Data? = nil) throws -> String {
        guard let closet else { throw CoreError.notOpen }
        switch try closet.call(method: method, a: a, b: b, c: c, bytes: bytes) {
        case .text(let value): return value
        case .nothing: return ""
        case let other: throw CoreError.unexpected("\(method) answered \(other)")
        }
    }

    /// A call that answers with bytes (photos, backups).
    func data(_ method: String, _ a: String? = nil, _ b: String? = nil, _ c: String? = nil, bytes: Data? = nil) throws -> Data {
        guard let closet else { throw CoreError.notOpen }
        switch try closet.call(method: method, a: a, b: b, c: c, bytes: bytes) {
        case .bytes(let value): return value
        case let other: throw CoreError.unexpected("\(method) answered \(other)")
        }
    }

    /// A call whose answer doesn't matter.
    func run(_ method: String, _ a: String? = nil, _ b: String? = nil, _ c: String? = nil, bytes: Data? = nil) throws {
        guard let closet else { throw CoreError.notOpen }
        _ = try closet.call(method: method, a: a, b: b, c: c, bytes: bytes)
    }
}
