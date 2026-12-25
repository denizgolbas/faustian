//! The app's hub connection (Ü0): `faustian_hub_client::AppHub` on a tokio runtime of its
//! own thread, so the window's thread never waits on the hub. What happens there comes to the
//! window as [`FromHub`] (it polls [`HubThread::try_recv`] on its timer).
//!
//! The hub is the real faustiand. `cargo run -p faustian-app` builds no `faustiand` binary,
//! so the app starts the hub from its own executable (`faustian-app --hubd`, which runs
//! `faustiand::daemon`), unless `FAUSTIAN_HUBD` names another program. The data root is
//! `FAUSTIAN_HOME`, else `~/.faustian-preview`; v2's `~/.faustian` is refused
//! (`AppHub::opts`).

use faustian_hub_client::{Account, AppHub, ConnectError, HubOpts, HubProgram};
use std::sync::mpsc;

/// The argument that makes this executable the hub.
pub const HUBD_ARG: &str = "--hubd";

/// What the hub thread tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum FromHub {
    /// Connected (the hub was started if none ran); its accounts.
    Ready { accounts: Vec<Account> },
    /// No connection: the CLI word (`not-running`, `failed`, …) and the reason.
    Failed { word: String, why: String },
}

pub struct HubThread {
    rx: mpsc::Receiver<FromHub>,
}

impl HubThread {
    /// What the hub thread said since the last call, if anything.
    pub fn try_recv(&self) -> Option<FromHub> {
        self.rx.try_recv().ok()
    }

    /// Waits for the next message (the headless `--hub-check`).
    pub fn recv(&self) -> Option<FromHub> {
        self.rx.recv().ok()
    }
}

/// The app's hub options: `AppHub::opts` (root, the `~/.faustian` guard, may start), and this
/// executable with [`HUBD_ARG`] as the hub unless `FAUSTIAN_HUBD` is set.
pub fn opts() -> Result<HubOpts, ConnectError> {
    let mut o = AppHub::opts()?;
    let named =
        std::env::var_os(faustian_hub_client::start::HUBD_ENV).is_some_and(|p| !p.is_empty());
    if !named && let Ok(exe) = std::env::current_exe() {
        o.starter.program = Some(HubProgram::new(exe).arg(HUBD_ARG));
    }
    Ok(o)
}

/// Starts the hub thread: connect (starting the hub when none answers), then list accounts.
pub fn spawn(opts: Result<HubOpts, ConnectError>) -> HubThread {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("hub".into())
        .spawn(move || {
            let fail = |e: &dyn ErrorWord| FromHub::Failed {
                word: e.word(),
                why: e.to_string(),
            };
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(FromHub::Failed {
                        word: "failed".into(),
                        why: e.to_string(),
                    });
                    return;
                }
            };
            rt.block_on(async move {
                let opts = match opts {
                    Ok(o) => o,
                    Err(e) => return drop(tx.send(fail(&e))),
                };
                let app = match AppHub::open_with(opts).await {
                    Ok(a) => a,
                    Err(e) => return drop(tx.send(fail(&e))),
                };
                let msg = match app.accounts().await {
                    Ok(accounts) => FromHub::Ready { accounts },
                    Err(e) => fail(&e),
                };
                if tx.send(msg).is_err() {
                    return;
                }
                // Stays connected while the window lives (the next steps send and stream here).
                std::future::pending::<()>().await;
            });
        })
        .expect("a thread can be spawned");
    HubThread { rx }
}

/// The two error types' CLI word and text.
trait ErrorWord: std::fmt::Display {
    fn word(&self) -> String;
}

impl ErrorWord for ConnectError {
    fn word(&self) -> String {
        ConnectError::word(self)
    }
}

impl ErrorWord for faustian_link::LinkError {
    fn word(&self) -> String {
        faustian_link::LinkError::word(self)
    }
}

/// The top bar's hub text.
pub fn status_text(msg: Option<&FromHub>) -> String {
    match msg {
        None => "hub: bağlanıyor".into(),
        Some(FromHub::Ready { accounts }) => match accounts.as_slice() {
            [] => "hub: hazır · hesap yok".into(),
            [one] => format!("hub: hazır · {}", one.label.as_deref().unwrap_or(&one.id)),
            many => format!("hub: hazır · {} hesap", many.len()),
        },
        Some(FromHub::Failed { word, .. }) => format!("hub: {word}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn account(id: &str, label: Option<&str>) -> Account {
        Account {
            id: id.into(),
            label: label.map(str::to_string),
            tool: None,
            raw: json!({}),
        }
    }

    #[test]
    fn the_top_bar_says_where_the_hub_is() {
        assert_eq!(status_text(None), "hub: bağlanıyor");
        assert_eq!(
            status_text(Some(&FromHub::Ready { accounts: vec![] })),
            "hub: hazır · hesap yok"
        );
        assert_eq!(
            status_text(Some(&FromHub::Ready {
                accounts: vec![account("w", Some("İş"))]
            })),
            "hub: hazır · İş"
        );
        assert_eq!(
            status_text(Some(&FromHub::Ready {
                accounts: vec![account("a", None), account("b", None)]
            })),
            "hub: hazır · 2 hesap"
        );
        let failed = FromHub::Failed {
            word: "not-running".into(),
            why: "x".into(),
        };
        assert_eq!(status_text(Some(&failed)), "hub: not-running");
    }

    #[test]
    fn a_refused_root_comes_back_as_failed() {
        let t = spawn(Err(ConnectError::Folder {
            path: "/x".into(),
            why: "no".into(),
        }));
        assert_eq!(
            t.recv(),
            Some(FromHub::Failed {
                word: "failed".into(),
                why: ConnectError::Folder {
                    path: "/x".into(),
                    why: "no".into()
                }
                .to_string()
            })
        );
    }
}
