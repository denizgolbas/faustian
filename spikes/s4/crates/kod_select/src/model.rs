//! The independent model for multi-cursor editing, shared by the proptest (`tests.rs`) and the
//! fuzz target (`fuzz/fuzz_targets/multi_cursor.rs`), which both include this file by path.
//!
//! The model is a `String` and a list of `(start, end)` byte ranges. It knows nothing of anchors,
//! fragments or ropes: it edits the string directly and moves the ranges by the rules written in
//! the crate docs. [`check`] runs the same actions on the model and on a real buffer and reports
//! the first difference. The including module must have in scope: `Range`, `Author`, `Buffer`,
//! `BufferId`, `Operation`, `Rope`, `SelectionSet`, `insert_at_selections`, `delete_backward`,
//! `delete_forward`.

use super::*;

#[derive(Clone, Debug)]
pub struct Model {
    pub text: String,
    /// Sorted, merged by the same rule as the crate's docs.
    pub sel: Vec<(usize, usize)>,
}

impl Model {
    pub fn new(text: &str, raw: &[(usize, usize)]) -> Self {
        let mut sel: Vec<(usize, usize)> = raw
            .iter()
            .map(|&(a, b)| {
                let (a, b) = (floor(text, a), floor(text, b));
                (a.min(b), a.max(b))
            })
            .collect();
        if sel.is_empty() {
            sel.push((0, 0));
        }
        let mut m = Model {
            text: text.to_string(),
            sel,
        };
        m.merge();
        m
    }

    pub fn merge(&mut self) {
        self.sel.sort();
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (s, e) in self.sel.drain(..) {
            if let Some(last) = out.last_mut() {
                let touching_cursor = s == last.1 && (s == e || last.0 == last.1);
                if s < last.1 || touching_cursor {
                    last.1 = last.1.max(e);
                    continue;
                }
            }
            out.push((s, e));
        }
        self.sel = out;
    }

    /// Replaces `edits` (sorted, disjoint) in the text; each selection becomes a cursor after its
    /// edit's new text. Returns how many edits change something.
    pub fn local(&mut self, edits: Vec<((usize, usize), String)>) -> usize {
        let mut text = String::new();
        let mut cursors = Vec::new();
        let mut at = 0;
        let mut changed = 0;
        for ((a, b), t) in &edits {
            text.push_str(&self.text[at..*a]);
            text.push_str(t);
            cursors.push((text.len(), text.len()));
            at = *b;
            if a != b || !t.is_empty() {
                changed += 1;
            }
        }
        text.push_str(&self.text[at..]);
        if changed > 0 {
            self.text = text;
            self.sel = cursors;
            self.merge();
        }
        changed
    }

    pub fn insert(&mut self, t: &str) -> usize {
        let edits = self.sel.iter().map(|&r| (r, t.to_string())).collect();
        self.local(edits)
    }

    pub fn backspace(&mut self) -> usize {
        let edits = self
            .sel
            .iter()
            .map(|&(s, e)| {
                let s = if s == e && s > 0 {
                    self.text[..s].char_indices().last().unwrap().0
                } else {
                    s
                };
                ((s, e), String::new())
            })
            .collect();
        self.local(edits)
    }

    pub fn delete(&mut self) -> usize {
        let edits = self
            .sel
            .iter()
            .map(|&(s, e)| {
                let e = if s == e && e < self.text.len() {
                    e + self.text[e..].chars().next().unwrap().len_utf8()
                } else {
                    e
                };
                ((s, e), String::new())
            })
            .collect();
        self.local(edits)
    }

    /// Someone else replaces `a..b` with `t`. A cursor is a left-biased point; a selection starts
    /// right-biased and ends left-biased.
    pub fn remote(&mut self, a: usize, b: usize, t: &str) {
        let shift = |c: usize| c - (b - a) + t.len();
        let left = |c: usize| {
            if c <= a {
                c
            } else if c <= b {
                a
            } else {
                shift(c)
            }
        };
        let right = |c: usize| {
            if c < a {
                c
            } else if c < b {
                a
            } else {
                shift(c)
            }
        };
        self.text.replace_range(a..b, t);
        for sel in &mut self.sel {
            *sel = if sel.0 == sel.1 {
                let c = left(sel.0);
                (c, c)
            } else {
                let (s, e) = (right(sel.0), left(sel.1));
                (s.min(e), s.max(e))
            };
        }
        self.merge();
    }
}

pub fn floor(text: &str, mut o: usize) -> usize {
    o = o.min(text.len());
    while !text.is_char_boundary(o) {
        o -= 1;
    }
    o
}

#[derive(Clone, Debug)]
pub enum Action {
    Type(String),
    Backspace,
    Delete,
    /// Someone else replaces a range (start and end as fractions of the length, in 1/1000).
    Remote(u16, u16, String),
    /// Add a selection (fractions of the length).
    Add(u16, u16),
}

/// A char boundary at `per_mille` / 1000 of `text`.
pub fn at(text: &str, per_mille: u16) -> usize {
    floor(text, text.len() * per_mille as usize / 1000)
}

/// Runs `actions` on the model and on a buffer holding `base` with selections over `raw` (pairs
/// of per-mille positions), and compares them after every action: the text, the selections, and
/// that each command made exactly one op (with one range per selection that changed something)
/// or none. At the end the log is replayed into a new buffer. `Err` names the first difference.
pub fn check(base: &str, raw: &[(u16, u16)], actions: &[Action]) -> Result<(), String> {
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(base), Author::Replay).unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let agent = buffer
        .intern_author(Author::Cli {
            client: "model-agent".into(),
        })
        .unwrap();
    let raw: Vec<(usize, usize)> = raw
        .iter()
        .map(|&(a, b)| (at(base, a), at(base, b)))
        .collect();
    let mut model = Model::new(base, &raw);
    let mut sel = SelectionSet::from_offsets(&buffer, raw.iter().map(|&(a, b)| a..b));
    let same = |buffer: &Buffer, sel: &SelectionSet, model: &Model, after: &dyn std::fmt::Debug| {
        if buffer.text() != model.text {
            return Err(format!(
                "text after {after:?}: {:?} != model {:?}",
                buffer.text(),
                model.text
            ));
        }
        let got: Vec<Range<usize>> = sel.all(buffer).iter().map(|s| s.start..s.end).collect();
        let want: Vec<Range<usize>> = model.sel.iter().map(|&(s, e)| s..e).collect();
        if got != want {
            return Err(format!(
                "selections after {after:?}: {got:?} != model {want:?}"
            ));
        }
        Ok(())
    };
    same(&buffer, &sel, &model, &"setup")?;

    for action in actions {
        let ops = buffer.operations().len();
        let local = match action {
            Action::Type(t) => Some((
                model.insert(t),
                insert_at_selections(&mut buffer, &mut sel, t, user),
            )),
            Action::Backspace => Some((
                model.backspace(),
                delete_backward(&mut buffer, &mut sel, user),
            )),
            Action::Delete => Some((model.delete(), delete_forward(&mut buffer, &mut sel, user))),
            Action::Remote(a, b, t) => {
                let (a, b) = (at(&model.text, *a), at(&model.text, *b));
                model.remote(a, b, t);
                buffer.edit(agent, [(a..b, t.as_str())]).unwrap();
                sel.refresh(&buffer);
                None
            }
            Action::Add(a, b) => {
                let (a, b) = (at(&model.text, *a), at(&model.text, *b));
                model.sel.push((a.min(b), a.max(b)));
                model.merge();
                sel.add(&buffer, a..b);
                None
            }
        };
        if let Some((changed, step)) = local {
            match step {
                Some(step) => {
                    let Some(Operation::Edit {
                        id, ranges, author, ..
                    }) = buffer.operations().last()
                    else {
                        return Err(format!("{action:?}: no op in the log"));
                    };
                    if buffer.operations().len() != ops + 1
                        || step.op != *id
                        || step.ranges != changed
                        || ranges.len() != changed
                        || *author != user
                    {
                        return Err(format!(
                            "{action:?}: {} ops (was {ops}), {} ranges, model changed {changed}",
                            buffer.operations().len(),
                            ranges.len()
                        ));
                    }
                }
                None if changed != 0 || buffer.operations().len() != ops => {
                    return Err(format!("{action:?}: no step, model changed {changed}"));
                }
                None => {}
            }
        }
        same(&buffer, &sel, &model, action)?;
    }

    let mut replay = Buffer::new(BufferId(2), Rope::from_str(base), Author::Replay).unwrap();
    replay.intern_author(Author::User).unwrap();
    replay
        .intern_author(Author::Cli {
            client: "model-agent".into(),
        })
        .unwrap();
    for op in buffer.operations() {
        replay.apply(op).map_err(|e| format!("replay: {e}"))?;
    }
    if replay.text() != buffer.text() {
        return Err("replay gives another text".into());
    }
    buffer.check_invariants();
    Ok(())
}
