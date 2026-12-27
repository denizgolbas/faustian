//! The first message an item's agent gets when it starts (v2's `workerPrompt`,
//! `extension/workitems/prompts.js`): the item, where it belongs, the results it builds on, and
//! how to report. Written for the agent, in English, as v2 writes it, word for word: v2 and v3
//! start an item's agent the same way. Kept under a limit; long parts are cut from the middle.
//! Lengths are counted as JavaScript counts them (UTF-16 units), so the cuts fall where v2's do.

/// v2's `contextChars` by default.
pub const LIMIT: usize = 12000;

const WORKER_PROTOCOL: &str = "How to report: if you have the `faustian` MCP tools (set_status, attach_result, request_review, ask_user, set_flags), use them.\n\
Otherwise end your reply with lines like these, each on its own line at the very end:\n\
`ITEM: done: <a one-line summary of what you did>` when the item is finished,\n\
`ITEM: review: <a note for the reviewer>` to ask for a review,\n\
`ITEM: ask: <your question>` when you need the user to decide something,\n\
`ITEM: flag: +risky -needs-design` to add or remove flags.";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The first `n` units of `s`.
fn head(s: &[u16], n: usize) -> String {
    String::from_utf16_lossy(&s[..n.min(s.len())])
}

/// `text` cut to `max` units by taking out its middle (v2's `cutMiddle`).
pub fn cut_middle(text: &str, max: usize) -> String {
    let s = units(text);
    if s.len() <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(20);
    let front = keep.div_ceil(2);
    let back = keep / 2;
    format!(
        "{}\n[…]\n{}",
        String::from_utf16_lossy(&s[..front]),
        String::from_utf16_lossy(&s[s.len() - back..])
    )
}

/// One item the prompt names: its outline number, title, status, description and result.
pub struct Named<'a> {
    pub number: &'a str,
    pub title: &'a str,
    pub status: &'a str,
    pub description: &'a str,
    pub result: &'a str,
}

/// What the worker's prompt says.
pub struct Worker<'a> {
    pub project_title: &'a str,
    pub item: Named<'a>,
    pub criteria: Vec<&'a str>,
    /// From the root down.
    pub ancestors: Vec<Named<'a>>,
    pub deps: Vec<Named<'a>>,
    pub siblings: Vec<Named<'a>>,
    pub branch: &'a str,
    pub worktree: &'a str,
    pub limit: usize,
}

/// The context a worker gets when it starts an item.
pub fn worker(c: &Worker) -> String {
    let head_text = [
        format!(
            "You are working on item {} \"{}\" of the project \"{}\", which Faustian keeps as a tree of work items.",
            c.item.number, c.item.title, c.project_title
        ),
        if c.branch.is_empty() {
            "Do not edit anything under .faustian/project/: Faustian keeps the project there."
                .to_string()
        } else {
            format!(
                "You are in your own git worktree {}, on the branch {}. Commit your work on this branch. Do not edit anything under .faustian/project/: Faustian keeps the project there and reads your item through its tools.",
                c.worktree, c.branch
            )
        },
    ]
    .join("\n");
    let numbered = c
        .criteria
        .iter()
        .enumerate()
        .map(|(i, t)| format!("{}. {t}", i + 1))
        .collect::<Vec<_>>()
        .join("\n");
    let item = [
        "## Your item".to_string(),
        if c.item.description.is_empty() {
            "(no description)".to_string()
        } else {
            c.item.description.to_string()
        },
        if c.criteria.is_empty() {
            String::new()
        } else {
            format!("\n## Acceptance criteria\n{numbered}")
        },
    ]
    .join("\n");
    let chain = if c.ancestors.is_empty() {
        String::new()
    } else {
        let lines = c
            .ancestors
            .iter()
            .map(|a| {
                let number = if a.number.is_empty() {
                    String::new()
                } else {
                    format!("{} ", a.number)
                };
                let description = if a.description.is_empty() {
                    String::new()
                } else {
                    format!(": {}", cut_middle(a.description, 600))
                };
                format!("- {number}{}{description}", a.title)
            })
            .collect::<Vec<_>>()
            .join("\n");
        format!("## Where it belongs\n{lines}")
    };
    let results = |list: &[Named], title: &str| {
        if list.is_empty() {
            return String::new();
        }
        let lines = list
            .iter()
            .map(|x| {
                let result = if x.result.is_empty() {
                    String::new()
                } else {
                    format!(": {}", cut_middle(x.result, 800))
                };
                format!("- {} {} ({}){result}", x.number, x.title, x.status)
            })
            .collect::<Vec<_>>()
            .join("\n");
        format!("## {title}\n{lines}")
    };
    // The item itself and how to report always fit; ancestors and results share what is left.
    let fixed = [head_text.as_str(), item.as_str(), WORKER_PROTOCOL].join("\n\n");
    let middle = [
        chain,
        results(&c.deps, "Results of the items this one depends on"),
        results(&c.siblings, "Done or accepted items beside this one"),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    let room = c.limit.saturating_sub(units(&fixed).len() + 8);
    let middle = if middle.is_empty() {
        String::new()
    } else {
        cut_middle(&middle, room)
    };
    let all = [head_text, item, middle, WORKER_PROTOCOL.to_string()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    head(&units(&all), c.limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_goes_when_too_long() {
        assert_eq!(cut_middle("short", 10), "short");
        let long = "a".repeat(30) + &"b".repeat(30);
        let cut = cut_middle(&long, 40);
        // 40 - 20 = 20 kept: 10 from each end.
        assert_eq!(cut, format!("{}\n[…]\n{}", "a".repeat(10), "b".repeat(10)));
    }
}
