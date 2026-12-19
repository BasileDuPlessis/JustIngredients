import App
import SwiftUI

struct SignInScreen: View {
    let view: SignInView
    let send: (Event) -> Void

    var body: some View {
        VStack(spacing: Tokens.Space.m) {
            Text(verbatim: "JustIngredients")
                .font(.largeTitle.bold())
                .accessibilityAddTraits(.isHeader)
            Text("Your recipes, saved with the Telegram bot.")
                .multilineTextAlignment(.center)
            Button {
                send(.signIn)
            } label: {
                HStack(spacing: Tokens.Space.s) {
                    if view.busy { ProgressView() }
                    Text("Sign in with Telegram")
                }
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .disabled(view.busy)
            .padding(.top, Tokens.Space.m)
            if let message = view.message {
                Text(message)
                    .foregroundStyle(Tokens.Palette.error)
                    .multilineTextAlignment(.center)
                    .onChange(of: message, initial: true) { _, message in
                        AccessibilityNotification.Announcement(message).post()
                    }
            }
        }
        .padding(Tokens.Space.l)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
