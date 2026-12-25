//! `faustian-link`: the hub client shared by the CLI, `faustian-mcp`, the app and relays
//! (CLI-1.1, plan/11 §5.1–5.2, plan/05-deep §3).
//!
//! - [`Link::connect`]: dial ([`transport`]: Unix socket, Windows named pipe with an owner check,
//!   `ssh … dial-stdio`), `hello` → `welcome`, and `auth` when the welcome carries a nonce
//!   ([`auth`]: the local cookie, CLI-0.5).
//! - [`Link::call_raw`] / [`Link::call`]: one op.
//! - [`Link::follow`]: v2's `chat.follow` events, for every hub.
//! - [`Link::subscribe`]: protocol 4 subscriptions (`chat.subscribe`), resumed by `seq`.
//! - Reconnect ([`ConnectOpts::reconnect`]): see [`client`].
//! - [`codec`]: `faustian-proto`'s codecs over tokio, with a pre-auth cap and Node's lone
//!   surrogates read ([`lossy`]).
//! - [`dial`]: the far side of ssh (`faustian daemon dial-stdio`).
//! - [`discover`]: where a hub listens (a stand-in until the hub's life cycle owns it).

pub mod auth;
pub mod client;
pub mod codec;
pub mod dial;
pub mod discover;
pub mod error;
pub mod lossy;
pub mod stream;
pub mod transport;

pub use client::{Backoff, ConnectOpts, Link, RESULT_MAX, Resume, Stats, Subscription};
pub use error::LinkError;
pub use faustian_proto::Framing;
pub use stream::{EventStream, StreamItem};
pub use transport::{Dial, Dialed, SshTarget, Target};
