//! Fuzz target for multi-cursor editing: random base text, selections and actions (typing,
//! backspace, delete, edits by another author, added selections) run on a buffer and on the
//! independent model in `src/model.rs`; any difference or panic is a finding.
#![no_main]

use std::ops::Range;

use kod_select::{SelectionSet, delete_backward, delete_forward, insert_at_selections};
use kod_text::{Author, Buffer, BufferId, Operation, Rope};
use libfuzzer_sys::fuzz_target;

#[path = "../../src/model.rs"]
#[allow(dead_code)]
mod model;
use model::{Action, check};

const CHARS: [&str; 8] = ["a", "b", " ", "\n", "é", "€", "😀", "c"];

/// Reads bytes as a small program. Running out of bytes ends it.
struct Input<'a>(&'a [u8]);

impl Input<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (&b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(b)
    }

    fn per_mille(&mut self) -> Option<u16> {
        Some((u16::from(self.byte()?) << 8 | u16::from(self.byte()?)) % 1001)
    }

    fn text(&mut self, max: u8) -> Option<String> {
        let n = self.byte()? % (max + 1);
        (0..n)
            .map(|_| Some(CHARS[usize::from(self.byte()? % 8)]))
            .collect()
    }
}

/// Base text, selections (per-mille pairs), actions.
type Program = (String, Vec<(u16, u16)>, Vec<Action>);

fn decode(data: &[u8]) -> Option<Program> {
    let mut input = Input(data);
    let base = input.text(80)?;
    let mut raw = Vec::new();
    for _ in 0..1 + input.byte()? % 16 {
        raw.push((input.per_mille()?, input.per_mille()?));
    }
    let mut actions = Vec::new();
    while let Some(kind) = input.byte() {
        let action = match kind % 13 {
            0..=4 => Action::Type(input.text(3)?),
            5..=7 => Action::Backspace,
            8..=9 => Action::Delete,
            10..=11 => {
                let (a, b) = (input.per_mille()?, input.per_mille()?);
                Action::Remote(a.min(b), a.max(b), input.text(4)?)
            }
            _ => Action::Add(input.per_mille()?, input.per_mille()?),
        };
        actions.push(action);
    }
    Some((base, raw, actions))
}

fuzz_target!(|data: &[u8]| {
    let Some((base, raw, actions)) = decode(data) else {
        return;
    };
    if let Err(e) = check(&base, &raw, &actions) {
        panic!("{e}");
    }
});
