//! Windows: a pipe another user created first (a squatter) is refused as `wrong-owner` (exit 5)
//! before anything is written to it (plan/11 §6.1, CLI-0.5).
//!
//! Needs a second local user holding the pipe, which the CI sets up (`faustian-link.yml`: the
//! spike's `squat.js` run as user `sqt` through a scheduled task) and names in
//! `FAUSTIAN_TEST_SQUAT_PIPE` and `FAUSTIAN_TEST_SQUAT_LOG` (where the squatter writes every byte
//! it gets). Skipped, loudly, without them.

#![cfg(windows)]

use faustian_link::{ConnectOpts, Link, LinkError, Target};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::windows::named_pipe::ClientOptions;

fn squat_log(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[tokio::test]
async fn a_squatted_pipe_is_wrong_owner_and_gets_nothing() {
    let (Ok(name), Ok(log)) = (
        std::env::var("FAUSTIAN_TEST_SQUAT_PIPE"),
        std::env::var("FAUSTIAN_TEST_SQUAT_LOG"),
    ) else {
        eprintln!(
            "SKIPPED: FAUSTIAN_TEST_SQUAT_PIPE / _LOG are not set (the CI sets up the squatter)"
        );
        return;
    };
    assert!(
        squat_log(&log).contains("listening"),
        "the squatter is up: {}",
        squat_log(&log)
    );

    let err = Link::connect(ConnectOpts::new(Target::Pipe(name.clone()), "faustian-cli"))
        .await
        .err()
        .expect("refused");
    assert!(matches!(err, LinkError::WrongOwner(_)), "{err:?}");
    assert_eq!((err.word(), err.exit()), ("wrong-owner".into(), 5));
    assert!(
        err.to_string().contains("runs as S-1-5-"),
        "names both SIDs: {err}"
    );
    assert!(
        !squat_log(&log).contains("received"),
        "nothing was written: {}",
        squat_log(&log)
    );

    // Control: the same pipe opened without the owner check does reach the squatter, so the
    // refusal above came from the check, not from a pipe that was not there.
    let mut raw = ClientOptions::new()
        .open(&name)
        .expect("the squatter's pipe opens");
    raw.write_all(b"{\"t\":\"hello\",\"role\":\"client\"}\n")
        .await
        .unwrap();
    raw.flush().await.unwrap();
    // Real waiting: the squatter is another user's process, writing its own log.
    for _ in 0..200 {
        if squat_log(&log).contains("received") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!(
        "the control write never reached the squatter: {}",
        squat_log(&log)
    );
}
