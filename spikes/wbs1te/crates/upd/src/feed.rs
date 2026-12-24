//! The signed feed: `feed.json` plus a detached Ed25519 signature over its exact bytes.
//!
//! The spike has one pinned root key. The real chain (root key → release key, `keys.json`,
//! expiry and revocation) is REL-1.4.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::UpdateError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Feed {
    pub version: String,
    pub generated: String,
    pub artifact: Artifact,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Artifact {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// A new key pair as (secret, public), both hex.
pub fn keygen() -> (String, String) {
    let secret: [u8; 32] = rand::random();
    let key = SigningKey::from_bytes(&secret);
    (hex::encode(secret), hex::encode(key.verifying_key().to_bytes()))
}

/// Sign the feed's bytes. Returns the base64 signature.
pub fn sign(feed_bytes: &[u8], secret_hex: &str) -> Result<String, UpdateError> {
    let secret: [u8; 32] = hex::decode(secret_hex.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| UpdateError::Other("secret key must be 32 bytes of hex".into()))?;
    Ok(B64.encode(SigningKey::from_bytes(&secret).sign(feed_bytes).to_bytes()))
}

/// Verify the signature first, and only then parse the feed. Never falls back to unsigned.
pub fn verify(feed_bytes: &[u8], sig_b64: &str, pubkey_hex: &str) -> Result<Feed, UpdateError> {
    let bad = |d: &str| UpdateError::BadSignature(d.to_string());
    let key: [u8; 32] = hex::decode(pubkey_hex.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| bad("public key must be 32 bytes of hex"))?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| bad("public key is not a valid point"))?;
    let sig: [u8; 64] = B64
        .decode(sig_b64.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| bad("signature must be 64 bytes of base64"))?;
    key.verify_strict(feed_bytes, &Signature::from_bytes(&sig))
        .map_err(|_| bad("signature does not match the feed"))?;
    serde_json::from_slice(feed_bytes).map_err(|e| UpdateError::Other(format!("feed parse: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_bytes() -> Vec<u8> {
        serde_json::to_vec(&Feed {
            version: "3.0.1".into(),
            generated: "2026-12-24T00:00:00Z".into(),
            artifact: Artifact {
                url: "https://example.invalid/a.zip".into(),
                size: 10,
                sha256: "00".repeat(32),
            },
        })
        .unwrap()
    }

    #[test]
    fn good_signature_is_accepted() {
        let (sk, pk) = keygen();
        let f = feed_bytes();
        let sig = sign(&f, &sk).unwrap();
        assert_eq!(verify(&f, &sig, &pk).unwrap().version, "3.0.1");
    }

    #[test]
    fn tampered_feed_is_refused() {
        let (sk, pk) = keygen();
        let f = feed_bytes();
        let sig = sign(&f, &sk).unwrap();
        let tampered = String::from_utf8(f).unwrap().replace("a.zip", "b.zip").into_bytes();
        assert!(matches!(
            verify(&tampered, &sig, &pk),
            Err(UpdateError::BadSignature(_))
        ));
    }

    #[test]
    fn other_key_is_refused() {
        let (sk, _) = keygen();
        let (_, other_pk) = keygen();
        let f = feed_bytes();
        let sig = sign(&f, &sk).unwrap();
        assert!(matches!(verify(&f, &sig, &other_pk), Err(UpdateError::BadSignature(_))));
    }

    #[test]
    fn garbage_signature_is_refused() {
        let (_, pk) = keygen();
        for sig in ["", "not base64!", &B64.encode([0u8; 64]), &B64.encode([1u8; 10])] {
            assert!(
                matches!(verify(&feed_bytes(), sig, &pk), Err(UpdateError::BadSignature(_))),
                "{sig}"
            );
        }
    }
}
