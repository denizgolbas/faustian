//! The phone link's crypto, Rust side, against v2's golden file `test/remote-vectors.json`
//! (copied to testing/oracle/golden/; the manifest pins v2's hash of it, checked below).
//!
//! What this proves, exactly: the RustCrypto primitives (x25519-dalek, hkdf + sha2,
//! chacha20poly1305), used with the parameters written in this file (empty salt = 32 zero bytes,
//! the nonce layout, the info strings, the frame and pairing-box rules), reproduce every byte v2's
//! hub makes. It tests NO hub code: the Rust hub has no crypto module yet (2mwct1). When it does,
//! these tests must call that module instead of the helpers below; until then they are the
//! specification that module must meet.
//!
//! The Node side is v2's own `remote-crypto.test.js`, which checks the hub's real code
//! (`remote/crypto.js`) against the same file (run in the oracle workflow).

use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use serde_json::Value;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

const INFO_P2H: &[u8] = b"faustian-remote-1 phone->hub";
const INFO_H2P: &[u8] = b"faustian-remote-1 hub->phone";
const INFO_PAIR: &[u8] = b"faustian-remote-1 pair";

fn golden_path() -> std::path::PathBuf {
    faustian_oracle::repo_root().join("testing/oracle/golden/remote-vectors.json")
}

fn vectors() -> Value {
    serde_json::from_str(&std::fs::read_to_string(golden_path()).unwrap()).unwrap()
}

fn hx(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap()).unwrap()
}

fn k32(b: &[u8]) -> [u8; 32] {
    b.try_into().unwrap()
}

/// remote/crypto.js `hkdf`: SHA-256; an empty salt is 32 zero bytes.
fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8], len: usize) -> Vec<u8> {
    let zero = [0u8; 32];
    let salt = if salt.is_empty() { &zero[..] } else { salt };
    let mut out = vec![0; len];
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info, &mut out)
        .unwrap();
    out
}

/// remote/crypto.js `nonceOf`: 12 bytes, the counter as u64 little-endian at offset 4.
fn nonce_of(n: u64) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[4..].copy_from_slice(&n.to_le_bytes());
    out
}

fn seal(key: &[u8], nonce: &[u8; 12], plain: &[u8]) -> Vec<u8> {
    ChaCha20Poly1305::new(Key::from_slice(key))
        .encrypt(Nonce::from_slice(nonce), plain)
        .unwrap()
}

fn open(key: &[u8], nonce: &[u8; 12], sealed: &[u8]) -> Option<Vec<u8>> {
    ChaCha20Poly1305::new(Key::from_slice(key))
        .decrypt(Nonce::from_slice(nonce), sealed)
        .ok()
}

fn b64url(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

#[test]
fn golden_copy_is_v2s_file() {
    let m = faustian_oracle::manifest::Manifest::load(
        &faustian_oracle::repo_root().join("testing/oracle/manifest.json"),
    )
    .unwrap();
    let pinned = m
        .files
        .iter()
        .find(|e| e.path == "test/remote-vectors.json")
        .expect("manifest pins test/remote-vectors.json");
    assert_eq!(
        faustian_oracle::manifest::hash_file(&golden_path()).unwrap(),
        pinned.sha256,
        "testing/oracle/golden/remote-vectors.json differs from v2's at the pinned commit"
    );
}

#[test]
fn x25519_keys_and_shared_secret() {
    let v = vectors();
    let x = &v["x25519"];
    let hub = StaticSecret::from(k32(&hx(&x["hubPriv"])));
    let phone = StaticSecret::from(k32(&hx(&x["phonePriv"])));
    assert_eq!(PublicKey::from(&hub).as_bytes().to_vec(), hx(&x["hubPub"]));
    assert_eq!(
        PublicKey::from(&phone).as_bytes().to_vec(),
        hx(&x["phonePub"])
    );
    let phone_pub = PublicKey::from(k32(&hx(&x["phonePub"])));
    let hub_pub = PublicKey::from(k32(&hx(&x["hubPub"])));
    assert_eq!(
        hub.diffie_hellman(&phone_pub).as_bytes().to_vec(),
        hx(&x["shared"])
    );
    assert_eq!(
        phone.diffie_hellman(&hub_pub).as_bytes().to_vec(),
        hx(&x["shared"])
    );
}

#[test]
fn hkdf_vectors() {
    let v = vectors();
    let cases = v["hkdf"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for c in cases {
        let len = c["length"].as_u64().unwrap() as usize;
        assert_eq!(
            hkdf(&hx(&c["ikm"]), &hx(&c["salt"]), &hx(&c["info"]), len),
            hx(&c["okm"])
        );
    }
}

#[test]
fn aead_vectors_seal_and_open() {
    let v = vectors();
    let cases = v["aead"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for (c, n) in cases.iter().zip([0u64, 1, 64, 300]) {
        let nonce = nonce_of(n);
        assert_eq!(hx(&c["nonce"]), nonce.to_vec(), "nonceOf({n})");
        let sealed = seal(&hx(&c["key"]), &nonce, &hx(&c["plain"]));
        assert_eq!(sealed, hx(&c["sealed"]));
        assert_eq!(open(&hx(&c["key"]), &nonce, &sealed), Some(hx(&c["plain"])));
        let mut bad = sealed.clone();
        bad[0] ^= 1;
        assert_eq!(open(&hx(&c["key"]), &nonce, &bad), None, "tampered frame");
    }
}

#[test]
fn session_keys_pairing_and_hub_frames() {
    let v = vectors();
    let shared = hx(&v["x25519"]["shared"]);
    let s = &v["session"];
    let salt = [hx(&s["phoneNonce"]), hx(&s["hubNonce"])].concat();
    let hub_to_phone = hkdf(&shared, &salt, INFO_H2P, 32);
    assert_eq!(hub_to_phone, hx(&s["hubToPhone"]));
    assert_eq!(hkdf(&shared, &salt, INFO_P2H, 32), hx(&s["phoneToHub"]));

    let p = &v["pairing"];
    let pair_key = hkdf(&shared, &hx(&s["phoneNonce"]), INFO_PAIR, 32);
    assert_eq!(pair_key, hx(&p["key"]));
    let body = p["body"].as_str().unwrap().as_bytes();
    assert_eq!(seal(&pair_key, &[0; 12], body), hx(&p["box"]));

    // The hub's channel: frame c is sealed with the hub→phone key and nonceOf(c).
    for (i, f) in v["hubFrames"].as_array().unwrap().iter().enumerate() {
        let c = f["frame"]["c"].as_u64().unwrap();
        assert_eq!(c, i as u64, "frames count up from 0");
        let d = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(f["frame"]["d"].as_str().unwrap())
            .unwrap();
        let plain = open(&hub_to_phone, &nonce_of(c), &d).expect("frame opens");
        let parsed: Value = serde_json::from_slice(&plain).unwrap();
        assert_eq!(parsed, f["obj"]);
        assert_eq!(seal(&hub_to_phone, &nonce_of(c), &plain), d);
    }
}

#[test]
fn compare_code_and_fingerprint() {
    let v = vectors();
    let hub_pub = hx(&v["x25519"]["hubPub"]);
    let phone_pub = hx(&v["x25519"]["phonePub"]);
    let h = Sha256::digest([hub_pub.as_slice(), phone_pub.as_slice()].concat());
    let n = ((u32::from(h[0]) << 16) | (u32::from(h[1]) << 8) | u32::from(h[2])) % 1_000_000;
    assert_eq!(format!("{n:06}"), v["compareCode"].as_str().unwrap());
    let fp = Sha256::digest(&hub_pub);
    assert_eq!(b64url(&fp[..16]), v["fingerprintB64"].as_str().unwrap());
}
