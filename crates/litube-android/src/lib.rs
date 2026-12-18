//! JNI entry points for `com.hhst.youtubelite.NativeBridge`.
//! The Kotlin shell loads `liblitube_android.so` (built in CI by cargo-ndk into
//! `jniLibs`) and calls these for the video-ID / start-position logic that
//! now lives in `litube-extractor`. Empty string means "no value", matching
//! the Kotlin wrapper's null handling.

use jni::objects::{JBooleanArray, JLongArray, JObject, JObjectArray, JString};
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

// --- SponsorBlock: parse, categories and the skip state machine ---

struct SponsorHandle {
    controller: std::sync::Mutex<litube_player::sponsor::SkipController>,
}

fn with_sponsor<R>(
    handle: i64,
    f: impl FnOnce(&mut litube_player::sponsor::SkipController) -> R,
) -> Option<R> {
    if handle == 0 {
        return None;
    }
    // The handle is created by nativeSponsorCreate and owned by the Kotlin
    // singleton for the process lifetime; the Mutex keeps calls safe even
    // if a caller ever crosses threads.
    let boxed = unsafe { &*(handle as *const SponsorHandle) };
    boxed.controller.lock().ok().map(|mut guard| f(&mut guard))
}

fn read_long_array(env: &mut JNIEnv, value: &JLongArray) -> Vec<i64> {
    let len = env.get_array_length(value).unwrap_or(0);
    if len <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0i64; len as usize];
    if env.get_long_array_region(value, 0, &mut buf).is_err() {
        return Vec::new();
    }
    buf
}

fn string_array<'local>(env: &mut JNIEnv<'local>, values: &[String]) -> JObjectArray<'local> {
    let fallback = JObjectArray::default();
    let Ok(array) =
        env.new_object_array(values.len() as i32, "java/lang/String", &JObject::null())
    else {
        return fallback;
    };
    for (index, value) in values.iter().enumerate() {
        let Ok(text) = env.new_string(value) else {
            return fallback;
        };
        if env.set_object_array_element(&array, index as i32, text).is_err() {
            return fallback;
        }
    }
    array
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorCreate<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    countdown_ms: i64,
) -> i64 {
    let boxed = Box::new(SponsorHandle {
        controller: std::sync::Mutex::new(litube_player::sponsor::SkipController::new(
            countdown_ms,
        )),
    });
    Box::into_raw(boxed) as i64
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorLoadSegments<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    starts: JLongArray<'local>,
    ends: JLongArray<'local>,
    categories: JObjectArray<'local>,
) {
    let starts = read_long_array(&mut env, &starts);
    let ends = read_long_array(&mut env, &ends);
    let count = env.get_array_length(&categories).unwrap_or(0).max(0) as usize;
    let mut segments = Vec::new();
    for index in 0..starts.len().min(ends.len()).min(count) {
        let element = env.get_object_array_element(&categories, index as i32);
        let category = match element {
            Ok(object) => {
                let text = JString::from(object);
                read_string(&mut env, &text)
            }
            Err(_) => String::new(),
        };
        segments.push(litube_player::sponsor::Segment::new(
            starts[index],
            ends[index],
            &category,
        ));
    }
    let _ = with_sponsor(handle, |controller| controller.load_segments(segments));
}

/// Rows of "startMs<TAB>endMs<TAB>category"; null on parse failure so the
/// shell can run its Kotlin parser, which raises exactly as before.
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorParse<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    text: JString<'local>,
    video_id: JString<'local>,
) -> JObjectArray<'local> {
    let text = read_string(&mut env, &text);
    let video_id = read_string(&mut env, &video_id);
    match litube_player::sponsor::parse_response(&text, &video_id) {
        Ok(segments) => {
            let rows: Vec<String> = segments
                .iter()
                .map(|s| format!("{}\t{}\t{}", s.start_ms, s.end_ms, s.category))
                .collect();
            string_array(&mut env, &rows)
        }
        Err(_) => JObjectArray::default(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorCategoryNames<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    mask: i32,
) -> JObjectArray<'local> {
    let names: Vec<String> = litube_player::sponsor::category_names(mask as u32)
        .into_iter()
        .map(str::to_string)
        .collect();
    string_array(&mut env, &names)
}

/// [seekTo|-1, countdownSec|-1, chipActive(0/1), chipIsHighlight(0/1),
/// nextBoundaryMs|-1]; empty on a bad handle.
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorTick<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    pos_ms: i64,
    countdown_enabled: jboolean,
) -> JLongArray<'local> {
    let values: Vec<i64> =
        match with_sponsor(handle, |c| c.tick(pos_ms, countdown_enabled != 0)) {
            Some(tick) => vec![
                tick.seek_to.unwrap_or(-1),
                tick.countdown_sec.unwrap_or(-1),
                tick.chip_active as i64,
                tick.chip_is_highlight as i64,
                tick.next_boundary_ms.unwrap_or(-1),
            ],
            None => Vec::new(),
        };
    match env.new_long_array(values.len() as i32) {
        Ok(array) => {
            let _ = env.set_long_array_region(&array, 0, &values);
            array
        }
        Err(_) => env.new_long_array(0).unwrap(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorOnUserSeek<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    pos_ms: i64,
) {
    let _ = with_sponsor(handle, |c| c.on_user_seek(pos_ms));
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorCancelPending<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) {
    let _ = with_sponsor(handle, |c| c.cancel_pending());
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorSkipPending<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) -> i64 {
    with_sponsor(handle, |c| c.skip_pending()).flatten().unwrap_or(-1)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorChipTarget<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    pos_ms: i64,
) -> i64 {
    with_sponsor(handle, |c| c.chip_target(pos_ms)).flatten().unwrap_or(-1)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorDismissHighlight<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) {
    let _ = with_sponsor(handle, |c| c.dismiss_highlight_chip());
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorReset<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) {
    let _ = with_sponsor(handle, |c| c.reset());
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSponsorDestroy<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) {
    if handle != 0 {
        unsafe {
            drop(Box::from_raw(handle as *mut SponsorHandle));
        }
    }
}

// --- Session-config fields, stream-client lookup, adaptive client order ---

/// Positional scalar fields for YoutubeSessionProvider:
/// [playerJsUrl, clientVersion, delegated, user, datasync, visitorData,
/// loggedIn(0/1), isPremium(0/1)]; empty when the JSON is not a config
/// object, so the Kotlin wrapper falls back to its tolerant accessors.
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSessionFields<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    config_json: JString<'local>,
) -> JObjectArray<'local> {
    let text = read_string(&mut env, &config_json);
    match litube_extractor::session_config::extract_fields(&text) {
        Some(fields) => {
            let values = vec![
                fields.player_js_url,
                fields.client_version,
                fields.delegated_session_id,
                fields.user_session_id,
                fields.datasync_id,
                fields.visitor_data.unwrap_or_default(),
                if fields.logged_in { "1".to_string() } else { "0".to_string() },
                if fields.is_premium { "1".to_string() } else { "0".to_string() },
            ];
            string_array(&mut env, &values)
        }
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeStreamClientByName<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    name: JString<'local>,
) -> JString<'local> {
    let text = read_string(&mut env, &name);
    let canonical =
        litube_extractor::media_plan::by_name(&text).map_or("", |client| client.name);
    env.new_string(canonical).unwrap()
}

static ADAPTIVE_ORDER: std::sync::OnceLock<
    litube_extractor::adaptive_client::AdaptiveClientOrder,
> = std::sync::OnceLock::new();

fn adaptive_order() -> &'static litube_extractor::adaptive_client::AdaptiveClientOrder {
    ADAPTIVE_ORDER.get_or_init(litube_extractor::adaptive_client::AdaptiveClientOrder::new)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeMediaForbidden<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
    identity: JString<'local>,
    client_name: JString<'local>,
    now_ms: i64,
) -> jboolean {
    let video_id = read_string(&mut env, &video_id);
    let identity = read_string(&mut env, &identity);
    let client_name = read_string(&mut env, &client_name);
    adaptive_order().media_forbidden(&video_id, &identity, &client_name, now_ms);
    1
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRefusedClientNames<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
    identity: JString<'local>,
    now_ms: i64,
) -> JObjectArray<'local> {
    let video_id = read_string(&mut env, &video_id);
    let identity = read_string(&mut env, &identity);
    let names = adaptive_order().refused_for(&video_id, &identity, now_ms);
    string_array(&mut env, &names)
}
