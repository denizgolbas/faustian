//! The far side of an SSH target: `faustian daemon dial-stdio` (plan/11 §6.3), as a library
//! function the CLI's command will call (until the CLI exists, the `faustian-link-dial` binary
//! wraps it).
//!
//! It reads the client's `hello` from stdin, connects to this computer's hub (with the same owner
//! checks as any local client), passes the hello on, and reads the hub's first answer. When that
//! is a welcome with a nonce, it answers the challenge itself with this computer's cookie and
//! passes the welcome on **without** the nonce, so the client sends no `auth` and the cookie never
//! leaves this computer. From then on it copies bytes both ways, untouched; either framing works.

use crate::codec::PRE_AUTH_CAP;
use crate::transport::Target;
use crate::{LinkError, auth};
use faustian_proto::frame::{self, FRAME_HEAD};
use faustian_proto::wire::MAGIC;
use faustian_proto::{Auth, Framing, Msg, detect, ndjson};
use std::path::PathBuf;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Where the local hub is.
#[derive(Debug, Clone)]
pub struct DialOpts {
    /// The local hub (a socket or a pipe).
    pub target: Target,
    /// Its cookie, to answer a nonce with.
    pub cookie: Option<PathBuf>,
}

/// One message's bytes, as they came, and what was read after them.
struct Raw {
    bytes: Vec<u8>,
    /// The JSON text inside `bytes`.
    json: std::ops::Range<usize>,
    msg: Option<Msg>,
    rest: Vec<u8>,
}

/// Bridges `input`/`output` (stdin/stdout under ssh) to the local hub until either side ends.
pub async fn dial_stdio<I, O>(opts: &DialOpts, mut input: I, mut output: O) -> Result<(), LinkError>
where
    I: AsyncRead + Unpin + Send,
    O: AsyncWrite + Unpin + Send,
{
    // The client's framing and hello.
    let mut buf = Vec::new();
    let framing = loop {
        if let Some(found) = detect(&buf) {
            break found.map_err(|e| LinkError::Protocol {
                hub: 0,
                ours: faustian_proto::PROTOCOL,
                why: format!("from the client: {e}"),
            })?;
        }
        if !fill(&mut input, &mut buf).await? {
            return Ok(()); // the client went before saying anything
        }
    };
    let hello = read_one(&mut input, buf, framing, true).await?;
    let Some(hello) = hello else { return Ok(()) };
    let name = match &hello.msg {
        Some(Msg::Hello(h)) => h
            .client
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        _ => String::new(),
    };

    let dialed = opts.target.dial().await?;
    let (mut hub_r, mut hub_w) = tokio::io::split(dialed.io);
    hub_w.write_all(&hello.bytes).await?;
    hub_w.flush().await?;

    let first = read_one(&mut hub_r, Vec::new(), framing, false).await?;
    let Some(first) = first else { return Ok(()) };
    let nonce = match &first.msg {
        Some(Msg::Welcome(w)) => w.nonce.clone(),
        _ => None,
    };
    match nonce {
        Some(nonce) => {
            match opts.cookie.as_ref().map(|p| auth::read_cookie(p)) {
                Some(Ok(cookie)) => {
                    let mac = auth::mac(&cookie, &nonce, &name);
                    hub_w
                        .write_all(&encode(&Msg::Auth(Auth { mac, ui: None }), framing)?)
                        .await?;
                    hub_w.flush().await?;
                }
                // The hub will refuse the client's first message with bye UNAUTHENTICATED,
                // which reaches the client as it should.
                Some(Err(e)) => eprintln!("faustian dial-stdio: cannot read the cookie: {e}"),
                None => {
                    eprintln!("faustian dial-stdio: the hub asks for a cookie and none is known")
                }
            }
            // The welcome goes on as the hub wrote it, less its nonce: fields this build does not
            // know reach the client too.
            output
                .write_all(&without_nonce(&first, framing, &nonce)?)
                .await?;
        }
        _ => output.write_all(&first.bytes).await?,
    }
    output.write_all(&first.rest).await?;
    output.flush().await?;
    hub_w.write_all(&hello.rest).await?;
    hub_w.flush().await?;

    // Bytes both ways. The hub closing ends the bridge; the client closing (stdin at its end)
    // closes our side of the hub connection, and the hub then closes too.
    let up = async {
        let _ = tokio::io::copy(&mut input, &mut hub_w).await;
        let _ = hub_w.shutdown().await;
        std::future::pending::<()>().await
    };
    let down = async {
        let r = tokio::io::copy(&mut hub_r, &mut output).await;
        let _ = output.flush().await;
        r
    };
    tokio::select! {
        r = down => { r?; }
        _ = up => {}
    }
    Ok(())
}

/// Reads more bytes; `false` at the end of the stream.
async fn fill<R: AsyncRead + Unpin>(r: &mut R, buf: &mut Vec<u8>) -> Result<bool, LinkError> {
    if buf.len() > PRE_AUTH_CAP + MAGIC.len() + FRAME_HEAD {
        return Err(LinkError::Protocol {
            hub: 0,
            ours: faustian_proto::PROTOCOL,
            why: format!("more than {PRE_AUTH_CAP} bytes before the handshake was over"),
        });
    }
    let mut chunk = [0u8; 8192];
    let n = r.read(&mut chunk).await?;
    buf.extend_from_slice(&chunk[..n]);
    Ok(n > 0)
}

/// The first message of a stream in `framing` (after the magic when `magic`), as raw bytes.
async fn read_one<R: AsyncRead + Unpin>(
    r: &mut R,
    mut buf: Vec<u8>,
    framing: Framing,
    magic: bool,
) -> Result<Option<Raw>, LinkError> {
    loop {
        match framing {
            Framing::Ndjson => {
                if let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                    let rest = buf.split_off(nl + 1);
                    let line = buf.strip_suffix(b"\n").unwrap_or(&buf);
                    let line = line.strip_suffix(b"\r").unwrap_or(line);
                    let line: &[u8] = line.trim_ascii();
                    if line.is_empty() {
                        buf = rest; // a blank line is skipped, as the codec does
                        continue;
                    }
                    let msg = parse(line);
                    let at = line.as_ptr() as usize - buf.as_ptr() as usize;
                    let json = at..at + line.len();
                    return Ok(Some(Raw {
                        bytes: buf,
                        json,
                        msg,
                        rest,
                    }));
                }
            }
            Framing::Framed => {
                let start = if magic { MAGIC.len() } else { 0 };
                if buf.len() >= start + FRAME_HEAD {
                    let len = u32::from_be_bytes(buf[start..start + 4].try_into().expect("4 bytes"))
                        as usize;
                    if len > PRE_AUTH_CAP {
                        return Err(LinkError::Protocol {
                            hub: 0,
                            ours: faustian_proto::PROTOCOL,
                            why: format!("a first frame of {len} bytes"),
                        });
                    }
                    let end = start + FRAME_HEAD + len;
                    if buf.len() >= end {
                        let rest = buf.split_off(end);
                        let kind = buf[start + 4];
                        let msg = (kind == 0)
                            .then(|| parse(&buf[start + FRAME_HEAD..]))
                            .flatten();
                        return Ok(Some(Raw {
                            bytes: buf,
                            json: start + FRAME_HEAD..end,
                            msg,
                            rest,
                        }));
                    }
                }
            }
        }
        if !fill(r, &mut buf).await? {
            return Ok(None);
        }
    }
}

/// `raw`'s message with its top-level `nonce` taken out, in `framing`; every other byte as the
/// hub wrote it.
fn without_nonce(raw: &Raw, framing: Framing, nonce: &str) -> Result<Vec<u8>, LinkError> {
    let text = &raw.bytes[raw.json.clone()];
    let json = match cut_member(text, nonce) {
        Some(j) => j,
        // Not written the compact way: parse and write again (other fields kept, numbers may
        // be spelt differently).
        None => {
            let mut v: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(text)
                .map_err(|e| LinkError::Io(std::io::Error::other(e.to_string())))?;
            v.remove("nonce");
            serde_json::to_vec(&v).map_err(|e| LinkError::Io(std::io::Error::other(e)))?
        }
    };
    let mut out = Vec::with_capacity(json.len() + FRAME_HEAD);
    match framing {
        Framing::Ndjson => {
            out.extend_from_slice(&json);
            out.push(b'\n');
        }
        Framing::Framed => {
            out.extend_from_slice(&(json.len() as u32).to_be_bytes());
            out.push(0); // a message frame
            out.extend_from_slice(&json);
        }
    }
    Ok(out)
}

/// Cuts `"nonce":"<nonce>"` and one comma beside it out of a compact JSON object, byte for byte.
/// The nonce is 64 hex digits, so its text cannot occur inside another string. `None` when it is
/// not there in that form.
fn cut_member(text: &[u8], nonce: &str) -> Option<Vec<u8>> {
    let member = format!("\"nonce\":\"{nonce}\"");
    let at = text
        .windows(member.len())
        .position(|w| w == member.as_bytes())?;
    let end = at + member.len();
    let (from, to) = if text.get(end) == Some(&b',') {
        (at, end + 1)
    } else if at > 0 && text[at - 1] == b',' {
        (at - 1, end)
    } else {
        (at, end)
    };
    let mut out = text[..from].to_vec();
    out.extend_from_slice(&text[to..]);
    Some(out)
}

/// A message, read as the client's codec reads it (a lone surrogate repaired), only to look at.
fn parse(json: &[u8]) -> Option<Msg> {
    serde_json::from_slice(json).ok().or_else(|| {
        crate::lossy::repair(json).and_then(|fixed| serde_json::from_slice(&fixed).ok())
    })
}

fn encode(msg: &Msg, framing: Framing) -> Result<Vec<u8>, LinkError> {
    let mut out = Vec::new();
    match framing {
        Framing::Ndjson => ndjson::encode(msg, &mut out),
        Framing::Framed => frame::encode_msg(msg, &mut out),
    }
    .map_err(|e| LinkError::Io(std::io::Error::other(e.to_string())))?;
    Ok(out)
}
