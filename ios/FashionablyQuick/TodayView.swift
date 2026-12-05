import SwiftUI

struct TodayView: View {
    @EnvironmentObject private var core: Core
    @State private var outfit: [Item] = []
    @State private var missing: [String] = []
    @State private var seed = "today"
    @State private var error: String?

    var body: some View {
        NavigationStack {
            List {
                if outfit.isEmpty && error == nil {
                    ContentUnavailableView("Nothing to suggest yet", systemImage: "sparkles",
                                           description: Text("Add a top, a bottom and shoes to get outfit suggestions."))
                }
                ForEach(outfit) { item in
                    HStack(spacing: 12) {
                        ItemCard(item: item).frame(width: 90)
                        VStack(alignment: .leading) {
                            Text(item.name).font(.headline)
                            Text(Taxonomy.shared.label(item.categoryId)).foregroundStyle(.secondary)
                        }
                    }
                }
                if !missing.isEmpty {
                    Section("Closest match") {
                        Text("Missing: \(missing.joined(separator: ", "))").foregroundStyle(.secondary)
                    }
                }
                if let error { Text(error).foregroundStyle(.secondary) }
            }
            .navigationTitle("Today")
            .toolbar {
                Button { seed = UUID().uuidString; suggest() } label: { Label("Shuffle", systemImage: "shuffle") }
            }
            .task { suggest() }
            .refreshable { seed = UUID().uuidString; suggest() }
        }
    }

    private func suggest() {
        do {
            let result = try core.generate(seed: seed)
            let items = try core.items()
            outfit = result.itemIds.compactMap { id in items.first { $0.id == id } }
            missing = result.missing
            error = nil
        } catch {
            outfit = []
            // The core's errors are "message-id|text"; show the text.
            self.error = error.localizedDescription.split(separator: "|").last.map(String.init)
        }
    }
}
