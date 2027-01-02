//! v3's MCP server is the hub's own (`faustiand mcp`). In a Rust hub's run, a test's start of
//! v2's mcp-server/server.js runs `<hub> mcp` instead, with v2's chat token given as a team
//! chat's and the team socket of the test's data root; the Node run keeps v2's server (the
//! baseline). v2's server started some other way (a shell line) is caught and the file is red.
//! Here a fake test starts the server and checks which one ran and with what.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: mcp_redirect (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::FileResult;

    /// Writes a v2 server that leaves a mark, starts it as fakes.js's mcpClient does (or through
    /// a shell line with SHELL_LINE set), and passes when WANT says who ran: `rust` (the hub's
    /// `mcp`, with the team token and address, no chat token, no preload) or `node` (v2's).
    const MCP: &str = r#"const { spawn } = require('child_process');
const fs = require('fs'); const os = require('os'); const path = require('path');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'oracle-mcp-'));
const server = path.join(__dirname, '..', 'mcp-server', 'server.js');
fs.mkdirSync(path.dirname(server), { recursive: true });
fs.writeFileSync(server, "require('fs').writeFileSync(require('path').join(process.env.HOME, 'v2-server-ran'), 'yes');\n");
const env = { ...process.env, HOME, USERPROFILE: HOME, FAUSTIAN_CHAT_TOKEN: 'chat-token-1' };
const child = process.env.SHELL_LINE
  ? spawn(`"${process.execPath}" "${server}"`, { env, shell: true, stdio: 'ignore' })
  : spawn(process.execPath, [server], { env, stdio: 'ignore' });
const mcp = path.join(HOME, '.faustian', 'run', 'mcp.json');
const v2 = path.join(HOME, 'v2-server-ran');
child.on('exit', () => {
  const ran = fs.existsSync(mcp) ? JSON.parse(fs.readFileSync(mcp, 'utf8')) : null;
  if (process.env.WANT === 'rust') {
    const ok = ran && ran.FAUSTIAN_TEAM_TOKEN === 'chat-token-1' && ran.FAUSTIAN_CHAT_TOKEN === null && ran.NODE_OPTIONS === null
      && ran.FAUSTIAN_HOME === path.join(HOME, '.faustian') && ran.FAUSTIAN_TEAM_ADDRESS === path.join(HOME, '.faustian', 'remote', 'team.sock') && !fs.existsSync(v2);
    console.log(ok ? 'PASS the hub\'s own MCP server ran, as the chat\'s team' : `FAIL what ran: ${JSON.stringify(ran)} v2: ${fs.existsSync(v2)}`);
  } else {
    console.log(fs.existsSync(v2) && !ran ? 'PASS v2\'s server ran' : `FAIL what ran: ${JSON.stringify(ran)} v2: ${fs.existsSync(v2)}`);
  }
  fs.rmSync(server);
  process.exit(0);
});
"#;

    fn mcp_run(tag: &str, kind: &str, want: &str, shell: bool) -> (FileResult, String) {
        let build = if kind == "rust" { Some("rust") } else { None };
        let mut env = vec![("WANT", want)];
        if shell {
            env.push(("SHELL_LINE", "1"));
        }
        let (_, r, all) = run_with_output(
            tag,
            kind,
            "mcp.test.js",
            build,
            &[("mcp.test.js", MCP)],
            &env,
        );
        (r.files[0].clone(), all)
    }

    #[test]
    fn a_rust_hubs_run_gets_the_hubs_own_mcp_server() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (f, all) = mcp_run("mcp-rust", "rust", "rust", false);
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}\n{all}");
        assert!(
            all.contains("mcp mcp.test.js "),
            "the start is in the preload's log:\n{all}"
        );
    }

    #[test]
    fn a_node_hubs_run_keeps_v2s_server() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (f, all) = mcp_run("mcp-node", "node", "node", false);
        assert_eq!((f.passed, f.failed), (1, 0), "{f:?}\n{all}");
    }

    #[test]
    fn v2s_server_started_through_a_shell_in_a_rust_run_is_red() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (f, all) = mcp_run("mcp-shell", "rust", "node", true);
        assert!(
            f.evidence
                .unredirected
                .iter()
                .any(|u| u.contains("v2-mcp-server-process")),
            "{f:?}\n{all}"
        );
        assert_ne!(f.status, faustian_oracle::run::Status::Green, "{f:?}");
    }
}
