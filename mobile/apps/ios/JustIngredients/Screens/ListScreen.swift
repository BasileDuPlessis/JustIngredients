import App
import SwiftUI

struct ListScreen: View {
    let view: ListView
    let send: (Event) -> Void
    let refresh: () async -> Void
    let openSettings: () -> Void
    // The field keeps its own text (and cursor); each change goes to the core, which filters.
    @State private var query = ""
    @State private var refreshing = false

    var body: some View {
        List {
            if let banner = view.banner {
                Banner(text: banner).listRowInsets(EdgeInsets())
            }
            if view.items.isEmpty, let empty = view.empty {
                Text(empty)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, Tokens.Space.xl)
                    .listRowSeparator(.hidden)
            }
            ForEach(view.items, id: \.id) { item in
                Button {
                    send(.openRecipe(item.id))
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.name).foregroundStyle(.primary)
                        if let memo = item.memo {
                            Text(memo).font(.subheadline).foregroundStyle(.secondary).lineLimit(2)
                        }
                    }
                }
            }
        }
        .listStyle(.plain)
        .overlay {
            // The first load, before any item (a pull shows its own spinner).
            if view.loading, view.items.isEmpty, !refreshing { ProgressView() }
        }
        .navigationTitle("Recipes")
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button(action: openSettings) {
                    Image(systemName: "gearshape")
                }
                .accessibilityLabel("Settings")
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search")
        .onChange(of: query) { _, query in send(.setQuery(query)) }
        .onSubmit(of: .search) { send(.search) }
        .refreshable {
            refreshing = true
            await refresh()
            refreshing = false
        }
        .onAppear { query = view.query }
    }

}
