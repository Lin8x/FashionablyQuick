import PhotosUI
import SwiftUI

struct ClosetView: View {
    @EnvironmentObject private var core: Core
    @State private var items: [Item] = []
    @State private var editing: Item?
    @State private var adding = false
    @State private var search = ""
    @State private var error: String?

    private var shown: [Item] {
        search.isEmpty ? items : items.filter { $0.name.localizedCaseInsensitiveContains(search) }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                if items.isEmpty {
                    ContentUnavailableView("No items yet", systemImage: "tshirt",
                                           description: Text("Add clothing or cosmetics to your closet."))
                        .padding(.top, 80)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
                    ForEach(shown) { item in
                        Button { editing = item } label: { ItemCard(item: item) }
                            .buttonStyle(.plain)
                    }
                }
                .padding()
            }
            .searchable(text: $search, prompt: "Find a piece")
            .navigationTitle("Closet")
            .toolbar {
                Button { adding = true } label: { Label("Add item", systemImage: "plus") }
            }
            .alert("Something went wrong", isPresented: .constant(error != nil)) {
                Button("OK") { error = nil }
            } message: { Text(error ?? "") }
            .sheet(isPresented: $adding, onDismiss: reload) { ItemEditor(item: Item.new(name: "")) }
            .sheet(item: $editing, onDismiss: reload) { ItemEditor(item: $0) }
            .task { reload() }
        }
    }

    private func reload() {
        do { items = try core.items() } catch { self.error = error.localizedDescription }
    }
}

struct ItemCard: View {
    @EnvironmentObject private var core: Core
    let item: Item
    @State private var image: UIImage?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ZStack {
                RoundedRectangle(cornerRadius: 12).fill(Color(white: 0.1))
                if let image {
                    Image(uiImage: image).resizable().scaledToFit().padding(8)
                } else {
                    Circle().fill(Color(uiColor: UIColor(hex: item.color))).frame(width: 44, height: 44)
                }
            }
            .aspectRatio(1, contentMode: .fit)
            Text(item.name).font(.headline).lineLimit(1)
            Text(Taxonomy.shared.label(item.categoryId)).font(.caption).foregroundStyle(.secondary)
        }
        .accessibilityElement(children: .combine)
        .task(id: item.id) {
            if let data = try? core.thumbnail(of: item.id) { image = UIImage(data: data) }
        }
    }
}

struct ItemEditor: View {
    @EnvironmentObject private var core: Core
    @Environment(\.dismiss) private var dismiss
    @State var item: Item
    @State private var pick: PhotosPickerItem?
    @State private var photo: UIImage?
    @State private var busy = false
    @State private var note: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    if let photo {
                        Image(uiImage: photo).resizable().scaledToFit().frame(maxHeight: 240)
                    }
                    PhotosPicker(selection: $pick, matching: .images) {
                        Label(photo == nil ? "Add a photo" : "Replace the photo", systemImage: "photo")
                    }
                    if let note { Text(note).font(.footnote).foregroundStyle(.secondary) }
                }
                Section {
                    TextField("Name", text: $item.name)
                    Picker("Category", selection: Binding(get: { item.categoryId ?? "" }, set: { item.categoryId = $0.isEmpty ? nil : $0 })) {
                        Text("No category").tag("")
                        ForEach(Taxonomy.shared.categories) { Text($0.label).tag($0.id) }
                    }
                    Toggle("Favorite", isOn: $item.favorite)
                    HStack {
                        Text("Main color")
                        Spacer()
                        Circle().fill(Color(uiColor: UIColor(hex: item.color))).frame(width: 24, height: 24)
                        Text(item.color).font(.caption.monospaced()).foregroundStyle(.secondary)
                    }
                }
                if item.raw["createdAt"] != nil || item.raw["updatedAt"] != nil {
                    Section {
                        Button("Delete this item", role: .destructive) {
                            try? core.run("delete", "item", item.id)
                            dismiss()
                        }
                    }
                }
            }
            .navigationTitle(item.name.isEmpty ? String(localized: "New item") : item.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(busy || item.name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
            .onChange(of: pick) { _, new in Task { await load(new) } }
            .task { if let d = try? core.thumbnail(of: item.id) { photo = UIImage(data: d) } }
        }
    }

    private func load(_ pick: PhotosPickerItem?) async {
        guard let pick, let data = try? await pick.loadTransferable(type: Data.self), let image = UIImage(data: data) else { return }
        photo = image
        note = String(localized: "The background is removed on this device when you save.")
    }

    private func save() async {
        busy = true
        defer { busy = false }
        do {
            let saved = try core.save(item)
            if pick != nil, let photo, let png = Photos.normalize(photo) {
                let original = try core.text("putPhoto", saved.id, "original", bytes: png)
                if let cut = await Photos.removeBackground(png) {
                    try core.run("putPhotoWithId", cutoutId(originalId: original), saved.id, "cutout", bytes: cut)
                    if let colors = Photos.palette(cut) {
                        var colored = saved
                        colored.color = colors.primary
                        colored.secondaryColor = colors.secondary
                        try core.save(colored)
                    }
                }
            }
            dismiss()
        } catch {
            note = error.localizedDescription
        }
    }
}
