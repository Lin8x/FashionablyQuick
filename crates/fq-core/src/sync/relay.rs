//! What devices and the relay server agree on for authentication.
//!
//! A device proves it holds its key by signing a one-time server challenge: hybrid signature,
//! context `relay-auth`, message `fashionablyquick relay auth v1|<nonce>`.

/// The signature context for relay sign-in.
pub const AUTH_CONTEXT: &str = "relay-auth";

/// The message a device signs for a challenge nonce.
pub fn auth_message(nonce: &str) -> Vec<u8> {
    format!("fashionablyquick relay auth v1|{nonce}").into_bytes()
}
