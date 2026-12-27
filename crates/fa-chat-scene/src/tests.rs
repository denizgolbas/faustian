use std::collections::HashMap;

use serde_json::json;

use crate::{
    checks::{CLAUDE_DOT, Seen, agent_texts, parse_probe, streamed, styled, type_and_send},
    files::{Files, URLS, boot_js, csp},
};

#[test]
fn the_origin_serves_the_page_the_shim_the_bridge_and_v2s_files() {
    let mut v2 = HashMap::new();
    v2.insert("chat.js".to_string(), b"// v2".to_vec());
    v2.insert("shared/tokens.css".to_string(), b":root{}".to_vec());
    let f = Files::new(v2, &json!({ "lang": "tr", "send": "Gönder" }));
    let (ct, page) = f.get("/index.html").unwrap();
    assert!(ct.starts_with("text/html"));
    let page = String::from_utf8(page.into_owned()).unwrap();
    for src in [
        "/bridge.js",
        URLS.compat,
        "/chat/boot.js",
        "/v2/chat.js",
        URLS.pane_css,
    ] {
        assert!(page.contains(src), "{src}");
    }
    // fa-chat-pane's own rules, served as CSS.
    let (ct, css) = f.get(URLS.pane_css).unwrap();
    assert!(ct.starts_with("text/css"));
    let css = String::from_utf8_lossy(&css);
    assert!(css.contains("[data-act=\"commands\"]"));
    // The composer's "+" is wired (attach.pick): drawn as design/'s clip, not hidden.
    assert!(
        !css.split('}')
            .any(|rule| rule.contains("[data-act=\"attach\"]") && rule.contains("display: none"))
    );
    assert!(
        f.get("/chat/compat.js")
            .unwrap()
            .1
            .starts_with(b"\"use strict\"")
    );
    assert!(f.get("/bridge.js").is_some());
    assert_eq!(&*f.get("/v2/chat.js").unwrap().1, b"// v2");
    assert!(
        f.get("/v2/shared/tokens.css")
            .unwrap()
            .0
            .starts_with("text/css")
    );
    assert!(f.get("/v2/missing.js").is_none());
    assert!(f.get("/../etc/passwd").is_none());
    let boot = String::from_utf8(f.get("/chat/boot.js").unwrap().1.into_owned()).unwrap();
    assert!(boot.contains("Gönder"));
}

#[test]
fn boot_and_csp_keep_scripts_out_of_markup() {
    assert!(!boot_js(&json!({ "x": "</script>" })).contains("</script>"));
    let c = csp();
    // The app's CSP, unchanged: v2's style attributes must work without 'unsafe-inline'.
    assert_eq!(c, s1_bridge::origin::CSP);
    assert!(!c.contains("unsafe-inline"));
    assert!(c.contains("script-src 'self'"));
    assert!(!c.contains("unsafe-eval"));
}

#[test]
fn the_probe_and_the_stream_checks_read_what_they_should() {
    let raw = serde_json::to_string(&r#"{"log":"hi\necho: x","input":"draft","bar":""}"#).unwrap();
    let seen = parse_probe(&raw).unwrap();
    assert_eq!(
        (seen.input.as_str(), seen.log.contains("echo: x")),
        ("draft", true)
    );
    assert!(parse_probe("not json").is_none());
    let raw = serde_json::to_string(
        r#"{"log":"","input":"","bar":"","dot":{"style":"background:#d97757","bg":"rgb(217, 119, 87)"}}"#,
    )
    .unwrap();
    let seen = parse_probe(&raw).unwrap();
    assert!(styled(&seen, CLAUDE_DOT), "{seen:?}");
    let mut dropped = seen.clone();
    dropped.dot_bg = "rgb(120, 120, 130)".into();
    assert!(
        !styled(&dropped, CLAUDE_DOT),
        "the stylesheet's colour, not the attribute's"
    );
    assert!(!styled(&Seen::default(), CLAUDE_DOT), "no dot drawn");
    let u =
        json!({ "items": [{ "kind": "user", "text": "a" }, { "kind": "agent", "text": "ec" }] });
    assert_eq!(agent_texts(&u), vec!["ec".to_string()]);
    let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(streamed(&p(&["", "ec", "echo"]), "echo").is_ok());
    assert!(
        streamed(&p(&["echo"]), "echo").is_err(),
        "one piece is no stream"
    );
    assert!(streamed(&p(&["ec", "xx", "echo"]), "echo").is_err());
    assert!(streamed(&p(&["ec", "ech"]), "echo").is_err());
    assert!(
        type_and_send("a\"b").contains(r#""a\"b""#),
        "typed text is a JSON string"
    );
}
