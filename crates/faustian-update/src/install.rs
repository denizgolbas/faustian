//! Install kinds (plan/08-deep §3.9 and §4.2). Store, snap, apt, Homebrew and winget own their
//! installs: the updater stands down and says where updates come from (`managed`, exit 5).
//!
//! Detection is a pure function of a [`Probe`], so every kind is testable on any OS.
//! [`Probe::current`] fills one from the running process. The self-updating layouts (app
//! bundle, Windows zip with `current.txt`, Windows setup, Linux tar, server bundle) are
//! provisional until the swap items (REL-1.7, REL-1.11, REL-1.13) fix them.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::UpdateError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Manager {
    MsStore,
    Snap,
    Apt,
    Homebrew,
    Winget,
}

impl Manager {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MsStore => "ms-store",
            Self::Snap => "snap",
            Self::Apt => "apt",
            Self::Homebrew => "homebrew",
            Self::Winget => "winget",
        }
    }

    /// What the user runs instead.
    pub fn hint(self) -> &'static str {
        match self {
            Self::MsStore => "the Microsoft Store (ms-windows-store://downloadsandupdates)",
            Self::Snap => "snap (snap refresh)",
            Self::Apt => "apt (sudo apt upgrade)",
            Self::Homebrew => "Homebrew (brew upgrade faustian)",
            Self::Winget => "winget (winget upgrade Faustian)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    MacApp {
        bundle: PathBuf,
    },
    WinZip {
        dir: PathBuf,
    },
    WinSetup {
        dir: PathBuf,
    },
    LinuxTar {
        root: PathBuf,
    },
    ServerBundle {
        root: PathBuf,
    },
    Managed(Manager),
    /// A dev build or a layout the updater does not know: it offers nothing.
    Unknown,
}

impl InstallKind {
    /// `Err(managed)` when a package manager or store owns this install.
    pub fn ensure_self_updating(&self) -> Result<(), UpdateError> {
        match self {
            Self::Managed(m) => Err(UpdateError::Managed { manager: *m }),
            Self::Unknown => Err(UpdateError::Other(
                "this build is not an installed Faustian; it does not update itself".into(),
            )),
            _ => Ok(()),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::MacApp { .. } => "mac-app",
            Self::WinZip { .. } => "win-zip",
            Self::WinSetup { .. } => "win-setup",
            Self::LinuxTar { .. } => "linux-tar",
            Self::ServerBundle { .. } => "server-bundle",
            Self::Managed(m) => m.as_str(),
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

/// What detection looks at. Paths are strings so tests can use any OS's shape.
#[derive(Debug, Clone)]
pub struct Probe {
    pub os: Os,
    /// The running executable (resolved).
    pub exe: String,
    /// `$SNAP`.
    pub snap: Option<String>,
    /// Windows: the process has a package identity (MSIX).
    pub package_identity: bool,
    /// Linux: a dpkg `*.list` file names `exe`.
    pub dpkg_owned: bool,
    /// Homebrew prefixes (`$HOMEBREW_PREFIX` and the standard ones).
    pub brew_prefixes: Vec<String>,
    /// File names next to the executable and in its parent folder.
    pub beside_exe: Vec<String>,
    pub beside_parent: Vec<String>,
}

fn norm(p: &str, os: Os) -> String {
    let p = p.replace('\\', "/");
    if os == Os::Windows {
        p.to_lowercase()
    } else {
        p
    }
}

fn parent(p: &str) -> &str {
    p.rsplit_once('/').map(|(a, _)| a).unwrap_or("")
}

/// The install kind for a probe. Managed kinds win over layouts.
pub fn detect(p: &Probe) -> InstallKind {
    let exe = norm(&p.exe, p.os);
    let under = |prefix: &str| {
        let pre = norm(prefix, p.os);
        let pre = pre.trim_end_matches('/');
        !pre.is_empty() && exe.starts_with(&format!("{pre}/"))
    };
    match p.os {
        Os::Windows => {
            if p.package_identity || exe.contains("/windowsapps/") {
                return InstallKind::Managed(Manager::MsStore);
            }
            if exe.contains("/winget/packages/") || exe.contains("/winget/links/") {
                return InstallKind::Managed(Manager::Winget);
            }
        }
        Os::Linux => {
            if p.snap.as_deref().is_some_and(under) {
                return InstallKind::Managed(Manager::Snap);
            }
            if p.dpkg_owned {
                return InstallKind::Managed(Manager::Apt);
            }
        }
        Os::Mac => {}
    }
    if p.os != Os::Windows && (p.brew_prefixes.iter().any(|b| under(b)) || exe.contains("/Cellar/"))
    {
        return InstallKind::Managed(Manager::Homebrew);
    }
    let dir = parent(&p.exe.replace('\\', "/")).to_string();
    let up = parent(&dir).to_string();
    let has = |list: &[String], name: &str| list.iter().any(|n| n.eq_ignore_ascii_case(name));
    if has(&p.beside_exe, ".faustian-server") || has(&p.beside_parent, ".faustian-server") {
        // `<root>/<version>/faustian` or `<root>/<version>/bin/faustian`.
        let root = if has(&p.beside_parent, ".faustian-server") {
            parent(&up)
        } else {
            &up
        };
        return InstallKind::ServerBundle {
            root: PathBuf::from(root),
        };
    }
    match p.os {
        Os::Mac => {
            // <bundle>.app/Contents/MacOS/<exe>
            let bundle = parent(parent(&dir));
            if dir.ends_with("/Contents/MacOS") && bundle.ends_with(".app") {
                return InstallKind::MacApp {
                    bundle: PathBuf::from(bundle),
                };
            }
            InstallKind::Unknown
        }
        Os::Windows => {
            if has(&p.beside_exe, "unins000.exe") {
                return InstallKind::WinSetup {
                    dir: PathBuf::from(dir),
                };
            }
            // <dir>\app-<version>\Faustian.exe with <dir>\current.txt
            let leaf = dir.rsplit('/').next().unwrap_or("");
            if leaf.to_lowercase().starts_with("app-") && has(&p.beside_parent, "current.txt") {
                return InstallKind::WinZip {
                    dir: PathBuf::from(up),
                };
            }
            InstallKind::Unknown
        }
        Os::Linux => {
            // <root>/<version>/faustian with <root>/current -> <version>
            if has(&p.beside_parent, "current") {
                return InstallKind::LinuxTar {
                    root: PathBuf::from(up),
                };
            }
            InstallKind::Unknown
        }
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Linux: does a dpkg file list name `exe`? Only paths dpkg could own are looked up.
fn dpkg_owns(exe: &Path) -> bool {
    let s = exe.to_string_lossy();
    if !(s.starts_with("/usr/") || s.starts_with("/opt/")) {
        return false;
    }
    let needle = format!("\n{s}\n");
    std::fs::read_dir("/var/lib/dpkg/info")
        .map(|it| {
            it.flatten().any(|e| {
                e.path().extension().is_some_and(|x| x == "list")
                    && std::fs::read_to_string(e.path())
                        .map(|t| format!("\n{t}").contains(&needle))
                        .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

impl Probe {
    /// A probe of the running process.
    pub fn current() -> std::io::Result<Self> {
        let exe = std::env::current_exe()?;
        let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        let os = match std::env::consts::OS {
            "macos" => Os::Mac,
            "windows" => Os::Windows,
            _ => Os::Linux,
        };
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let up = dir.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut brew = vec![
            "/opt/homebrew".to_string(),
            "/usr/local/Homebrew".to_string(),
            "/home/linuxbrew/.linuxbrew".to_string(),
        ];
        if let Ok(p) = std::env::var("HOMEBREW_PREFIX") {
            brew.push(p);
        }
        Ok(Self {
            os,
            snap: std::env::var("SNAP").ok(),
            // A packaged (MSIX) process runs from WindowsApps; detect() checks that path too.
            package_identity: false,
            dpkg_owned: os == Os::Linux && dpkg_owns(&exe),
            brew_prefixes: brew,
            beside_exe: names_in(&dir),
            beside_parent: names_in(&up),
            exe: exe.to_string_lossy().into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(os: Os, exe: &str) -> Probe {
        Probe {
            os,
            exe: exe.into(),
            snap: None,
            package_identity: false,
            dpkg_owned: false,
            brew_prefixes: vec!["/opt/homebrew".into(), "/home/linuxbrew/.linuxbrew".into()],
            beside_exe: vec![],
            beside_parent: vec![],
        }
    }

    fn managed(p: &Probe, m: Manager) {
        let k = detect(p);
        assert_eq!(k, InstallKind::Managed(m), "{p:?}");
        let e = k.ensure_self_updating().unwrap_err();
        assert_eq!(e.code(), "managed");
        assert_eq!(e.exit(), 5);
    }

    #[test]
    fn every_managed_kind_gives_managed() {
        let mut p = probe(
            Os::Windows,
            r"C:\Program Files\WindowsApps\Faustian_3.0.0.0_x64__abc\Faustian.exe",
        );
        managed(&p, Manager::MsStore);
        p.exe = r"C:\Users\test\AppData\Local\Faustian\app-3.0.0\Faustian.exe".into();
        p.package_identity = true;
        managed(&p, Manager::MsStore);

        let p = probe(
            Os::Windows,
            r"C:\Users\test\AppData\Local\Microsoft\WinGet\Packages\Faustian.Faustian_x\faustian.exe",
        );
        managed(&p, Manager::Winget);

        let mut p = probe(Os::Linux, "/snap/faustian/12/bin/faustian");
        p.snap = Some("/snap/faustian/12".into());
        managed(&p, Manager::Snap);

        let mut p = probe(Os::Linux, "/usr/lib/faustian/faustian");
        p.dpkg_owned = true;
        managed(&p, Manager::Apt);

        managed(
            &probe(Os::Mac, "/opt/homebrew/Cellar/faustian/3.0.0/bin/faustian"),
            Manager::Homebrew,
        );
        managed(
            &probe(Os::Mac, "/opt/homebrew/bin/faustian"),
            Manager::Homebrew,
        );
        managed(
            &probe(Os::Linux, "/home/linuxbrew/.linuxbrew/bin/faustian"),
            Manager::Homebrew,
        );
    }

    #[test]
    fn self_updating_layouts() {
        let p = probe(
            Os::Mac,
            "/Applications/Faustian Preview.app/Contents/MacOS/Faustian",
        );
        assert_eq!(
            detect(&p),
            InstallKind::MacApp {
                bundle: "/Applications/Faustian Preview.app".into()
            }
        );
        assert!(detect(&p).ensure_self_updating().is_ok());

        let mut p = probe(
            Os::Windows,
            r"C:\Users\test\AppData\Local\Faustian\app-3.0.1\Faustian.exe",
        );
        p.beside_parent = vec!["current.txt".into(), "app-3.0.1".into()];
        assert_eq!(
            detect(&p),
            InstallKind::WinZip {
                dir: "C:/Users/test/AppData/Local/Faustian".into()
            }
        );

        let mut p = probe(Os::Windows, r"C:\Program Files\Faustian\Faustian.exe");
        p.beside_exe = vec!["Faustian.exe".into(), "unins000.exe".into()];
        assert!(matches!(detect(&p), InstallKind::WinSetup { .. }));

        let mut p = probe(Os::Linux, "/home/test/.local/share/faustian/3.0.1/faustian");
        p.beside_parent = vec!["3.0.1".into(), "current".into()];
        assert_eq!(
            detect(&p),
            InstallKind::LinuxTar {
                root: "/home/test/.local/share/faustian".into()
            }
        );

        let mut p = probe(
            Os::Linux,
            "/home/test/.local/share/faustian-server/3.0.1/bin/faustian",
        );
        p.beside_parent = vec![".faustian-server".into(), "bin".into()];
        assert_eq!(
            detect(&p),
            InstallKind::ServerBundle {
                root: "/home/test/.local/share/faustian-server".into()
            }
        );
    }

    #[test]
    fn a_dev_build_offers_nothing() {
        let k = detect(&probe(
            Os::Linux,
            "/home/test/src/faustian/target/debug/faustian",
        ));
        assert_eq!(k, InstallKind::Unknown);
        assert!(k.ensure_self_updating().is_err());
    }

    #[test]
    fn current_probe_runs() {
        let p = Probe::current().unwrap();
        // A test binary in target/ is never mistaken for an install that updates itself.
        assert!(!matches!(
            detect(&p),
            InstallKind::MacApp { .. } | InstallKind::WinZip { .. }
        ));
    }
}
