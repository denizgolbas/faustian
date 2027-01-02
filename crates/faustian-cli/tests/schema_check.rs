//! The test-side validator and `schema-compat` (tests/support/schema.rs) against the real schema,
//! with a red case for each rule.

mod support;

use serde_json::{Value, json};
use support::schema::{KEYWORDS, Validator, compat};

/// The checked-in file (tree.rs checks it is what this build generates): a `required` taken
/// out of it lets a document without that field through, and the refusals below go red.
fn schema() -> Value {
    serde_json::from_str(&std::fs::read_to_string("../../schema/cli-output.v1.json").unwrap())
        .unwrap()
}

/// Each keyword the validator checks, in a schema of its own: a value that fits and one that
/// does not.
#[test]
fn each_keyword_passes_a_good_value_and_refuses_a_bad_one() {
    let cases = [
        ("type", json!({"type": "integer"}), json!(3), json!("3")),
        (
            "properties",
            json!({"type": "object", "properties": {"a": {"type": "string"}}}),
            json!({"a": "x", "b": 1}),
            json!({"a": 1}),
        ),
        (
            "required",
            json!({"type": "object", "required": ["a"]}),
            json!({"a": 1}),
            json!({"b": 1}),
        ),
        (
            "additionalProperties",
            json!({"type": "object", "properties": {"a": true}, "additionalProperties": false}),
            json!({"a": 1}),
            json!({"a": 1, "b": 2}),
        ),
        (
            "items",
            json!({"type": "array", "items": {"type": "integer"}}),
            json!([1, 2]),
            json!([1, "x"]),
        ),
        (
            "$ref",
            json!({"$defs": {"N": {"type": "integer"}}, "$ref": "#/$defs/N"}),
            json!(1),
            json!("x"),
        ),
        (
            "allOf",
            json!({"allOf": [{"type": "integer"}, {"minimum": 0}]}),
            json!(1),
            json!(-1),
        ),
        // Exactly one: -1 fits only the first; 1 fits both.
        (
            "oneOf",
            json!({"oneOf": [{"type": "integer"}, {"minimum": 0}]}),
            json!(-1),
            json!(1),
        ),
        (
            "anyOf",
            json!({"anyOf": [{"type": "integer"}, {"type": "null"}]}),
            json!(null),
            json!("x"),
        ),
        ("const", json!({"const": 1}), json!(1), json!(2)),
        ("enum", json!({"enum": ["a", "b"]}), json!("a"), json!("c")),
        ("minimum", json!({"minimum": 0}), json!(0), json!(-1)),
        ("maximum", json!({"maximum": 9}), json!(9), json!(10)),
        (
            "minLength",
            json!({"minLength": 2}),
            json!("ab"),
            json!("a"),
        ),
        (
            "maxLength",
            json!({"maxLength": 2}),
            json!("ab"),
            json!("abc"),
        ),
        (
            "format",
            json!({"type": "integer", "format": "uint8"}),
            json!(255),
            json!(256),
        ),
    ];
    for (word, schema, good, bad) in &cases {
        let v = Validator::new(schema);
        assert_eq!(
            v.errors(good),
            Vec::<String>::new(),
            "{word}: {good} fits {schema}"
        );
        assert!(
            !v.errors(bad).is_empty(),
            "{word}: {bad} does not fit {schema}"
        );
    }
    let covered: Vec<&str> = cases.iter().map(|c| c.0).collect();
    for word in KEYWORDS {
        assert!(covered.contains(word), "{word}: no good and bad case");
    }
}

#[test]
fn documents_the_cli_writes_are_valid() {
    let s = schema();
    let v = Validator::new(&s);
    for doc in [
        json!({"v": 1, "type": "status", "ok": true, "running": false}),
        json!({"v": 1, "type": "status", "ok": true, "running": true, "protocol": 4, "phone": false,
            "windows": [{"id": "c3", "label": "faustian-app", "chats": 2, "proven": true}],
            "chats": {"total": 2, "working": 1, "waiting": 0, "idle": 1}, "version": "3.0.0", "headless": false}),
        json!({"v": 1, "type": "chat.list", "ok": true, "chats": [{"key": "w:c1", "window": "w", "nickname": "N",
            "tool": "claude", "toolName": "Claude Code", "account": "Work", "folder": "/p", "state": "idle",
            "waitingPermission": false, "autoApprove": false, "title": "t"}]}),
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
            json!({"v": 1, "type": "job.list", "ok": true, "jobs": []}),
            "no such type in this build",
        ),
        (
            json!({"v": 1, "type": "status", "ok": true, "running": true, "chats": 2}),
            "status's chats are v2's counts, not the hub's number",
        ),
        (
            json!({"v": 1, "type": "chat.list", "ok": true, "chats": [{"key": "w:c1"}]}),
            "a chat has v2's fields",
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
            s["$defs"]["job.list"] = json!({"type": "object"});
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
