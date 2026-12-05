// Sync through a FashionablyQuick server (the relay), as the web and desktop apps do
// (web/src/sync.ts): signed device sign-in, encrypted batches out and in, encrypted photos, and
// pairing this iPhone with an existing closet. The server only ever sees ciphertext.
import Foundation

struct SyncState: Codable {
    var server = ""
    var enabled = false
    var cursor: Int64 = 0
    var uploadedPhotos: [String] = []
    var lastSync: Date?
    var lastError: String?
    /// Pairing in progress: the pending identity (sealed with this device's master key).
    var pending: Pending?

    struct Pending: Codable {
        var sealed: [UInt8]
        var publicKey: [UInt8]
        var fingerprint: String
        var device: String
        var deviceName: String
    }
}

enum SyncError: LocalizedError {
    case server(String)
    case notConnected
    var errorDescription: String? {
        switch self {
        case .server(let m): return m
        case .notConnected: return String(localized: "Connect this closet to a server first.")
        }
    }
}

@MainActor
final class Sync: ObservableObject {
    static let shared = Sync()
    private static let key = "fashionablyquick.sync"

    @Published private(set) var state: SyncState
    private var token: (value: String, expires: Date)?
    private var running = false

    private init() {
        state = (UserDefaults.standard.data(forKey: Sync.key)).flatMap { try? JSONDecoder().decode(SyncState.self, from: $0) } ?? SyncState()
    }

    private func save(_ change: (inout SyncState) -> Void) {
        change(&state)
        if let data = try? JSONEncoder().encode(state) { UserDefaults.standard.set(data, forKey: Sync.key) }
    }

    // MARK: HTTP

    private func url(_ server: String, _ path: String) throws -> URL {
        guard let u = URL(string: server.trimmingCharacters(in: CharacterSet(charactersIn: "/")) + path),
              u.scheme == "https" || u.host == "localhost" || u.host == "127.0.0.1" else {
            throw SyncError.server(String(localized: "Use the server's https:// address."))
        }
        return u
    }

    private func send(_ server: String, _ path: String, method: String = "GET", json: Any? = nil, body: Data? = nil,
                      headers: [String: String] = [:], bearer: String? = nil) async throws -> Data {
        var req = URLRequest(url: try url(server, path))
        req.httpMethod = method
        req.httpShouldHandleCookies = false
        if let json {
            req.httpBody = try JSONSerialization.data(withJSONObject: json)
            req.setValue("application/json", forHTTPHeaderField: "content-type")
        } else if let body {
            req.httpBody = body
            req.setValue("application/octet-stream", forHTTPHeaderField: "content-type")
        }
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
        if let bearer { req.setValue("Bearer \(bearer)", forHTTPHeaderField: "authorization") }
        let (data, response) = try await URLSession.shared.data(for: req)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else {
            if status == 401 { token = nil }
            let message = (try? JSONSerialization.jsonObject(with: data) as? [String: Any]).flatMap { ($0["error"] as? [String: Any])?["message"] as? String }
            throw SyncError.server(message ?? String(localized: "The server answered \(status)."))
        }
        return data
    }

    private func object(_ data: Data) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
    }

    private func challenge(_ server: String) async throws -> String {
        try object(try await send(server, "/v1/auth/challenge", method: "POST", json: [String: Any]()))["nonce"] as? String ?? ""
    }

    private func identity() throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: Data(try Core.shared.text("identity").utf8)) as? [String: Any] ?? [:]
    }

    private static func bytes(_ v: Any?) -> Data { Data((v as? [Any] ?? []).compactMap { ($0 as? NSNumber)?.uint8Value }) }

    private func bearer() async throws -> String {
        if let token, token.expires > Date().addingTimeInterval(60) { return token.value }
        let server = state.server
        let id = try identity()
        let nonce = try await challenge(server)
        let sig = try Core.shared.data("signRelayAuth", nonce)
        let r = try object(try await send(server, "/v1/auth/token", method: "POST",
                                          json: ["device": id["device"] as? String ?? "", "nonce": nonce, "signature": sig.base64EncodedString()]))
        let value = r["token"] as? String ?? ""
        token = (value, Date(timeIntervalSince1970: (r["expires"] as? Double ?? 0) / 1000))
        return value
    }

    private func authed(_ path: String, method: String = "GET", json: Any? = nil, body: Data? = nil, headers: [String: String] = [:]) async throws -> Data {
        try await send(state.server, path, method: method, json: json, body: body, headers: headers, bearer: try await bearer())
    }

    // MARK: Connecting

    /// Connects this closet to a server with an invite code from its operator.
    func register(server: String, invite: String) async throws {
        let id = try identity()
        let nonce = try await challenge(server)
        let sig = try Core.shared.data("signRelayAuth", nonce)
        let r = try object(try await send(server, "/v1/register", method: "POST", json: [
            "invite": invite.trimmingCharacters(in: .whitespaces), "collection": id["collection"] as? String ?? "",
            "public": Sync.bytes(id["public"]).base64EncodedString(), "nonce": nonce, "signature": sig.base64EncodedString(),
        ]))
        token = (r["token"] as? String ?? "", Date(timeIntervalSince1970: (r["expires"] as? Double ?? 0) / 1000))
        save { $0 = SyncState(server: server, enabled: true) }
        try await syncNow()
    }

    func disconnect() {
        token = nil
        save { $0.enabled = false }
    }

    /// Adds another device from the pairing code it shows.
    func addDevice(code: String, name: String) async throws {
        guard state.enabled else { throw SyncError.notConnected }
        guard let pub = Data(base64Encoded: code.trimmingCharacters(in: .whitespacesAndNewlines)) else {
            throw SyncError.server(String(localized: "That pairing code isn't valid."))
        }
        let invitation = try Core.shared.data("invite", name, bytes: pub)
        let r = try object(try await authed("/v1/devices", method: "POST", json: ["public": pub.base64EncodedString()]))
        _ = try await authed("/v1/mailbox/\(r["device"] as? String ?? "")", method: "POST", body: invitation, headers: ["x-fq-kind": "device-invite"])
        try await syncNow()
    }

    // MARK: Pairing this iPhone with an existing closet

    /// Makes a pending identity; returns the code and fingerprint to enter on a paired device.
    func startPairing(server: String, deviceName: String, master: Data) throws -> (code: String, fingerprint: String) {
        let json = try JSONSerialization.jsonObject(with: Data(try pendingIdentity(master: master).utf8)) as? [String: Any] ?? [:]
        let p = SyncState.Pending(sealed: [UInt8](Sync.bytes(json["sealed"])), publicKey: [UInt8](Sync.bytes(json["public"])),
                                  fingerprint: json["fingerprint"] as? String ?? "", device: json["device"] as? String ?? "", deviceName: deviceName)
        save { $0 = SyncState(server: server, pending: p) }
        return (Data(p.publicKey).base64EncodedString(), p.fingerprint)
    }

    /// Checks whether a paired device has added this one; when it has, joins the closet.
    func finishPairing(master: Data) async throws -> Bool {
        guard let p = state.pending else { return false }
        let server = state.server
        let nonce = try await challenge(server)
        let sig = try signPending(master: master, sealed: Data(p.sealed), nonce: nonce)
        guard let tokenData = try? await send(server, "/v1/auth/token", method: "POST",
                                              json: ["device": p.device, "nonce": nonce, "signature": sig.base64EncodedString()]) else {
            return false // not added yet
        }
        let tok = try object(tokenData)["token"] as? String ?? ""
        let mail = try object(try await send(server, "/v1/mailbox", bearer: tok))["messages"] as? [[String: Any]] ?? []
        guard let invite = mail.first(where: { $0["kind"] as? String == "device-invite" }) else { return false }
        let devices = try object(try await send(server, "/v1/devices", bearer: tok))["devices"] as? [[String: Any]] ?? []
        guard let inviter = devices.first(where: { $0["id"] as? String == invite["sender"] as? String }),
              let inviterPublic = Data(base64Encoded: inviter["public"] as? String ?? ""),
              let invitation = Data(base64Encoded: invite["body"] as? String ?? "") else { return false }
        try Core.shared.join(master: master, sealed: Data(p.sealed), inviterPublic: inviterPublic, invitation: invitation)
        _ = try? await send(server, "/v1/mailbox/\(invite["id"] ?? "")", method: "DELETE", bearer: tok)
        save { $0.pending = nil; $0.enabled = true; $0.cursor = 0 }
        try await syncNow()
        return true
    }

    // MARK: Syncing

    /// Sends local changes, then fetches and applies everything new, then photos.
    func syncNow() async throws {
        guard state.enabled, !running else { return }
        running = true
        defer { running = false }
        do {
            let core = Core.shared
            // 1. Local changes.
            while true {
                let out = try core.text("outboxBatch")
                guard out != "null", let o = try? JSONSerialization.jsonObject(with: Data(out.utf8)) as? [String: Any] else { break }
                _ = try await authed("/v1/messages", method: "POST", body: Sync.bytes(o["batch"]), headers: ["x-fq-kind": "batch"])
                let ids = try JSONSerialization.data(withJSONObject: o["ids"] ?? [])
                try core.run("markSent", String(decoding: ids, as: UTF8.self))
            }
            // 2. Key updates (this app doesn't create friend shares, so only "keys").
            let outgoing = try JSONSerialization.jsonObject(with: Data(try core.text("outgoing").utf8)) as? [[String: Any]] ?? []
            var sent: [String] = []
            for m in outgoing where m["kind"] as? String == "keys" {
                _ = try await authed("/v1/messages", method: "POST", body: Sync.bytes(m["body"]), headers: ["x-fq-kind": "keys"])
                if let id = m["id"] as? String { sent.append(id) }
            }
            if !sent.isEmpty {
                try core.run("markOutgoingSent", String(decoding: try JSONSerialization.data(withJSONObject: sent), as: UTF8.self))
            }
            // 3. New messages from the closet's other devices.
            let me = try identity()["device"] as? String ?? ""
            var cursor = state.cursor
            while true {
                let page = try object(try await authed("/v1/messages?after=\(cursor)&limit=200"))
                for m in page["messages"] as? [[String: Any]] ?? [] {
                    let sender = m["sender"] as? String ?? ""
                    if sender != me, let body = Data(base64Encoded: m["body"] as? String ?? "") {
                        try core.run("receive", m["kind"] as? String ?? "", sender, bytes: body)
                    }
                    cursor = (m["seq"] as? NSNumber)?.int64Value ?? cursor
                }
                save { $0.cursor = cursor }
                if page["more"] as? Bool != true { break }
            }
            // 4. Photos: upload ours, fetch missing ones.
            try await syncPhotos()
            save { $0.lastSync = Date(); $0.lastError = nil }
        } catch {
            save { $0.lastError = error.localizedDescription }
            throw error
        }
    }

    private func syncPhotos() async throws {
        let core = Core.shared
        let stored = try JSONSerialization.jsonObject(with: Data(try core.text("allPhotos").utf8)) as? [[String]] ?? []
        let have = Set(stored.compactMap(\.first))
        var uploaded = Set(state.uploadedPhotos)
        for id in have where !uploaded.contains(id) {
            _ = try await authed("/v1/blobs/\(id)", method: "PUT", body: try core.data("sealedPhoto", id))
            uploaded.insert(id)
        }
        for item in try core.items() {
            // The item record lists its photos; the files arrive separately.
            let originals = (item.raw["photos"] as? [[String: Any]] ?? []).compactMap { $0["id"] as? String }
            for original in originals {
                for (id, variant) in [(original, "original"), (cutoutId(originalId: original), "cutout")] where !have.contains(id) {
                    guard let sealed = try? await authed("/v1/blobs/\(id)") else { continue }
                    let meta = String(decoding: try JSONSerialization.data(withJSONObject: [id, item.id, variant]), as: UTF8.self)
                    try core.run("putSealedPhoto", meta, bytes: sealed)
                    uploaded.insert(id)
                }
            }
        }
        save { $0.uploadedPhotos = Array(uploaded) }
    }
}
