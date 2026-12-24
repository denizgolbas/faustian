//! Which display backend the app starts on (plan/03 §5.4, owner decision 30: XWayland in 3.0).
//!
//! Islands are X11 child windows, so they need the X11 backend. On a Wayland session that
//! means running the whole app through XWayland. The choice is a selector (plan/13, "her
//! otomatik seçimin elle seçeneği var"): `auto` plus the two manual values, the value in use
//! is reported, and a forced value that cannot be met is an error, never a silent fallback.

use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackendSetting {
    #[default]
    Auto,
    X11,
    Wayland,
}

impl BackendSetting {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::X11 => "x11",
            Self::Wayland => "wayland",
        }
    }
}

impl FromStr for BackendSetting {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "auto" => Ok(Self::Auto),
            "x11" => Ok(Self::X11),
            "wayland" => Ok(Self::Wayland),
            other => Err(format!("bad --backend: {other} (auto, x11 or wayland)")),
        }
    }
}

/// What the session offers, read from `WAYLAND_DISPLAY` and `DISPLAY`. A Wayland session with
/// XWayland sets both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Session {
    pub wayland: bool,
    pub x11: bool,
}

impl Session {
    /// `get` is `std::env::var` in the app. An empty value counts as unset, as GPUI reads it.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name| get(name).is_some_and(|v| !v.is_empty());
        Self {
            wayland: set("WAYLAND_DISPLAY"),
            x11: set("DISPLAY"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    X11,
    Wayland,
}

impl Backend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::X11 => "x11",
            Self::Wayland => "wayland",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub backend: Backend,
    /// The X server is XWayland: the session is Wayland and the app runs as an X11 client.
    pub via_xwayland: bool,
    /// Whether islands can be hosted. False on native Wayland.
    pub islands: bool,
}

impl Decision {
    /// The line the app shows for the value in use.
    pub fn label(&self) -> &'static str {
        match (self.backend, self.via_xwayland) {
            (Backend::X11, false) => "X11",
            (Backend::X11, true) => "XWayland",
            (Backend::Wayland, _) => "Wayland (ada yok: XWayland gerekli)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendError {
    /// Neither `DISPLAY` nor `WAYLAND_DISPLAY` is set.
    NoDisplay,
    /// X11 was forced on a Wayland session that has no XWayland.
    XWaylandMissing,
    /// Wayland was forced but `WAYLAND_DISPLAY` is not set.
    WaylandMissing,
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoDisplay => "ekran sunucusu yok (DISPLAY ve WAYLAND_DISPLAY boş)",
            Self::XWaylandMissing => {
                "X11 seçildi ama bu Wayland oturumunda XWayland yok (DISPLAY boş); --backend auto deneyin"
            }
            Self::WaylandMissing => {
                "Wayland seçildi ama WAYLAND_DISPLAY boş; --backend auto deneyin"
            }
        })
    }
}

pub fn decide(setting: BackendSetting, session: Session) -> Result<Decision, BackendError> {
    let x11 = Decision {
        backend: Backend::X11,
        via_xwayland: session.wayland,
        islands: true,
    };
    let wayland = Decision {
        backend: Backend::Wayland,
        via_xwayland: false,
        islands: false,
    };
    match setting {
        BackendSetting::Auto if session.x11 => Ok(x11),
        // No X server at all: the app still opens, islands are off and the app says why.
        BackendSetting::Auto if session.wayland => Ok(wayland),
        BackendSetting::Auto => Err(BackendError::NoDisplay),
        BackendSetting::X11 if session.x11 => Ok(x11),
        BackendSetting::X11 if session.wayland => Err(BackendError::XWaylandMissing),
        BackendSetting::X11 => Err(BackendError::NoDisplay),
        BackendSetting::Wayland if session.wayland => Ok(wayland),
        BackendSetting::Wayland => Err(BackendError::WaylandMissing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X11_ONLY: Session = Session {
        wayland: false,
        x11: true,
    };
    const WAYLAND_XWAYLAND: Session = Session {
        wayland: true,
        x11: true,
    };
    const WAYLAND_ONLY: Session = Session {
        wayland: true,
        x11: false,
    };
    const NOTHING: Session = Session {
        wayland: false,
        x11: false,
    };

    #[test]
    fn auto_prefers_x11_and_knows_xwayland() {
        let d = decide(BackendSetting::Auto, X11_ONLY).unwrap();
        assert_eq!(
            (d.backend, d.via_xwayland, d.islands),
            (Backend::X11, false, true)
        );
        assert_eq!(d.label(), "X11");
        // The point of the XWayland mode: GPUI alone would pick Wayland here.
        let d = decide(BackendSetting::Auto, WAYLAND_XWAYLAND).unwrap();
        assert_eq!(
            (d.backend, d.via_xwayland, d.islands),
            (Backend::X11, true, true)
        );
        assert_eq!(d.label(), "XWayland");
    }

    #[test]
    fn auto_without_x_server_runs_on_wayland_with_islands_off() {
        let d = decide(BackendSetting::Auto, WAYLAND_ONLY).unwrap();
        assert_eq!((d.backend, d.islands), (Backend::Wayland, false));
        assert!(d.label().contains("XWayland gerekli"));
    }

    #[test]
    fn forced_values_never_fall_back() {
        assert_eq!(
            decide(BackendSetting::X11, WAYLAND_ONLY),
            Err(BackendError::XWaylandMissing)
        );
        assert_eq!(
            decide(BackendSetting::Wayland, X11_ONLY),
            Err(BackendError::WaylandMissing)
        );
        for setting in [BackendSetting::Auto, BackendSetting::X11] {
            assert_eq!(decide(setting, NOTHING), Err(BackendError::NoDisplay));
        }
        assert_eq!(
            decide(BackendSetting::Wayland, NOTHING),
            Err(BackendError::WaylandMissing)
        );
    }

    #[test]
    fn forced_wayland_turns_islands_off() {
        let d = decide(BackendSetting::Wayland, WAYLAND_XWAYLAND).unwrap();
        assert_eq!(
            (d.backend, d.via_xwayland, d.islands),
            (Backend::Wayland, false, false)
        );
    }

    #[test]
    fn empty_variables_count_as_unset() {
        let env = |name: &str| match name {
            "WAYLAND_DISPLAY" => Some(String::new()),
            "DISPLAY" => Some(":99".to_string()),
            _ => None,
        };
        assert_eq!(Session::from_env(env), X11_ONLY);
        assert_eq!(Session::from_env(|_| None), NOTHING);
    }

    #[test]
    fn setting_round_trips_through_text() {
        for s in [
            BackendSetting::Auto,
            BackendSetting::X11,
            BackendSetting::Wayland,
        ] {
            assert_eq!(s.as_str().parse::<BackendSetting>().unwrap(), s);
        }
    }
}
