import App
import SwiftUI

@main
struct SpikeApp: SwiftUI.App {  // `App` is also the generated types module
    @StateObject private var core = Core()

    var body: some Scene {
        WindowGroup { RecipeListView(core: core) }
    }
}

struct RecipeListView: View {
    @ObservedObject var core: Core
    private let baseUrl = "http://localhost:8787"

    var body: some View {
        NavigationStack {
            Group {
                if core.view.screenOpen {
                    List {
                        if let banner = core.view.banner {
                            Text(banner).foregroundStyle(.orange)
                        }
                        ForEach(core.view.items, id: \.id) { item in
                            VStack(alignment: .leading) {
                                Text(item.title).font(.headline)
                                Text(item.subtitle).font(.subheadline).foregroundStyle(.secondary)
                            }
                        }
                    }
                    .overlay { if core.view.loading { ProgressView() } }
                } else {
                    ContentUnavailableView("Écran quitté", systemImage: "list.bullet")
                }
            }
            .navigationTitle("Recettes")
            .toolbar {
                Menu("Essais") {
                    Button("Ouvrir") { open(delay: 0) }
                    Button("Ouvrir lent (8 s)") { open(delay: 8000) }
                    Button("Quitter l'écran") { core.send(.leave) }
                    Button("Panique gardée") { core.send(.panic) }
                    Button("Panique non gardée", role: .destructive) { core.panicUnguarded() }
                }
            }
            .safeAreaInset(edge: .bottom) {
                Text("Source : \(core.view.source) · périmées ignorées : \(core.view.staleIgnored)")
                    .font(.footnote).foregroundStyle(.secondary)
            }
        }
        .onAppear { open(delay: 0) }
    }

    private func open(delay: UInt32) {
        core.send(.open(OpenRequest(baseUrl: baseUrl, delayMs: delay)))
    }
}
