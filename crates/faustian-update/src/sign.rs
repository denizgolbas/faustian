//! Ed25519 keys and signatures over a document's canonical JSON ([`crate::canon`]).
//!
//! A signed document has a top-level member `"sig": {"keyId": "...", "ed25519": "<base64>"}`.
//!
//! Secret key files are JSON: `{"type": "faustian-update-secret-key", "id": "...", "ed25519":
//! "<base64 32-byte seed>", "test": true}`. **Only test keys are made by this repository**:
//! [`SecretKey::generate_test`] marks them, and they are never used outside tests and test
//! feeds. The real root and release keys come from the key ceremony
//! (`crates/faustian-update/ANAHTAR-TORENI.md`), which this code does not run.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::UpdateError;
use crate::canon;

pub const SECRET_KEY_TYPE: &str = "faustian-update-secret-key";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretKeyFile {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub ed25519: String,
    /// True for keys made by tests and test tools. Real keys carry `false`.
    pub test: bool,
}

/// A signing key with its id.
pub struct SecretKey {
    pub id: String,
    pub test: bool,
    key: SigningKey,
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print key material.
        write!(f, "SecretKey({}, test={})", self.id, self.test)
    }
}

impl SecretKey {
    /// A new random **test** key. The id must say so (it must contain `test`).
    pub fn generate_test(id: &str) -> Result<Self, UpdateError> {
        if !id.contains("test") {
            return Err(UpdateError::Other(format!(
                "test key ids must contain \"test\": {id:?}"
            )));
        }
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| UpdateError::Other(format!("random: {e}")))?;
        Ok(Self {
            id: id.into(),
            test: true,
            key: SigningKey::from_bytes(&seed),
        })
    }

    /// A new random key for the key ceremony (`ANAHTAR-TORENI.md`), run by the owner on an
    /// offline machine. Never called by tests or CI. Ids containing `test` are refused, so a
    /// ceremony key and a test key cannot be confused.
    pub fn generate_for_ceremony(id: &str) -> Result<Self, UpdateError> {
        if id.contains("test") || id.is_empty() {
            return Err(UpdateError::Other(format!(
                "ceremony key ids may not contain \"test\": {id:?}"
            )));
        }
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| UpdateError::Other(format!("random: {e}")))?;
        Ok(Self {
            id: id.into(),
            test: false,
            key: SigningKey::from_bytes(&seed),
        })
    }

    /// A deterministic **test** key from a seed, for reproducible fixtures.
    pub fn test_from_seed(id: &str, seed: [u8; 32]) -> Self {
        Self {
            id: id.into(),
            test: true,
            key: SigningKey::from_bytes(&seed),
        }
    }

    pub fn from_file(f: &SecretKeyFile) -> Result<Self, UpdateError> {
        if f.kind != SECRET_KEY_TYPE {
            return Err(UpdateError::Other(format!(
                "not a secret key file: {}",
                f.kind
            )));
        }
        let seed: [u8; 32] = B64
            .decode(f.ed25519.trim())
            .ok()
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| UpdateError::Other("secret key must be 32 bytes of base64".into()))?;
        Ok(Self {
            id: f.id.clone(),
            test: f.test,
            key: SigningKey::from_bytes(&seed),
        })
    }

    pub fn to_file(&self) -> SecretKeyFile {
        SecretKeyFile {
            kind: SECRET_KEY_TYPE.into(),
            id: self.id.clone(),
            ed25519: B64.encode(self.key.to_bytes()),
            test: self.test,
        }
    }

    pub fn public(&self) -> PublicKey {
        PublicKey {
            id: self.id.clone(),
            key: self.key.verifying_key(),
        }
    }

    /// Set `doc.sig` to this key's signature over the canonical JSON of the rest of `doc`.
    pub fn sign_doc(&self, doc: &mut Value) -> Result<(), UpdateError> {
        let bytes = canon::signed_bytes(doc).map_err(UpdateError::BadFeed)?;
        let sig = self.key.sign(&bytes);
        let Value::Object(m) = doc else {
            return Err(UpdateError::BadFeed("not an object".into()));
        };
        m.insert(
            "sig".into(),
            json!({ "keyId": self.id, "ed25519": B64.encode(sig.to_bytes()) }),
        );
        Ok(())
    }
}

/// A verifying key with its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    pub id: String,
    pub key: VerifyingKey,
}

impl PublicKey {
    pub fn from_b64(id: &str, b64: &str) -> Result<Self, UpdateError> {
        let bad = || UpdateError::BadSignature(format!("key {id}: not a valid Ed25519 public key"));
        let raw: [u8; 32] = B64
            .decode(b64.trim())
            .ok()
            .and_then(|b| b.try_into().ok())
            .ok_or_else(bad)?;
        Ok(Self {
            id: id.into(),
            key: VerifyingKey::from_bytes(&raw).map_err(|_| bad())?,
        })
    }

    pub fn to_b64(&self) -> String {
        B64.encode(self.key.to_bytes())
    }
}

/// The `sig` member of a signed document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sig {
    pub key_id: String,
    pub ed25519: String,
}

/// Read `doc.sig` (without checking it).
pub fn sig_of(doc: &Value) -> Result<Sig, UpdateError> {
    let s = doc
        .get("sig")
        .ok_or_else(|| UpdateError::BadSignature("the document is not signed".into()))?;
    serde_json::from_value(s.clone())
        .map_err(|e| UpdateError::BadSignature(format!("malformed sig: {e}")))
}

/// Check `doc.sig` against `key`. The key ids must match and the signature must verify
/// (`verify_strict`: no malleable or small-order forms).
pub fn verify_doc(doc: &Value, key: &PublicKey) -> Result<(), UpdateError> {
    let sig = sig_of(doc)?;
    if sig.key_id != key.id {
        return Err(UpdateError::BadSignature(format!(
            "signed by {:?}, expected {:?}",
            sig.key_id, key.id
        )));
    }
    let raw: [u8; 64] = B64
        .decode(sig.ed25519.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| UpdateError::BadSignature("signature must be 64 bytes of base64".into()))?;
    let bytes = canon::signed_bytes(doc).map_err(UpdateError::BadFeed)?;
    key.key
        .verify_strict(&bytes, &Signature::from_bytes(&raw))
        .map_err(|_| UpdateError::BadSignature(format!("signature by {} does not verify", key.id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify() {
        let k = SecretKey::generate_test("rel-test").unwrap();
        let mut d = json!({"v": 1, "b": [1, 2]});
        k.sign_doc(&mut d).unwrap();
        verify_doc(&d, &k.public()).unwrap();
        // Member order and white space do not matter; content does.
        let text = serde_json::to_string_pretty(&d).unwrap();
        let back = canon::parse_strict(text.as_bytes()).unwrap();
        verify_doc(&back, &k.public()).unwrap();
        let mut t = d.clone();
        t["b"][1] = json!(3);
        assert!(matches!(
            verify_doc(&t, &k.public()),
            Err(UpdateError::BadSignature(_))
        ));
    }

    #[test]
    fn other_key_with_the_same_id_fails() {
        let a = SecretKey::generate_test("rel-test").unwrap();
        let b = SecretKey::generate_test("rel-test").unwrap();
        let mut d = json!({"v": 1});
        a.sign_doc(&mut d).unwrap();
        assert!(verify_doc(&d, &b.public()).is_err());
    }

    #[test]
    fn real_looking_ids_are_not_made_as_test_keys() {
        assert!(SecretKey::generate_test("rel-2027").is_err());
        // The ceremony path refuses test ids before making anything (it is never run here).
        assert!(SecretKey::generate_for_ceremony("rel-test").is_err());
        assert!(SecretKey::generate_for_ceremony("").is_err());
    }

    #[test]
    fn key_files_round_trip_and_never_print_the_secret() {
        let k = SecretKey::generate_test("root-test").unwrap();
        let f = k.to_file();
        assert!(f.test);
        let back = SecretKey::from_file(&f).unwrap();
        assert_eq!(back.public(), k.public());
        assert!(!format!("{k:?}").contains(&f.ed25519));
    }
}
