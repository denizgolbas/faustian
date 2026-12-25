//! Strict JSON reading and the canonical form every signature covers.
//!
//! A signed document (`keys.json`, a feed) carries its signature in a `sig` member. The
//! signature covers the canonical JSON (RFC 8785, JCS) of the document without `sig`:
//! object members sorted by their UTF-16 code units, no white space, strings escaped as
//! `JSON.stringify` does, numbers in ECMAScript form.
//!
//! **Duplicate keys are refused.** With duplicates, two readers could see two different
//! documents behind one signature (one keeps the first value, the other the last).
//!
//! Numbers: integers of any size that `serde_json` holds, and finite non-integers whose
//! magnitude is in [1e-6, 1e21). The feed only has rollout fractions there; anything that would
//! need ECMAScript's exponent form is refused rather than risk a second encoding.

use std::fmt;

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// Parse JSON, refusing duplicate object keys anywhere in the document.
pub fn parse_strict(bytes: &[u8]) -> Result<Value, String> {
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let v = StrictValue
        .deserialize(&mut de)
        .map_err(|e| e.to_string())?;
    de.end().map_err(|e| e.to_string())?;
    Ok(v)
}

struct StrictValue;

impl<'de> DeserializeSeed<'de> for StrictValue {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("number is not finite"))
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }
    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(v) = seq.next_element_seed(StrictValue)? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(k) = map.next_key::<String>()? {
            if out.contains_key(&k) {
                return Err(de::Error::custom(format!("duplicate key {k:?}")));
            }
            let v = map.next_value_seed(StrictValue)?;
            out.insert(k, v);
        }
        Ok(Value::Object(out))
    }
}

/// The canonical bytes of `v` (RFC 8785).
pub fn canonical(v: &Value) -> Result<Vec<u8>, String> {
    let mut out = String::new();
    write(v, &mut out)?;
    Ok(out.into_bytes())
}

/// The canonical bytes of a signed document: everything except its top-level `sig` member.
pub fn signed_bytes(doc: &Value) -> Result<Vec<u8>, String> {
    let Value::Object(m) = doc else {
        return Err("a signed document must be a JSON object".into());
    };
    let mut m = m.clone();
    m.remove("sig");
    canonical(&Value::Object(m))
}

fn write(v: &Value, out: &mut String) -> Result<(), String> {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number(n)?),
        Value::String(s) => out.push_str(&serde_json::to_string(s).map_err(|e| e.to_string())?),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out)?;
            }
            out.push(']');
        }
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).map_err(|e| e.to_string())?);
                out.push(':');
                write(&m[k], out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn number(n: &Number) -> Result<String, String> {
    if let Some(u) = n.as_u64() {
        return Ok(u.to_string());
    }
    if let Some(i) = n.as_i64() {
        return Ok(i.to_string());
    }
    let f = n.as_f64().ok_or("number out of range")?;
    if f == 0.0 {
        return Ok("0".into());
    }
    let a = f.abs();
    if !(1e-6..1e21).contains(&a) {
        return Err(format!(
            "number {f} needs an exponent; not allowed in signed JSON"
        ));
    }
    // Rust's Display prints the shortest round-trip digits without an exponent and without a
    // trailing ".0", which is ECMAScript's Number::toString in this range.
    Ok(format!("{f}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> String {
        String::from_utf8(canonical(&parse_strict(s.as_bytes()).unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn sorts_and_strips_white_space() {
        assert_eq!(
            c(r#"{ "b": [1, 2, {"z":true, "a": null}], "a": "x" }"#),
            r#"{"a":"x","b":[1,2,{"a":null,"z":true}]}"#
        );
    }

    #[test]
    fn numbers_take_ecmascript_form() {
        assert_eq!(
            c("[1.0, 0.5, 0.1, -0.0, 100, 1e2, 0.000001]"),
            "[1,0.5,0.1,0,100,100,0.000001]"
        );
        assert!(canonical(&parse_strict(b"[1e-7]").unwrap()).is_err());
        assert!(canonical(&parse_strict(b"[1e21]").unwrap()).is_err());
    }

    #[test]
    fn strings_escape_like_json_stringify() {
        assert_eq!(c(r#"["\u0001\n\"\\é€/"]"#), "[\"\\u0001\\n\\\"\\\\é€/\"]");
    }

    #[test]
    fn keys_sort_by_utf16_units() {
        // U+FF61 sorts after U+1F600 by UTF-16 (0xFF61 > 0xD83D) but before it by code point.
        assert_eq!(
            c("{\"\u{1F600}\":1,\"\u{FF61}\":2}"),
            "{\"\u{1F600}\":1,\"\u{FF61}\":2}"
        );
    }

    #[test]
    fn duplicate_keys_are_refused_at_any_depth() {
        assert!(parse_strict(br#"{"a":1,"a":2}"#).is_err());
        assert!(parse_strict(br#"{"x":[{"a":1,"a":1}]}"#).is_err());
        assert!(parse_strict(br#"{"a":1} trailing"#).is_err());
    }

    #[test]
    fn signed_bytes_leave_out_sig_only() {
        let v = parse_strict(br#"{"v":1,"sig":{"x":1},"z":{"sig":2}}"#).unwrap();
        assert_eq!(signed_bytes(&v).unwrap(), br#"{"v":1,"z":{"sig":2}}"#);
    }
}
