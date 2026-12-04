//! "Unlock with Windows Hello / Touch ID" on desktop.
//!
//! When it's on, the app asks the system to verify the person (Windows Hello: face, fingerprint or
//! PIN; macOS: Touch ID or the login password) before it reads the master key from the OS
//! keystore. This is a check by the app, not a key bound to the check: the keystores these apps
//! use (Credential Manager, Keychain through `keyring`) don't tie items to a biometric. Someone who
//! can run code as this user can still read the keystore item; a passphrase lock is the stronger
//! choice there. Android's lock is bound to the key (see android.rs). Linux has no standard
//! system check, so it offers the passphrase lock only.

use std::path::Path;

const MARKER: &str = "system-unlock";

/// Whether unlocking asks the system first.
pub fn required(dir: &Path) -> bool {
    dir.join(MARKER).exists()
}

/// Turns the check on or off.
pub fn set_required(dir: &Path, on: bool) {
    if on {
        let _ = std::fs::write(dir.join(MARKER), b"1");
    } else {
        let _ = std::fs::remove_file(dir.join(MARKER));
    }
}

/// Whether this computer offers a system check.
pub fn available() -> bool {
    imp::available()
}

/// Asks the system to verify the person. `Err("unlock-cancelled ...")` when they don't.
pub fn verify(reason: &str) -> Result<(), String> {
    imp::verify(reason)
}

#[cfg(windows)]
mod imp {
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::core::HSTRING;

    pub fn available() -> bool {
        UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|op| op.join())
            .is_ok_and(|a| a == UserConsentVerifierAvailability::Available)
    }

    pub fn verify(reason: &str) -> Result<(), String> {
        let result = UserConsentVerifier::RequestVerificationAsync(&HSTRING::from(reason))
            .and_then(|op| op.join())
            .map_err(|e| format!("unlock-cancelled: {e}"))?;
        if result == UserConsentVerificationResult::Verified {
            Ok(())
        } else {
            Err(format!("unlock-cancelled: {result:?}"))
        }
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // Objective-C calls; each is documented as safe to call with these arguments.
mod imp {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    use std::sync::mpsc;

    pub fn available() -> bool {
        // SAFETY: a fresh context, a valid policy constant.
        unsafe { LAContext::new().canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication) }
            .is_ok()
    }

    pub fn verify(reason: &str) -> Result<(), String> {
        let (tx, rx) = mpsc::channel::<bool>();
        let reply = RcBlock::new(move |ok: Bool, _err: *mut NSError| {
            let _ = tx.send(ok.as_bool());
        });
        let context = unsafe { LAContext::new() };
        // SAFETY: the reply block is Send-safe (it only sends a bool on a channel) and the reason
        // string lives for the call.
        unsafe {
            context.evaluatePolicy_localizedReason_reply(
                LAPolicy::DeviceOwnerAuthentication,
                &NSString::from_str(reason),
                &reply,
            )
        };
        match rx.recv_timeout(std::time::Duration::from_secs(300)) {
            Ok(true) => Ok(()),
            _ => Err("unlock-cancelled".into()),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    pub fn available() -> bool {
        false
    }
    pub fn verify(_: &str) -> Result<(), String> {
        Err("unlock-cancelled: this system has no fingerprint or face check the app can use".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_turns_the_check_on_and_off() {
        let d = tempfile::tempdir().unwrap();
        assert!(!required(d.path()));
        set_required(d.path(), true);
        assert!(required(d.path()));
        set_required(d.path(), false);
        assert!(!required(d.path()));
    }
}
