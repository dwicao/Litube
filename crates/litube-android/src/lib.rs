//! JNI entry points for `com.hhst.youtubelite.NativeBridge`.
//! The Kotlin shell loads `liblitube_android.so` (built in CI by cargo-ndk into
//! `jniLibs`) and calls these for the video-ID / start-position logic that
//! now lives in `litube-extractor`. Empty string means "no value", matching
//! the Kotlin wrapper's null handling.

use jni::objects::{JBooleanArray, JObject, JString};
use jni::sys::jboolean;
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

/// Hide-shorts feed filter: per-item shelf/short flags in, visibility mask
/// out. An empty array signals failure; the Kotlin wrapper then falls back
/// to its own predicate (and also falls back on length mismatch).
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShortsFeedMask<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    shelf_flags: JBooleanArray<'local>,
    short_flags: JBooleanArray<'local>,
    hide_shorts: jboolean,
) -> JBooleanArray<'local> {
    let empty = env.new_boolean_array(0).unwrap();
    let len = match env.get_array_length(&shelf_flags) {
        Ok(len) if len >= 0 => len as usize,
        _ => return empty,
    };
    if env.get_array_length(&short_flags).unwrap_or(-1) as usize != len {
        return empty;
    }
    let mut shelf = vec![0 as jboolean; len];
    let mut short = vec![0 as jboolean; len];
    if env.get_boolean_array_region(&shelf_flags, 0, &mut shelf).is_err()
        || env.get_boolean_array_region(&short_flags, 0, &mut short).is_err()
    {
        return empty;
    }
    let items: Vec<(bool, bool)> = shelf
        .iter()
        .zip(short.iter())
        .map(|(&a, &b)| (a != 0, b != 0))
        .collect();
    let mask = litube_domains::shorts::feed_visible_mask(&items, hide_shorts != 0);
    let out_flags: Vec<jboolean> = mask.iter().map(|&v| v as jboolean).collect();
    match env.new_boolean_array(len as i32) {
        Ok(out) => {
            let _ = env.set_boolean_array_region(&out, 0, &out_flags);
            out
        }
        Err(_) => empty,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDestinationVisible<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    kind: JString<'local>,
    hide_shorts: jboolean,
) -> jboolean {
    let text = read_string(&mut env, &kind);
    litube_domains::shorts::destination_visible(&text, hide_shorts != 0) as jboolean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_string_shape() {
        assert!(version_string().starts_with("litube-rust/"));
    }
}
