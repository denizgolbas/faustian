//! The string shapes of ledger fields (schema `x-formats`), checked by hand.
//!
//! The shared validators (`faustian_proto::validate`) know types, lengths and enums but no
//! patterns, so the shapes are checked here from the generated table of which field has which.
//! The messages are the ones `hub/review-ledger` gives, word for word.

use crate::generated::SHAPES;
use crate::ids::{BlobRef, ChangeSetId, ContentHash, HunkId, RelPath, Sha256, is_color};
use serde_json::Value;

/// Whether `text` has the shape `format` names; `None` for a format this build does not know.
pub fn fits(format: &str, text: &str) -> Option<bool> {
    Some(match format {
        "ulid" => text.parse::<ChangeSetId>().is_ok(),
        "hunk" => text.parse::<HunkId>().is_ok(),
        "sha256" => text.parse::<Sha256>().is_ok(),
        "sha256-or-absent" => matches!(text.parse(), Ok(BlobRef::Stored(_) | BlobRef::Absent)),
        "sha256-absent-unknown" => text.parse::<BlobRef>().is_ok(),
        "hash16" => text.parse::<ContentHash>().is_ok(),
        "color" => is_color(text),
        "path" => text.parse::<RelPath>().is_ok(),
        _ => return None,
    })
}

fn check(value: &Value, steps: &[&str], format: &str, at: &mut String) -> Result<(), String> {
    let Some((step, rest)) = steps.split_first() else {
        return match value {
            Value::String(text) if fits(format, text) == Some(false) => {
                Err(format!("{at} is not a valid {format}"))
            }
            // Another type, or a format from a newer schema: not this check's business.
            _ => Ok(()),
        };
    };
    let len = at.len();
    if *step == "[]" {
        if let Value::Array(list) = value {
            for (i, entry) in list.iter().enumerate() {
                at.push_str(&format!("[{i}]"));
                check(entry, rest, format, at)?;
                at.truncate(len);
            }
        }
    } else if let Some(field) = value.get(step) {
        at.push('.');
        at.push_str(step);
        check(field, rest, format, at)?;
        at.truncate(len);
    }
    Ok(())
}

/// The first string of `value` (a value of the def `def`) that has not the shape its field
/// asks for, as `"<def>.<field> is not a valid <format>"`; `Ok` when every one fits. Absent and
/// null fields, and fields of another type, are left to the validator.
pub fn check_shapes(def: &str, value: &Value) -> Result<(), String> {
    for (owner, steps, format) in SHAPES {
        if *owner == def {
            check(value, steps, format, &mut def.to_string())?;
        }
    }
    Ok(())
}
