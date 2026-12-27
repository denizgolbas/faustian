//! v3's hub asks every local client for the cookie (welcome carries a nonce, the client answers
//! `auth {mac}`); v2's clients never do. Against a non-Node hub the preload answers for them, with
//! the cookie beside the hub's socket, and only in a scratch folder: never in the real home. The
//! cookie and the mac appear in nothing the oracle writes.
//!
//! The fake v2 tests here host their own stand-in hub on `<home>/.faustian/remote/hub.sock`, so
//! they check the exact lines a client sends.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: v3_cookie (the preload answers on Unix sockets only)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    const COOKIE: &str = "5c3a0f7e9b1d2c4e6a8f0b2d4c6e8a0f1b3d5c7e9a1f3b5d7c9e1a3f5b7d9c1e";
    const NONCE: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

    /// A stand-in hub in `home`, then a v2-style client: hello and a call written at once, before
    /// any welcome. The hub wants the auth line first, with the right mac, and answers the call.
    const HOST: &str = r#"const fs = require('fs'); const net = require('net'); const os = require('os'); const path = require('path');
const crypto = require('crypto');
module.exports = (home, expectAuth) => new Promise((done) => {
  const dir = path.join(home, '.faustian', 'remote');
  fs.mkdirSync(dir, { recursive: true });
  const cookie = Buffer.from(process.env.FAKE_COOKIE, 'hex');
  fs.writeFileSync(path.join(dir, 'local.cookie'), cookie);
  const sock = path.join(dir, 'hub.sock');
  const want = crypto.createHmac('sha256', cookie).update(process.env.FAKE_NONCE).update('test').digest('hex');
  const lines = [];
  const srv = net.createServer((s) => {
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        lines.push(m.t);
        if (m.t === 'hello') { s.write(JSON.stringify({ t: 'welcome', protocol: 4, nonce: process.env.FAKE_NONCE }) + '\n'); }
        if (m.t === 'auth' && m.mac !== want) { console.log('FAIL the mac is wrong'); }
        if (m.t === 'call') { s.write(JSON.stringify({ t: 'result', id: m.id, ok: true, data: 1 }) + '\n'); }
      }
    });
  });
  srv.listen(sock, () => {
    const c = net.connect(sock);
    c.on('connect', () => {
      c.write(JSON.stringify({ t: 'hello', role: 'client', client: { name: 'test', version: '' } }) + '\n');
      c.write(JSON.stringify({ t: 'call', id: 1, op: 'chats.list', args: {} }) + '\n');
    });
    let got = '';
    c.on('data', (d) => {
      got += d;
      if (!/"t":"result"/.test(got)) { return; }
      const ok = expectAuth ? lines.join() === 'hello,auth,call' : lines.join() === 'hello,call';
      console.log(ok ? `PASS the hub read ${lines.join(' ')}` : `FAIL the hub read ${lines.join(' ')}`);
      c.destroy(); srv.close(); done();
    });
  });
});
"#;

    const IN_SCRATCH: &str = r#"const fs = require('fs'); const os = require('os'); const path = require('path');
require('./host.js')(fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-cookie-')), true).then(() => process.exit(0));
"#;

    const IN_REAL_HOME: &str = r#"require('./host.js')(process.env.FAUSTIAN_ORACLE_REAL_HOME, false).then(() => process.exit(0));
"#;

    fn env<'a>(more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut v = vec![("FAKE_COOKIE", COOKIE), ("FAKE_NONCE", NONCE)];
        v.extend_from_slice(more);
        v
    }

    #[test]
    fn a_v2_client_answers_the_cookie_of_a_v3_hub_in_a_scratch_home() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r, all) = run_with_output(
            "cookie-scratch",
            "rust",
            "scratch.test.js",
            Some("dev"),
            &[("scratch.test.js", IN_SCRATCH), ("host.js", HOST)],
            &env(&[]),
        );
        let f = &r.files[0];
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
        assert!(f.evidence.refused.is_empty(), "{f:?}");
        // What the oracle wrote names neither the cookie nor the mac it gave.
        let mac = {
            use hmac::{Hmac, KeyInit, Mac};
            let key = hex::decode(COOKIE).unwrap();
            let mut m = Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
            m.update(NONCE.as_bytes());
            m.update(b"test");
            hex::encode(m.finalize().into_bytes())
        };
        assert!(all.contains("PASS the hub read hello auth call"), "{all}");
        assert!(
            !all.contains(COOKIE) && !all.contains(&mac),
            "a secret in the output"
        );
    }

    #[test]
    fn a_cookie_in_the_real_home_is_never_read() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        // The oracle's HOME is the real home it protects: a stand-in, so nothing real is near.
        let real = std::path::Path::new("/tmp").join(format!("oracle-real-{}", std::process::id()));
        std::fs::create_dir_all(&real).unwrap();
        let real = std::fs::canonicalize(&real).unwrap();
        let (_, r) = run_with(
            "cookie-real",
            "rust",
            "real.test.js",
            Some("dev"),
            &[("real.test.js", IN_REAL_HOME), ("host.js", HOST)],
            &env(&[("HOME", real.to_str().unwrap())]),
        );
        let _ = std::fs::remove_dir_all(&real);
        let f = &r.files[0];
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}");
        assert_eq!(f.status, Status::Red, "{f:?}");
        assert_eq!(f.evidence.refused.len(), 1, "{f:?}");
        assert!(
            f.evidence.refused[0]
                .contains("cookie: the hub socket's folder is in the real home's Faustian data"),
            "{f:?}"
        );
    }
}
