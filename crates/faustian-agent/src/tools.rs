//! The agents an account can be of, and how each one is signed in (v2's
//! `extension/core/agents.js` `TOOLS`): its program, the environment variable that points it at an
//! account's own folder, the tool's own sign-in command, and how the hub sees that it is signed
//! in. Only Claude Code runs chats in v3 so far; the others are signed in and shown.
//!
//! Faustian never reads, writes or moves a sign-in: of a tool's sign-in file only whether it is
//! there is looked at ([`Tool::signed_in`]), the file is not opened. Where its being there does
//! not say it (OpenCode's file holds one sign-in per model provider; Antigravity keeps its one in
//! the system's keyring), the hub does not know, and says nothing.

use std::path::Path;

/// How the hub sees that an account of a tool is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Claude Code: its `.claude.json` names an account ([`crate::signed_in`]).
    Claude,
    /// The tool's sign-in file is there, at this path in the account's folder. Not opened.
    File(&'static str),
    /// Nothing in the folder says it.
    Unknown,
}

/// An agent an account can be of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    /// As `accounts.json` names it (`tool`).
    pub id: &'static str,
    /// As the user reads it.
    pub name: &'static str,
    /// The program, looked for on the program search.
    pub program: &'static str,
    /// The variable that points the tool at an account's folder; none for a tool with one
    /// sign-in for the whole computer (Antigravity), whose account has no folder.
    pub env: Option<&'static str>,
    /// The tool's own sign-in command, after the program.
    pub login: &'static [&'static str],
    pub seen: Seen,
    /// Its colour, the one its first account is shown in (v2's `TOOL_COLORS`).
    pub color: &'static str,
    /// Where a tool with one sign-in for the whole computer keeps it, under the home (v2's
    /// `TOOLS[id].home`): its card's `directory`. None for the others.
    pub home: Option<&'static str>,
}

/// Claude Code, the one tool v3 runs chats with.
pub const CLAUDE: Tool = Tool {
    id: "claude",
    name: "Claude Code",
    program: "claude",
    env: Some("CLAUDE_CONFIG_DIR"),
    login: &[],
    seen: Seen::Claude,
    color: "#d97757",
    home: None,
};

/// The seven, in v2's order.
pub const TOOLS: [Tool; 7] = [
    CLAUDE,
    Tool {
        id: "codex",
        name: "Codex",
        program: "codex",
        env: Some("CODEX_HOME"),
        // A link and a one-time code to open in any browser: the everyday one, with whatever
        // account is open there, is not opened by itself.
        login: &["login", "--device-auth"],
        seen: Seen::File("auth.json"),
        color: "#10a37f",
        home: None,
    },
    Tool {
        id: "gemini",
        name: "Gemini CLI",
        program: "gemini",
        env: Some("GEMINI_CLI_HOME"),
        login: &[],
        seen: Seen::File(".gemini/oauth_creds.json"),
        color: "#4f8cfa",
        home: None,
    },
    Tool {
        id: "grok",
        name: "Grok",
        program: "grok",
        env: Some("GROK_HOME"),
        login: &["login"],
        seen: Seen::File("auth.json"),
        color: "#c2c8d0",
        home: None,
    },
    // OpenCode keeps its data, its sign-ins among it, under XDG_DATA_HOME: an account's folder
    // is its own. It also works with no sign-in, on its free models.
    Tool {
        id: "opencode",
        name: "OpenCode",
        program: "opencode",
        env: Some("XDG_DATA_HOME"),
        login: &["auth", "login"],
        seen: Seen::Unknown,
        color: "#fab283",
        home: None,
    },
    // DeepSeek runs on OpenCode, with its API key as OpenCode's DeepSeek sign-in.
    Tool {
        id: "deepseek",
        name: "DeepSeek",
        program: "opencode",
        env: Some("XDG_DATA_HOME"),
        login: &["auth", "login", "--provider", "deepseek"],
        seen: Seen::Unknown,
        color: "#4d6bfe",
        home: None,
    },
    // One sign-in, in the system's keyring: no folder to point it at.
    Tool {
        id: "antigravity",
        name: "Antigravity",
        program: "agy",
        env: None,
        login: &["acp", "--login"],
        seen: Seen::Unknown,
        color: "#9a7bf7",
        home: Some(".gemini"),
    },
];

/// The tool `id` names; none for one Faustian does not know.
pub fn tool(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

impl Tool {
    /// Whether the account with the folder `dir` is signed in, as far as its folder says; `None`
    /// when it does not say ([`Seen::Unknown`]). A sign-in file is only looked for, never opened.
    pub fn signed_in(&self, dir: &Path) -> Option<bool> {
        match self.seen {
            Seen::Claude => Some(crate::signed_in(dir)),
            Seen::File(f) => Some(dir.join(f).symlink_metadata().is_ok()),
            Seen::Unknown => None,
        }
    }

    /// The command that signs the account with the folder `dir` in, to paste as it is in a
    /// terminal (PowerShell on Windows): the tool's own sign-in with its variable set to the
    /// folder, quoted. Claude Code's is [`crate::sign_in_command`].
    pub fn sign_in_command(&self, dir: &Path) -> String {
        if self.seen == Seen::Claude {
            return crate::sign_in_command(dir);
        }
        let run = std::iter::once(self.program)
            .chain(self.login.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        let Some(var) = self.env else {
            return run;
        };
        let d = dir.display().to_string();
        if cfg!(windows) {
            format!("$env:{var}='{}'; {run}", d.replace('\'', "''"))
        } else {
            format!("{var}='{}' {run}", d.replace('\'', r"'\''"))
        }
    }

    /// Whether its account has no folder: one sign-in for the whole computer.
    pub fn single(&self) -> bool {
        self.env.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seven of v2, each with its own program, variable and sign-in; ids are one each.
    #[test]
    fn the_seven_tools_are_v2s() {
        let ids: Vec<&str> = TOOLS.iter().map(|t| t.id).collect();
        assert_eq!(
            ids,
            [
                "claude",
                "codex",
                "gemini",
                "grok",
                "opencode",
                "deepseek",
                "antigravity"
            ]
        );
        let vars: Vec<Option<&str>> = TOOLS.iter().map(|t| t.env).collect();
        assert_eq!(
            vars,
            [
                Some("CLAUDE_CONFIG_DIR"),
                Some("CODEX_HOME"),
                Some("GEMINI_CLI_HOME"),
                Some("GROK_HOME"),
                Some("XDG_DATA_HOME"),
                Some("XDG_DATA_HOME"),
                None
            ]
        );
        assert_eq!(tool("deepseek").map(|t| t.program), Some("opencode"));
        assert!(tool("antigravity").is_some_and(Tool::single));
        assert_eq!(tool("cursor"), None, "one Faustian does not know");
        let colours: Vec<&str> = TOOLS.iter().map(|t| t.color).collect();
        assert_eq!(
            colours,
            [
                "#d97757", "#10a37f", "#4f8cfa", "#c2c8d0", "#fab283", "#4d6bfe", "#9a7bf7"
            ],
            "v2's TOOL_COLORS"
        );
        let homes: Vec<Option<&str>> = TOOLS.iter().map(|t| t.home).collect();
        assert_eq!(
            homes,
            [None, None, None, None, None, None, Some(".gemini")],
            "only the one with a single sign-in keeps it in a folder of the home"
        );
    }

    /// A sign-in file's being there is what is seen, not what it holds: one that cannot be read,
    /// or holds nothing, is still a sign-in, and the file is not opened. Where the folder does
    /// not say, nothing is said.
    #[test]
    fn a_sign_in_file_is_looked_for_and_not_opened() {
        let d = tempfile::tempdir().unwrap();
        for id in ["codex", "gemini", "grok"] {
            let t = tool(id).unwrap();
            let dir = d.path().join(id);
            std::fs::create_dir_all(&dir).unwrap();
            assert_eq!(t.signed_in(&dir), Some(false), "{id}: nothing there");
            let Seen::File(f) = t.seen else {
                panic!("{id}: a file")
            };
            let file = dir.join(f);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            }
            assert_eq!(t.signed_in(&dir), Some(true), "{id}: it is there");
        }
        for id in ["opencode", "deepseek", "antigravity"] {
            let dir = d.path().join(id);
            std::fs::create_dir_all(dir.join("opencode")).unwrap();
            std::fs::write(dir.join("opencode/auth.json"), "").unwrap();
            assert_eq!(tool(id).unwrap().signed_in(&dir), None, "{id}");
        }
        let claude = d.path().join("claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(claude.join(".claude.json"), r#"{"oauthAccount": {}}"#).unwrap();
        assert_eq!(CLAUDE.signed_in(&claude), Some(true));
    }

    /// Each tool's own sign-in, with its variable set to the account's folder, quoted, to paste
    /// in a terminal as it is; Antigravity's alone, with no folder.
    #[test]
    fn each_tools_sign_in_command_names_its_folder() {
        let dir = Path::new("/tmp/it's here/accounts/work");
        let c = |id: &str| tool(id).unwrap().sign_in_command(dir);
        assert_eq!(c("claude"), crate::sign_in_command(dir));
        assert_eq!(c("antigravity"), "agy acp --login");
        let (codex, deepseek) = if cfg!(windows) {
            (
                "$env:CODEX_HOME='/tmp/it''s here/accounts/work'; codex login --device-auth",
                "$env:XDG_DATA_HOME='/tmp/it''s here/accounts/work'; \
                 opencode auth login --provider deepseek",
            )
        } else {
            (
                r"CODEX_HOME='/tmp/it'\''s here/accounts/work' codex login --device-auth",
                r"XDG_DATA_HOME='/tmp/it'\''s here/accounts/work' opencode auth login --provider deepseek",
            )
        };
        assert_eq!(c("codex"), codex);
        assert_eq!(c("deepseek"), deepseek);
        for (id, var, run) in [
            ("gemini", "GEMINI_CLI_HOME", "gemini"),
            ("grok", "GROK_HOME", "grok login"),
            ("opencode", "XDG_DATA_HOME", "opencode auth login"),
        ] {
            let got = c(id);
            assert!(got.contains(var) && got.ends_with(run), "{got}");
        }
    }
}
