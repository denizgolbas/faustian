//! Exit codes, error words and op names, all from `faustian-proto` (generated from `schema/`). What the
//! schema does not hold yet stays here, named, and is listed in RAPOR.md under "Şemada gerekenler".

use faustian_proto::{Cli, ErrorCode, OPS};

pub const EXIT_OK: i32 = 0;
/// "Faustian is not running" is a client state with no hub to send an error: the schema has no code for it.
pub const EXIT_NOT_RUNNING: i32 = 3;
/// v2 calls a refused call `not-allowed`; the schema's word for REFUSED is `refused`. Same exit (5).
pub const WORD_NOT_ALLOWED: &str = "not-allowed";
/// Client-side refusal of a pipe another user owns (CLI-0.5). Exit is REFUSED's.
#[cfg(windows)]
pub const WORD_WRONG_OWNER: &str = "wrong-owner";
pub const WORD_NOT_RUNNING: &str = "not-running";

/// The op a `faustian <words>` command calls, found in the op table by its `cli` entry.
pub fn op_for(words: &[&str]) -> &'static str {
    OPS.iter()
        .find(|o| matches!(o.cli, Cli::Path(p) | Cli::Local(p) if p == words))
        .map(|o| o.name)
        .unwrap_or_else(|| {
            panic!(
                "no op for `faustian {}` in schema/ops.json",
                words.join(" ")
            )
        })
}
pub fn status_op() -> &'static str {
    op_for(&["status"])
}
pub fn chats_op() -> &'static str {
    op_for(&["chats"])
}

pub fn exit(code: ErrorCode) -> i32 {
    code.exit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_commands_find_their_ops() {
        assert_eq!(status_op(), "hub.status");
        assert_eq!(chats_op(), "chats.list");
    }

    #[test]
    fn the_exit_codes_the_client_relies_on_are_v2s() {
        // v2 (plan/11 §4.4): failed 1, usage 2, not-allowed 5, timeout 124. A schema change that moves
        // one of these breaks v2 compatibility and must show up here.
        assert_eq!(ErrorCode::Failed.exit(), 1);
        assert_eq!(ErrorCode::BadArgs.exit(), 2);
        assert_eq!(ErrorCode::Refused.exit(), 5);
        assert_eq!(ErrorCode::NotConnected.exit(), 5);
        assert_eq!(ErrorCode::Timeout.exit(), 124);
        assert_eq!(ErrorCode::NotConnected.word(None), "unauthenticated");
        assert_eq!(ErrorCode::BadArgs.word(None), "usage");
        assert_eq!(ErrorCode::Failed.word(None), "failed");
        assert_eq!(ErrorCode::Timeout.word(None), "timeout");
    }
}
