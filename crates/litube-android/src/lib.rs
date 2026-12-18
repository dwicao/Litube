//! JNI entry points for `com.hhst.youtubelite.NativeBridge`.
//! The Kotlin shell loads `liblitube_android.so` (built in CI by cargo-ndk into
//! `jniLibs`) and calls these for the video-ID / start-position logic that
//! now lives in `litube-extractor`. Empty string means "no value", matching
//! the Kotlin wrapper's null handling.

use jni::objects::{JBooleanArray, JIntArray, JLongArray, JObject, JObjectArray, JString};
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
