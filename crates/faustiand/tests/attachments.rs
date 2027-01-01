//! A message's attachments (`agent.start`, `chat.send`): a file by its path and a pasted image
//! go to the agent beside the text (a link, an image block; a link to the kept image when the
//! agent takes no images), as pasted bytes of another type do (a link with its type); the user
//! item says each, and is saved; pasted bytes, and a file from outside the chat's folder, are
//! copied into the folder's `.faustian/attachments` (v2's saveDropped). What cannot be taken is
//! refused with a code and args, and nothing is kept or shown.

mod guard;

use base64::Engine as _;
use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env("FAUSTIAN_TEST_OPS", "1"),
    );
    o
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

/// The agent's answer that starts with "echo: <start>", once the chat is idle.
async fn answer(c: &HubClient, chat: &str, start: &str) -> String {
    let want = format!("echo: {start}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                .await
                .unwrap();
            let said = p["items"].as_array().unwrap().iter().find_map(|i| {
                i["text"]
                    .as_str()
                    .filter(|t| i["kind"] == "agent" && t.starts_with(&want))
                    .map(str::to_string)
            });
            if let Some(s) = said.filter(|_| p["meta"]["state"] == "idle") {
                return s;
            }
        }
    })
    .await
    .expect("answered in time")
}

/// The chat's meta now.
async fn meta(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 1}))
        .await
        .unwrap()["meta"]
        .clone()
}

/// The chat's user item with `text`.
async fn user_item(c: &HubClient, chat: &str, text: &str) -> Value {
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    p["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "user" && i["text"] == text)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The copies kept in `folder` (its `.faustian/attachments`, less its `.gitignore`).
fn kept(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder.join(".faustian").join("attachments"))
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n != ".gitignore")
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_takes_files_and_pasted_images_to_the_agent() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    let plain = dir.path().join("work-no-images");
    for d in [&work, &plain] {
        std::fs::create_dir_all(d).unwrap();
    }
    let notes = work.join("my notes.txt");
    std::fs::write(&notes, "remember\n").unwrap();
    let png: &[u8] = b"\x89PNG\r\n\x1a\n";
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    let image = json!({"name": "shot.png", "mimeType": "image/png", "data": data});
    let c = HubClient::connect(opts(&root)).await.unwrap();

    // The first message: a file and an image, each to the agent and in its user item.
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "look",
                "attachments": [{"path": notes.to_string_lossy()}, image]}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let said = answer(&c, &chat, "look").await;
    // file:///w/my%20notes.txt; on Windows file:///C:/w/my%20notes.txt (forward slashes).
    let path = notes
        .to_string_lossy()
        .replace('\\', "/")
        .replace(' ', "%20");
    let uri = if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    };
    assert_eq!(
        said,
        format!("echo: look [link my notes.txt {uri}] [image image/png, 8 bytes]")
    );
    let item = user_item(&c, &chat, "look").await;
    let atts = item["attachments"].as_array().expect("attachments").clone();
    assert_eq!(
        atts[0],
        json!({"kind": "file", "name": "my notes.txt", "path": notes.to_string_lossy(),
            "rel": "my notes.txt"}),
        "a file in the chat's folder is not copied"
    );
    assert_eq!(
        (
            &atts[1]["kind"],
            &atts[1]["name"],
            &atts[1]["mimeType"],
            &atts[1]["size"]
        ),
        (
            &json!("image"),
            &json!("shot.png"),
            &json!("image/png"),
            &json!(8)
        )
    );
    let at = Path::new(atts[1]["path"].as_str().unwrap()).to_path_buf();
    assert_eq!(
        at,
        work.join(".faustian").join("attachments").join("shot.png")
    );
    assert_eq!(
        (&atts[1]["rel"], &atts[1]["kept"]),
        (&json!(".faustian/attachments/shot.png"), &json!(true))
    );
    assert_eq!(std::fs::read(&at).unwrap(), png, "its bytes are kept");
    serde_json::from_value::<faustian_proto::generated::types::UserItem>(item.clone()).unwrap();

    // To an agent that takes no images: a link to the kept image.
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": plain.to_string_lossy()}),
        )
        .await
        .unwrap();
    let other = r["chat"].as_str().unwrap().to_string();
    c.call_raw(
        "chat.send",
        json!({"chat": other, "text": "see", "attachments": [image]}),
    )
    .await
    .unwrap();
    let said = answer(&c, &other, "see").await;
    assert!(
        said.starts_with("echo: see [link .faustian/attachments/shot.png file://")
            && said.ends_with("/work-no-images/.faustian/attachments/shot.png image/png]"),
        "{said}"
    );

    // Waiting behind a running turn: the meta says how many attachments each waiting message
    // has, and one with them is not taken into the turn; it goes as its own.
    c.call_raw("chat.send", json!({"chat": chat, "text": "slow"}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while meta(&c, &chat).await["state"] != "running" {
            check.tick().await;
        }
    })
    .await
    .expect("the slow turn runs");
    for (text, attachments) in [("plain", json!([])), ("with", json!([image, image]))] {
        c.call_raw(
            "chat.send",
            json!({"chat": chat, "text": text, "queue": true, "attachments": attachments}),
        )
        .await
        .unwrap();
    }
    let m = meta(&c, &chat).await;
    assert_eq!(
        (&m["queued"], &m["queuedAttachments"], &m["queuedSteerable"]),
        (
            &json!(["plain", "with"]),
            &json!([0, 2]),
            &json!([true, false])
        ),
        "{m}"
    );
    serde_json::from_value::<faustian_proto::generated::types::ChatMeta>(m).unwrap();
    match c
        .call_raw(
            "chat.steer",
            json!({"chat": chat, "index": 1, "text": "with"}),
        )
        .await
    {
        Err(faustian_link::LinkError::Hub {
            code: Some(faustian_proto::ErrorCode::Refused),
            ..
        }) => {}
        other => panic!("refused, not {other:?}"),
    }
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    answer(&c, &chat, "with").await;
    assert!(
        meta(&c, &chat).await.get("queuedAttachments").is_none(),
        "none waits"
    );

    // Pasted bytes of another type (a page knows no path): kept as a file, a link with its type.
    let pdf = base64::engine::general_purpose::STANDARD.encode(b"%PDF-1.7\n");
    c.call_raw(
        "chat.send",
        json!({"chat": chat, "text": "read", "attachments": [
            {"name": "plan.pdf", "mimeType": "application/pdf", "data": pdf},
            {"name": "old.bmp", "mimeType": "image/bmp", "data": data},
            {"data": pdf},
        ]}),
    )
    .await
    .unwrap();
    let said = answer(&c, &chat, "read").await;
    let item = user_item(&c, &chat, "read").await;
    let atts = item["attachments"].as_array().expect("attachments").clone();
    let mut want = String::from("echo: read");
    for (a, (name, mime, size, file)) in atts.iter().zip([
        ("plan.pdf", "application/pdf", 9, "plan.pdf"),
        ("old.bmp", "image/bmp", 8, "old.bmp"),
        ("pasted file", "application/octet-stream", 9, "pasted-file"),
    ]) {
        assert_eq!(
            (&a["kind"], &a["name"], &a["mimeType"], &a["size"]),
            (&json!("file"), &json!(name), &json!(mime), &json!(size)),
            "{a}"
        );
        let at = Path::new(a["path"].as_str().unwrap()).to_path_buf();
        assert_eq!(at, work.join(".faustian").join("attachments").join(file));
        let rel = format!(".faustian/attachments/{file}");
        assert_eq!(a["rel"], json!(rel));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&at).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "private, never executable: {mode:o}");
        }
        let uri = faustiand::attach::file_uri(&at);
        want.push_str(&format!(" [link {rel} {uri} {mime}]"));
    }
    assert_eq!(atts.len(), 3);
    assert_eq!(said, want);
    serde_json::from_value::<faustian_proto::generated::types::UserItem>(item.clone()).unwrap();

    // A start refused after its attachments were checked keeps none, and leaves the user's file.
    let before = kept(&work).len();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "no/such", "folder": work.to_string_lossy(), "prompt": "x",
                "attachments": [{"path": notes.to_string_lossy()},
                    {"name": "plan.pdf", "mimeType": "application/pdf", "data": pdf}]}),
        )
        .await;
    assert!(r.is_err(), "{r:?}");
    assert_eq!(kept(&work).len(), before, "the pasted file goes");
    assert!(notes.exists(), "the user's own file stays");

    // What cannot be taken: refused, saying why; nothing kept, nothing shown. The most a file
    // may be is the limit registry's chat.dropMax (50 MB; 1 here), which the refusal names.
    c.call_raw("test.limit", json!({"key": "chat.dropMax", "value": 1}))
        .await
        .unwrap();
    let before = kept(&work).len();
    let refused = |attachments: Value| {
        let c = &c;
        let chat = chat.clone();
        async move {
            match c
                .call_raw(
                    "chat.send",
                    json!({"chat": chat, "text": "refused", "attachments": attachments}),
                )
                .await
            {
                Err(faustian_link::LinkError::Hub {
                    code: Some(faustian_proto::ErrorCode::BadArgs),
                    detail,
                    ..
                }) => Value::Object(detail.expect("a detail")),
                other => panic!("refused as BAD_ARGS, not {other:?}"),
            }
        }
    };
    let gone = work.join("gone.txt");
    let many: Vec<Value> = (0..11)
        .map(|_| json!({"path": notes.to_string_lossy()}))
        .collect();
    const MB: u64 = 1024 * 1024;
    let big = base64::engine::general_purpose::STANDARD.encode(vec![0u8; MB as usize + 1]);
    let big_on_disk = work.join("big.bin");
    std::fs::write(&big_on_disk, vec![0u8; MB as usize + 1]).unwrap();
    for (attachments, want) in [
        (
            json!(many),
            json!({"code": "attachment_too_many", "args": {"max": 10}}),
        ),
        (
            json!([image, {"path": gone.to_string_lossy()}]),
            json!({"code": "attachment_missing", "args": {"path": gone.to_string_lossy()}}),
        ),
        (
            json!([{"path": "notes.txt"}]),
            json!({"code": "attachment_missing", "args": {"path": "notes.txt"}}),
        ),
        (
            json!([{"name": "a.txt", "mimeType": "text", "data": data}]),
            json!({"code": "attachment_bad_type", "args": {"name": "a.txt", "mimeType": "text"}}),
        ),
        (
            json!([{"name": "big.zip", "mimeType": "application/zip", "data": big}]),
            json!({"code": "attachment_too_large",
                "args": {"name": "big.zip", "size": MB + 1, "max": MB, "setting": "chat.dropMax"}}),
        ),
        (
            json!([{"path": big_on_disk.to_string_lossy()}]),
            json!({"code": "attachment_too_large",
                "args": {"name": "big.bin", "size": MB + 1, "max": MB, "setting": "chat.dropMax"}}),
        ),
        (
            json!([{"name": "a.png", "mimeType": "image/png", "data": "not base64!"}]),
            json!({"code": "attachment_bad_data", "args": {"name": "a.png"}}),
        ),
        (
            json!([{"name": "big.png", "mimeType": "image/png", "data": big}]),
            json!({"code": "attachment_too_large",
                "args": {"name": "big.png", "size": MB + 1, "max": MB, "setting": "chat.dropMax"}}),
        ),
    ] {
        assert_eq!(refused(attachments).await, want);
    }
    assert_eq!(
        kept(&work).len(),
        before,
        "nothing kept for a refused message"
    );
    assert!(
        user_item(&c, &chat, "refused").await.is_null(),
        "nothing shown"
    );

    // Saved with the chat: a later hub has the attachments.
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let item = user_item(&c, &chat, "look").await;
    assert_eq!(
        item["attachments"].as_array().map(Vec::len),
        Some(2),
        "{item}"
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deleted_chat_takes_the_images_it_alone_kept_and_no_file_of_the_user() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let notes = work.join("notes.txt");
    std::fs::write(&notes, "remember\n").unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\n");
    let image = |name: &str| json!({"name": name, "mimeType": "image/png", "data": data});
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let start = |prompt: &'static str, attachments: Value| {
        let c = &c;
        let work = work.clone();
        async move {
            let r = c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": work.to_string_lossy(),
                        "prompt": prompt, "attachments": attachments}),
                )
                .await
                .unwrap();
            let chat = r["chat"].as_str().unwrap().to_string();
            answer(c, &chat, prompt).await;
            let item = user_item(c, &chat, prompt).await;
            let path = item["attachments"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == "image")
                .map(|a| std::path::PathBuf::from(a["path"].as_str().unwrap()))
                .unwrap();
            (chat, path)
        }
    };
    let forget = |chat: String| {
        let c = &c;
        async move {
            c.call_raw("chat.forget", json!({"chat": chat}))
                .await
                .unwrap();
        }
    };
    let (alone, mine) = start(
        "one",
        json!([{"path": notes.to_string_lossy()}, image("a.png")]),
    )
    .await;
    let (old, shared) = start("two", json!([image("b.png")])).await;
    // Put in the same folder by someone else (the user, another hub): not this delete's, nor a
    // link there to the user's file.
    let copies = work.join(".faustian").join("attachments");
    let stray = copies.join("stray.png");
    std::fs::write(&stray, b"x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&notes, copies.join("link.png")).unwrap();
    assert_eq!(
        mine.parent(),
        Some(copies.as_path()),
        "copied into the chat's folder"
    );

    // Handed over: the new chat's transcript says where the image is.
    let r = c
        .call_raw("chat.handover", json!({"chat": old, "account": "other"}))
        .await
        .unwrap();
    let new = r["chat"].as_str().unwrap().to_string();
    answer(&c, &new, "You are taking over work").await;

    forget(alone).await;
    assert!(!mine.exists(), "its own image goes");
    assert!(notes.exists(), "a file attached by its path is the user's");
    assert!(shared.exists() && stray.exists(), "not another chat's");

    forget(old).await;
    assert!(
        shared.exists(),
        "the chat it was handed over to still names it"
    );
    forget(new).await;
    assert!(!shared.exists(), "named by none now");
    assert!(stray.exists() && notes.exists());
    #[cfg(unix)]
    assert!(std::fs::symlink_metadata(copies.join("link.png")).is_ok());
    assert!(
        copies.join(".gitignore").exists(),
        "the folder still ignores itself"
    );
    stop(c, &root).await;
}

/// A HEIC picture (`tests/fixtures/heic/red.heic`, 16×16, made by macOS's sips): one the hub
/// copies becomes a real JPEG on macOS, as v2's saveDropped made it: pasted, an image the agent
/// gets as `image/jpeg`; a file from outside the folder (an HDR screenshot named `.jpg`), a JPEG
/// file. One sips cannot read is kept as it came, named `.heic`, and the chat says so in words.
/// On Windows and Linux none is turned: each is kept as `.heic` and the chat says there is no
/// converter here. The message goes all the same, and nothing half made is left.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_heic_picture_becomes_a_jpeg_on_macos_and_the_chat_says_when_it_cannot() {
    const HEIC: &[u8] = include_bytes!("fixtures/heic/red.heic");
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    let outside = dir.path().join("outside");
    for d in [&work, &outside] {
        std::fs::create_dir_all(d).unwrap();
    }
    let shot = outside.join("Screenshot.jpg");
    std::fs::write(&shot, HEIC).unwrap();
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let mut broken = b"\0\0\0\x18ftypheic".to_vec();
    broken.extend_from_slice(&[7; 64]);
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "look",
            "attachments": [
                {"name": "photo.HEIC", "mimeType": "image/heic", "data": b64(HEIC)},
                {"path": shot.to_string_lossy()},
                {"name": "broken.heic", "mimeType": "image/heic", "data": b64(&broken)},
            ]}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let said = answer(&c, &chat, "look").await;
    let item = user_item(&c, &chat, "look").await;
    serde_json::from_value::<faustian_proto::generated::types::UserItem>(item.clone()).unwrap();
    let atts = item["attachments"].as_array().expect("attachments").clone();
    let part = |a: &Value| {
        (
            a["kind"].as_str().unwrap_or("").to_string(),
            a["name"].as_str().unwrap_or("").to_string(),
            a["mimeType"].as_str().unwrap_or("").to_string(),
            a["rel"].as_str().unwrap_or("").to_string(),
        )
    };
    let parts: Vec<_> = atts.iter().map(part).collect();
    let p = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    let notes: Vec<(String, String)> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["code"] == "attachment_not_converted")
        .map(|i| {
            let text = i["text"].as_str().unwrap_or("");
            assert!(
                text.contains("is a HEIC picture") && text.ends_with("so it goes as a file."),
                "{i}"
            );
            (
                i["args"]["name"].as_str().unwrap_or("").to_string(),
                i["args"]["reason"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    let mut kept = kept(&work);
    kept.sort();
    let at = |rel: &str| work.join(rel);
    let s = |v: &str| v.to_string();
    if cfg!(target_os = "macos") {
        assert_eq!(
            parts,
            [
                (
                    s("image"),
                    s("photo.HEIC"),
                    s("image/jpeg"),
                    s(".faustian/attachments/photo.jpg")
                ),
                (
                    s("file"),
                    s("Screenshot.jpg"),
                    s("image/jpeg"),
                    s(".faustian/attachments/Screenshot.jpg")
                ),
                (
                    s("file"),
                    s("broken.heic"),
                    s("image/heic"),
                    s(".faustian/attachments/broken.heic")
                ),
            ]
        );
        for a in &atts[..2] {
            let bytes = std::fs::read(at(a["rel"].as_str().unwrap())).unwrap();
            assert_eq!(&bytes[..3], [0xFF, 0xD8, 0xFF], "a real JPEG: {a}");
            assert_eq!(a["size"], json!(bytes.len()), "{a}");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let mode = std::fs::metadata(at(a["rel"].as_str().unwrap()))
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o777, 0o600, "the user's alone: {a}");
            }
        }
        assert!(
            said.starts_with("echo: look [image image/jpeg, "),
            "the agent gets a JPEG: {said}"
        );
        assert_eq!(notes, [(s("broken.heic"), s("failed"))]);
        assert_eq!(
            kept,
            ["Screenshot.jpg", "broken.heic", "photo.jpg"],
            "nothing half made"
        );
    } else {
        assert_eq!(
            parts,
            [
                (
                    s("file"),
                    s("photo.HEIC"),
                    s("image/heic"),
                    s(".faustian/attachments/photo.heic")
                ),
                (
                    s("file"),
                    s("Screenshot.jpg"),
                    s(""),
                    s(".faustian/attachments/Screenshot.heic")
                ),
                (
                    s("file"),
                    s("broken.heic"),
                    s("image/heic"),
                    s(".faustian/attachments/broken.heic")
                ),
            ]
        );
        assert_eq!(
            std::fs::read(at(".faustian/attachments/photo.heic")).unwrap(),
            HEIC,
            "kept as it came"
        );
        assert!(!said.contains("[image"), "no image block of a HEIC: {said}");
        assert_eq!(
            notes,
            [
                (s("photo.HEIC"), s("no_converter")),
                (s("Screenshot.jpg"), s("no_converter")),
                (s("broken.heic"), s("no_converter")),
            ]
        );
        assert_eq!(kept, ["Screenshot.heic", "broken.heic", "photo.heic"]);
    }
    stop(c, &root).await;
}
