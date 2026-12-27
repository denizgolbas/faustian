//! The first message an item's agents get (v2's `extension/workitems/prompts.js`): a worker
//! starting it (`workerPrompt`: the item, where it belongs, the results it builds on, and how to
//! report), a planner breaking it down (`plannerPrompt`), a reviewer checking it
//! (`reviewerPrompt`). Written for the agent, in English, as v2 writes it, word for word: v2 and v3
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
    let numbered = numbered(&c.criteria);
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

fn numbered(criteria: &[&str]) -> String {
    criteria
        .iter()
        .enumerate()
        .map(|(i, t)| format!("{}. {t}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

fn or_none(description: &str) -> &str {
    if description.is_empty() {
        "(no description)"
    } else {
        description
    }
}

/// What the planner's prompt says.
pub struct Planner<'a> {
    pub project_title: &'a str,
    pub item: Named<'a>,
    pub criteria: Vec<&'a str>,
    /// Planning the project's goal, not an item of it.
    pub is_root: bool,
    /// From the root down; only their titles are said.
    pub ancestors: Vec<Named<'a>>,
    /// The items already under it.
    pub children: Vec<Named<'a>>,
    pub limit: usize,
}

const PLANNER_SIZES: &str = "## How to size items\n\
- A leaf is work for one agent chat, roughly an hour or two.\n\
- At most four levels under the item.\n\
- Every leaf has acceptance criteria that can be checked.\n\
- Dependencies only where order matters.\n\
- Give each leaf a size: S (under an hour), M (an hour or two) or L (more; consider splitting it).";

const PLANNER_ANSWER: &str = "## How to answer\n\
If you have the `faustian` MCP tools, use create_items. Otherwise end your reply with one fenced block like this (two spaces per level):\n\
```faustian-items\n\
- Login page\n  \
Email and password sign-in on the web app.\n  \
- [ ] Signing in with a valid account lands on the dashboard.\n  \
size: M\n  \
after: Auth API\n  \
- Form validation\n    \
- [ ] A wrong password shows an error under the field.\n\
- Auth API\n  \
- [ ] The API returns a session token.\n\
```\n\
Your items arrive as drafts. The user edits them and accepts the plan; when the user asks you to change the plan, answer with the whole block again.\n\
When you must ask the user to choose before planning further, end your reply with a block like this, one question per line, its options after `|`:\n\
```faustian-choices\n\
1. How do customers pay by card? | POS device | Payment link | Both\n\
```";

/// The planner's first message: the goal, where the item sits, how to size items, how to answer.
pub fn planner(c: &Planner) -> String {
    let (what, whose) = if c.is_root {
        ("the project", "its goal")
    } else {
        ("an item of the project", "the item")
    };
    let heading = if c.is_root {
        "Goal".to_string()
    } else {
        format!("Item {}", c.item.number)
    };
    let criteria = if c.criteria.is_empty() {
        String::new()
    } else {
        format!("\n\nAcceptance criteria:\n{}", numbered(&c.criteria))
    };
    let chain = if c.ancestors.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = c
            .ancestors
            .iter()
            .map(|a| format!("- {}", a.title))
            .collect();
        format!("## Where it belongs\n{}", lines.join("\n"))
    };
    let existing = if c.children.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = c
            .children
            .iter()
            .map(|x| format!("- {} {} ({})", x.number, x.title, x.status))
            .collect();
        format!("## Items already under it\n{}", lines.join("\n"))
    };
    let text = [
        format!(
            "You are planning {what} \"{}\". Break {whose} below into a tree of work items. Do not change any files.",
            c.project_title
        ),
        format!(
            "## {heading}: {}\n{}{criteria}",
            c.item.title,
            or_none(c.item.description)
        ),
        chain,
        existing,
        PLANNER_SIZES.to_string(),
        PLANNER_ANSWER.to_string(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    cut_middle(&text, c.limit)
}

/// What the agent that did the work says of one criterion (v2's `claims`).
pub struct Claim<'a> {
    pub met: bool,
    pub evidence: &'a str,
}

/// One file the branch changed, as `git diff --name-status` says it.
pub struct Changed<'a> {
    pub status: &'a str,
    pub path: &'a str,
}

/// What the reviewer's prompt says.
pub struct Reviewer<'a> {
    pub project_title: &'a str,
    pub item: Named<'a>,
    pub criteria: Vec<&'a str>,
    /// Per criterion, in order; `None` where the agent said nothing of it.
    pub claims: Vec<Option<Claim<'a>>>,
    pub branch: &'a str,
    pub base: &'a str,
    pub files: Vec<Changed<'a>>,
    pub may_accept: bool,
    pub limit: usize,
}

/// The reviewer's first message: the criteria, the agent's claims and summary, the files changed.
pub fn reviewer(c: &Reviewer) -> String {
    let crit = c
        .criteria
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let said = match c.claims.get(i).and_then(Option::as_ref) {
                Some(claim) => format!(
                    " (the agent says: {}{})",
                    if claim.met { "met" } else { "not met" },
                    if claim.evidence.is_empty() {
                        String::new()
                    } else {
                        format!(", {}", claim.evidence)
                    }
                ),
                None => String::new(),
            };
            format!("{}. {t}{said}", i + 1)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let on = if c.branch.is_empty() {
        String::new()
    } else {
        format!(" on the branch {}, compared with {}", c.branch, c.base)
    };
    let files = if c.files.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = c
            .files
            .iter()
            .take(200)
            .map(|f| format!("{} {}", f.status, f.path))
            .collect();
        format!("## Files changed\n{}", lines.join("\n"))
    };
    let answer = [
        "## How to answer",
        "If you have the `faustian` MCP tools, use submit_review. Otherwise end your reply with lines like these:",
        "`ITEM: finding: high src/login.js:42 The error is shown as a toast, not under the field.` (severity: high, medium or low)",
        "`ITEM: verdict: accept` or `ITEM: verdict: reopen: <what must change>`",
        if c.may_accept {
            "Your verdict is applied."
        } else {
            "Your verdict is a recommendation; the user decides."
        },
    ]
    .join("\n");
    let text = [
        format!(
            "You are reviewing item {} \"{}\" of the project \"{}\". Another agent did the work{on}. You are in its worktree; read the code and run what helps, but do not change files.",
            c.item.number, c.item.title, c.project_title
        ),
        format!("## The item\n{}", or_none(c.item.description)),
        if crit.is_empty() {
            String::new()
        } else {
            format!("## Acceptance criteria\n{crit}")
        },
        if c.item.result.is_empty() {
            String::new()
        } else {
            format!("## The agent's summary\n{}", cut_middle(c.item.result, 3000))
        },
        files,
        answer,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    cut_middle(&text, c.limit)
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
