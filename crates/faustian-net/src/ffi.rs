//! C ABI for the Expo module (Swift on iOS, JNI shim on Android).
//!
//! Spike surface only: one blocking call that dials a probe listener and
//! returns the JSON report. The production surface (BAG-22/23) will be an
//! event stream, not a blocking call.

use std::ffi::{CStr, CString, c_char};
use std::time::Duration;

use crate::probe::{DialOpts, Opts, dial};

pub(crate) fn run(target: &str, secs: f64, relay_only: bool) -> String {
    let target = match target.parse() {
        Ok(t) => t,
        Err(e) => return format!("{{\"error\":\"bad endpoint id: {e}\"}}"),
    };
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => return format!("{{\"error\":\"runtime: {e}\"}}"),
    };
    let opts = Opts {
        seed: None,
        relay_only,
        path_idle: None,
    };
    let d = DialOpts {
        label: "ffi".into(),
        target,
        secs,
        tick_ms: 10,
        connect_timeout: Duration::from_secs(20),
        hooks: Vec::new(),
    };
    let rep = rt.block_on(dial(&opts, &d));
    serde_json::to_string(&rep).unwrap_or_else(|e| format!("{{\"error\":\"json: {e}\"}}"))
}

/// Dial `endpoint_id` (z-base-32/hex string), stream for `secs`, return a JSON
/// report. Blocks the calling thread. Free the result with
/// [`fnet_string_free`].
///
/// # Safety
/// `endpoint_id` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fnet_probe_dial(
    endpoint_id: *const c_char,
    secs: f64,
    relay_only: bool,
) -> *mut c_char {
    let target = if endpoint_id.is_null() {
        String::new()
    } else {
        // SAFETY: caller passes a valid C string.
        unsafe { CStr::from_ptr(endpoint_id) }
            .to_string_lossy()
            .into_owned()
    };
    let out = run(&target, secs, relay_only);
    CString::new(out).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// Free a string returned by this library.
///
/// # Safety
/// `s` must come from `fnet_probe_dial` and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fnet_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: pointer came from CString::into_raw.
        drop(unsafe { CString::from_raw(s) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_id_is_an_error_json() {
        let id = CString::new("nope").unwrap();
        let p = unsafe { fnet_probe_dial(id.as_ptr(), 1.0, false) };
        let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned();
        unsafe { fnet_string_free(p) };
        assert!(s.contains("bad endpoint id"), "{s}");
    }
}
