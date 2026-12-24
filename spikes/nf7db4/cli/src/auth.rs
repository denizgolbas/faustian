//! The local identity cookie (plan/11 §6.1): `<home>/.faustian/remote/local.cookie` holds 32 random
//! bytes. The hub's `welcome` carries a `nonce`; the client answers `auth{mac}` with
//! `mac = hex(HMAC-SHA256(cookie, nonce || client.name))`. The nonce is a 64-character lowercase hex
//! string, so the concatenation is unambiguous.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::path::Path;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn mac(cookie: &[u8], nonce: &str, client_name: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(cookie).expect("HMAC takes any key length");
    m.update(nonce.as_bytes());
    m.update(client_name.as_bytes());
    hex(&m.finalize().into_bytes())
}

pub fn cookie_path(home: &Path) -> std::path::PathBuf {
    home.join(".faustian").join("remote").join("local.cookie")
}

pub fn read_cookie(home: &Path) -> Option<Vec<u8>> {
    // Test hook (`test-hooks` builds only): another cookie file than the home's own, to play a client
    // with the wrong cookie.
    let path = crate::hooks::var("FAUSTIAN_TEST_COOKIE_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| cookie_path(home));
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        None
    } else {
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_matches_the_node_reference() {
        // Computed with Node: createHmac('sha256', Buffer.alloc(32, 7)).update('ab'.repeat(32) + 'faustian-cli').digest('hex')
        let cookie = [7u8; 32];
        let nonce = "ab".repeat(32);
        assert_eq!(
            mac(&cookie, &nonce, "faustian-cli"),
            "5aa156b0bd3b8ed028c48b56172b24a45c19906019efcd386d60f771987cadab"
        );
    }

    #[test]
    fn a_different_name_gives_a_different_mac() {
        let cookie = [1u8; 32];
        assert_ne!(mac(&cookie, "n", "a"), mac(&cookie, "n", "b"));
    }
}
