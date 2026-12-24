//! JNI entry for the Expo module's Kotlin side (Android only).

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jdouble, jstring};

/// `FaustianNetModule.nativeProbeDial(endpointId, secs, relayOnly): String`
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_faustiannet_FaustianNetModule_nativeProbeDial<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    endpoint_id: JString<'l>,
    secs: jdouble,
    relay_only: jboolean,
) -> jstring {
    let id: String = env
        .get_string(&endpoint_id)
        .map(Into::into)
        .unwrap_or_default();
    let out = crate::ffi::run(&id, secs, relay_only != 0);
    env.new_string(out)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
