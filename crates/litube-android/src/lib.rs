//! JNI entry points for `com.hhst.youtubelite.NativeBridge`.
//! The Kotlin shell loads `liblitube_android.so` (built in CI by cargo-ndk into
//! `jniLibs`) and calls these for the video-ID / start-position logic that
//! now lives in `litube-extractor`. Empty string means "no value", matching
//! the Kotlin wrapper's null handling.

use jni::objects::{JBooleanArray, JByteArray, JIntArray, JLongArray, JObject, JObjectArray, JString};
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

// --- Format selection, subtitles, downloader pure objects ---
// The shell flattens its value objects into tab-joined rows / parallel
// arrays in ONE call per operation (never per item or per tick); indexes
// come back so the shell can map to its own objects. -1 / empty = no pick.

fn read_int_array(env: &mut JNIEnv, value: &JIntArray) -> Vec<i32> {
    let len = env.get_array_length(value).unwrap_or(0);
    if len <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0i32; len as usize];
    if env.get_int_array_region(value, 0, &mut buf).is_err() {
        return Vec::new();
    }
    buf
}

fn read_bool_array(env: &mut JNIEnv, value: &JBooleanArray) -> Vec<bool> {
    let len = env.get_array_length(value).unwrap_or(0);
    if len <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0 as jboolean; len as usize];
    if env.get_boolean_array_region(value, 0, &mut buf).is_err() {
        return Vec::new();
    }
    buf.iter().map(|&value| value != 0).collect()
}

fn read_string_array(env: &mut JNIEnv, value: &JObjectArray) -> Vec<String> {
    let len = env.get_array_length(value).unwrap_or(0).max(0) as usize;
    let mut out = Vec::with_capacity(len);
    for index in 0..len {
        let text = match env.get_object_array_element(value, index as i32) {
            Ok(object) => {
                let text = JString::from(object);
                read_string(env, &text)
            }
            Err(_) => String::new(),
        };
        out.push(text);
    }
    out
}

fn int_array<'local>(env: &mut JNIEnv<'local>, values: &[i32]) -> JIntArray<'local> {
    match env.new_int_array(values.len() as i32) {
        Ok(array) => {
            let _ = env.set_int_array_region(&array, 0, values);
            array
        }
        Err(_) => JIntArray::default(),
    }
}

/// One tab-joined row per Kotlin `Format` (see the shell's row builder):
/// url, codec, height, fps, bitrate, audioTrackType, audioLocale,
/// audioTrackId, audioTrackName, audioTrackOriginal, videoOnly, audioOnly,
/// hasRequestPlan, initStart, initEnd, indexStart, indexEnd.
fn parse_format_rows(rows: &[String]) -> Vec<litube_extractor::model::Format> {
    rows.iter()
        .map(|row| {
            let fields: Vec<&str> = row.split('\t').collect();
            let get = |index: usize| fields.get(index).copied().unwrap_or("");
            let num = |index: usize| get(index).parse::<i32>().unwrap_or(0);
            let flag = |index: usize| get(index) == "1";
            let opt = |index: usize| {
                let value = get(index);
                if value.is_empty() {
                    None
                } else {
                    Some(value.to_string())
                }
            };
            litube_extractor::model::Format {
                url: get(0).to_string(),
                codec: opt(1),
                height: num(2),
                fps: num(3),
                bitrate: num(4),
                audio_track_type: opt(5),
                audio_locale: opt(6),
                audio_track_id: opt(7),
                audio_track_name: opt(8),
                audio_track_original: flag(9),
                video_only: flag(10),
                audio_only: flag(11),
                has_request_plan: flag(12),
                init_start: num(13),
                init_end: num(14),
                index_start: num(15),
                index_end: num(16),
                ..litube_extractor::model::Format::new("")
            }
        })
        .collect()
}

fn picked_index(
    formats: &[litube_extractor::model::Format],
    picked: &litube_extractor::model::Format,
) -> i32 {
    formats
        .iter()
        .position(|format| std::ptr::eq(format, picked))
        .map(|index| index as i32)
        .unwrap_or(-1)
}

fn picked_indexes(
    formats: &[litube_extractor::model::Format],
    picked: &[&litube_extractor::model::Format],
) -> Vec<i32> {
    picked
        .iter()
        .filter_map(|candidate| {
            formats
                .iter()
                .position(|format| std::ptr::eq(format, *candidate))
                .map(|index| index as i32)
        })
        .collect()
}

fn optional_text(value: &str) -> Option<&str> {
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCodecPriority<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    codec: JString<'local>,
) -> i32 {
    let codec = read_string(&mut env, &codec);
    litube_player::selection::codec_priority(optional_text(&codec))
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeParseHeight<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    quality: JString<'local>,
) -> i32 {
    let quality = read_string(&mut env, &quality);
    litube_player::selection::parse_height(&quality)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeParseFps<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    quality: JString<'local>,
) -> i32 {
    let quality = read_string(&mut env, &quality);
    litube_player::selection::parse_fps(&quality)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeStreamingClient<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> JString<'local> {
    let url = read_string(&mut env, &url);
    let client = litube_player::selection::streaming_client(&url).unwrap_or("");
    env.new_string(client).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeHasPoTokenUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> jboolean {
    let url = read_string(&mut env, &url);
    let format = litube_extractor::model::Format::new(&url);
    litube_player::selection::has_po_token(&format) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeIsBetterRow<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    a_row: JString<'local>,
    b_row: JString<'local>,
) -> jboolean {
    let a_row = read_string(&mut env, &a_row);
    let b_row = read_string(&mut env, &b_row);
    let a = parse_format_rows(std::slice::from_ref(&a_row));
    let b = parse_format_rows(std::slice::from_ref(&b_row));
    litube_player::selection::is_better(&a[0], &b[0]) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSelectVideoIndex<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    preferred_quality: JString<'local>,
) -> i32 {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let preferred = read_string(&mut env, &preferred_quality);
    match litube_player::selection::select_video(&formats, optional_text(&preferred)) {
        Some(picked) => picked_index(&formats, picked),
        None => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSelectVideoQualityIndex<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    heights: JIntArray<'local>,
    fpss: JIntArray<'local>,
    preferred_quality: JString<'local>,
) -> i32 {
    let heights = read_int_array(&mut env, &heights);
    let fpss = read_int_array(&mut env, &fpss);
    let preferred = read_string(&mut env, &preferred_quality);
    let pairs: Vec<(i32, i32)> = heights
        .iter()
        .zip(fpss.iter())
        .map(|(&height, &fps)| (height, fps))
        .collect();
    match litube_player::selection::select_video_quality(
        &pairs,
        optional_text(&preferred),
        |pair| pair.0,
        |pair| pair.1,
    ) {
        Some(picked) => pairs
            .iter()
            .position(|pair| std::ptr::eq(pair, picked))
            .map(|index| index as i32)
            .unwrap_or(-1),
        None => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAudioCandidateIndexes<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    preferred_key: JString<'local>,
) -> JIntArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let key = read_string(&mut env, &preferred_key);
    let picked =
        litube_player::selection::audio_candidates(&formats, optional_text(&key));
    int_array(&mut env, &picked_indexes(&formats, &picked))
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSelectAudioIndex<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    preferred_key: JString<'local>,
) -> i32 {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let key = read_string(&mut env, &preferred_key);
    match litube_player::selection::select_audio(&formats, optional_text(&key)) {
        Some(picked) => picked_index(&formats, picked),
        None => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeFilterBestIndexes<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
) -> JIntArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let picked = litube_player::selection::filter_best(&formats);
    int_array(&mut env, &picked_indexes(&formats, &picked))
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativePreferPlayableIndexes<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    decodable: JBooleanArray<'local>,
    allow_android_vr: jboolean,
) -> JIntArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let flags = read_bool_array(&mut env, &decodable);
    let picked = litube_player::selection::prefer_playable(
        &formats,
        |format| {
            formats
                .iter()
                .position(|candidate| std::ptr::eq(candidate, format))
                .map_or(false, |index| flags.get(index).copied().unwrap_or(false))
        },
        allow_android_vr != 0,
    );
    int_array(&mut env, &picked_indexes(&formats, &picked))
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastSelectIndex<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    is_aac: JBooleanArray<'local>,
    preferred_key: JString<'local>,
) -> i32 {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_format_rows(&rows);
    let flags = read_bool_array(&mut env, &is_aac);
    let key = read_string(&mut env, &preferred_key);
    match litube_player::selection::cast_select(&formats, &flags, optional_text(&key)) {
        Some(picked) => picked_index(&formats, picked),
        None => -1,
    }
}

fn parse_subtitles(
    languages: &[String],
    autos: &[bool],
) -> Vec<litube_extractor::model::Subtitle> {
    languages
        .iter()
        .enumerate()
        .map(|(index, language)| litube_extractor::model::Subtitle {
            language_code: language.clone(),
            auto_generated: autos.get(index).copied().unwrap_or(false),
            ..litube_extractor::model::Subtitle::default()
        })
        .collect()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSubtitleKey<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    language: JString<'local>,
    auto_generated: jboolean,
) -> JString<'local> {
    let language = read_string(&mut env, &language);
    let key = litube_player::subtitle_selection::key(&language, auto_generated != 0);
    env.new_string(key).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSubtitleLanguageOf<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    track_key: JString<'local>,
) -> JString<'local> {
    let track_key = read_string(&mut env, &track_key);
    let language = litube_player::subtitle_selection::language_of(&track_key);
    env.new_string(language).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSubtitleAutoGenerated<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    track_key: JString<'local>,
) -> i32 {
    let track_key = read_string(&mut env, &track_key);
    match litube_player::subtitle_selection::auto_generated(&track_key) {
        Some(true) => 1,
        Some(false) => 0,
        None => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSubtitleSelectIndex<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    languages: JObjectArray<'local>,
    autos: JBooleanArray<'local>,
    track_key: JString<'local>,
) -> i32 {
    let languages = read_string_array(&mut env, &languages);
    let autos = read_bool_array(&mut env, &autos);
    let subtitles = parse_subtitles(&languages, &autos);
    let key = read_string(&mut env, &track_key);
    match litube_player::subtitle_selection::select(&subtitles, optional_text(&key)) {
        Some(picked) => subtitles
            .iter()
            .position(|subtitle| std::ptr::eq(subtitle, picked))
            .map(|index| index as i32)
            .unwrap_or(-1),
        None => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSubtitleMigrate<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    preferred: JString<'local>,
    languages: JObjectArray<'local>,
    autos: JBooleanArray<'local>,
) -> JString<'local> {
    let preferred = read_string(&mut env, &preferred);
    let languages = read_string_array(&mut env, &languages);
    let autos = read_bool_array(&mut env, &autos);
    let subtitles = parse_subtitles(&languages, &autos);
    let migrated =
        litube_player::subtitle_selection::migrate(optional_text(&preferred), &subtitles)
            .unwrap_or_default();
    env.new_string(migrated).unwrap()
}

// Downloader enum ordinals mirror the Kotlin declaration order exactly
// (DownloadPhase, DownloadStatus, CompletionKind, FileAvailability,
// BackgroundDecision were verified variant-for-variant).

fn phase_from(ordinal: i32) -> litube_downloader::model::DownloadPhase {
    use litube_downloader::model::DownloadPhase::*;
    match ordinal {
        0 => Resolve,
        1 => Transfer,
        2 => WaitingProcess,
        3 => MergeVerify,
        4 => Save,
        5 => Complete,
        _ => Resolve,
    }
}

fn status_from(ordinal: i32) -> litube_downloader::model::DownloadStatus {
    use litube_downloader::model::DownloadStatus::*;
    match ordinal {
        0 => Queued,
        1 => Running,
        2 => Pausing,
        3 => Paused,
        4 => WaitingNetwork,
        5 => WaitingSystem,
        6 => Failed,
        7 => Cancelled,
        _ => Queued,
    }
}

fn completion_from(ordinal: i32) -> litube_downloader::model::CompletionKind {
    use litube_downloader::model::CompletionKind::*;
    match ordinal {
        0 => None,
        1 => Partial,
        2 => Full,
        _ => None,
    }
}

fn availability_from(ordinal: i32) -> litube_downloader::model::FileAvailability {
    use litube_downloader::model::FileAvailability::*;
    match ordinal {
        0 => Exists,
        1 => Missing,
        2 => Inaccessible,
        _ => Exists,
    }
}

fn task_view(
    status_ordinal: i32,
    phase_ordinal: i32,
    completion_ordinal: i32,
    user_paused: bool,
    user_cancelled: bool,
    generation: i64,
) -> litube_downloader::model::TaskView {
    litube_downloader::model::TaskView {
        phase: phase_from(phase_ordinal),
        status: status_from(status_ordinal),
        completion: completion_from(completion_ordinal),
        execution_generation: generation,
        user_paused,
        user_cancelled,
    }
}

fn asset_views(
    published: &[bool],
    failed: &[bool],
    availability_ordinals: Option<&[i32]>,
) -> Vec<litube_downloader::model::AssetView> {
    published
        .iter()
        .enumerate()
        .map(|(index, &is_published)| litube_downloader::model::AssetView {
            published: is_published,
            failed: failed.get(index).copied().unwrap_or(false),
            file_availability: availability_ordinals.map_or(
                litube_downloader::model::FileAvailability::Exists,
                |ordinals| availability_from(ordinals.get(index).copied().unwrap_or(0)),
            ),
        })
        .collect()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAcceptBackground<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    generation: i64,
    task_generation: i64,
    user_cancelled: jboolean,
    user_paused: jboolean,
    status_ordinal: i32,
    phase_ordinal: i32,
    completion_ordinal: i32,
    incoming_ordinal: i32,
) -> i32 {
    let task = task_view(
        status_ordinal,
        phase_ordinal,
        completion_ordinal,
        user_paused != 0,
        user_cancelled != 0,
        task_generation,
    );
    litube_downloader::state_machine::accept_background(
        &task,
        generation,
        status_from(incoming_ordinal),
    ) as i32
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCompletionOf<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    published: JBooleanArray<'local>,
) -> i32 {
    let published = read_bool_array(&mut env, &published);
    let assets = asset_views(&published, &[], None);
    litube_downloader::state_machine::completion_of(&assets) as i32
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeFullyDownloaded<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    published: JBooleanArray<'local>,
) -> jboolean {
    let published = read_bool_array(&mut env, &published);
    let assets = asset_views(&published, &[], None);
    litube_downloader::state_machine::fully_downloaded(&assets) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeFileAvailability<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    published: JBooleanArray<'local>,
    availability_ordinals: JIntArray<'local>,
) -> i32 {
    let published = read_bool_array(&mut env, &published);
    let ordinals = read_int_array(&mut env, &availability_ordinals);
    let assets = asset_views(&published, &[], Some(&ordinals));
    litube_downloader::state_machine::file_availability(&assets) as i32
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRollupPhase<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    published: JBooleanArray<'local>,
    failed: JBooleanArray<'local>,
    current_ordinal: i32,
) -> i32 {
    let published = read_bool_array(&mut env, &published);
    let failed = read_bool_array(&mut env, &failed);
    let assets = asset_views(&published, &failed, None);
    litube_downloader::state_machine::rollup_phase(&assets, phase_from(current_ordinal)) as i32
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRollupStatus<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    published: JBooleanArray<'local>,
    failed: JBooleanArray<'local>,
    user_cancelled: jboolean,
    user_paused: jboolean,
    task_status_ordinal: i32,
) -> i32 {
    let published = read_bool_array(&mut env, &published);
    let failed = read_bool_array(&mut env, &failed);
    let assets = asset_views(&published, &failed, None);
    let task = task_view(
        task_status_ordinal,
        0,
        0,
        user_paused != 0,
        user_cancelled != 0,
        0,
    );
    litube_downloader::state_machine::rollup_status(&assets, &task) as i32
}

/// [completed, failed, cancelled, skipped, running, queued, paused, total]
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeBatchStats<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    skipped: JBooleanArray<'local>,
    user_cancelled: JBooleanArray<'local>,
    user_paused: JBooleanArray<'local>,
    status_ordinals: JIntArray<'local>,
    phase_ordinals: JIntArray<'local>,
    completion_ordinals: JIntArray<'local>,
) -> JIntArray<'local> {
    let skipped = read_bool_array(&mut env, &skipped);
    let user_cancelled = read_bool_array(&mut env, &user_cancelled);
    let user_paused = read_bool_array(&mut env, &user_paused);
    let status_ordinals = read_int_array(&mut env, &status_ordinals);
    let phase_ordinals = read_int_array(&mut env, &phase_ordinals);
    let completion_ordinals = read_int_array(&mut env, &completion_ordinals);
    let flag = |values: &[bool], index: usize| values.get(index).copied().unwrap_or(false);
    let ordinal = |values: &[i32], index: usize| values.get(index).copied().unwrap_or(0);
    let tasks: Vec<litube_downloader::model::TaskView> = (0..skipped.len())
        .map(|index| {
            task_view(
                ordinal(&status_ordinals, index),
                ordinal(&phase_ordinals, index),
                ordinal(&completion_ordinals, index),
                flag(&user_paused, index),
                flag(&user_cancelled, index),
                0,
            )
        })
        .collect();
    let items: Vec<litube_downloader::batch_stats::BatchItemView> = skipped
        .iter()
        .enumerate()
        .map(|(index, &is_skipped)| litube_downloader::batch_stats::BatchItemView {
            skipped: is_skipped,
            task: &tasks[index],
        })
        .collect();
    let stats = litube_downloader::batch_stats::compute(&items);
    int_array(
        &mut env,
        &[
            stats.completed as i32,
            stats.failed as i32,
            stats.cancelled as i32,
            stats.skipped as i32,
            stats.running as i32,
            stats.queued as i32,
            stats.paused as i32,
            stats.total as i32,
        ],
    )
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeMediaComboMatrix<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    proven_avc_aac: jboolean,
    proven_aac_m4a: jboolean,
) -> JObjectArray<'local> {
    let rows: Vec<String> =
        litube_downloader::media_combo::matrix(proven_avc_aac != 0, proven_aac_m4a != 0)
            .into_iter()
            .map(|entry| {
                format!(
                    "{}\t{}\t{}\t{}",
                    entry.container,
                    entry.video_mime.unwrap_or("-"),
                    entry.audio_mime.unwrap_or("-"),
                    entry.status == litube_downloader::media_combo::ComboStatus::Enabled
                )
            })
            .collect();
    string_array(&mut env, &rows)
}

static SHARE_ONCE: std::sync::OnceLock<std::sync::Mutex<litube_downloader::share::ShareOnce>> =
    std::sync::OnceLock::new();

fn share_once() -> &'static std::sync::Mutex<litube_downloader::share::ShareOnce> {
    SHARE_ONCE.get_or_init(|| std::sync::Mutex::new(litube_downloader::share::ShareOnce::new()))
}

/// [kind, url, videoId|listId, dedupeKey] for "video"/"playlist"; empty
/// array when the intent text carries no target.
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareParse<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    action: JString<'local>,
    extra_text: JString<'local>,
    data_string: JString<'local>,
) -> JObjectArray<'local> {
    let action = read_string(&mut env, &action);
    let extra_text = read_string(&mut env, &extra_text);
    let data_string = read_string(&mut env, &data_string);
    match litube_downloader::share::parse(
        optional_text(&action),
        optional_text(&extra_text),
        optional_text(&data_string),
    ) {
        Some(target) => {
            let (kind, id) = match &target {
                litube_downloader::share::DownloadShareTarget::Video { video_id, .. } => {
                    ("video", video_id.clone())
                }
                litube_downloader::share::DownloadShareTarget::Playlist { list_id, .. } => {
                    ("playlist", list_id.clone().unwrap_or_default())
                }
            };
            string_array(
                &mut env,
                &[
                    kind.to_string(),
                    target.url().to_string(),
                    id,
                    target.dedupe_key(),
                ],
            )
        }
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareExtractUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    candidate: JString<'local>,
) -> JString<'local> {
    let candidate = read_string(&mut env, &candidate);
    let url = litube_downloader::share::extract_url(optional_text(&candidate))
        .unwrap_or_default();
    env.new_string(url).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSharePlaylistId<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> JString<'local> {
    let url = read_string(&mut env, &url);
    let id = litube_downloader::share::playlist_id(optional_text(&url)).unwrap_or_default();
    env.new_string(id).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareIsPlaylistOnly<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> jboolean {
    let url = read_string(&mut env, &url);
    litube_downloader::share::is_playlist_only(optional_text(&url)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareSamePlaylist<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    a: JString<'local>,
    b: JString<'local>,
) -> jboolean {
    let a = read_string(&mut env, &a);
    let b = read_string(&mut env, &b);
    litube_downloader::share::same_playlist(optional_text(&a), optional_text(&b)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareOnceConsume<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    key: JString<'local>,
    now_ms: i64,
) -> jboolean {
    let key = read_string(&mut env, &key);
    let consumed = share_once()
        .lock()
        .map(|mut guard| guard.consume(&key, now_ms))
        .unwrap_or(false);
    consumed as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareOnceReset<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
) {
    if let Ok(mut guard) = share_once().lock() {
        guard.reset();
    }
}

// --- Phase W: domains/downloader/cast/diagnostics wiring ---
// Same rules as above: one call per operation, tab-joined rows, -1/empty =
// no value so the Kotlin wrapper runs its identical fallback body.

fn read_byte_array(env: &mut JNIEnv, value: &JByteArray) -> Vec<u8> {
    let len = env.get_array_length(value).unwrap_or(0);
    if len <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0i8; len as usize];
    if env.get_byte_array_region(value, 0, &mut buf).is_err() {
        return Vec::new();
    }
    buf.iter().map(|byte| *byte as u8).collect()
}

fn byte_array<'local>(env: &mut JNIEnv<'local>, values: &[u8]) -> JByteArray<'local> {
    match env.new_byte_array(values.len() as i32) {
        Ok(array) => {
            let signed: Vec<i8> = values.iter().map(|byte| *byte as i8).collect();
            let _ = env.set_byte_array_region(&array, 0, &signed);
            array
        }
        Err(_) => JByteArray::default(),
    }
}

fn long_array<'local>(env: &mut JNIEnv<'local>, values: &[i64]) -> JLongArray<'local> {
    match env.new_long_array(values.len() as i32) {
        Ok(array) => {
            let _ = env.set_long_array_region(&array, 0, values);
            array
        }
        Err(_) => JLongArray::default(),
    }
}

/// Text fields that may contain tabs/newlines travel %-escaped so tab-joined
/// rows stay unambiguous (% → %25, TAB → %09, LF → %0A).
fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '\t' => out.push_str("%09"),
            '\n' => out.push_str("%0A"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            match &value[index + 1..index + 3] {
                "25" => {
                    out.push('%');
                    index += 3;
                    continue;
                }
                "09" => {
                    out.push('\t');
                    index += 3;
                    continue;
                }
                "0A" | "0a" => {
                    out.push('\n');
                    index += 3;
                    continue;
                }
                _ => {}
            }
        }
        let ch_len = value[index..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&value[index..index + ch_len]);
        index += ch_len;
    }
    out
}

fn download_config(
    quality: &str,
    audio_only: bool,
    audio_track: &str,
    include_subtitle: bool,
    subtitle_language: &str,
    include_cover: bool,
    template: &str,
    attachments_only: bool,
    bitrate_has: bool,
    bitrate: i64,
) -> litube_downloader::model::DownloadConfig {
    litube_downloader::model::DownloadConfig {
        video_quality: optional_text(quality).map(str::to_string),
        audio_only,
        audio_track: optional_text(audio_track).map(str::to_string),
        include_subtitle,
        subtitle_language: optional_text(subtitle_language).map(str::to_string),
        include_cover,
        file_name_template: optional_text(template).map(str::to_string),
        attachments_only,
        audio_bitrate: if bitrate_has { Some(bitrate) } else { None },
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDownloadConfigFingerprint<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
    quality: JString<'local>,
    audio_only: jboolean,
    audio_track: JString<'local>,
    include_subtitle: jboolean,
    subtitle_language: JString<'local>,
    include_cover: jboolean,
    template: JString<'local>,
    attachments_only: jboolean,
    bitrate_has: jboolean,
    bitrate: i64,
) -> JString<'local> {
    let video_id = read_string(&mut env, &video_id);
    let quality = read_string(&mut env, &quality);
    let audio_track = read_string(&mut env, &audio_track);
    let subtitle_language = read_string(&mut env, &subtitle_language);
    let template = read_string(&mut env, &template);
    let config = download_config(
        &quality,
        audio_only != 0,
        &audio_track,
        include_subtitle != 0,
        &subtitle_language,
        include_cover != 0,
        &template,
        attachments_only != 0,
        bitrate_has != 0,
        bitrate,
    );
    env.new_string(config.fingerprint(&video_id)).unwrap()
}

/// [kind, value]: kind 0 = accepted, 1 = TooManyItems, 2 = TooLarge.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSnapshotValidate<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    name: JString<'local>,
    source_name: JString<'local>,
    quality: JString<'local>,
    audio_only: jboolean,
    audio_track: JString<'local>,
    include_subtitle: jboolean,
    subtitle_language: JString<'local>,
    include_cover: jboolean,
    template: JString<'local>,
    attachments_only: jboolean,
    bitrate_has: jboolean,
    bitrate: i64,
    item_rows: JObjectArray<'local>,
    payload_has: jboolean,
    payload_bytes: i64,
) -> JLongArray<'local> {
    let name = read_string(&mut env, &name);
    let source_name = read_string(&mut env, &source_name);
    let quality = read_string(&mut env, &quality);
    let audio_track = read_string(&mut env, &audio_track);
    let subtitle_language = read_string(&mut env, &subtitle_language);
    let template = read_string(&mut env, &template);
    let config = download_config(
        &quality,
        audio_only != 0,
        &audio_track,
        include_subtitle != 0,
        &subtitle_language,
        include_cover != 0,
        &template,
        attachments_only != 0,
        bitrate_has != 0,
        bitrate,
    );
    let rows = read_string_array(&mut env, &item_rows);
    // Owned configs per item outlive the views.
    let mut owned: Vec<(String, String, Option<String>, Option<String>, litube_downloader::model::DownloadConfig)> =
        Vec::with_capacity(rows.len());
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        let get = |i: usize| f.get(i).copied().unwrap_or("");
        let item_config = download_config(
            &unescape_field(get(6)),
            get(7) == "1",
            &unescape_field(get(8)),
            get(9) == "1",
            &unescape_field(get(10)),
            get(11) == "1",
            &unescape_field(get(12)),
            get(13) == "1",
            get(14) == "1",
            get(15).parse::<i64>().unwrap_or(0),
        );
        owned.push((
            unescape_field(get(0)),
            unescape_field(get(1)),
            if get(2) == "1" { Some(unescape_field(get(3))) } else { None },
            if get(4) == "1" { Some(unescape_field(get(5))) } else { None },
            item_config,
        ));
    }
    let items: Vec<litube_downloader::snapshot_guard::SnapshotItemView> = owned
        .iter()
        .map(|(video_id, title, author, thumb, item_config)| litube_downloader::snapshot_guard::SnapshotItemView {
            video_id,
            title,
            author: author.as_deref(),
            thumbnail_url: thumb.as_deref(),
            config: item_config,
        })
        .collect();
    let payload = if payload_has != 0 { Some(payload_bytes) } else { None };
    let result = match litube_downloader::snapshot_guard::validate(&name, &source_name, &config, &items, payload) {
        None => vec![0, 0],
        Some(litube_downloader::snapshot_guard::SnapshotReject::TooManyItems { count }) => {
            vec![1, count as i64]
        }
        Some(litube_downloader::snapshot_guard::SnapshotReject::TooLarge { bytes }) => vec![2, bytes],
    };
    long_array(&mut env, &result)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeBackoffMs<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    attempt: i32,
) -> i64 {
    litube_downloader::settings::backoff_for_attempt(attempt.max(0) as usize)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeStableIsDevelopment<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    version: JString<'local>,
) -> jboolean {
    let version = read_string(&mut env, &version);
    litube_domains::stable_version::is_development(&version) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeStableIsNewer<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    current: JString<'local>,
    latest: JString<'local>,
) -> jboolean {
    let current = read_string(&mut env, &current);
    let latest = read_string(&mut env, &latest);
    litube_domains::stable_version::is_newer(&current, &latest) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAnonymousVisitorCookie<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    headers: JString<'local>,
    stored: JString<'local>,
) -> JString<'local> {
    let headers = read_string(&mut env, &headers);
    let stored = read_string(&mut env, &stored);
    let cookie = litube_domains::data_media::anonymous_visitor_cookie(&headers, optional_text(&stored))
        .unwrap_or_default();
    env.new_string(cookie).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRecommendationEndpoint<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
) -> JObjectArray<'local> {
    let video_id = read_string(&mut env, &video_id);
    match litube_domains::data_media::recommendation_menu_endpoint(&video_id) {
        Some((panel_id, params)) => string_array(&mut env, &[panel_id, params]),
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeResumePositionMs<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    seconds: i64,
) -> i64 {
    litube_domains::data_media::resume_position_ms(Some(seconds)).unwrap_or(-1)
}

fn rating_from(ordinal: i32) -> litube_domains::watch::VideoRating {
    match ordinal {
        1 => litube_domains::watch::VideoRating::Like,
        2 => litube_domains::watch::VideoRating::Dislike,
        _ => litube_domains::watch::VideoRating::None,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeVoteFor<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rating: i32,
    previous: i32,
) -> JString<'local> {
    let vote = litube_domains::data_media::vote_for(rating_from(rating), rating_from(previous));
    env.new_string(vote).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRatingExpectedState<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rating: i32,
) -> JString<'local> {
    let state = litube_domains::data_media::expected_rating_state(rating_from(rating));
    env.new_string(state).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeRatingRecognized<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    state: JString<'local>,
) -> jboolean {
    let state = read_string(&mut env, &state);
    litube_domains::data_media::is_recognized_rating(&state) as jboolean
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeLiveChatKey<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    has_video: jboolean,
    video_live: jboolean,
    chat_key: JString<'local>,
    player_live: jboolean,
    comments_open: jboolean,
    search_open: jboolean,
    fullscreen: jboolean,
    pip: jboolean,
) -> JString<'local> {
    let chat_key = read_string(&mut env, &chat_key);
    let video = litube_domains::watch::LiveChatVideo {
        live: video_live != 0,
        chat_key: optional_text(&chat_key),
    };
    let input = if has_video != 0 { Some(&video) } else { None };
    let key = litube_domains::watch::live_chat_target(
        input,
        player_live != 0,
        comments_open != 0,
        search_open != 0,
        fullscreen != 0,
        pip != 0,
    )
    .map_or(String::new(), |target| target.key);
    env.new_string(key).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSafeCommentUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    value: JString<'local>,
) -> JString<'local> {
    let value = read_string(&mut env, &value);
    let safe = litube_domains::comments::safe_comment_url(&value).unwrap_or_default();
    env.new_string(safe).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCommentTimestamp<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    value: JString<'local>,
) -> i64 {
    let value = read_string(&mut env, &value);
    litube_domains::comments::comment_timestamp(&value).unwrap_or(-1)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAdjustedCommentCount<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    value: JString<'local>,
    delta: i32,
) -> JString<'local> {
    let value = read_string(&mut env, &value);
    let adjusted = litube_domains::comments::adjusted_comment_count(&value, delta as i64);
    env.new_string(adjusted).unwrap()
}

fn comment_run_from_row(row: &str) -> litube_domains::comments::CommentTextRun {
    let f: Vec<&str> = row.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    let seconds = |extra: &str| -> Option<i64> {
        if extra.is_empty() {
            None
        } else {
            extra.parse::<i64>().ok()
        }
    };
    let link = match get(1) {
        "1" => Some(litube_domains::comments::CommentLink::Video {
            id: unescape_field(get(2)),
            seconds: seconds(get(4)),
        }),
        "2" => Some(litube_domains::comments::CommentLink::Channel {
            id: unescape_field(get(2)),
        }),
        "3" => Some(litube_domains::comments::CommentLink::External {
            url: unescape_field(get(3)),
        }),
        _ => None,
    };
    litube_domains::comments::CommentTextRun {
        text: unescape_field(get(0)),
        link,
        bold: get(5) == "1",
        italic: get(6) == "1",
        strikethrough: get(7) == "1",
    }
}

fn comment_run_row(run: &litube_domains::comments::CommentTextRun) -> String {
    let (kind, id, url, seconds) = match &run.link {
        Some(litube_domains::comments::CommentLink::Video { id, seconds }) => {
            ("1", id.clone(), String::new(), seconds.map_or(String::new(), |s| s.to_string()))
        }
        Some(litube_domains::comments::CommentLink::Channel { id }) => {
            ("2", id.clone(), String::new(), String::new())
        }
        Some(litube_domains::comments::CommentLink::External { url }) => {
            ("3", String::new(), url.clone(), String::new())
        }
        None => ("0", String::new(), String::new(), String::new()),
    };
    format!(
        "{}\t{kind}\t{}\t{}\t{seconds}\t{}\t{}\t{}",
        escape_field(&run.text),
        escape_field(&id),
        escape_field(&url),
        run.bold as i32,
        run.italic as i32,
        run.strikethrough as i32,
    )
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCommentTextRuns<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    body: JString<'local>,
    rows: JObjectArray<'local>,
    video_id: JString<'local>,
) -> JObjectArray<'local> {
    let body = read_string(&mut env, &body);
    let rows = read_string_array(&mut env, &rows);
    let video_id = read_string(&mut env, &video_id);
    let runs: Vec<litube_domains::comments::CommentTextRun> =
        rows.iter().map(|row| comment_run_from_row(row)).collect();
    let out = litube_domains::comments::text_runs(&body, &runs, optional_text(&video_id));
    let rows: Vec<String> = out.iter().map(comment_run_row).collect();
    string_array(&mut env, &rows)
}

fn comment_link(kind: i32, id: &str, url: &str, seconds_has: bool, seconds: i64) -> litube_domains::comments::CommentLink {
    match kind {
        1 => litube_domains::comments::CommentLink::Video {
            id: id.to_string(),
            seconds: if seconds_has { Some(seconds) } else { None },
        },
        2 => litube_domains::comments::CommentLink::Channel { id: id.to_string() },
        _ => litube_domains::comments::CommentLink::External { url: url.to_string() },
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCommentSeekPosition<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    kind: i32,
    link_id: JString<'local>,
    link_url: JString<'local>,
    seconds_has: jboolean,
    seconds: i64,
    current_id: JString<'local>,
    duration_ms: i64,
    live: jboolean,
) -> i64 {
    let link_id = read_string(&mut env, &link_id);
    let link_url = read_string(&mut env, &link_url);
    let current_id = read_string(&mut env, &current_id);
    let link = comment_link(kind, &link_id, &link_url, seconds_has != 0, seconds);
    litube_domains::comments::seek_position(
        &link,
        optional_text(&current_id),
        duration_ms,
        live != 0,
    )
    .unwrap_or(-1)
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCommentLinkUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    kind: i32,
    link_id: JString<'local>,
    link_url: JString<'local>,
    seconds_has: jboolean,
    seconds: i64,
) -> JString<'local> {
    let link_id = read_string(&mut env, &link_id);
    let link_url = read_string(&mut env, &link_url);
    let link = comment_link(kind, &link_id, &link_url, seconds_has != 0, seconds);
    let url = litube_domains::comments::link_url(&link).unwrap_or_default();
    env.new_string(url).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeGalleryAllowed<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> jboolean {
    let url = read_string(&mut env, &url);
    litube_domains::gallery::allowed(&url) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeGalleryEvictionPlan<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    names: JObjectArray<'local>,
    mtimes: JLongArray<'local>,
    lengths: JLongArray<'local>,
    now_ms: i64,
) -> JObjectArray<'local> {
    let names = read_string_array(&mut env, &names);
    let mtimes = read_long_array(&mut env, &mtimes);
    let lengths = read_long_array(&mut env, &lengths);
    let files: Vec<(&str, i64, i64)> = names
        .iter()
        .zip(mtimes.iter())
        .zip(lengths.iter())
        .map(|((name, &mtime), &length)| (name.as_str(), mtime, length))
        .collect();
    let plan = litube_domains::gallery::eviction_plan(&files, now_ms);
    string_array(&mut env, &plan)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeGallerySampleSize<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    width: i32,
    height: i32,
) -> i32 {
    litube_domains::gallery::sample_size(width, height)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeThumbnailHostAllowed<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    url: JString<'local>,
) -> jboolean {
    let url = read_string(&mut env, &url);
    litube_core::url_policy::thumbnail_host_allowed(&url) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDeArrowThumbnailUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
    has_time: jboolean,
    time: f64,
) -> JString<'local> {
    let video_id = read_string(&mut env, &video_id);
    let url = litube_domains::dearrow::thumbnail_url(&video_id, if has_time != 0 { Some(time) } else { None })
        .unwrap_or_default();
    env.new_string(url).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDeArrowDisplayTitle<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    has_replaced: jboolean,
    replaced: JString<'local>,
    original: JString<'local>,
) -> JString<'local> {
    let replaced = read_string(&mut env, &replaced);
    let original = read_string(&mut env, &original);
    let shown = litube_domains::dearrow::display_title(
        if has_replaced != 0 { Some(replaced.as_str()) } else { None },
        &original,
    );
    env.new_string(shown).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDeArrowDisplayArtwork<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    has_replaced: jboolean,
    replaced: JString<'local>,
    original: JString<'local>,
) -> JString<'local> {
    let replaced = read_string(&mut env, &replaced);
    let original = read_string(&mut env, &original);
    let shown = litube_domains::dearrow::display_artwork(
        if has_replaced != 0 { Some(replaced.as_str()) } else { None },
        &original,
    );
    env.new_string(shown).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareVideoUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
) -> JString<'local> {
    let video_id = read_string(&mut env, &video_id);
    let url = litube_domains::share::video_url_for(&video_id).unwrap_or_default();
    env.new_string(url).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSharePlaylistUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    playlist_id: JString<'local>,
) -> JString<'local> {
    let playlist_id = read_string(&mut env, &playlist_id);
    let url = litube_domains::share::playlist_url_for(&playlist_id).unwrap_or_default();
    env.new_string(url).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShareChannelUrl<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    channel_id: JString<'local>,
) -> JString<'local> {
    let channel_id = read_string(&mut env, &channel_id);
    let url = litube_domains::share::channel_url_for(&channel_id).unwrap_or_default();
    env.new_string(url).unwrap()
}

static WATCH_PROVISIONAL: std::sync::OnceLock<
    std::sync::Mutex<litube_domains::watch::WatchProvisionalStore>,
> = std::sync::OnceLock::new();

fn watch_provisional_store() -> &'static std::sync::Mutex<litube_domains::watch::WatchProvisionalStore> {
    WATCH_PROVISIONAL.get_or_init(|| {
        std::sync::Mutex::new(litube_domains::watch::WatchProvisionalStore::new())
    })
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchPut<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
    title: JString<'local>,
    channel: JString<'local>,
    channel_id: JString<'local>,
    avatar_has: jboolean,
    avatar: JString<'local>,
    artwork: JString<'local>,
    views: JString<'local>,
    age: JString<'local>,
    duration: JString<'local>,
    live: jboolean,
    progress_has: jboolean,
    progress: f32,
) {
    let item = litube_domains::watch::WatchProvisional {
        video_id: read_string(&mut env, &video_id),
        title: read_string(&mut env, &title),
        channel: read_string(&mut env, &channel),
        channel_id: read_string(&mut env, &channel_id),
        avatar: if avatar_has != 0 {
            Some(read_string(&mut env, &avatar))
        } else {
            None
        },
        artwork: read_string(&mut env, &artwork),
        views: read_string(&mut env, &views),
        age: read_string(&mut env, &age),
        duration: read_string(&mut env, &duration),
        live: live != 0,
        progress: if progress_has != 0 { Some(progress) } else { None },
    };
    if let Ok(mut guard) = watch_provisional_store().lock() {
        guard.put(item);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchConsume<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    video_id: JString<'local>,
) -> JObjectArray<'local> {
    let video_id = read_string(&mut env, &video_id);
    let item = watch_provisional_store()
        .lock()
        .ok()
        .and_then(|mut guard| guard.consume(&video_id));
    match item {
        Some(item) => {
            let row = format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                escape_field(&item.video_id),
                escape_field(&item.title),
                escape_field(&item.channel),
                escape_field(&item.channel_id),
                item.avatar.is_some() as i32,
                escape_field(item.avatar.as_deref().unwrap_or("")),
                escape_field(&item.artwork),
                escape_field(&item.views),
                escape_field(&item.age),
                escape_field(&item.duration),
                item.live as i32,
                item.progress.is_some() as i32,
                item.progress.map_or(String::new(), |value| value.to_string()),
            );
            string_array(&mut env, &[row])
        }
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAutomaticPagingPaused<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    empty_auto_loads: i32,
) -> jboolean {
    litube_domains::home::automatic_paging_paused(empty_auto_loads) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeEnumerationCapped<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    loaded: i32,
) -> jboolean {
    litube_domains::playlist::enumeration_capped(loaded.max(0) as usize) as jboolean
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeSearchMerge<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    title: JString<'local>,
    channel: JString<'local>,
    channel_id: JString<'local>,
    views: JString<'local>,
    age: JString<'local>,
    duration: JString<'local>,
    artwork: JString<'local>,
    avatar_has: jboolean,
    avatar: JString<'local>,
    o_title: JString<'local>,
    o_channel: JString<'local>,
    o_channel_id: JString<'local>,
    o_views: JString<'local>,
    o_age: JString<'local>,
    o_duration: JString<'local>,
    o_artwork: JString<'local>,
    o_avatar_has: jboolean,
    o_avatar: JString<'local>,
) -> JObjectArray<'local> {
    let own = litube_domains::search::SearchResult {
        title: read_string(&mut env, &title),
        channel: read_string(&mut env, &channel),
        channel_id: read_string(&mut env, &channel_id),
        views: read_string(&mut env, &views),
        age: read_string(&mut env, &age),
        duration: read_string(&mut env, &duration),
        artwork: read_string(&mut env, &artwork),
        avatar: if avatar_has != 0 {
            Some(read_string(&mut env, &avatar))
        } else {
            None
        },
        ..litube_domains::search::SearchResult::default()
    };
    let other = litube_domains::search::SearchResult {
        title: read_string(&mut env, &o_title),
        channel: read_string(&mut env, &o_channel),
        channel_id: read_string(&mut env, &o_channel_id),
        views: read_string(&mut env, &o_views),
        age: read_string(&mut env, &o_age),
        duration: read_string(&mut env, &o_duration),
        artwork: read_string(&mut env, &o_artwork),
        avatar: if o_avatar_has != 0 {
            Some(read_string(&mut env, &o_avatar))
        } else {
            None
        },
        ..litube_domains::search::SearchResult::default()
    };
    let merged = own.with_missing_display_from(&other);
    string_array(
        &mut env,
        &[
            merged.title,
            merged.channel,
            merged.channel_id,
            merged.views,
            merged.age,
            merged.duration,
            merged.artwork,
            if merged.avatar.is_some() { "1".to_string() } else { "0".to_string() },
            merged.avatar.unwrap_or_default(),
        ],
    )
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeHomeMerge<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    title: JString<'local>,
    author: JString<'local>,
    metadata: JString<'local>,
    artwork: JString<'local>,
    duration: JString<'local>,
    channel_id: JString<'local>,
    age_has: jboolean,
    age: JString<'local>,
    avatar_has: jboolean,
    avatar: JString<'local>,
    o_title: JString<'local>,
    o_author: JString<'local>,
    o_metadata: JString<'local>,
    o_artwork: JString<'local>,
    o_duration: JString<'local>,
    o_channel_id: JString<'local>,
    o_age_has: jboolean,
    o_age: JString<'local>,
    o_avatar_has: jboolean,
    o_avatar: JString<'local>,
) -> JObjectArray<'local> {
    let own = litube_domains::home::FeedVideo {
        title: read_string(&mut env, &title),
        author: read_string(&mut env, &author),
        metadata: read_string(&mut env, &metadata),
        artwork: read_string(&mut env, &artwork),
        duration: read_string(&mut env, &duration),
        channel_id: read_string(&mut env, &channel_id),
        age: if age_has != 0 {
            Some(read_string(&mut env, &age))
        } else {
            None
        },
        avatar: if avatar_has != 0 {
            Some(read_string(&mut env, &avatar))
        } else {
            None
        },
        ..litube_domains::home::FeedVideo::default()
    };
    let other = litube_domains::home::FeedVideo {
        title: read_string(&mut env, &o_title),
        author: read_string(&mut env, &o_author),
        metadata: read_string(&mut env, &o_metadata),
        artwork: read_string(&mut env, &o_artwork),
        duration: read_string(&mut env, &o_duration),
        channel_id: read_string(&mut env, &o_channel_id),
        age: if o_age_has != 0 {
            Some(read_string(&mut env, &o_age))
        } else {
            None
        },
        avatar: if o_avatar_has != 0 {
            Some(read_string(&mut env, &o_avatar))
        } else {
            None
        },
        ..litube_domains::home::FeedVideo::default()
    };
    let merged = own.with_missing_display_from(&other);
    string_array(
        &mut env,
        &[
            merged.title,
            merged.author,
            merged.metadata,
            merged.artwork,
            merged.duration,
            merged.channel_id,
            if merged.age.is_some() { "1".to_string() } else { "0".to_string() },
            merged.age.unwrap_or_default(),
            if merged.avatar.is_some() { "1".to_string() } else { "0".to_string() },
            merged.avatar.unwrap_or_default(),
        ],
    )
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShortsEntryUsable<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    generation: i64,
    identity: i64,
    started_ms: i64,
    now_ms: i64,
    cancelled: jboolean,
) -> jboolean {
    litube_domains::shorts::entry_usable(generation, identity, started_ms, now_ms, cancelled != 0)
        as jboolean
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeShortsFillFrom<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    id: JString<'local>,
    title: JString<'local>,
    author: JString<'local>,
    channel_id: JString<'local>,
    artwork: JString<'local>,
    views: JString<'local>,
    likes: JString<'local>,
    comments: JString<'local>,
    avatar: JString<'local>,
    d_title: JString<'local>,
    d_author: JString<'local>,
    d_channel_id: JString<'local>,
    d_artwork: JString<'local>,
    d_views: JString<'local>,
    d_likes: JString<'local>,
    d_comments: JString<'local>,
    d_avatar: JString<'local>,
) -> JObjectArray<'local> {
    let base = litube_domains::shorts::ShortItem {
        id: read_string(&mut env, &id),
        title: read_string(&mut env, &title),
        author: read_string(&mut env, &author),
        channel_id: read_string(&mut env, &channel_id),
        artwork: read_string(&mut env, &artwork),
        views: read_string(&mut env, &views),
        likes: read_string(&mut env, &likes),
        comments: read_string(&mut env, &comments),
        avatar: read_string(&mut env, &avatar),
    };
    let detail = litube_domains::shorts::ShortItem {
        id: base.id.clone(),
        title: read_string(&mut env, &d_title),
        author: read_string(&mut env, &d_author),
        channel_id: read_string(&mut env, &d_channel_id),
        artwork: read_string(&mut env, &d_artwork),
        views: read_string(&mut env, &d_views),
        likes: read_string(&mut env, &d_likes),
        comments: read_string(&mut env, &d_comments),
        avatar: read_string(&mut env, &d_avatar),
    };
    let filled = base.fill_from(&detail);
    string_array(
        &mut env,
        &[
            filled.title,
            filled.author,
            filled.channel_id,
            filled.artwork,
            filled.views,
            filled.likes,
            filled.comments,
            filled.avatar,
        ],
    )
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastSidxParse<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    data: JByteArray<'local>,
    data_start_offset: i64,
) -> JLongArray<'local> {
    let bytes = read_byte_array(&mut env, &data);
    match litube_cast::sidx::parse(&bytes, data_start_offset) {
        Some(index) => {
            let mut flat: Vec<i64> = Vec::with_capacity(1 + index.sizes.len() * 4);
            flat.push(index.sizes.len() as i64);
            flat.extend(index.sizes.iter().map(|&size| size as i64));
            flat.extend(index.offsets.iter().copied());
            flat.extend(index.durations_us.iter().copied());
            flat.extend(index.times_us.iter().copied());
            long_array(&mut env, &flat)
        }
        None => long_array(&mut env, &[]),
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastMediaStatus<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    media_session_id: i32,
    player_state: JString<'local>,
    idle_reason: JString<'local>,
    has_current: jboolean,
    current_seconds: f64,
    has_duration: jboolean,
    duration_seconds: f64,
) -> JObjectArray<'local> {
    let player_state = read_string(&mut env, &player_state);
    let idle_reason = read_string(&mut env, &idle_reason);
    let input = litube_cast::protocol::MediaStatusInput {
        media_session_id,
        player_state: optional_text(&player_state).map(str::to_string),
        idle_reason: optional_text(&idle_reason).map(str::to_string),
        current_time_seconds: if has_current != 0 { Some(current_seconds) } else { None },
        media_duration_seconds: if has_duration != 0 { Some(duration_seconds) } else { None },
    };
    let status = litube_cast::protocol::MediaStatus::parse(&input);
    string_array(
        &mut env,
        &[
            status.media_session_id.to_string(),
            status.position_ms.to_string(),
            status.duration_ms.to_string(),
            status.player_state.unwrap_or_default(),
            status.idle_reason.unwrap_or_default(),
        ],
    )
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastCodecEncode<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    protocol_version: i32,
    source_id: JString<'local>,
    destination_id: JString<'local>,
    namespace: JString<'local>,
    payload_type: i32,
    payload_utf8: JString<'local>,
    payload_binary: JByteArray<'local>,
    has_binary: jboolean,
) -> JByteArray<'local> {
    let binary = read_byte_array(&mut env, &payload_binary);
    let message = litube_cast::protocol::CastMessage {
        protocol_version,
        source_id: read_string(&mut env, &source_id),
        destination_id: read_string(&mut env, &destination_id),
        namespace: read_string(&mut env, &namespace),
        payload_type,
        payload_utf8: Some(read_string(&mut env, &payload_utf8)),
        payload_binary: if has_binary != 0 { Some(binary) } else { None },
    };
    let encoded = litube_cast::protocol::encode(&message);
    byte_array(&mut env, &encoded)
}

/// [protocolVersion, sourceId, destId, namespace, payloadType, utf8Has,
/// utf8, binaryHas]; empty on malformed input (the Kotlin codec then throws).
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastCodecDecode<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    data: JByteArray<'local>,
) -> JObjectArray<'local> {
    let bytes = read_byte_array(&mut env, &data);
    match litube_cast::protocol::decode(&bytes) {
        Some(message) => string_array(
            &mut env,
            &[
                message.protocol_version.to_string(),
                message.source_id,
                message.destination_id,
                message.namespace,
                message.payload_type.to_string(),
                if message.payload_utf8.is_some() { "1".to_string() } else { "0".to_string() },
                message.payload_utf8.unwrap_or_default(),
                if message.payload_binary.is_some() { "1".to_string() } else { "0".to_string() },
            ],
        ),
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeCastCodecDecodeBinary<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    data: JByteArray<'local>,
) -> JByteArray<'local> {
    let bytes = read_byte_array(&mut env, &data);
    match litube_cast::protocol::decode(&bytes) {
        Some(message) => match message.payload_binary {
            Some(binary) => byte_array(&mut env, &binary),
            None => JByteArray::default(),
        },
        None => JByteArray::default(),
    }
}

struct WatchdogHandle {
    watchdog: std::sync::Mutex<litube_diagnostics::watchdog::ProgressWatchdog>,
}

fn with_watchdog<R>(
    handle: i64,
    f: impl FnOnce(&mut litube_diagnostics::watchdog::ProgressWatchdog) -> R,
) -> Option<R> {
    if handle == 0 {
        return None;
    }
    let boxed = unsafe { &*(handle as *const WatchdogHandle) };
    boxed.watchdog.lock().ok().map(|mut guard| f(&mut guard))
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchdogCreate<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    threshold_ms: i64,
    stack_after_has: jboolean,
    stack_after_ms: i64,
) -> i64 {
    let boxed = Box::new(WatchdogHandle {
        watchdog: std::sync::Mutex::new(litube_diagnostics::watchdog::ProgressWatchdog::new(
            threshold_ms,
            if stack_after_has != 0 { Some(stack_after_ms) } else { None },
        )),
    });
    Box::into_raw(boxed) as i64
}

/// Rows: [stackDue(0/1), "reason<TAB>durationMs"...] — empty when no handle.
#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchdogSample<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    now_ms: i64,
    has_value: jboolean,
    value: i64,
    eligible: jboolean,
) -> JObjectArray<'local> {
    let outcome = with_watchdog(handle, |watchdog| {
        watchdog.sample(
            now_ms,
            if has_value != 0 { Some(value) } else { None },
            eligible != 0,
        )
    });
    match outcome {
        Some(outcome) => {
            let mut rows: Vec<String> = vec![if outcome.stack_due { "1".to_string() } else { "0".to_string() }];
            rows.extend(
                outcome
                    .transitions
                    .iter()
                    .map(|t| format!("{}\t{}", t.reason, t.duration_ms)),
            );
            string_array(&mut env, &rows)
        }
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchdogReset<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
    reason: JString<'local>,
) -> JObjectArray<'local> {
    let reason = read_string(&mut env, &reason);
    let transitions = with_watchdog(handle, |watchdog| watchdog.reset(&reason));
    match transitions {
        Some(transitions) => {
            let rows: Vec<String> = transitions
                .iter()
                .map(|t| format!("{}\t{}", t.reason, t.duration_ms))
                .collect();
            string_array(&mut env, &rows)
        }
        None => string_array(&mut env, &[]),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeWatchdogDestroy<'local>(
    _env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: i64,
) {
    if handle != 0 {
        drop(unsafe { Box::from_raw(handle as *mut WatchdogHandle) });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAudioTrackKey<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    row: JString<'local>,
) -> JString<'local> {
    let row = read_string(&mut env, &row);
    let formats = parse_format_rows(std::slice::from_ref(&row));
    let key = litube_player::audio_track::key(&formats[0]);
    env.new_string(key).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeAudioTrackMatches<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    row: JString<'local>,
    track_key: JString<'local>,
) -> jboolean {
    let row = read_string(&mut env, &row);
    let track_key = read_string(&mut env, &track_key);
    let formats = parse_format_rows(std::slice::from_ref(&row));
    litube_player::audio_track::matches(&formats[0], &track_key) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeParseConfig<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    html: JString<'local>,
) -> JString<'local> {
    let html = read_string(&mut env, &html);
    let config = litube_extractor::parse_config::parse_config(&html);
    env.new_string(config).unwrap()
}

/// [expectedBytes, totalHas, total, errorMessage]; errorMessage "" on success.
// kindOrdinal: 0 = HEADER, 1 = QUERY, 2 = NONE (Kotlin MediaRange order).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeMediaWindow<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    query_range: JString<'local>,
    range_header: JString<'local>,
    content_range: JString<'local>,
    body_length: i64,
    code: i32,
    kind_ordinal: i32,
    chunk_limit: i64,
    resource_length: i64,
) -> JObjectArray<'local> {
    let query_range = read_string(&mut env, &query_range);
    let range_header = read_string(&mut env, &range_header);
    let content_range = read_string(&mut env, &content_range);
    let kind = match kind_ordinal {
        0 => litube_extractor::media_window::MediaRangeKind::Header,
        1 => litube_extractor::media_window::MediaRangeKind::Query,
        _ => litube_extractor::media_window::MediaRangeKind::None,
    };
    let input = litube_extractor::media_window::MediaWindowInput {
        query_range: optional_text(&query_range),
        range_header: optional_text(&range_header),
        content_range: optional_text(&content_range),
        body_content_length: body_length,
        code,
        kind,
        chunk_limit,
        resource_length,
    };
    let values: Vec<String> = match litube_extractor::media_window::evaluate(&input) {
        Ok(window) => vec![
            window.expected_bytes.to_string(),
            if window.total.is_some() { "1".to_string() } else { "0".to_string() },
            window.total.map_or(String::new(), |total| total.to_string()),
            String::new(),
        ],
        Err(message) => vec!["0".to_string(), "0".to_string(), String::new(), message.to_string()],
    };
    string_array(&mut env, &values)
}

fn parse_dash_rows(rows: &[String]) -> Vec<litube_extractor::model::Format> {
    let mut formats = parse_format_rows(rows);
    for (format, row) in formats.iter_mut().zip(rows.iter()) {
        let fields: Vec<&str> = row.split('\t').collect();
        let get = |index: usize| fields.get(index).copied().unwrap_or("");
        format.width = get(17).parse::<i32>().unwrap_or(0);
        format.itag = get(18).parse::<i32>().ok();
        format.container = optional_text(get(19)).map(str::to_string);
        format.mime_type = get(20).to_string();
        format.approx_duration_ms = get(21).parse::<i64>().unwrap_or(-1);
        format.sample_rate = get(22).parse::<i32>().unwrap_or(-1);
        format.audio_channels = get(23).parse::<i32>().unwrap_or(-1);
    }
    formats
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDashBuild<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    duration_fallback: i64,
) -> JString<'local> {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_dash_rows(&rows);
    let mpd = formats
        .first()
        .and_then(|format| litube_player::dash::build(format, duration_fallback))
        .unwrap_or_default();
    env.new_string(mpd).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeDashBuildPool<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    duration_fallback: i64,
) -> JString<'local> {
    let rows = read_string_array(&mut env, &rows);
    let formats = parse_dash_rows(&rows);
    let mpd = litube_player::dash::build_pool(&formats, duration_fallback).unwrap_or_default();
    env.new_string(mpd).unwrap()
}

fn queue_item_from_row(row: &str) -> litube_player::queue::QueueItem {
    let f: Vec<&str> = row.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    litube_player::queue::QueueItem {
        video_id: unescape_field(get(0)),
        url: unescape_field(get(1)),
        title: unescape_field(get(2)),
        author: if get(3) == "1" { Some(unescape_field(get(4))) } else { None },
        thumbnail_url: if get(5) == "1" { Some(unescape_field(get(6))) } else { None },
    }
}

fn queue_item_row(item: &litube_player::queue::QueueItem) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}",
        escape_field(&item.video_id),
        escape_field(&item.url),
        escape_field(&item.title),
        item.author.is_some() as i32,
        escape_field(item.author.as_deref().unwrap_or("")),
        item.thumbnail_url.is_some() as i32,
        escape_field(item.thumbnail_url.as_deref().unwrap_or("")),
    )
}

fn queue_rows<'local>(
    env: &mut JNIEnv<'local>,
    items: &[litube_player::queue::QueueItem],
) -> JObjectArray<'local> {
    let rows: Vec<String> = items.iter().map(queue_item_row).collect();
    string_array(env, &rows)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueOwnerId<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    signed_in: jboolean,
    account_id: JString<'local>,
    on_behalf_of_user: JString<'local>,
) -> JString<'local> {
    let account_id = read_string(&mut env, &account_id);
    let on_behalf = read_string(&mut env, &on_behalf_of_user);
    let owner = litube_player::queue::owner_id(
        signed_in != 0,
        optional_text(&account_id),
        optional_text(&on_behalf),
    );
    env.new_string(owner).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueSanitize<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    row: JString<'local>,
) -> JString<'local> {
    let row = read_string(&mut env, &row);
    let item = queue_item_from_row(&row);
    let clean = litube_player::queue::sanitize(&item)
        .map(|clean| queue_item_row(&clean))
        .unwrap_or_default();
    env.new_string(clean).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueAdd<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    item_row: JString<'local>,
    playing_id: JString<'local>,
) -> JObjectArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let item = queue_item_from_row(&read_string(&mut env, &item_row));
    let playing = read_string(&mut env, &playing_id);
    let next = litube_player::queue::add(&items, &item, optional_text(&playing));
    queue_rows(&mut env, &next)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueAddNext<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    item_row: JString<'local>,
    playing_id: JString<'local>,
) -> JObjectArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let item = queue_item_from_row(&read_string(&mut env, &item_row));
    let playing = read_string(&mut env, &playing_id);
    let next = litube_player::queue::add_next(&items, &item, optional_text(&playing));
    queue_rows(&mut env, &next)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueRemove<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    video_id: JString<'local>,
) -> JObjectArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let video_id = read_string(&mut env, &video_id);
    let next = litube_player::queue::remove(&items, &video_id);
    queue_rows(&mut env, &next)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueMove<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    from_index: i32,
    to_index: i32,
) -> JObjectArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let next = litube_player::queue::move_item(&items, from_index, to_index);
    queue_rows(&mut env, &next)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueUpsertPlaying<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    item_row: JString<'local>,
) -> JObjectArray<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let item = queue_item_from_row(&read_string(&mut env, &item_row));
    let next = litube_player::queue::upsert_playing(&items, &item);
    queue_rows(&mut env, &next)
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueueNextStrict<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    current_id: JString<'local>,
) -> JString<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let current = read_string(&mut env, &current_id);
    let next = litube_player::queue::next_strict(&items, optional_text(&current))
        .map(|item| queue_item_row(&item))
        .unwrap_or_default();
    env.new_string(next).unwrap()
}

#[no_mangle]
pub extern "system" fn Java_com_hhst_youtubelite_NativeBridge_nativeQueuePrevious<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    rows: JObjectArray<'local>,
    current_id: JString<'local>,
) -> JString<'local> {
    let rows = read_string_array(&mut env, &rows);
    let items: Vec<litube_player::queue::QueueItem> =
        rows.iter().map(|row| queue_item_from_row(row)).collect();
    let current = read_string(&mut env, &current_id);
    let next = litube_player::queue::previous(&items, &current)
        .map(|item| queue_item_row(&item))
        .unwrap_or_default();
    env.new_string(next).unwrap()
}
