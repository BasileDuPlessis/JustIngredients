import App
import SwiftUI

struct SettingsScreen: View {
    let view: SettingsView
    let send: (Event) -> Void

    /// A choice of the settings: `nil` is the account's (made in the bot).
    private enum Choice<T: Hashable>: Hashable {
        case account
        case own(T)
    }

    var body: some View {
        Form {
            Section("Language of measures") {
                Picker("Language of measures", selection: lang) {
                    // The account's choice, shown with what it is now.
                    Text("From my account (\(Text(langLabel(view.lang))))").tag(Choice<Lang>.account)
                    Text("French").tag(Choice<Lang>.own(.fr))
                    Text("English").tag(Choice<Lang>.own(.en))
                }
                .pickerStyle(.inline)
                .labelsHidden()
            }
            Section("Units of a newly opened recipe") {
                Picker("Units of a newly opened recipe", selection: units) {
                    Text("From my account (\(Text(unitLabel(view.units))))").tag(Choice<Units>.account)
                    ForEach(unitLabels, id: \.0) { units, label in
                        Text(label).tag(Choice<Units>.own(units))
                    }
                }
                .pickerStyle(.inline)
                .labelsHidden()
            }
            Section {
                KeepAwakeToggle(on: view.keepAwake, send: send)
            }
            Section {
                if let message = view.message {
                    Text(message)
                        .foregroundStyle(Tokens.Palette.error)
                        .onChange(of: message, initial: true) { _, message in
                            AccessibilityNotification.Announcement(message).post()
                        }
                }
                Button("Sign out") { send(.signOut) }
                Button(role: .destructive) {
                    send(.askDeleteAccount)
                } label: {
                    HStack(spacing: Tokens.Space.s) {
                        Text("Delete my account")
                        if view.deleting { ProgressView() }
                    }
                }
                .disabled(view.deleting)
            }
        }
        .navigationTitle("Settings")
        .alert("Delete the account?", isPresented: confirming) {
            Button("Delete", role: .destructive) { send(.confirmDeleteAccount) }
            Button("Cancel", role: .cancel) { send(.cancelDeleteAccount) }
        } message: {
            Text("Your recipes are deleted from the server, for the bot too. This cannot be undone.")
        }
    }

    private var lang: Binding<Choice<Lang>> {
        Binding(
            get: { view.langFromAccount ? .account : .own(view.lang) },
            set: { choice in
                switch choice {
                case .account: send(.setLang(nil))
                case let .own(lang): send(.setLang(lang))
                }
            }
        )
    }

    private var units: Binding<Choice<Units>> {
        Binding(
            get: { view.unitsFromAccount ? .account : .own(view.units) },
            set: { choice in
                switch choice {
                case .account: send(.setDefaultUnits(nil))
                case let .own(units): send(.setDefaultUnits(units))
                }
            }
        )
    }

    /// Shown while the core asks; each button answers, so the binding's own write does nothing.
    private var confirming: Binding<Bool> {
        Binding(get: { view.confirmingDelete }, set: { _ in })
    }

    private func langLabel(_ lang: Lang) -> LocalizedStringKey {
        lang == .fr ? "French" : "English"
    }
}
