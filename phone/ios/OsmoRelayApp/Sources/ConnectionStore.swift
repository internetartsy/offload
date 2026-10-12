import Foundation
import OsmoRelayUploader
import Security

/// The paired computer. The address lives in UserDefaults; the token, which
/// is the whole access control, lives in the Keychain and is never logged.
@MainActor
final class ConnectionStore: ObservableObject {
    @Published private(set) var link: ConnectionLink?

    private let defaults: UserDefaults
    private let keychainAccount = "receiver-token"

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if
            let base = defaults.string(forKey: "receiver.url").flatMap(URL.init(string:)),
            let token = Keychain.read(account: keychainAccount)
        {
            link = ConnectionLink(baseURL: base, token: token, fingerprint: defaults.string(forKey: "receiver.fp"))
        }
    }

    func save(_ newLink: ConnectionLink) {
        defaults.set(newLink.baseURL.absoluteString, forKey: "receiver.url")
        defaults.set(newLink.fingerprint, forKey: "receiver.fp")
        Keychain.write(newLink.token, account: keychainAccount)
        link = newLink
    }

    func forget() {
        defaults.removeObject(forKey: "receiver.url")
        defaults.removeObject(forKey: "receiver.fp")
        Keychain.delete(account: keychainAccount)
        link = nil
    }
}

enum Keychain {
    private static let service = "dev.osmorelay.uploader"

    static func write(_ value: String, account: String) {
        delete(account: account)
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            kSecValueData as String: Data(value.utf8),
        ]
        SecItemAdd(query as CFDictionary, nil)
    }

    static func read(account: String) -> String? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    static func delete(account: String) {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
        SecItemDelete(query as CFDictionary)
    }
}
