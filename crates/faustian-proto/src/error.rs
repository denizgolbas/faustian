//! What a codec can refuse (hand-written).

use crate::ErrorCode;
use std::fmt;

/// Why a codec refused bytes or a message.
///
/// Fatal errors ([`CodecError::is_fatal`]) mean the stream cannot be read any further: the reader
/// returns the error once and then nothing, and the hub closes the connection (with a `bye` when
/// [`CodecError::bye_code`] gives one). The others concern one line or frame; the next one is read
/// normally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    /// A line or frame over the limit (`x-wire` maxLine / maxFrame). Fatal: `bye TOO_LARGE`.
    /// `len` is the frame's length, or the line's when its newline was read; for a line refused
    /// before its end it is the bytes read so far (more than `max`), so it depends on how the
    /// bytes arrived.
    TooLarge { len: usize, max: usize },
    /// The first bytes are neither `{` (NDJSON) nor the framed magic. Fatal: closed without a bye,
    /// as the peer's framing is not known.
    BadStart,
    /// A frame whose payload does not fit its kind (a binary header longer than the payload, a ping
    /// that is not 8 bytes). Only that frame is lost.
    BadFrame(&'static str),
    /// A line or frame that is not a message (not JSON, not an object, no `t`, a field of the wrong
    /// type). Only that line or frame is lost.
    Json(String),
    /// A value the writer will not send: `Msg::Unknown`, or a binary header that is not an object.
    NotSendable(&'static str),
}

impl CodecError {
    /// The stream cannot be read past this.
    pub fn is_fatal(&self) -> bool {
        matches!(self, CodecError::TooLarge { .. } | CodecError::BadStart)
    }

    /// The code a hub closes the connection with, when it can still say why.
    pub fn bye_code(&self) -> Option<ErrorCode> {
        match self {
            CodecError::TooLarge { .. } => Some(ErrorCode::TooLarge),
            _ => None,
        }
    }
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::TooLarge { len, max } => {
                write!(f, "too large: {len} bytes, the limit is {max}")
            }
            CodecError::BadStart => {
                write!(f, "not a Faustian connection: neither NDJSON nor framed")
            }
            CodecError::BadFrame(why) => write!(f, "bad frame: {why}"),
            CodecError::Json(why) => write!(f, "not a message: {why}"),
            CodecError::NotSendable(why) => write!(f, "not sendable: {why}"),
        }
    }
}

impl std::error::Error for CodecError {}
