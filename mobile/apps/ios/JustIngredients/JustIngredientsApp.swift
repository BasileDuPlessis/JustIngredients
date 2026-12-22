import AuthenticationServices
import SwiftUI
import UIKit

/// One core per process (plan §7): created here, it lives as long as the process. Runs what
/// needs the system: the sign-in sheet (ASWebAuthenticationSession, back through the https
/// callback /app/callback), keeping the screen on, and Resume when back in the foreground.
@main
struct JustIngredientsApp: SwiftUI.App {
    @State private var core = Core(
        dataDir: JustIngredientsApp.dataDir(),
        secureStore: SecureStore(),
        server: Bundle.main.object(forInfoDictionaryKey: "JIServer") as? String ?? "",
        // The language iOS picked for the labels (en or fr), not the phone's first one: the core's
        // texts match them. iOS ends the app when the language changes: no SetLocale needed.
        locale: Bundle.main.preferredLocalizations.first ?? "en"
    )
    @Environment(\.scenePhase) private var scenePhase
    @State private var wasInBackground = false

    var body: some Scene {
        WindowGroup {
            RootView(view: core.view, send: core.send, refresh: core.refresh, refreshRecipe: core.refreshRecipe)
                .background(SignInSheet(core: core))
                .onOpenURL(perform: core.callback)
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                    if let url = activity.webpageURL { core.callback(url) }
                }
                .onChange(of: core.keepAwake, initial: true) { _, on in
                    UIApplication.shared.isIdleTimerDisabled = on
                }
        }
        .onChange(of: scenePhase) { _, phase in
            // Back in the foreground: the core refreshes the list. Not at launch (Start does it),
            // nor after the sign-in sheet (the app only went inactive).
            switch phase {
            case .background: wasInBackground = true
            case .active where wasInBackground:
                wasInBackground = false
                core.send(.resume)
            default: break
            }
        }
    }

    /// Application Support/core, excluded from the backup: the cache only (the session is in
    /// the Keychain). Empty if it cannot be made: the core keeps its cache in memory.
    private static func dataDir() -> String {
        do {
            var dir = try FileManager.default
                .url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                .appending(path: "core", directoryHint: .isDirectory)
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            try dir.setResourceValues(values)
            return dir.path(percentEncoded: false)
        } catch {
            log.error("no data directory: \(error.localizedDescription)")
            return ""
        }
    }
}

/// Opens the sign-in page the core asks for and answers once: the callback, cancelled (the
/// sheet was closed) or failed.
private struct SignInSheet: View {
    let core: Core
    @Environment(\.webAuthenticationSession) private var session

    var body: some View {
        Color.clear
            .task(id: core.browser) {
                guard let request = core.browser else { return }
                do {
                    let url = try await session.authenticate(
                        using: request.url,
                        callback: Self.callback(for: request.callback),
                        preferredBrowserSession: Self.browserSession(for: request.callback),
                        additionalHeaderFields: [:]
                    )
                    guard core.browser == request else { return }
                    core.browserBack(.callback(Self.answer(url, for: request.callback)))
                } catch {
                    guard core.browser == request else { return }
                    let cancelled = (error as? ASWebAuthenticationSessionError)?.code == .canceledLogin
                    if !cancelled { log.error("sign-in sheet failed: \(error.localizedDescription)") }
                    core.browserBack(cancelled ? .cancelled : .failed)
                }
            }
    }

    private static func callback(for url: URL) -> ASWebAuthenticationSession.Callback {
        #if DEBUG
        // scripts/fake-server.py is plain http, which no Universal Link can be: it redirects to
        // jidev://callback instead. Only in debug builds, whose core accepts http (dev-http).
        if url.scheme == "http" { return .customScheme("jidev") }
        #endif
        return .https(host: url.host() ?? "", path: url.path())
    }

    /// Shared with Safari, so that a Telegram sign-in already made there is reused (iOS asks
    /// first). The fake server has no cookies worth sharing: no question, nothing kept.
    private static func browserSession(for url: URL) -> WebAuthenticationSession.BrowserSession {
        #if DEBUG
        if url.scheme == "http" { return .ephemeral }
        #endif
        return .shared
    }

    private static func answer(_ url: URL, for callback: URL) -> String {
        #if DEBUG
        if url.scheme == "jidev", let query = url.query() {
            return "\(callback.absoluteString)?\(query)"
        }
        #endif
        return url.absoluteString
    }
}
