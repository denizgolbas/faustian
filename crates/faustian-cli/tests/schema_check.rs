//! The test-side validator and `schema-compat` (tests/support/schema.rs) against the real schema,
//! with a red case for each rule.

mod support;

use serde_json::{Value, json};
use support::schema::{Validator, compat};

fn schema() -> Value {
    serde_json::from_str(&faustian_cli::docs::cli_output_schema_text()).unwrap()
}

#[test]
fn documents_the_cli_writes_are_valid() {
    let s = schema();
    let v = Validator::new(&s);
    for doc in [
        json!({"v": 1, "type": "status", "ok": true, "running": false}),
        json!({"v": 1, "type": "status", "ok": true, "running": true, "protocol": 4, "chats": 2}),
        json!({"v": 1, "type": "error", "ok": false, "error": {"code": "no-chat", "message": "m", "exit": 4, "detail": {"what": "chat"}}}),
        json!({"v": 1, "type": "event", "event": "end", "seq": 3, "reason": "idle"}),
        json!({"v": 1, "type": "call", "ok": true, "op": "hub.status", "data": {"anything": [1, "x"]}}),
        json!({"v": 1, "type": "version", "ok": true, "version": "0.0.0", "protocol": 4, "minProtocol": 3, "schema": 1, "channel": "preview", "hub": {"running": false}}),
        json!({"v": 1, "type": "schema", "ok": true, "name": "ops", "schema": {}}),
    ] {
        assert_eq!(v.errors(&doc), Vec::<String>::new(), "{doc}");
    }
}

#[test]
fn documents_that_break_the_schema_are_refused() {
    let s = schema();
    let v = Validator::new(&s);
    for (doc, why) in [
        (
            json!({"type": "status", "ok": true, "running": false}),
            "v is missing",
        ),
        (
            json!({"v": 2, "type": "status", "ok": true, "running": false}),
            "v is 1",
        ),
        (
            json!({"v": 1, "type": "status", "ok": true}),
            "running is required",
        ),
        (
            json!({"v": 1, "type": "status", "ok": "yes", "running": true}),
            "ok is a boolean",
        ),
        (
            json!({"v": 1, "type": "status", "ok": false, "running": true}),
            "a success has ok: true",
        ),
        (
            json!({"v": 1, "type": "error", "ok": true, "error": {"code": "x", "message": "m", "exit": 1}}),
            "an error has ok: false",
        ),
        (
            json!({"v": 1, "type": "error", "ok": false, "error": {"code": "x", "exit": 1}}),
            "error.message",
        ),
        (
            json!({"v": 1, "type": "error", "ok": false, "error": {"code": "x", "message": "m", "exit": "1"}}),
            "exit is an integer",
        ),
        (
            json!({"v": 1, "type": "chat.list", "ok": true, "chats": []}),
            "no such type in this build",
        ),
        (
            json!({"v": 1, "type": "version", "ok": true, "version": "0", "protocol": -1, "minProtocol": 3, "schema": 1, "channel": "p", "hub": {"running": false}}),
            "uint32",
        ),
        (
            json!({"v": 1, "type": "event", "seq": 3}),
            "event is required",
        ),
    ] {
        assert!(!v.errors(&doc).is_empty(), "{why}: {doc}");
    }
    // A keyword the validator does not know is an error, never skipped.
    let odd = json!({"$defs": {}, "type": "object", "patternProperties": {"^x": true}});
    assert!(Validator::new(&odd).errors(&json!({"x": 1}))[0].contains("patternProperties"));
}

#[test]
fn schema_compat_refuses_what_breaks_v1() {
    let old = schema();
    assert_eq!(compat(&old, &old), Vec::<String>::new());

    let change = |f: &dyn Fn(&mut Value)| {
        let mut new = old.clone();
        f(&mut new);
        compat(&old, &new)
    };
    // Additive: a new document type, a new field, a field made required.
    assert!(
        change(&|s| {
            s["$defs"]["chat.list"] = json!({"type": "object"});
        })
        .is_empty()
    );
    assert!(
        change(&|s| {
            s["$defs"]["StatusDoc"]["properties"]["epoch"] = json!({"type": "integer"});
        })
        .is_empty()
    );
    assert!(
        change(&|s| {
            s["$defs"]["VersionHub"]["required"]
                .as_array_mut()
                .unwrap()
                .push(json!("version"));
        })
        .is_empty()
    );
    // Breaking.
    for (why, f) in [
        (
            "a type removed",
            Box::new(|s: &mut Value| {
                s["$defs"].as_object_mut().unwrap().remove("version");
            }) as Box<dyn Fn(&mut Value)>,
        ),
        (
            "a field removed",
            Box::new(|s: &mut Value| {
                s["$defs"]["VersionDoc"]["properties"]
                    .as_object_mut()
                    .unwrap()
                    .remove("channel");
            }),
        ),
        (
            "a field no longer required",
            Box::new(|s: &mut Value| {
                s["$defs"]["StatusDoc"]["required"] = json!([]);
            }),
        ),
        (
            "a type widened",
            Box::new(|s: &mut Value| {
                s["$defs"]["StatusDoc"]["properties"]["running"]["type"] =
                    json!(["boolean", "null"]);
            }),
        ),
        (
            "a type changed",
            Box::new(|s: &mut Value| {
                s["$defs"]["VersionDoc"]["properties"]["version"]["type"] = json!("integer");
            }),
        ),
        (
            "a const changed",
            Box::new(|s: &mut Value| {
                s["$defs"]["error"]["properties"]["ok"]["const"] = json!(true);
            }),
        ),
    ] {
        assert!(!change(&*f).is_empty(), "{why}");
    }
    // A major bump (v 2) may break anything.
    assert!(
        change(&|s| {
            s["$defs"]["envelope"]["properties"]["v"]["const"] = json!(2);
            s["$defs"].as_object_mut().unwrap().remove("version");
        })
        .is_empty()
    );
}
