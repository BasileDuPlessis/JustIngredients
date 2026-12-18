import App
import SwiftUI

struct SignInScreen: View {
    let view: SignInView
    let send: (Event) -> Void

    var body: some View {
        VStack(spacing: 16) {
            Text(verbatim: "JustIngredients")
                .font(.largeTitle.bold())
                .accessibilityAddTraits(.isHeader)
            Text("Your recipes, saved with the Telegram bot.")
                .multilineTextAlignment(.center)
            Button {
                send(.signIn)
            } label: {
                HStack(spacing: 8) {
                    if view.busy { ProgressView() }
                    Text("Sign in with Telegram")
                }
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .disabled(view.busy)
            .padding(.top, 16)
            if let message = view.message {
                Text(message)
                    .foregroundStyle(.red)
                    .multilineTextAlignment(.center)
                    .onChange(of: message, initial: true) { _, message in
                        AccessibilityNotification.Announcement(message).post()
                    }
            }
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
