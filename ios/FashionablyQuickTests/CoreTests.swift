// Runs the real Rust core on the simulator through the Swift bindings.
import XCTest
@testable import FashionablyQuick

final class CoreTests: XCTestCase {
    @MainActor
    func testAClosetWorksThroughTheBindings() throws {
        let core = Core.shared
        try? FileManager.default.removeItem(at: try Core.folder())
        let master = try newMaster()
        XCTAssertEqual(master.count, 32)
        try core.create(deviceName: "Simulator", master: master)
        var item = Item.new(name: "Linen shirt")
        item.categoryId = "tops"
        let saved = try core.save(item)
        XCTAssertEqual(saved.name, "Linen shirt")
        core.close()
        try core.open(master: master)
        XCTAssertEqual(try core.items().map(\.name), ["Linen shirt"])
        XCTAssertFalse(try core.data("backup").isEmpty)
        XCTAssertEqual(cutoutId(originalId: "0b6a4c3e-6a0e-4c5b-9a3e-1f2d3c4b5a69"), "0ee14f6b-13c5-4c67-bcf5-3aad2a5f499b")
        XCTAssertFalse(Taxonomy.shared.categories.isEmpty)
        core.close()
    }

    func testPassphraseSealing() throws {
        let sealed = try wrapMaster(master: Data(repeating: 7, count: 32), passphrase: "correct horse battery staple")
        XCTAssertEqual(try unwrapMaster(sealed: sealed, passphrase: "correct horse battery staple"), Data(repeating: 7, count: 32))
        XCTAssertThrowsError(try unwrapMaster(sealed: sealed, passphrase: "wrong"))
    }
}
