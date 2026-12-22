import App
import SwiftUI

/// Which screen the view asks for. The recipes open above the list are the core's stack
/// (`recipes`, the last on top): the navigation path is drawn from it, and a swipe back sends
/// `LeaveRecipe`. Only the settings screen is a shell matter.
struct RootView: View {
    let view: ViewModel
    let send: (Event) -> Void
    let refresh: () async -> Void
    let refreshRecipe: () async -> Void
    @State private var settingsOpen = false

    var body: some View {
        switch view.screen {
        case .starting:
            ProgressView()
        case .signIn:
            SignInScreen(view: view.signIn, send: send)
                .onAppear { settingsOpen = false }
        case .recipes:
            NavigationStack(path: path) {
                ListScreen(view: view.list, send: send, refresh: refresh, openSettings: { settingsOpen = true })
                    .navigationDestination(for: Route.self) { route in
                        switch route {
                        case .settings:
                            SettingsScreen(view: view.settings, send: send)
                        case let .recipe(depth, id):
                            if depth < view.recipes.count, view.recipes[depth].id == id {
                                // Its own state per recipe: the scale field of the one below is not reused.
                                RecipeScreen(view: view.recipes[depth], send: send, refresh: refreshRecipe).id(route)
                            }
                        }
                    }
            }
        }
    }

    enum Route: Hashable {
        case settings
        case recipe(depth: Int, id: Int64)
    }

    private var path: Binding<[Route]> {
        Binding(
            get: {
                (settingsOpen ? [.settings] : [])
                    + view.recipes.enumerated().map { .recipe(depth: $0.offset, id: $0.element.id) }
            },
            set: { next in
                // Only pops come from SwiftUI (back button, swipe): each recipe gone is one LeaveRecipe.
                let recipes = next.filter { if case .recipe = $0 { true } else { false } }.count
                for _ in recipes..<max(recipes, view.recipes.count) { send(.leaveRecipe) }
                if !next.contains(.settings) { settingsOpen = false }
            }
        )
    }
}

/// A state from the core ("offline", "busy"…), read out by VoiceOver when it appears.
struct Banner: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Tokens.Typography.banner)
            .foregroundStyle(Tokens.Palette.onBanner)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.m)
            .padding(.vertical, Tokens.Space.s)
            .background(Tokens.Palette.banner)
            .accessibilityIdentifier("banner")
            .onChange(of: text, initial: true) { _, text in
                AccessibilityNotification.Announcement(text).post()
            }
    }
}

/// The unit views in their order on screen, with their labels.
let unitLabels: [(Units, LocalizedStringKey)] = [
    (.recipe, "Recipe"),
    (.weight, "Grams"),
    (.french, "units.french"), // "French" is also a language: its own key
    (.us, "US"),
]

func unitLabel(_ units: Units) -> LocalizedStringKey {
    unitLabels.first { $0.0 == units }?.1 ?? "Recipe"
}

/// "Keep the screen on", on the recipe and in the settings.
struct KeepAwakeToggle: View {
    let on: Bool
    let send: (Event) -> Void

    var body: some View {
        Toggle("Keep the screen on", isOn: Binding(get: { on }, set: { send(.setKeepAwake($0)) }))
    }
}
