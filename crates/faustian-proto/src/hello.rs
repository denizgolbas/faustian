//! Telling the two local framings apart, and agreeing on the protocol (plan/05-deep §3.1, §3.3).
//! Hand-written.

use crate::error::CodecError;
use crate::generated::wire::{MAGIC, START_MAX};
use crate::{ErrorCode, Hello, MIN_PROTOCOL, PROTOCOL, Role, Welcome};

/// The protocol a hello without `protocol` speaks: a v2 Link client's.
pub const V2_PROTOCOL: u32 = 3;

/// How a local connection is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// One JSON object per line (v2 Link clients, scripts). Read from the first byte.
    Ndjson,
    /// The magic, then frames. Read after the magic (`FrameDecoder::new` expects it).
    Framed,
}

/// The framing of a new connection, from the bytes read so far: `None` until there are enough.
/// ASCII white space before `{` is allowed (a person typing into `socat`), but at most `x-wire`
/// startMax bytes of it, so a reader never holds more than that before it knows the framing.
pub fn detect(first: &[u8]) -> Option<Result<Framing, CodecError>> {
    let Some(at) = first.iter().position(|b| !b.is_ascii_whitespace()) else {
        return (first.len() > START_MAX).then_some(Err(CodecError::BadStart));
    };
    if at > START_MAX {
        return Some(Err(CodecError::BadStart));
    }
    let rest = &first[at..];
    if rest[0] == b'{' {
        return Some(Ok(Framing::Ndjson));
    }
    if at > 0 {
        return Some(Err(CodecError::BadStart));
    }
    let n = rest.len().min(MAGIC.len());
    if rest[..n] != MAGIC[..n] {
        return Some(Err(CodecError::BadStart));
    }
    (n == MAGIC.len()).then_some(Ok(Framing::Framed))
}

impl Hello {
    /// The protocol this client speaks: `protocol`, or 3 when it is absent (a v2 Link client).
    pub fn speaks(&self) -> u64 {
        self.protocol.unwrap_or(V2_PROTOCOL as u64)
    }
}

/// The hub's side: the protocol to speak with a client that sent `hello`. A client older than
/// `MIN_PROTOCOL`, or with a role this build does not know, gets `PROTOCOL` (bye PROTOCOL; CLI
/// exit 10). A newer client is answered at this hub's protocol; it must step down (features rule,
/// plan/05-deep §3.3). Which known roles a hub serves (v2's `window`, HUB-30) is the hub's call.
pub fn negotiate(hello: &Hello) -> Result<u32, ErrorCode> {
    let theirs = hello.speaks();
    if theirs < MIN_PROTOCOL as u64 || hello.role == Role::Unknown {
        return Err(ErrorCode::Protocol);
    }
    Ok(theirs.min(PROTOCOL as u64) as u32)
}

/// The client's side: whether it can talk to the hub that sent `welcome`. A hub older than
/// `MIN_PROTOCOL` gets `PROTOCOL` (CLI exit 10).
pub fn check_welcome(welcome: &Welcome) -> Result<u32, ErrorCode> {
    if welcome.protocol < MIN_PROTOCOL as u64 {
        return Err(ErrorCode::Protocol);
    }
    Ok(welcome.protocol.min(PROTOCOL as u64) as u32)
}

/// The features both sides list (plan/05-deep §3.3: a feature is used only when both do), in the
/// order of `ours`.
pub fn common_features<'a>(ours: &'a [String], theirs: Option<&[String]>) -> Vec<&'a str> {
    let theirs = theirs.unwrap_or_default();
    ours.iter()
        .filter(|f| theirs.contains(f))
        .map(String::as_str)
        .collect()
}
