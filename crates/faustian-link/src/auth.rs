//! The local cookie and its challenge (CLI-0.5, plan/11 §6.1).
//!
//! The hub writes 32 random bytes to `<root>/remote/local.cookie` (owner-only) at each start, and
//! puts a fresh `nonce` (32 random bytes as 64 lower-case hex characters) in every welcome. A local
//! client answers `auth{mac}` with `mac = hex(HMAC-SHA256(cookie, nonce ‖ client.name))`: the nonce
//! as its 64 ASCII characters, then the client's name in UTF-8, exactly as the Node prototype
//! (`spikes/nf7db4/auth/link-auth.js`) computes it. Both sides are here: [`mac`] for clients,
//! [`verify`] (form check plus a constant-time comparison) and [`new_nonce`] / [`write_cookie`]
//! for a hub, so the Rust hub and the test hubs check it the one way.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::io;
use std::path::{Path, PathBuf};

/// The cookie's length in bytes.
pub const COOKIE_LEN: usize = 32;
/// A MAC's and a nonce's length in hex characters.
pub const HEX_LEN: usize = 64;

/// `<root>/remote/local.cookie`, where `root` is the data root (`~/.faustian` for v2's layout,
/// `~/.faustian-preview` for Preview, or `FAUSTIAN_HOME`).
pub fn cookie_path(root: &Path) -> PathBuf {
    root.join("remote").join("local.cookie")
}

/// Reads the cookie file. A file of another length is refused (it is not a cookie this hub wrote);
/// no more than one byte past a cookie is read, whatever the file holds. (Owner and mode checks on
/// read are CLI-1.23's.)
pub fn read_cookie(path: &Path) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::with_capacity(COOKIE_LEN + 1);
    std::fs::File::open(path)?
        .take(COOKIE_LEN as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() != COOKIE_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "{} has {}{} bytes, a cookie has {COOKIE_LEN}",
                path.display(),
                if bytes.len() > COOKIE_LEN {
                    "more than "
                } else {
                    ""
                },
                bytes.len().min(COOKIE_LEN)
            ),
        ));
    }
    Ok(bytes)
}

fn hmac(cookie: &[u8], nonce: &str, client_name: &str) -> Hmac<Sha256> {
    let mut m =
        <Hmac<Sha256> as KeyInit>::new_from_slice(cookie).expect("HMAC takes a key of any length");
    m.update(nonce.as_bytes());
    m.update(client_name.as_bytes());
    m
}

/// The client's answer: 64 lower-case hex characters.
pub fn mac(cookie: &[u8], nonce: &str, client_name: &str) -> String {
    hex(&hmac(cookie, nonce, client_name).finalize().into_bytes())
}

/// The hub's check: `mac` must be exactly 64 lower-case hex characters (the validators only check
/// the length; review note 3 of PR #152), and is compared in constant time.
pub fn verify(cookie: &[u8], nonce: &str, client_name: &str, mac: &str) -> bool {
    let Some(raw) = unhex_lower(mac) else {
        return false;
    };
    hmac(cookie, nonce, client_name).verify_slice(&raw).is_ok()
}

/// A fresh nonce: 32 random bytes as 64 lower-case hex characters.
pub fn new_nonce() -> io::Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(hex(&b))
}

/// The hub's side at start: a fresh random cookie written owner-only (0600 from its first byte on
/// Unix, in a 0700 folder; on Windows the folder's ACL is the hub's job, CLI-1.23). Returns it.
pub fn write_cookie(path: &Path) -> io::Result<Vec<u8>> {
    let mut cookie = vec![0u8; COOKIE_LEN];
    getrandom::fill(&mut cookie).map_err(|e| io::Error::other(e.to_string()))?;
    if let Some(dir) = path.parent() {
        create_private_dir(dir)?;
    }
    // A random name: a stale temp file (a crash, a reused pid) never blocks the next start.
    let mut tag = [0u8; 8];
    getrandom::fill(&mut tag).map_err(|e| io::Error::other(e.to_string()))?;
    let tmp = path.with_extension(format!("{}.tmp", hex(&tag)));
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        use std::io::Write;
        let mut f = opts.open(&tmp)?;
        f.write_all(&cookie)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(cookie)
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// Lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 15) as usize] as char);
    }
    s
}

/// 64 lower-case hex characters to 32 bytes; anything else is `None`.
fn unhex_lower(s: &str) -> Option<Vec<u8>> {
    if s.len() != HEX_LEN {
        return None;
    }
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    s.as_bytes()
        .chunks(2)
        .map(|p| Some(digit(p[0])? << 4 | digit(p[1])?))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Computed with Node (the hub's language):
    // createHmac('sha256', Buffer.alloc(32, 7)).update('ab'.repeat(32)).update('faustian-cli').digest('hex')
    const NODE: &str = "5aa156b0bd3b8ed028c48b56172b24a45c19906019efcd386d60f771987cadab";

    #[test]
    fn mac_matches_node() {
        assert_eq!(mac(&[7u8; 32], &"ab".repeat(32), "faustian-cli"), NODE);
    }

    #[test]
    fn verify_accepts_only_the_right_mac_in_its_one_form() {
        let cookie = [7u8; 32];
        let nonce = "ab".repeat(32);
        assert!(verify(&cookie, &nonce, "faustian-cli", NODE));
        assert!(
            !verify(&cookie, &nonce, "faustian-mcp", NODE),
            "bound to the client's name"
        );
        assert!(
            !verify(&cookie, &"cd".repeat(32), "faustian-cli", NODE),
            "bound to the nonce"
        );
        assert!(
            !verify(&[8u8; 32], &nonce, "faustian-cli", NODE),
            "bound to the cookie"
        );
        assert!(
            !verify(&cookie, &nonce, "faustian-cli", &NODE.to_uppercase()),
            "upper case is refused"
        );
        assert!(!verify(&cookie, &nonce, "faustian-cli", ""));
        assert!(!verify(&cookie, &nonce, "faustian-cli", &NODE[..62]));
        assert!(!verify(
            &cookie,
            &nonce,
            "faustian-cli",
            &format!("{NODE}00")
        ));
        assert!(!verify(
            &cookie,
            &nonce,
            "faustian-cli",
            &format!("zz{}", &NODE[2..])
        ));
    }

    #[test]
    fn nonces_are_fresh_hex() {
        let a = new_nonce().unwrap();
        let b = new_nonce().unwrap();
        assert_ne!(a, b);
        assert!(unhex_lower(&a).is_some());
    }

    #[test]
    fn cookie_file_round_trip_and_mode() {
        let dir = tempfile::tempdir().unwrap();
        let path = cookie_path(dir.path());
        let written = write_cookie(&path).unwrap();
        assert_eq!(read_cookie(&path).unwrap(), written);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert_eq!(
                std::fs::metadata(path.parent().unwrap())
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o700
            );
        }
        let again = write_cookie(&path).unwrap();
        assert_ne!(again, written, "a fresh cookie at each start");
        std::fs::write(&path, b"short").unwrap();
        assert!(read_cookie(&path).is_err());
    }
}
