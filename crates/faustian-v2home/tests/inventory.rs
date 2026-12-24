//! MIG-0.1's acceptance, as tests: every row of the plan's §2.3-2.5 is in the TOML (and nothing else
//! claims to be); a v2-shaped home is built from the fixtures; a test fails on any file it creates that
//! has no row. Then the fixtures are real (their contents parse as the format the row says), and the
//! checks catch what they exist to catch (a row removed, a file with no row, a pattern that matches
//! nothing).

use faustian_v2home::{Inventory, Row, check, generate, glob, plan, read_fixtures, repo_roots};
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn home() -> (tempfile::TempDir, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let created = generate(&root(), dir.path()).unwrap();
    (dir, created)
}

fn inventory() -> Inventory {
    Inventory::read(&root()).unwrap()
}

#[test]
fn the_inventory_is_sound_and_matches_the_plan_and_a_generated_home() {
    let (_, problems) = check(&root()).unwrap();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_plan_row_has_a_toml_row_in_the_plans_order() {
    let md = fs::read_to_string(root().join("plan/08-platforms-release-deep.md")).unwrap();
    let rows = plan::rows(&md);
    // 50 in §2.3, 15 in §2.4, 29 in §2.5 (17 state and file rows, 12 settings rows).
    assert_eq!(
        rows.len(),
        94,
        "the plan's tables changed: update migrate/v2-files.toml and this count"
    );
    let inv = inventory();
    let from_toml: Vec<(&str, &str)> = inv
        .file
        .iter()
        .filter_map(|f| f.plan_cell.as_deref().map(|c| (f.section.as_str(), c)))
        .collect();
    let from_plan: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.section.as_str(), r.cell.as_str()))
        .collect();
    assert_eq!(
        from_toml, from_plan,
        "the TOML keeps the plan's rows, in the plan's order"
    );
}

/// The rows that are not in the plan's tables are a list that is kept on purpose: a row added here
/// without a plan row, or a plan row dropped from here, fails this test instead of passing unnoticed.
#[test]
fn the_rows_that_are_additions_to_the_plan_are_exactly_these() {
    let inv = inventory();
    let mut added: Vec<(&str, &str)> = inv
        .file
        .iter()
        .filter(|f| f.plan_cell.is_none())
        .map(|f| (f.section.as_str(), f.id.as_str()))
        .collect();
    added.sort();
    assert_eq!(
        added,
        vec![
            ("2.2", "faustiand-lock"),
            ("2.2", "owner-file"),
            ("2.2", "schema-file"),
            ("2.3+", "chat-flags"),
            ("2.3+", "mcp-always"),
            ("2.5+", "cfg-carried-over"),
            ("2.6", "jobs-sidecars"),
            ("2.6", "owners-json"),
            ("2.6", "owners-lock"),
            ("2.9", "export-snapshot"),
        ],
        "the additions to the plan's tables changed: say so here, and in the PR"
    );
}

/// The two files v2 writes that the plan's tables miss are carried over, with fixtures in the shape v2 writes.
#[test]
fn chat_flags_and_mcp_always_are_carried_over_and_have_fixtures() {
    let inv = inventory();
    for (id, file) in [
        ("chat-flags", "chatflags.json"),
        ("mcp-always", "mcp-always.json"),
    ] {
        let r = inv.file.iter().find(|r| r.id == id).unwrap();
        assert_eq!(r.preview, "copy", "{id}");
        assert_eq!(r.p4, "adopt", "{id}");
        assert!(
            r.plan_cell.is_none() && r.section == "2.3+",
            "{id} is an addition"
        );
        assert_eq!(r.paths, vec![format!("data:{file}")], "{id}");
        assert!(r.no_fixture.is_none(), "{id} has a fixture");
    }
    let (dir, created) = home();
    for f in [".faustian/chatflags.json", ".faustian/mcp-always.json"] {
        assert!(created.contains(&f.to_string()), "{f} is generated");
    }
    let flags: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.path().join(".faustian/chatflags.json")).unwrap(),
    )
    .unwrap();
    let chats = flags["chats"].as_object().expect("chats is an object");
    assert!(
        chats
            .values()
            .all(|m| m["at"].is_number() && (m["starred"] == true || m["important"] == true)),
        "every entry has a mark and a time"
    );
    let always: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.path().join(".faustian/mcp-always.json")).unwrap(),
    )
    .unwrap();
    assert!(
        always["folders"]
            .as_array()
            .is_some_and(|a| !a.is_empty() && a.iter().all(|f| f.is_string())),
        "folders is a list of paths"
    );
    // The orphan check knows them: with their rows gone, their files have none.
    let fixtures = read_fixtures(&root()).unwrap();
    for gone in ["chat-flags", "mcp-always"] {
        let mut without = inv.clone();
        without.file.retain(|r| r.id != gone);
        assert!(
            !without.orphans(&created, &fixtures.scaffold).is_empty(),
            "without {gone}, its file has no row"
        );
    }
}

#[test]
fn a_file_with_no_row_is_found() {
    let (dir, mut created) = home();
    let inv = inventory();
    let fixtures = read_fixtures(&root()).unwrap();
    assert!(inv.orphans(&created, &fixtures.scaffold).is_empty());
    // A file the inventory does not know, under each kind of base.
    for stray in [
        ".faustian/surprise.json",
        "Library/Application Support/Faustian/User/surprise.json",
        "work/demo-repo/.faustian/surprise.json",
        ".local/bin/surprise",
        ".faustian/jobs/odd/surprise.json",
    ] {
        let p = dir.path().join(stray);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, "x").unwrap();
        created.push(stray.to_string());
    }
    let orphans = inv.orphans(&created, &fixtures.scaffold);
    assert_eq!(orphans.len(), 5, "{orphans:?}");
}

#[test]
fn a_row_removed_leaves_its_files_without_a_row() {
    let (_, created) = home();
    let fixtures = read_fixtures(&root()).unwrap();
    let full = inventory();
    for gone in [
        "accounts",
        "jobs-files",
        "open-chats",
        "repo-project",
        "slot-launchd",
        "hub-key",
    ] {
        let mut inv = full.clone();
        let before = inv.file.len();
        inv.file.retain(|r| r.id != gone);
        assert_eq!(inv.file.len(), before - 1, "{gone} exists");
        assert!(
            !inv.orphans(&created, &fixtures.scaffold).is_empty(),
            "without {gone}, some file has no row"
        );
    }
}

#[test]
fn a_row_nothing_matches_is_found_unless_it_says_why() {
    let (_, created) = home();
    let mut inv = inventory();
    assert!(inv.unproven(&created).is_empty());
    let mut row: Row = inv
        .file
        .iter()
        .find(|r| r.id == "accounts")
        .unwrap()
        .clone();
    row.id = "phantom".into();
    row.paths = vec!["data:never-created.json".into()];
    inv.file.push(row.clone());
    assert_eq!(inv.unproven(&created), vec!["phantom".to_string()]);
    inv.file.last_mut().unwrap().no_fixture = Some("because".into());
    assert!(inv.unproven(&created).is_empty());
}

#[test]
fn the_plan_check_notices_a_missing_and_a_stale_row() {
    let inv = inventory();
    let md = fs::read_to_string(root().join("plan/08-platforms-release-deep.md")).unwrap();
    assert!(faustian_v2home::plan_problems(&inv, &md).is_empty());
    let added = md.replace(
        "| `hidden.json` (W): hidden default tools |",
        "| `new-file.json` (W): added to the plan |\n| `hidden.json` (W): hidden default tools |",
    );
    assert!(
        faustian_v2home::plan_problems(&inv, &added)
            .iter()
            .any(|p| p.contains("new-file.json"))
    );
    let renamed = md.replace(
        "`hidden.json` (W): hidden default tools",
        "`hidden.json` (W): hidden default tools, renamed",
    );
    let problems = faustian_v2home::plan_problems(&inv, &renamed);
    assert!(
        problems.iter().any(|p| p.contains("renamed"))
            && problems.iter().any(|p| p.starts_with("hidden:")),
        "{problems:?}"
    );
}

#[test]
fn problems_are_reported_for_a_bad_inventory() {
    let mut inv = inventory();
    inv.file[0].preview = "teleport".into();
    inv.file[1].id = inv.file[2].id.clone();
    inv.file[3].paths = vec!["accounts.json".into()];
    inv.file[4].strict = true;
    let p = inv.problems().join("\n");
    assert!(p.contains("unknown preview action"), "{p}");
    assert!(p.contains("used twice"), "{p}");
    assert!(p.contains("has no base"), "{p}");
    assert!(p.contains("strict row"), "{p}");
}

#[test]
fn rows_keep_their_promises() {
    let inv = inventory();
    // The strict rows are the ones the plan calls strict: jobs, items, mcp.json, and the frozen in-repo files.
    let mut strict: Vec<&str> = inv
        .file
        .iter()
        .filter(|r| r.strict)
        .map(|r| r.id.as_str())
        .collect();
    strict.sort();
    assert_eq!(
        strict,
        [
            "jobs-files",
            "mcp-config",
            "project-files",
            "repo-project",
            "repo-runs"
        ]
    );
    for r in inv.file.iter().filter(|r| r.strict && r.sidecar.is_some()) {
        assert!(
            r.sidecar.as_deref().unwrap().contains(".v3.")
                || r.sidecar.as_deref().unwrap().ends_with(".v3.json"),
            "{}",
            r.id
        );
    }
    // Account folders are referenced, never copied (R3), and the secrets are never copied raw.
    let acc = inv.file.iter().find(|r| r.id == "account-folders").unwrap();
    assert_eq!(
        (acc.preview.as_str(), acc.p4.as_str()),
        ("reference", "reference")
    );
    // The import moves jobs, it does not copy them (plan §2.6).
    for id in [
        "jobs-files",
        "jobs-state",
        "jobs-history",
        "jobs-run-records",
    ] {
        assert_eq!(
            inv.file.iter().find(|r| r.id == id).unwrap().preview,
            "move",
            "{id}"
        );
    }
    // The three settings keys the plan's mapping omits are carried over to v3 with the same meaning.
    let kept = inv
        .file
        .iter()
        .find(|r| r.id == "cfg-carried-over")
        .unwrap();
    assert_eq!(kept.preview, "copy");
    assert_eq!(kept.p4, "adopt");
}

#[test]
fn settings_rows_list_keys_the_fixture_settings_hold() {
    let inv = inventory();
    let (dir, _) = home();
    let file = dir
        .path()
        .join("Library/Application Support/Faustian/User/settings.json");
    let text = fs::read_to_string(file).unwrap();
    let json = parse_jsonc(&text);
    let obj = json.as_object().expect("settings.json is an object");
    let mut covered = 0;
    for r in inv.file.iter().filter(|r| r.format == "setting") {
        for k in r.keys.as_ref().unwrap() {
            assert!(
                obj.contains_key(k),
                "{}: the fixture settings.json has no {k}",
                r.id
            );
            covered += 1;
        }
    }
    // Every faustian.* key the fixture holds is in some row (a key with no row is an unclassified setting).
    let listed: Vec<&String> = inv
        .file
        .iter()
        .filter(|r| r.format == "setting")
        .flat_map(|r| r.keys.iter().flatten())
        .collect();
    for k in obj.keys().filter(|k| k.starts_with("faustian.")) {
        assert!(listed.contains(&k), "{k} has no settings row");
    }
    assert!(
        covered >= 57,
        "all 57 faustian.* settings of v2's package.json are covered, got {covered}"
    );
}

/// JSON with `//` comments (what the editor writes): comment lines dropped.
fn parse_jsonc(text: &str) -> serde_json::Value {
    let body: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("not JSON: {e}\n{body}"))
}

#[test]
fn fixture_files_are_what_their_row_says() {
    let inv = inventory();
    let (dir, created) = home();
    let repos = repo_roots(&created);
    let mut checked = 0;
    for rel in &created {
        let full = dir.path().join(rel);
        if fs::symlink_metadata(&full)
            .unwrap()
            .file_type()
            .is_symlink()
        {
            continue;
        }
        let text = fs::read_to_string(&full).unwrap_or_default();
        for r in inv.rows_for(rel, &repos) {
            let name = rel.rsplit('/').next().unwrap();
            if name.ends_with(".jsonl") {
                for (n, line) in text
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| !l.trim().is_empty())
                {
                    serde_json::from_str::<serde_json::Value>(line)
                        .unwrap_or_else(|e| panic!("{rel}:{}: {e}", n + 1));
                }
                checked += 1;
            } else if name.ends_with(".json") && r.format != "jsonc" {
                let v: serde_json::Value =
                    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"));
                if r.format == "json-array" {
                    assert!(v.is_array(), "{rel} is an array");
                }
                checked += 1;
            } else if r.format == "jsonc" && name.ends_with(".json") {
                parse_jsonc(&text);
                checked += 1;
            } else if r.format == "md-frontmatter" && name.ends_with(".md") {
                assert!(
                    text.starts_with("---\n") && text[4..].contains("\n---\n"),
                    "{rel} has front matter"
                );
                for key in ["id:", "status:", "rev:"] {
                    assert!(text.contains(key), "{rel} has {key}");
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 30, "only {checked} files were checked");
}

/// The fixtures are the bytes Faustian 2 writes (LF). A checkout that converts line endings (Windows with
/// core.autocrlf) would hand every test CRLF; the root `.gitattributes` says `-text` for them, and this
/// fails with that cause instead of a front-matter panic if it ever stops holding. The generator copies
/// bytes (`fs::copy`) and writes `.git/HEAD` as bytes, so what is generated is what is checked in.
#[test]
fn generated_files_are_the_checked_in_bytes_with_no_line_ending_conversion() {
    let attributes = fs::read_to_string(root().join(".gitattributes")).unwrap_or_default();
    assert!(
        attributes.lines().any(
            |l| l.split_whitespace().collect::<Vec<_>>() == ["migrate/v2-fixtures/**", "-text"]
        ),
        ".gitattributes must say `migrate/v2-fixtures/** -text`"
    );
    let (dir, created) = home();
    let fixtures = faustian_v2home::fixture_home(&root());
    let mut compared = 0;
    for rel in &created {
        let from = fixtures.join(rel);
        let to = dir.path().join(rel);
        if !from.is_file() || fs::symlink_metadata(&to).unwrap().file_type().is_symlink() {
            continue; // made by the generator (links, .git)
        }
        let bytes = fs::read(&to).unwrap();
        assert_eq!(
            bytes,
            fs::read(&from).unwrap(),
            "{rel} is copied byte for byte"
        );
        assert!(
            !bytes.contains(&b'\r'),
            "{rel} holds a carriage return: the checkout converted its line endings (see .gitattributes)"
        );
        compared += 1;
    }
    assert!(compared >= 60, "only {compared} files compared");
    let head = fs::read(dir.path().join("work/demo-repo/.git/HEAD")).unwrap();
    assert_eq!(
        head, b"ref: refs/heads/main\n",
        "the generated .git/HEAD is exact"
    );
}

#[test]
fn fixtures_hold_no_secret_and_no_real_path() {
    let (dir, created) = home();
    for rel in &created {
        let full = dir.path().join(rel);
        if fs::symlink_metadata(&full)
            .unwrap()
            .file_type()
            .is_symlink()
        {
            continue;
        }
        let text = fs::read_to_string(&full).unwrap_or_default();
        for bad in [
            "/Users/",
            "C:\\Users",
            "sk-ant-",
            "eyJ",
            "BEGIN PRIVATE KEY",
            "@gmail.com",
            "@ekinadademir",
        ] {
            assert!(!text.contains(bad), "{rel} holds {bad:?}");
        }
    }
}

#[test]
fn the_home_has_the_modes_and_links_v2_makes() {
    let (dir, created) = home();
    // Modes and links are checked on Unix only (Windows has neither); the folder is only read there.
    #[cfg(not(unix))]
    drop(dir);
    assert!(
        created.contains(&".local/bin/faustian".to_string())
            && created.contains(&"work/demo-repo/CLAUDE.md".to_string())
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| {
            fs::metadata(dir.path().join(p))
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        assert_eq!(mode(".faustian/mcp.json"), 0o600);
        assert_eq!(mode(".faustian/remote/key.json"), 0o600);
        assert_eq!(mode(".faustian/bin/faustian-mcp"), 0o755);
        let link = fs::read_link(dir.path().join("work/demo-repo/CLAUDE.md")).unwrap();
        assert_eq!(link, Path::new("AGENTS.md"));
        assert!(
            fs::metadata(dir.path().join("work/demo-repo/CLAUDE.md"))
                .unwrap()
                .is_file(),
            "CLAUDE.md leads to AGENTS.md"
        );
        assert!(
            fs::metadata(dir.path().join(".local/bin/faustian"))
                .unwrap()
                .is_file(),
            "the faustian link leads to the launcher"
        );
    }
}

#[test]
fn the_generator_is_deterministic_and_the_scaffold_is_not_faustians() {
    let (_, a) = home();
    let (_, b) = home();
    assert_eq!(a, b);
    let fixtures = read_fixtures(&root()).unwrap();
    for s in fixtures
        .scaffold
        .iter()
        .chain(std::iter::once(&"work/demo-repo/.git/HEAD".to_string()))
    {
        assert!(
            !s.contains(".faustian"),
            "{s}: scaffold is never inside a .faustian folder"
        );
    }
    // The scaffold matches only what it should: nothing of Faustian's own.
    let inv = inventory();
    let repos = repo_roots(&a);
    for f in a
        .iter()
        .filter(|f| fixtures.scaffold.iter().any(|p| glob::matches(p, f)))
    {
        assert!(
            inv.rows_for(f, &repos).is_empty(),
            "{f} is scaffold and also has a row"
        );
    }
}

#[test]
fn no_file_belongs_to_two_rows() {
    let inv = inventory();
    let (_, created) = home();
    let repos = repo_roots(&created);
    for f in &created {
        let rows = inv.rows_for(f, &repos);
        assert!(
            rows.len() <= 1,
            "{f} matches {:?}",
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>()
        );
    }
}
