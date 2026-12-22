// The generated types are plain values that do not say Sendable (never edited by hand).
@preconcurrency import App
import Foundation
import Network
import Observation
import OSLog
import Shared

let log = Logger(subsystem: "com.justingredients.app", category: "shell")

/// The shell's half of the bridge (plan §7). It owns the Rust core, draws nothing and decides
/// nothing: it hands events over, publishes the view, and runs the effects that belong to the
/// system (SecureStore, Browser, KeepAwake). Http, Cache and Random run in Rust.
///
/// Effect batches may arrive on any thread, inside `update` too: they are always posted to the
/// main queue, never handled inline, so the core is never re-entered.
@MainActor
@Observable
final class Core {
    /// A sign-in page to open; answered once, by `browserBack`.
    struct BrowserRequest: Equatable {
        let id: UInt32
        let url: URL
        let callback: URL
    }

    private(set) var view: ViewModel
    private(set) var browser: BrowserRequest?
    private(set) var keepAwake = false

    @ObservationIgnored private var ffi: CoreFfi!
    @ObservationIgnored private let secureStore: SecureStore
    // One queue, so the session's reads and writes keep the order the core asked for.
    @ObservationIgnored private let storage = DispatchQueue(label: "com.justingredients.app.storage")
    // Each usable network (the first one at start too) is told to the core, which reloads only
    // what was offline.
    @ObservationIgnored private let network = NWPathMonitor()

    init(dataDir: String, secureStore: SecureStore, server: String, locale: String) {
        self.secureStore = secureStore
        view = Core.empty
        ffi = CoreFfi(shell: ShellBridge(core: self), dataDir: dataDir)
        readView()
        send(.start(StartConfig(server: server, platform: .ios, locale: locale)))
        network.pathUpdateHandler = { [weak self] path in
            guard path.status == .satisfied else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.send(.online) }
            }
        }
        network.start(queue: DispatchQueue(label: "com.justingredients.app.network"))
    }

    /// Hands an event over. The view is read back at once (not only on the next Render):
    /// SwiftUI bindings (an alert, a pushed screen) must not see the state they just left.
    func send(_ event: Event) {
        guard let bytes = try? event.bincodeSerialize() else {
            log.error("unencodable event")
            return
        }
        if !ffi.update(data: Data(bytes)) { log.error("the core refused an event") }
        readView()
    }

    /// A pull on the list: refreshes, and returns once the core says it is loaded (15 s at most),
    /// so that the pull's spinner stays until then.
    func refresh() async {
        send(.refresh)
        for _ in 0..<150 where view.list.loading {
            try? await Task.sleep(for: .milliseconds(100))
        }
    }

    /// A pull on the recipe on top: asks it again, and returns once answered (15 s at most).
    func refreshRecipe() async {
        send(.refreshRecipe)
        for _ in 0..<150 where view.recipes.last?.refreshing == true {
            try? await Task.sleep(for: .milliseconds(100))
        }
    }

    /// The sign-in came back: its callback, or the sheet was closed, or it failed.
    func browserBack(_ output: BrowserOutput) {
        guard let request = browser else { return }
        browser = nil
        resolve(request.id, output)
    }

    /// A Universal Link opened the app: the callback, if a sign-in waits for it.
    func callback(_ url: URL) {
        guard let request = browser else { return }
        if url.absoluteString.hasPrefix(request.callback.absoluteString) {
            browserBack(.callback(url.absoluteString))
        }
    }

    private func resolve<T: BincodeSerializable>(_ id: UInt32, _ output: T) {
        guard let bytes = try? output.bincodeSerialize() else {
            log.error("unencodable effect output")
            return
        }
        if !ffi.resolve(effectId: id, data: Data(bytes)) { log.error("the core refused an effect's output") }
        readView()
    }

    fileprivate func handle(_ bytes: Data) {
        guard let requests = try? Requests.bincodeDeserialize(input: [UInt8](bytes)) else {
            log.error("undecodable effects")
            return
        }
        for request in requests.value {
            switch request.effect {
            case .render:
                readView()
            case let .secureStore(operation):
                let store = secureStore
                let id = request.id
                storage.async {
                    let output = store.run(operation)
                    DispatchQueue.main.async { self.resolve(id, output) }
                }
            case let .browser(operation):
                // A new sign-in replaces one left waiting (it is answered as cancelled).
                if let waiting = browser { resolve(waiting.id, BrowserOutput.cancelled) }
                guard let url = URL(string: operation.url), let callback = URL(string: operation.callback) else {
                    browser = nil
                    resolve(request.id, BrowserOutput.failed)
                    continue
                }
                browser = BrowserRequest(id: request.id, url: url, callback: callback)
            case let .keepAwake(operation):
                keepAwake = operation.on
            case .http, .cache, .random:
                // Routed to Rust by crates/shared/src/router.rs; the generated type still lists them.
                log.fault("a Rust-side effect reached the shell")
            }
        }
    }

    private func readView() {
        guard let next = try? ViewModel.bincodeDeserialize(input: [UInt8](ffi.view())) else {
            log.error("undecodable view")
            return
        }
        if next != view { view = next }
    }

    private static let empty = ViewModel(
        screen: .starting,
        signIn: SignInView(busy: false, message: nil),
        list: ListView(query: "", items: [], loading: false, banner: nil, empty: nil),
        recipes: [],
        settings: SettingsView(
            lang: .fr, langFromAccount: true, units: .french, unitsFromAccount: true,
            keepAwake: false, confirmingDelete: false, deleting: false, message: nil
        )
    )
}

/// What the Rust core calls back, on any thread. Holds the core weakly (the core holds the FFI
/// object, which holds this) and posts every batch to the main queue.
private final class ShellBridge: CruxShell, @unchecked Sendable {
    weak var core: Core?

    init(core: Core) { self.core = core }

    func processEffects(bytes: Data) {
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated { self?.core?.handle(bytes) }
        }
    }
}

/// The generated types that the shell sends back to the core.
protocol BincodeSerializable {
    func bincodeSerialize() throws -> [UInt8]
}

extension BrowserOutput: BincodeSerializable {}
extension SecureStoreOutput: BincodeSerializable {}
