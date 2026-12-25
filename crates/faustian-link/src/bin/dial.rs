//! `faustian-link-dial`: a stand-in for `faustian daemon dial-stdio` (plan/11 §6.3) until the CLI
//! (egt6g1) has the command; the ssh tests run it as the remote command.
//!
//! ```text
//! faustian-link-dial --v2-home <home>              # v2's (the Node hub's) address and cookie
//! faustian-link-dial --root <data root>            # v3 Preview address and cookie
//! faustian-link-dial --socket <path> | --pipe <name> [--cookie <file>]
//! ```
//!
//! Exit: 0 when either side ended, 3 when no hub answers here, 5 for a squatted pipe or socket.

use faustian_link::dial::{DialOpts, dial_stdio};
use faustian_link::discover::{self, Channel, DataRoot};
use faustian_link::transport::Target;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut target = None;
    let mut cookie = None;
    while let Some(a) = args.next() {
        let mut val = || {
            args.next()
                .unwrap_or_else(|| usage(&format!("{a} needs a value")))
        };
        match a.as_str() {
            "--v2-home" => {
                let home = PathBuf::from(val());
                target = Some(Target::from(discover::v2_address(&home)));
                cookie = Some(faustian_link::auth::cookie_path(&discover::v2_root(&home)));
            }
            "--root" => {
                let root = PathBuf::from(val());
                let root = DataRoot::resolve(
                    Some(&root),
                    discover::home_from_env().as_deref(),
                    Channel::Preview,
                )
                .unwrap_or_else(|| usage("--root needs a folder"));
                target = Some(Target::from(root.address()));
                cookie = Some(root.cookie());
            }
            "--env" => {
                let root = DataRoot::from_env(Channel::Preview)
                    .unwrap_or_else(|| usage("neither FAUSTIAN_HOME nor a home folder is set"));
                target = Some(Target::from(root.address()));
                cookie = Some(root.cookie());
            }
            "--socket" => target = Some(Target::Socket(PathBuf::from(val()))),
            "--pipe" => target = Some(Target::Pipe(val())),
            "--cookie" => cookie = Some(PathBuf::from(val())),
            _ => usage(&format!("unknown argument {a}")),
        }
    }
    let Some(target) = target else {
        usage("where is the hub? --v2-home, --root, --env, --socket or --pipe")
    };
    let opts = DialOpts { target, cookie };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let r = rt.block_on(dial_stdio(&opts, tokio::io::stdin(), tokio::io::stdout()));
    if let Err(e) = r {
        eprintln!("faustian dial-stdio: {e}");
        std::process::exit(e.exit());
    }
    // stdin's reader thread may still block on a read; leave without waiting for it.
    std::process::exit(0);
}

fn usage(why: &str) -> ! {
    eprintln!(
        "faustian-link-dial: {why}\nusage: faustian-link-dial (--v2-home DIR | --root DIR | --env | --socket PATH | --pipe NAME) [--cookie FILE]"
    );
    std::process::exit(2);
}
