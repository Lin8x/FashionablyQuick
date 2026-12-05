// Closet records as the core sends them (JSON). Items keep every field they came with, so saving
// an edit never drops fields this app doesn't show.
import Foundation

struct Item: Identifiable, Hashable {
    var raw: [String: Any]

    var id: String { raw["id"] as? String ?? "" }
    var name: String {
        get { raw["name"] as? String ?? "" }
        set { raw["name"] = newValue }
    }
    var categoryId: String? {
        get { raw["categoryId"] as? String }
        set { raw["categoryId"] = newValue }
    }
    var color: String {
        get { raw["color"] as? String ?? "#808080" }
        set { raw["color"] = newValue }
    }
    var secondaryColor: String {
        get { raw["secondaryColor"] as? String ?? "" }
        set { raw["secondaryColor"] = newValue }
    }
    var favorite: Bool {
        get { raw["favorite"] as? Bool ?? false }
        set { raw["favorite"] = newValue }
    }
    var brand: String { raw["brand"] as? String ?? "" }

    static func new(name: String) -> Item {
        Item(raw: ["id": UUID().uuidString.lowercased(), "name": name])
    }

    func json() throws -> String {
        String(decoding: try JSONSerialization.data(withJSONObject: raw), as: UTF8.self)
    }

    static func == (a: Item, b: Item) -> Bool {
        NSDictionary(dictionary: a.raw).isEqual(to: b.raw)
    }

    func hash(into h: inout Hasher) { h.combine(id) }
}

struct Category: Identifiable, Hashable, Decodable {
    let id: String
    let label: String
    let slot: String
}

struct Taxonomy: Decodable {
    let categories: [Category]
    let styles: [String]

    static let shared: Taxonomy = {
        (try? JSONDecoder().decode(Taxonomy.self, from: Data(taxonomy().utf8))) ?? Taxonomy(categories: [], styles: [])
    }()

    func label(_ id: String?) -> String {
        categories.first { $0.id == id }?.label ?? String(localized: "No category")
    }
}

struct Generated: Decodable {
    let itemIds: [String]
    let missing: [String]
    let matchedAllParameters: Bool
    let seed: String
}

extension Core {
    func items() throws -> [Item] {
        let list = try JSONSerialization.jsonObject(with: Data(try text("items").utf8)) as? [[String: Any]] ?? []
        return list.map { Item(raw: $0) }.filter { ($0.raw["deleted"] as? Bool) != true }
    }

    @discardableResult
    func save(_ item: Item) throws -> Item {
        let saved = try text("putItem", try item.json())
        let raw = try JSONSerialization.jsonObject(with: Data(saved.utf8)) as? [String: Any] ?? item.raw
        return Item(raw: raw)
    }

    /// Photo IDs and variants (`original`, `cutout`) of an item.
    func photos(of itemId: String) throws -> [(id: String, variant: String)] {
        let list = try JSONSerialization.jsonObject(with: Data(try text("photosOf", itemId).utf8)) as? [[String]] ?? []
        return list.compactMap { $0.count >= 2 ? (id: $0[0], variant: $0[1]) : nil }
    }

    /// The cut-out if there is one, otherwise the original.
    func thumbnail(of itemId: String) throws -> Data? {
        let photos = try photos(of: itemId)
        guard let pick = photos.first(where: { $0.variant == "cutout" }) ?? photos.first else { return nil }
        return try data("photo", pick.id)
    }

    func generate(seed: String) throws -> Generated {
        let request = "{\"seed\":\"\(seed)\",\"allowPartial\":true}"
        let day = ISO8601DateFormatter.string(from: Date(), timeZone: .current, formatOptions: [.withFullDate])
        return try JSONDecoder().decode(Generated.self, from: Data(try text("generate", request, day).utf8))
    }
}
