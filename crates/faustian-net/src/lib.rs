//! `faustian-net` S17 spike: iroh 1.x endpoint, path probe and a C ABI the
//! Expo module links against. Not production code (that is BAG-22).

#[cfg(target_os = "android")]
mod android;
pub mod ffi;
pub mod probe;
pub mod stats;
