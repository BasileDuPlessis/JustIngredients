import App
import Foundation
import Security

/// The `SecureStore` effect: the session (two tokens) as one Keychain item, readable after the
/// first unlock, on this device only (never in a backup restored elsewhere, never in iCloud
/// Keychain). Blocking: run off the main queue.
///
/// An item that no longer decodes is deleted and read as no session: the person signs in again.
final class SecureStore: @unchecked Sendable {
    private let service = "com.justingredients.app.session"
    private let account = "session"

    func run(_ operation: SecureStoreOperation) -> SecureStoreOutput {
        switch operation {
        case .load:
            return load()
        case let .save(session):
            guard let bytes = try? session.bincodeSerialize() else { return .failed }
            return save(Data(bytes)) ? .done : .failed
        case .delete:
            return delete() ? .done : .failed
        }
    }

    private var query: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: account]
    }

    /// Kept in `UserDefaults`, which an uninstall wipes, unlike the Keychain.
    private let installedKey = "secureStore.installed"

    private func load() -> SecureStoreOutput {
        // First launch after an install: a Keychain item left by an earlier install (perhaps
        // another person's, on a handed-down phone) is dropped, not signed in with
        let defaults = UserDefaults.standard
        if !defaults.bool(forKey: installedKey) {
            guard delete() else { return .failed }
            defaults.set(true, forKey: installedKey)
            return .loaded(nil)
        }
        var search = query
        search[kSecReturnData] = true
        search[kSecMatchLimit] = kSecMatchLimitOne
        var item: CFTypeRef?
        let status = SecItemCopyMatching(search as CFDictionary, &item)
        if status == errSecItemNotFound { return .loaded(nil) }
        guard status == errSecSuccess, let data = item as? Data else {
            log.error("secure store load failed: \(status)")
            return .failed
        }
        guard let session = try? Session.bincodeDeserialize(input: [UInt8](data)) else {
            log.warning("saved session unreadable, dropped")
            _ = delete()
            return .loaded(nil)
        }
        return .loaded(session)
    }

    private func save(_ data: Data) -> Bool {
        let attributes: [CFString: Any] = [
            kSecValueData: data,
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        var status = SecItemUpdate(query as CFDictionary, attributes as CFDictionary)
        if status == errSecItemNotFound {
            status = SecItemAdd(query.merging(attributes) { $1 } as CFDictionary, nil)
        }
        if status != errSecSuccess { log.error("secure store save failed: \(status)") }
        return status == errSecSuccess
    }

    private func delete() -> Bool {
        let status = SecItemDelete(query as CFDictionary)
        if status != errSecSuccess && status != errSecItemNotFound {
            log.error("secure store delete failed: \(status)")
            return false
        }
        return true
    }
}
