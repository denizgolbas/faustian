//! ED-S4-12 acceptance: ledger replay, headless.
//!
//! The fixture (`tests/fixtures/review`, built by `make_fixture.py` next to it) is a ledger with
//! three change sets on one file, its blobs, the file as it is on disk, and the expected files.
//! The expected files were put together by plain string replacement in that script, not by this
//! crate.
//!
//! - Replay equals the disk text.
//! - Rejecting hunk 2 of change set 3 gives the expected bytes.
//! - Hunk ids match a golden file (this test runs on macOS, Windows and Linux in CI).

use std::path::{Path, PathBuf};
use std::process::Command;

use kod_review::{HunkId, HunkState, Ledger, Replay, ReviewError};
use kod_text::RejectMode;
use proptest::prelude::*;
use serde_json::{Value, json};

const PATH: &str = "src/config.rs";
const CS1: &str = "01jg7k00000000000000000001";
const CS2: &str = "01jg7k00000000000000000002";
const CS3: &str = "01jg7k00000000000000000003";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/review")
}

fn read(name: &str) -> String {
    let path = fixture().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

fn hunk(cs: &str, index: u16) -> HunkId {
    HunkId {
        change_set: cs.into(),
        file: 0,
        index,
    }
}

fn ledger() -> Ledger {
    Ledger::open(&fixture()).expect("the fixture ledger reads")
}

/// The fixture's ledger with more records at its end, as the hub would have appended them.
fn ledger_with(extra: &[Value]) -> Ledger {
    let mut text = read("ledger/000001.jsonl");
    let mut seq = text.lines().count() as u64;
    for record in extra {
        seq += 1;
        let mut record = record.clone();
        record["seq"] = json!(seq);
        record["t"] = json!(1_798_142_500_000u64 + seq);
        text.push_str(&format!("{record}\n"));
    }
    Ledger::parse(&text)
        .expect("the ledger reads")
        .with_blob_dir(&fixture().join("blobs"))
}

fn states(replay: &Replay) -> Vec<&'static str> {
    replay
        .hunks()
        .iter()
        .map(|hunk| hunk.state.as_str())
        .collect()
}

#[test]
fn replay_equals_the_disk_text() {
    let disk = read("disk/src/config.rs");
    // Without looking at the disk: the chain alone ends at the disk text.
    let replay = Replay::new(&ledger(), PATH, None).unwrap();
    assert_eq!(replay.text(), disk);
    // With the disk: nothing differs, so nothing is applied on top and nothing diverged.
    let replay = Replay::new(&ledger(), PATH, Some(&disk)).unwrap();
    assert_eq!(replay.text(), disk);
    assert!(replay.disk_delta().is_empty());
    assert_eq!(states(&replay), ["pending"; 7]);
    replay.buffer().check_invariants();

    // Every change set is a transaction of its own agent, one operation per hunk.
    let buffer = replay.buffer();
    let mut transactions = Vec::new();
    for hunk in replay.hunks() {
        let id = buffer.transaction_of(hunk.op).unwrap();
        if transactions.last() != Some(&id) {
            transactions.push(id);
        }
        let author = buffer.author(buffer.author_of(hunk.op).unwrap()).unwrap();
        let kod_text::Author::Agent(agent) = author else {
            panic!("a hunk's author is its agent, not {author:?}");
        };
        assert_eq!(agent.change_set.as_ref().unwrap().0, hunk.id.change_set);
    }
    assert_eq!(transactions.len(), 3);
    assert_eq!(buffer.operations().len(), 7);
    assert_eq!(ledger().paths(), [PATH]);
}

/// The golden file was printed once by `replay … list`, read by eye, and frozen. The diff must
/// produce the same hunks, in the same order, with the same rows and bytes on every OS.
#[test]
fn hunk_ids_match_the_golden_file() {
    let replay = Replay::new(&ledger(), PATH, None).unwrap();
    assert_eq!(replay.listing(), read("golden/hunks.txt"));
    // Ids round-trip through their text form.
    for hunk in replay.hunks() {
        assert_eq!(hunk.id.to_string().parse::<HunkId>().unwrap(), hunk.id);
    }
    assert!("x:1".parse::<HunkId>().is_err() && "x:1:2:3".parse::<HunkId>().is_err());
    assert!("x:a:0".parse::<HunkId>().is_err());
}

#[test]
fn rejecting_hunk_2_of_change_set_3_gives_the_expected_bytes() {
    let mut replay = Replay::new(&ledger(), PATH, Some(&read("disk/src/config.rs"))).unwrap();
    // Hunk 2 is index 1: the line that change set 1 added and change set 3 rewrote.
    let id = hunk(CS3, 1);
    let outcome = replay.reject(&id, RejectMode::Refuse).unwrap();
    let expected = read("golden/reject-cs3-hunk2.rs");
    assert_eq!(replay.text(), expected);
    assert_eq!(outcome.rejected, std::slice::from_ref(&id));
    assert!(!outcome.kept);
    assert_eq!(replay.hunk(&id).unwrap().state, HunkState::Rejected);
    // Rejecting it again is refused.
    assert_eq!(
        replay.reject(&id, RejectMode::Refuse),
        Err(ReviewError::NotPending(id.clone(), HunkState::Rejected))
    );

    // The record for the hub names the hunk and the content it was decided for.
    assert_eq!(outcome.records.len(), 1);
    let record = &outcome.records[0];
    assert_eq!(record["type"], "hunk.decided");
    assert_eq!(record["hunk"], id.to_string());
    assert_eq!(record["state"], "rejected");
    assert_eq!(
        record["contentHash"],
        replay.hunk(&id).unwrap().content_hash_hex()
    );

    // Once the hub has appended it and the file is written, a fresh replay arrives at the same
    // bytes: the decision replays, and the disk holds nothing the ledger does not explain.
    let again = Replay::new(&ledger_with(&outcome.records), PATH, Some(&expected)).unwrap();
    assert_eq!(again.text(), expected);
    assert!(again.disk_delta().is_empty());
    assert_eq!(again.hunk(&id).unwrap().state, HunkState::Rejected);
    assert_eq!(
        states(&again).iter().filter(|s| **s == "pending").count(),
        6
    );

    // Another hunk of the same change set, on its own.
    let mut replay = Replay::new(&ledger(), PATH, None).unwrap();
    replay.reject(&hunk(CS3, 2), RejectMode::Refuse).unwrap();
    assert_eq!(replay.text(), read("golden/reject-cs3-hunk3.rs"));
}

/// K5 through the ledger: change set 3 rewrote a line that change set 1 wrote.
#[test]
fn a_hunk_under_a_later_hunk_is_refused_cascaded_or_kept() {
    let mut replay = Replay::new(&ledger(), PATH, None).unwrap();
    let (under, over) = (hunk(CS1, 1), hunk(CS3, 1));
    let before = replay.text();
    assert_eq!(
        replay.reject(&under, RejectMode::Refuse),
        Err(ReviewError::DependsOnLater(vec![over.clone()]))
    );
    assert_eq!(replay.text(), before);
    assert_eq!(states(&replay), ["pending"; 7]);

    // keep-later: nothing of the older hunk is left to take away.
    let outcome = replay.reject(&under, RejectMode::KeepLater).unwrap();
    assert!(outcome.kept);
    assert_eq!(replay.text(), before);

    // cascade: both go, and both get a record that replays.
    let mut replay = Replay::new(&ledger(), PATH, None).unwrap();
    let outcome = replay.reject(&under, RejectMode::Cascade).unwrap();
    let expected = read("golden/reject-cs1-hunk2-cascade.rs");
    assert_eq!(replay.text(), expected);
    assert_eq!(outcome.rejected, [under.clone(), over.clone()]);
    assert_eq!(outcome.records.len(), 2);
    let again = Replay::new(&ledger_with(&outcome.records), PATH, Some(&expected)).unwrap();
    assert_eq!(again.text(), expected);
    assert!(again.disk_delta().is_empty());
    assert_eq!(again.hunk(&under).unwrap().state, HunkState::Rejected);
    assert_eq!(again.hunk(&over).unwrap().state, HunkState::Rejected);

    // The stack from the top: rejecting the later hunk first frees the earlier one.
    let mut replay = Replay::new(&ledger(), PATH, None).unwrap();
    replay.reject(&over, RejectMode::Refuse).unwrap();
    replay.reject(&under, RejectMode::Refuse).unwrap();
    assert_eq!(replay.text(), expected);
}

/// Review property of plan/04 §9: rejecting every hunk of a change set gives back its `before`.
#[test]
fn rejecting_every_hunk_of_a_change_set_gives_back_its_before_text() {
    let mut replay = Replay::new(&ledger(), PATH, None).unwrap();
    for index in [2, 0, 1] {
        replay
            .reject(&hunk(CS3, index), RejectMode::Refuse)
            .unwrap();
    }
    assert_eq!(replay.text(), read("golden/after2.rs"));
    for id in [hunk(CS1, 0), hunk(CS2, 1), hunk(CS1, 1), hunk(CS2, 0)] {
        replay.reject(&id, RejectMode::Refuse).unwrap();
    }
    assert_eq!(replay.text(), read("golden/base.rs"));
    assert_eq!(states(&replay), ["rejected"; 7]);
    replay.buffer().check_invariants();
}

/// K11: with the app closed someone edits the lines of a pending hunk. Replay finds the
/// difference, takes the disk's text, and refuses a decision on that hunk.
#[test]
fn a_hunk_the_disk_changed_under_cannot_be_decided() {
    let disk = read("disk/src/config.rs").replace("{} ms)", "{} milliseconds)");
    assert_ne!(disk, read("disk/src/config.rs"));
    let mut replay = Replay::new(&ledger(), PATH, Some(&disk)).unwrap();
    assert_eq!(replay.text(), disk, "the buffer shows what is on disk");
    assert_eq!(replay.disk_delta().len(), 1);
    let diverged = hunk(CS3, 2);
    assert_eq!(
        states(&replay),
        [
            "pending",
            "pending",
            "pending",
            "pending",
            "pending",
            "pending",
            "disk-diverged"
        ]
    );
    assert_eq!(
        replay.reject(&diverged, RejectMode::Refuse),
        Err(ReviewError::NotPending(diverged, HunkState::DiskDiverged))
    );
    assert_eq!(replay.text(), disk, "nothing is written");
    // Hunks away from the outside change can still be decided, and the outside change stays.
    replay.reject(&hunk(CS3, 0), RejectMode::Refuse).unwrap();
    assert_eq!(
        replay.text(),
        disk.replacen("//! Reads the service configuration.\n\n", "", 1)
    );
}

#[test]
fn a_damaged_or_foreign_ledger_is_refused_not_guessed_at() {
    let text = read("ledger/000001.jsonl");
    let blobs = fixture().join("blobs");
    let open = |text: &str| Ledger::parse(text).map(|ledger| ledger.with_blob_dir(&blobs));
    let disk = read("disk/src/config.rs");

    // A torn last line (the hub died mid-write) is dropped; the rest replays.
    for tail in [
        "{\"v\":1,\"seq\":7,\"type\":\"hunk.dec",
        "{\"v\":1,\"seq\":7,\"type\":\"cs.open\"}",
    ] {
        let ledger = open(&format!("{text}{tail}")).unwrap();
        assert!(ledger.torn_tail);
        assert_eq!(Replay::new(&ledger, PATH, None).unwrap().text(), disk);
    }
    assert!(!open(&text).unwrap().torn_tail);
    // A broken line in the middle is not a torn write.
    let broken = text.replacen("\n", "\nnot json\n", 1);
    assert!(matches!(
        open(&broken),
        Err(ReviewError::BadRecord { line: 2, .. })
    ));
    // A newer ledger version must not be acted on.
    let newer = format!(
        "{text}{}\n",
        json!({"v": 2, "seq": 7, "t": 0, "type": "cs.open"})
    );
    assert_eq!(open(&newer).err(), Some(ReviewError::NewerLedger { v: 2 }));
    // Record types this reader does not know are skipped (additive changes keep v = 1).
    let unknown = format!(
        "{text}{}\n",
        json!({"v": 1, "seq": 7, "t": 0, "type": "ask.sent"})
    );
    assert_eq!(
        Replay::new(&open(&unknown).unwrap(), PATH, None)
            .unwrap()
            .text(),
        disk
    );

    assert_eq!(
        Replay::new(&ledger(), "src/other.rs", None).err(),
        Some(ReviewError::UnknownPath("src/other.rs".into()))
    );
    // K17: a decision for other content than the hunk has.
    let stale = json!({"v": 1, "type": "hunk.decided", "hunk": format!("{CS3}:0:1"),
        "state": "rejected", "by": {"kind": "user"}, "contentHash": "0000000000000000"});
    assert_eq!(
        Replay::new(&ledger_with(&[stale]), PATH, None).err(),
        Some(ReviewError::HunkChanged(hunk(CS3, 1)))
    );
    // A blob name that is not a hash is never turned into a path.
    let escaped = text.replacen("\"after\":\"", "\"after\":\"../../disk/src/config.rs", 1);
    assert!(matches!(
        Replay::new(&open(&escaped).unwrap(), PATH, None),
        Err(ReviewError::MissingBlob(_))
    ));
    // A chain whose next `before` is not where the previous `after` left it.
    let mut lines: Vec<&str> = text.lines().collect();
    lines.drain(2..4);
    let gap = lines.join("\n") + "\n";
    assert!(matches!(
        Replay::new(&open(&gap).unwrap(), PATH, None),
        Err(ReviewError::ChainBroken { .. })
    ));
}

/// Headless, end to end: the `replay` binary on the fixture, with its exit codes.
#[test]
fn the_replay_binary_works_without_app_or_hub() {
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_replay"))
            .arg(fixture())
            .arg(PATH)
            .args(args)
            .output()
            .expect("the replay binary runs");
        (
            output.status.code(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (code, out, _) = run(&["list"]);
    assert_eq!((code, out), (Some(0), read("golden/hunks.txt")));
    let (code, out, _) = run(&["text"]);
    assert_eq!((code, out), (Some(0), read("disk/src/config.rs")));

    let target = format!("{CS3}:0:1");
    let (code, out, err) = run(&["reject", &target]);
    assert_eq!((code, out), (Some(0), read("golden/reject-cs3-hunk2.rs")));
    let record: Value = serde_json::from_str(err.trim()).expect("one record on stderr");
    assert_eq!(record["hunk"], target);

    // Conflict: exit 11 unless --cascade or --keep-later (plan/04 §3.6 K5).
    let under = format!("{CS1}:0:1");
    let (code, out, err) = run(&["reject", &under]);
    assert_eq!((code, out.as_str()), (Some(11), ""));
    assert!(err.contains(&target), "{err}");
    let (code, out, _) = run(&["reject", &under, "--mode", "cascade"]);
    assert_eq!(
        (code, out),
        (Some(0), read("golden/reject-cs1-hunk2-cascade.rs"))
    );
    let (code, out, _) = run(&["reject", &under, "--mode", "keep-later"]);
    assert_eq!((code, out), (Some(0), read("disk/src/config.rs")));

    assert_eq!(run(&["reject", "nonsense"]).0, Some(1));
    assert_eq!(run(&["frobnicate"]).0, Some(2));
}

// ---------------------------------------------------------------------------------------------
// proptest: any chain of three writes
// ---------------------------------------------------------------------------------------------

fn some_lines() -> impl Strategy<Value = String> {
    let line = prop_oneof![
        5 => "[abc ]{0,5}",
        1 => Just("    }".to_string()),
        1 => Just("é€".to_string()),
        1 => Just(String::new()),
    ];
    (prop::collection::vec(line, 0..14), any::<bool>()).prop_map(|(lines, newline)| {
        let mut text = lines.join("\n");
        if newline && !text.is_empty() {
            text.push('\n');
        }
        text
    })
}

/// A new text made from `old` the way a tool edits a file.
fn rewritten(old: &str, changes: &[(u16, u8, String)]) -> String {
    let mut lines: Vec<String> = old.split_inclusive('\n').map(str::to_string).collect();
    if let Some(last) = lines.last_mut()
        && !last.ends_with('\n')
    {
        last.push('\n');
    }
    for (seed, kind, text) in changes {
        let at = *seed as usize % (lines.len() + 1);
        match kind % 3 {
            0 if at < lines.len() => {
                lines.remove(at);
            }
            1 if at < lines.len() => lines[at] = format!("{text}\n"),
            _ => lines.insert(at, format!("{text}\n")),
        }
    }
    lines.concat()
}

/// A ledger in memory: one file, one change set per text after the first.
fn chain(texts: &[String]) -> (Ledger, Vec<String>) {
    let mut lines = String::new();
    let mut ids = Vec::new();
    let mut seq = 0;
    let mut push = |record: Value| {
        seq += 1;
        let mut record = record;
        record["v"] = json!(1);
        record["seq"] = json!(seq);
        record["t"] = json!(seq);
        lines.push_str(&format!("{record}\n"));
    };
    for k in 1..texts.len() {
        let cs = format!("cs{k}");
        push(json!({"type": "cs.open", "cs": cs, "chat": format!("chat-{}", k % 2)}));
        push(
            json!({"type": "file.observed", "cs": cs, "file": 0, "path": "f",
            "before": format!("b{}", k - 1), "after": format!("b{k}"),
            "kind": "modified", "diffAlgo": kod_diff::DIFF_ALGO}),
        );
        ids.push(cs);
    }
    let mut ledger = Ledger::parse(&lines).unwrap();
    for (k, text) in texts.iter().enumerate() {
        ledger.insert_blob(&format!("b{k}"), text);
    }
    (ledger, ids)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 500,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Replay of any chain ends at its last text; rejecting every hunk of the last change set
    /// gives the text before it; rejecting everything (cascading) gives the base; and the
    /// records of all those rejects replay to the same bytes.
    #[test]
    fn replay_and_rejects_agree_with_the_chain(
        base in some_lines(),
        changes in prop::collection::vec(
            prop::collection::vec((any::<u16>(), any::<u8>(), "[abc ]{0,4}"), 1..5), 3),
        order in any::<u64>(),
    ) {
        let mut texts = vec![base];
        for change in &changes {
            texts.push(rewritten(texts.last().unwrap(), change));
        }
        let (ledger, ids) = chain(&texts);
        let mut replay = Replay::new(&ledger, "f", Some(&texts[3])).unwrap();
        prop_assert_eq!(replay.text(), texts[3].clone());
        prop_assert!(replay.disk_delta().is_empty());
        let listing = replay.listing();
        prop_assert_eq!(&Replay::new(&ledger, "f", None).unwrap().listing(), &listing);

        // Every hunk of the last change set, in an order picked by the seed.
        let mut last: Vec<HunkId> = replay
            .hunks()
            .iter()
            .filter(|hunk| *hunk.id.change_set == *ids[2])
            .map(|hunk| hunk.id.clone())
            .collect();
        if order % 2 == 1 {
            last.reverse();
        }
        let mut records = Vec::new();
        for id in &last {
            records.extend(replay.reject(id, RejectMode::Refuse).unwrap().records);
        }
        prop_assert_eq!(replay.text(), texts[2].clone());

        // Everything else, oldest first, cascading over whatever was written on top.
        let rest: Vec<HunkId> = replay
            .hunks()
            .iter()
            .filter(|hunk| hunk.state == HunkState::Pending)
            .map(|hunk| hunk.id.clone())
            .collect();
        for id in &rest {
            if replay.hunk(id).unwrap().state == HunkState::Pending {
                records.extend(replay.reject(id, RejectMode::Cascade).unwrap().records);
            }
        }
        prop_assert_eq!(replay.text(), texts[0].clone());
        replay.buffer().check_invariants();

        // The decisions, appended to the ledger, replay to the same end.
        let mut text = String::new();
        for record in ledger.records() {
            text.push_str(&format!("{record}\n"));
        }
        for (i, record) in records.iter().enumerate() {
            let mut record = record.clone();
            record["seq"] = json!(100 + i);
            text.push_str(&format!("{record}\n"));
        }
        let mut decided = Ledger::parse(&text).unwrap();
        for (k, text) in texts.iter().enumerate() {
            decided.insert_blob(&format!("b{k}"), text);
        }
        let again = Replay::new(&decided, "f", Some(&texts[0])).unwrap();
        prop_assert_eq!(again.text(), texts[0].clone());
        prop_assert!(again.disk_delta().is_empty());
        prop_assert!(again.hunks().iter().all(|hunk| hunk.state == HunkState::Rejected));
    }
}
