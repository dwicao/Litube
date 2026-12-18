//! JNI entry points for `com.hhst.youtubelite.NativeBridge`.
//! The Kotlin shell loads `liblitube_android.so` (built in CI by cargo-ndk into
//! `jniLibs`) and calls these for the video-ID / start-position logic that
//! now lives in `litube-extractor`. Empty string means "no value", matching
//! the Kotlin wrapper's null handling.

use jni::objects::{JObject, JString};
use jni::JNIEnv;

fn version_string() -> String {
    format!("litube-rust/{}", env!("CARGO_PKG_VERSION"))
}

fn read_string(env: &mut JNIEnv, value: &JString) -> String {
    env.get_string(value)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeVersion<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
) -> JString<'local> {
    env.new_string(version_string()).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeVideoId<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    input: JString<'local>,
) -> JString<'local> {
    let text = read_string(&mut env, &input);
    let video_id = litube_extractor::video_id::parse(Some(&text)).unwrap_or_default();
    env.new_string(video_id).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeStartPositionMs<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    input: JString<'local>,
) -> i64 {
    let text = read_string(&mut env, &input);
    litube_extractor::video_id::start_position_ms(Some(&text)).unwrap_or(-1)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeContentLinkKind<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    input: JString<'local>,
) -> JString<'local> {
    let text = read_string(&mut env, &input);
    let kind = litube_domains::navigation::parse(&text).map_or("", |link| link.kind_name());
    env.new_string(kind).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_string_shape() {
        assert!(version_string().starts_with("litube-rust/"));
    }
}
