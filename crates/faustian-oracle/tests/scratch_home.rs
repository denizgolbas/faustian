//! Every file runs in a scratch home: HOME, USERPROFILE and the temp folder are never the real
//! ones. A fake test that looks at its own home goes red under an oracle that passes the real
//! HOME through (as the first version did).

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: scratch_home (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    const LOOKS: &str = r#"const os = require('os');
const realHome = process.env.ORACLE_TEST_REAL_HOME;
const realTmp = process.env.ORACLE_TEST_REAL_TMP;
const home = os.homedir();
const ok = home !== realHome && !realHome.startsWith(home + '/') && os.tmpdir() !== realTmp && process.env.USERPROFILE === home;
console.log(ok ? 'PASS a scratch home' : `FAIL the real home: ${home} ${os.tmpdir()}`);
const leaked = ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_MCP_TOKEN', 'FAUSTIAN_MACHINE', 'FAUSTIAN_JOB', 'FAUSTIAN_RUN', 'FAUSTIAN_HUB_IDLE_MS', 'ANDROID_AVD_HOME'].filter((k) => k in process.env);
console.log(leaked.length ? `FAIL the caller's session reached the test: ${leaked}` : 'PASS no caller session variables');
console.log(process.env.FAUSTIAN_LAUNCH === '' && (process.env.FAUSTIAN_LAUNCH_COMMAND || '').includes('launch-stub.js') && !process.env.FAUSTIAN_EDITOR ? 'PASS launching goes to the stub' : 'FAIL launching can reach the app');
"#;

    #[test]
    fn a_test_never_sees_the_real_home() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let real_home = std::env::var("HOME").unwrap();
        let real_tmp = std::env::temp_dir()
            .to_string_lossy()
            .trim_end_matches('/')
            .to_string();
        let (_, r) = run_with(
            "home",
            "v2",
            "looks.test.js",
            None,
            &[("looks.test.js", LOOKS)],
            &[
                ("ORACLE_TEST_REAL_HOME", real_home.as_str()),
                ("ORACLE_TEST_REAL_TMP", real_tmp.as_str()),
                ("FAUSTIAN_LAUNCH_COMMAND", "should-be-replaced"),
                ("FAUSTIAN_EDITOR", "should-be-removed"),
                ("FAUSTIAN_CHAT", "caller-chat"),
                ("FAUSTIAN_CHAT_TOKEN", "caller-token"),
                ("FAUSTIAN_MCP_TOKEN", "caller-mcp"),
                ("FAUSTIAN_MACHINE", "caller-machine"),
                ("FAUSTIAN_JOB", "caller-job"),
                ("FAUSTIAN_RUN", "caller-run"),
                ("FAUSTIAN_HUB_IDLE_MS", "1"),
                ("ANDROID_AVD_HOME", "/caller/avd"),
            ],
        );
        let f = &r.files[0];
        assert_eq!(f.status, Status::Green, "{f:?}");
        assert_eq!(f.passed, 3, "{f:?}");
    }
}
