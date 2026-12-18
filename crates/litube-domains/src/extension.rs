//! Preference keys, first-launch defaults and settings-backup validation.
//! Ports of `extension/PreferenceKeys.kt` constants and the validation
//! rules in `extension/SettingsBackup.kt` (JSON parsing/storage stay shell-side).

use litube_downloader::settings as download_settings;

pub const HAPTIC_STRENGTH: &str = "haptic_strength";
pub const THEME_MODE: &str = "theme_mode";
pub const APP_LANGUAGE: &str = "app_language";
pub const ENABLE_DISPLAY_DISLIKES: &str = "enable_display_dislikes";
pub const ENABLE_HIDE_SHORTS: &str = "enable_hide_shorts";
pub const PRIVATE_BROWSING: &str = "private_browsing";
pub const REMEMBER_QUALITY: &str = "remember_quality";
pub const REMEMBER_PLAYBACK_SPEED: &str = "remember_playback_speed";
pub const REMEMBER_LAST_POSITION: &str = "remember_last_position";
pub const REMEMBER_RESIZE_MODE: &str = "remember_resize_mode";
pub const USE_ORIGINAL_TITLE: &str = "use_original_title";
pub const ENABLE_AUTOPLAY: &str = "enable_autoplay";
pub const ENABLE_BACKGROUND_PLAY: &str = "enable_background_play";
pub const ENABLE_PIP: &str = "enable_pip";
pub const ENABLE_IN_APP_MINI_PLAYER: &str = "enable_in_app_mini_player";
pub const DATA_SAVER: &str = "data_saver";
pub const SKIP_SPONSORS: &str = "skip_sponsors";
pub const SKIP_SELF_PROMO: &str = "skip_self_promo";
pub const SKIP_INTERACTION: &str = "skip_interaction";
pub const SKIP_INTRO: &str = "skip_intro";
pub const SKIP_OUTRO: &str = "skip_outro";
pub const SKIP_PREVIEW: &str = "skip_preview";
pub const SKIP_MUSIC_OFFTOPIC: &str = "skip_music_offtopic";
pub const SKIP_FILLER: &str = "skip_filler";
pub const SKIP_POI_HIGHLIGHT: &str = "skip_poi_highlight";
pub const SPONSOR_COUNTDOWN: &str = "sponsor_countdown";
pub const DEARROW_TITLES: &str = "dearrow_titles";
pub const DEARROW_THUMBNAILS: &str = "dearrow_thumbnails";
pub const ENABLE_SHOW_LIKES: &str = "enable_show_likes";
pub const ENABLE_PLAYER_GESTURES: &str = "enable_player_gestures";

pub const GESTURE_TAP_WINDOWED: &str = "gesture_tap_windowed";
pub const GESTURE_TAP_FULLSCREEN: &str = "gesture_tap_fullscreen";
pub const GESTURE_DOUBLE_TAP_WINDOWED: &str = "gesture_double_tap_windowed";
pub const GESTURE_DOUBLE_TAP_FULLSCREEN: &str = "gesture_double_tap_fullscreen";
pub const GESTURE_LONG_PRESS_WINDOWED: &str = "gesture_long_press_windowed";
pub const GESTURE_LONG_PRESS_FULLSCREEN: &str = "gesture_long_press_fullscreen";
pub const GESTURE_BRIGHTNESS_WINDOWED: &str = "gesture_brightness_windowed";
pub const GESTURE_BRIGHTNESS_FULLSCREEN: &str = "gesture_brightness_fullscreen";
pub const GESTURE_VOLUME_WINDOWED: &str = "gesture_volume_windowed";
pub const GESTURE_VOLUME_FULLSCREEN: &str = "gesture_volume_fullscreen";
pub const GESTURE_SEEK_WINDOWED: &str = "gesture_seek_windowed";
pub const GESTURE_SEEK_FULLSCREEN: &str = "gesture_seek_fullscreen";
pub const GESTURE_FULLSCREEN_WINDOWED: &str = "gesture_fullscreen_windowed";
pub const GESTURE_FULLSCREEN_FULLSCREEN: &str = "gesture_fullscreen_fullscreen";

pub const GESTURE_KEYS: [&str; 14] = [
    GESTURE_TAP_WINDOWED,
    GESTURE_TAP_FULLSCREEN,
    GESTURE_DOUBLE_TAP_WINDOWED,
    GESTURE_DOUBLE_TAP_FULLSCREEN,
    GESTURE_LONG_PRESS_WINDOWED,
    GESTURE_LONG_PRESS_FULLSCREEN,
    GESTURE_BRIGHTNESS_WINDOWED,
    GESTURE_BRIGHTNESS_FULLSCREEN,
    GESTURE_VOLUME_WINDOWED,
    GESTURE_VOLUME_FULLSCREEN,
    GESTURE_SEEK_WINDOWED,
    GESTURE_SEEK_FULLSCREEN,
    GESTURE_FULLSCREEN_WINDOWED,
    GESTURE_FULLSCREEN_FULLSCREEN,
];

pub fn is_gesture_key(key: &str) -> bool {
    GESTURE_KEYS.contains(&key)
}

/// First-launch defaults for the boolean keys that have one.
pub fn default_for(key: &str) -> Option<bool> {
    Some(match key {
        ENABLE_DISPLAY_DISLIKES | ENABLE_SHOW_LIKES | SKIP_SPONSORS | SKIP_SELF_PROMO
        | SKIP_INTERACTION | SKIP_INTRO | SKIP_OUTRO | SKIP_PREVIEW | SKIP_MUSIC_OFFTOPIC
        | SKIP_FILLER | SKIP_POI_HIGHLIGHT | SPONSOR_COUNTDOWN | REMEMBER_LAST_POSITION
        | REMEMBER_QUALITY | ENABLE_BACKGROUND_PLAY | ENABLE_AUTOPLAY | ENABLE_PIP
        | ENABLE_IN_APP_MINI_PLAYER => true,
        ENABLE_HIDE_SHORTS | PRIVATE_BROWSING | DEARROW_TITLES | DEARROW_THUMBNAILS
        | DATA_SAVER | REMEMBER_RESIZE_MODE | REMEMBER_PLAYBACK_SPEED | USE_ORIGINAL_TITLE => false,
        GESTURE_TAP_WINDOWED | GESTURE_TAP_FULLSCREEN | GESTURE_DOUBLE_TAP_WINDOWED
        | GESTURE_DOUBLE_TAP_FULLSCREEN | GESTURE_LONG_PRESS_WINDOWED
        | GESTURE_LONG_PRESS_FULLSCREEN | GESTURE_BRIGHTNESS_WINDOWED
        | GESTURE_BRIGHTNESS_FULLSCREEN | GESTURE_VOLUME_WINDOWED | GESTURE_VOLUME_FULLSCREEN
        | GESTURE_SEEK_WINDOWED | GESTURE_SEEK_FULLSCREEN | GESTURE_FULLSCREEN_WINDOWED
        | GESTURE_FULLSCREEN_FULLSCREEN => true,
        _ => return None,
    })
}

/// Number of entries in the Kotlin DEFAULTS map (40).
pub const DEFAULTS_COUNT: usize = 40;

pub const BACKUP_SCHEMA: &str = "litube-settings";
pub const BACKUP_VERSION: i64 = 1;
pub const BACKUP_MAX_TEXT_BYTES: usize = 512 * 1024;

/// Validation rules of `SettingsBackup.parse`/`apply`, over fields the shell
/// extracts from the backup JSON (newer versions are refused, never
/// half-applied).
pub fn backup_is_valid(
    schema: Option<&str>,
    version: Option<i64>,
    preferences_count: Option<usize>,
    preferences_all_bool: bool,
    haptic_strength: Option<i64>,
    download_max_connections: Option<i64>,
    default_quality: Option<&str>,
) -> bool {
    if schema != Some(BACKUP_SCHEMA) || version != Some(BACKUP_VERSION) {
        return false;
    }
    if let Some(count) = preferences_count {
        if count > DEFAULTS_COUNT + 32 || !preferences_all_bool {
            return false;
        }
    }
    if let Some(haptic) = haptic_strength {
        if !(0..=100).contains(&haptic) {
            return false;
        }
    }
    if let Some(connections) = download_max_connections {
        if !download_settings::connections_in_range(connections) {
            return false;
        }
    }
    if let Some(quality) = default_quality {
        if !(1..=32).contains(&quality.chars().count()) {
            return false;
        }
    }
    true
}

pub fn backup_text_is_within_limit(text_len_bytes: usize) -> bool {
    text_len_bytes <= BACKUP_MAX_TEXT_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gesture_keys_and_defaults() {
        assert_eq!(GESTURE_KEYS.len(), 14);
        assert!(is_gesture_key(GESTURE_SEEK_FULLSCREEN));
        assert!(!is_gesture_key(SKIP_INTRO));
        assert_eq!(default_for(SKIP_OUTRO), Some(true));
        assert_eq!(default_for(DEARROW_TITLES), Some(false));
        assert_eq!(default_for(GESTURE_TAP_FULLSCREEN), Some(true));
        assert_eq!(default_for(THEME_MODE), None);
        assert_eq!(default_for("nope"), None);
    }

    #[test]
    fn backup_validation_rules() {
        assert!(backup_is_valid(Some(BACKUP_SCHEMA), Some(1), Some(40), true, Some(50), Some(4), Some("720p")));
        assert!(backup_is_valid(Some(BACKUP_SCHEMA), Some(1), None, false, None, None, None));
        assert!(!backup_is_valid(Some("other"), Some(1), None, false, None, None, None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(2), None, false, None, None, None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), Some(73), true, None, None, None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), Some(10), false, None, None, None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), None, false, Some(101), None, None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), None, false, None, Some(99), None));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), None, false, None, None, Some("")));
        assert!(!backup_is_valid(Some(BACKUP_SCHEMA), Some(1), None, false, None, None, Some(&"q".repeat(33))));
        assert!(backup_text_is_within_limit(512 * 1024));
        assert!(!backup_text_is_within_limit(512 * 1024 + 1));
    }
}
