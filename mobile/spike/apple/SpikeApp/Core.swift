import App
import Foundation
import os
import Shared

/// Receives effect batches from Rust, on any thread, and queues them in order.
private final class ShellCallback: CruxShell, @unchecked Sendable {
    let continuation: AsyncStream<Data>.Continuation
    init(_ continuation: AsyncStream<Data>.Continuation) { self.continuation = continuation }
    func processEffects(bytes: Data) { continuation.yield(bytes) }
}

@MainActor
final class Core: ObservableObject {
    @Published private(set) var view = ViewModel(
        screenOpen: false, loading: false, banner: nil, source: "", items: [], staleIgnored: 0)

    private let ffi: CoreFfi
    private let log = Logger(subsystem: "com.justingredients.spike", category: "shell")

    init() {
        let (stream, continuation) = AsyncStream<Data>.makeStream()
        ffi = CoreFfi(shell: ShellCallback(continuation), dbPath: Core.dbPath())
        refreshView()
        // One task on the main actor reads the batches: in order, never inside `update`.
        Task { [weak self] in
            for await bytes in stream { self?.handle(bytes) }
        }
    }

    func send(_ event: Event) {
        guard let bytes = try? event.bincodeSerialize() else { return }
        if !ffi.update(data: Data(bytes)) { log.error("core refused the event") }
    }

    func panicUnguarded() { ffi.panicUnguarded() }

    private func handle(_ bytes: Data) {
        guard let requests = try? Requests.bincodeDeserialize(input: [UInt8](bytes)) else {
            log.error("undecodable effects")
            return
        }
        for request in requests.value {
            switch request.effect {
            case .render: refreshView()
            // Routed to Rust; the generated enum still lists them (crux #623).
            case .http, .cache: log.fault("Rust-side effect reached the shell")
            }
        }
    }

    private func refreshView() {
        if let next = try? ViewModel.bincodeDeserialize(input: [UInt8](ffi.view())) { view = next }
    }

    private static func dbPath() -> String {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first ?? FileManager.default.temporaryDirectory
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("cache.sqlite").path
    }
}
