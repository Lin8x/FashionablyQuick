// The closet's master key in the iOS Keychain, this device only. With Face ID / Touch ID lock on,
// the Keychain item itself requires the check (SecAccessControl .userPresence), so the key can't
// be read without it. Keys never sync to iCloud Keychain.
import Foundation
import LocalAuthentication
import Security

enum KeyStoreError: LocalizedError {
    case status(OSStatus)
    case cancelled
    var errorDescription: String? {
        switch self {
        case .cancelled: return String(localized: "Unlocking was cancelled.")
        case .status(let s): return SecCopyErrorMessageString(s, nil) as String? ?? "Keychain error \(s)"
        }
    }
}

enum KeyStore {
    static let service = "io.github.lin8x.fashionablyquick"
    static let account = "master-key-v1"
    private static let lockedFlag = "fashionablyquick.biometricLock"

    static var biometricLock: Bool { UserDefaults.standard.bool(forKey: lockedFlag) }

    static var biometricAvailable: Bool {
        LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
    }

    static var hasKey: Bool {
        var query = base()
        query[kSecUseAuthenticationUI as String] = kSecUseAuthenticationUIFail
        let s = SecItemCopyMatching(query as CFDictionary, nil)
        return s == errSecSuccess || s == errSecInteractionNotAllowed
    }

    private static func base() -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service,
         kSecAttrAccount as String: account]
    }

    /// Saves the key (replacing any), optionally behind Face ID / Touch ID / passcode.
    static func save(_ key: Data, biometric: Bool) throws {
        SecItemDelete(base() as CFDictionary)
        var item = base()
        item[kSecValueData as String] = key
        item[kSecAttrSynchronizable as String] = false
        if biometric {
            var error: Unmanaged<CFError>?
            guard let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .userPresence, &error) else {
                throw KeyStoreError.status(errSecParam)
            }
            item[kSecAttrAccessControl as String] = access
        } else {
            item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        }
        let s = SecItemAdd(item as CFDictionary, nil)
        guard s == errSecSuccess else { throw KeyStoreError.status(s) }
        UserDefaults.standard.set(biometric, forKey: lockedFlag)
    }

    /// Reads the key; with the lock on, iOS asks for Face ID / Touch ID / passcode first.
    static func load(reason: String) throws -> Data? {
        var query = base()
        query[kSecReturnData as String] = true
        let context = LAContext()
        context.localizedReason = reason
        query[kSecUseAuthenticationContext as String] = context
        var out: AnyObject?
        let s = SecItemCopyMatching(query as CFDictionary, &out)
        switch s {
        case errSecSuccess: return out as? Data
        case errSecItemNotFound: return nil
        case errSecUserCanceled, errSecAuthFailed: throw KeyStoreError.cancelled
        default: throw KeyStoreError.status(s)
        }
    }

    static func delete() {
        SecItemDelete(base() as CFDictionary)
        UserDefaults.standard.removeObject(forKey: lockedFlag)
    }
}
