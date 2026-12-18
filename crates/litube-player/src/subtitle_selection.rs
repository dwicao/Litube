//! Caption pick by concrete track identity (`en|manual` / `en|auto`). A
//! language-only preferred value is the pre-identity pref: human captions
//! for that language, then auto-generated.
//! Port of `player/datasource/SubtitleSelection.kt`.

use litube_extractor::model::Subtitle;

const AUTO: &str = "auto";

pub fn key(language: &str, auto_generated: bool) -> String {
    format!("{language}|{}", if auto_generated { "auto" } else { "manual" })
}

pub fn language_of(track_key: &str) -> &str {
    track_key.split('|').next().unwrap_or(track_key)
}

pub fn auto_generated(track_key: &str) -> Option<bool> {
    let sep = track_key.find('|')?;
    Some(&track_key[sep + 1..] == AUTO)
}

pub fn select<'a>(subtitles: &'a [Subtitle], track_key: Option<&str>) -> Option<&'a Subtitle> {
    let track_key = track_key?;
    if track_key.trim().is_empty() {
        return None;
    }
    let language = language_of(track_key);
    let want_auto = auto_generated(track_key);
    let matches: Vec<&Subtitle> = subtitles
        .iter()
        .filter(|s| s.language_code.eq_ignore_ascii_case(language))
        .collect();
    if matches.is_empty() {
        return None;
    }
    if let Some(want) = want_auto {
        return matches
            .iter()
            .copied()
            .find(|s| s.auto_generated == want)
            .or_else(|| matches.first().copied());
    }
    matches
        .iter()
        .copied()
        .find(|s| !s.auto_generated)
        .or_else(|| matches.first().copied())
}

/// Maps a stored pref (legacy language or track key) onto a persistable key.
pub fn migrate<'a>(preferred: Option<&str>, subtitles: &'a [Subtitle]) -> Option<String> {
    let preferred = preferred?;
    if preferred.trim().is_empty() {
        return None;
    }
    match select(subtitles, Some(preferred)) {
        Some(picked) => Some(key(&picked.language_code, picked.auto_generated)),
        None => Some(preferred.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subtitle(language: &str, auto: bool) -> Subtitle {
        Subtitle { language_code: language.to_string(), auto_generated: auto, ..Subtitle::default() }
    }

    #[test]
    fn key_parsing() {
        assert_eq!(key("en", true), "en|auto");
        assert_eq!(key("en", false), "en|manual");
        assert_eq!(language_of("en|manual"), "en");
        assert_eq!(language_of("en"), "en");
        assert_eq!(auto_generated("en|auto"), Some(true));
        assert_eq!(auto_generated("en|manual"), Some(false));
        assert_eq!(auto_generated("en"), None);
    }

    #[test]
    fn selection_rules() {
        let subtitles = vec![subtitle("en", true), subtitle("en", false), subtitle("es", false)];
        assert_eq!(select(&subtitles, Some("en|manual")).unwrap().auto_generated, false);
        assert_eq!(select(&subtitles, Some("en|auto")).unwrap().auto_generated, true);
        // Language-only pref: human first.
        assert_eq!(select(&subtitles, Some("en")).unwrap().auto_generated, false);
        // Requested kind missing: fall back to any caption in the language.
        let only_auto = vec![subtitle("de", true)];
        assert_eq!(select(&only_auto, Some("de|manual")).unwrap().auto_generated, true);
        assert_eq!(select(&subtitles, Some("fr")), None);
        assert_eq!(select(&subtitles, None), None);
        assert_eq!(select(&subtitles, Some("  ")), None);
        assert_eq!(select(&[], Some("en")), None);
    }

    #[test]
    fn migrate_rules() {
        let subtitles = vec![subtitle("en", false)];
        assert_eq!(migrate(Some("en"), &subtitles).unwrap(), "en|manual");
        assert_eq!(migrate(Some("fr"), &subtitles).unwrap(), "fr");
        assert_eq!(migrate(None, &subtitles), None);
        assert_eq!(migrate(Some(""), &subtitles), None);
    }
}
