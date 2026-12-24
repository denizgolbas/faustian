//! Test hooks: environment variables that change how the client behaves, so the tests can play a client
//! with the wrong cookie, skip the pipe owner check for a control run, or leave a note of the Ctrl+C exit
//! code. They exist only in a build with `--features test-hooks` (and in `cargo test`); a release build
//! has no code that reads them, so a process that sets them in the client's environment gains nothing.

use std::ffi::OsString;

#[cfg(any(test, feature = "test-hooks"))]
pub fn var(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

#[cfg(not(any(test, feature = "test-hooks")))]
pub fn var(_name: &str) -> Option<OsString> {
    None
}
