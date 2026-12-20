import Foundation
import KovaCore
import Security

final class KeychainSecrets: SecretStore, @unchecked Sendable {
    private let service = "dev.alessiodam.kova"

    func load(name: String) -> String? {
        var query = item(name)
        query[kSecReturnData] = true
        var found: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess,
              let data = found as? Data
        else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func store(name: String, value: String) -> Bool {
        let content: [CFString: Any] = [
            kSecValueData: Data(value.utf8),
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let updated = SecItemUpdate(item(name) as CFDictionary, content as CFDictionary)
        guard updated == errSecItemNotFound else { return updated == errSecSuccess }
        let added = item(name).merging(content) { _, new in new }
        return SecItemAdd(added as CFDictionary, nil) == errSecSuccess
    }

    func delete(name: String) { SecItemDelete(item(name) as CFDictionary) }

    private func item(_ name: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: name]
    }
}
