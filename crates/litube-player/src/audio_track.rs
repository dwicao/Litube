//! Audio-track keys and matching. Port of
//! `com.hhst.youtubelite.player.datasource.AudioTrackIdentity` (the
//! locale-display-name helper is shell-side; identity logic is here).

use litube_extractor::model::Format;

#[derive(Clone, Debug, PartialEq)]
pub struct AudioTrackChoice {
    pub key: String,
    pub label: String,
    pub language_tag: Option<String>,
    pub track_type: Option<String>,
    pub track_name: Option<String>,
}

fn contains_original_label(label: &str) -> bool {
    let lower = label.to_ascii_lowercase();
    // Word-boundary-ish check for "original", plus the CJK labels the
    // Kotlin regex enumerates.
    let padded = format!(" {lower} ");
    padded.contains(" original ")
        || padded.contains("）original")
        || label.contains("原始")
        || label.contains("原聲")
        || label.contains("原声")
        || label.contains("オリジナル")
        || label.contains("오리지널")
        || viral_word_original(&lower)
}

fn viral_word_original(lower: &str) -> bool {
    // ASCII word match for `original` bounded by non-letters.
    let bytes = lower.as_bytes();
    let needle = b"original";
    if lower.len() < needle.len() {
        return false;
    }
    (0..=lower.len() - needle.len()).any(|i| {
        &bytes[i..i + needle.len()] == needle
            && (i == 0 || !bytes[i - 1].is_ascii_alphabetic())
            && (i + needle.len() >= lower.len() || !bytes[i + needle.len()].is_ascii_alphabetic())
    })
}

pub fn is_original(format: &Format) -> bool {
    format.audio_track_original
        || format
            .audio_track_type
            .as_deref()
            .map_or(false, |t| t.eq_ignore_ascii_case("original"))
}

/// Keys fall back id → locale+type → name; old language-only prefs (`en`)
/// still match via [`matches`].
pub fn key(format: &Format) -> String {
    if let Some(id) = format.audio_track_id.as_deref().filter(|s| !s.is_empty()) {
        return format!("id:{id}");
    }
    let locale = format.audio_locale.as_deref().unwrap_or("");
    let track_type = format.audio_track_type.as_deref().unwrap_or("");
    if !locale.is_empty() {
        return format!("loc:{locale}|{track_type}");
    }
    if let Some(name) = format.audio_track_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return if track_type.is_empty() {
            format!("name:{name}")
        } else {
            format!("name:{name}|{track_type}")
        };
    }
    if !track_type.is_empty() {
        return format!("loc:|{track_type}");
    }
    String::new()
}

pub fn language_of(tag: Option<&str>) -> String {
    tag.unwrap_or("")
        .split('-')
        .next()
        .unwrap_or("")
        .split('_')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn locale_matches(actual: &str, stored: &str) -> bool {
    if actual.eq_ignore_ascii_case(stored) {
        return true;
    }
    let stored_lang = language_of(Some(stored));
    language_of(Some(actual)) == stored_lang && !stored_lang.is_empty()
}

pub fn matches(format: &Format, track_key: &str) -> bool {
    if track_key.is_empty() {
        return false;
    }
    if key(format) == track_key {
        return true;
    }
    let Some(locale) = format.audio_locale.as_deref() else { return false };
    if track_key.starts_with("id:") || track_key.starts_with("name:") {
        return false;
    }
    if let Some(rest) = track_key.strip_prefix("loc:") {
        let (want_loc, want_type) = match rest.split_once('|') {
            Some((loc, ty)) => (loc, ty),
            None => (rest, ""),
        };
        if !want_loc.is_empty() && !locale_matches(locale, want_loc) {
            return false;
        }
        if !want_type.is_empty()
            && !format.audio_track_type.as_deref().unwrap_or("").eq_ignore_ascii_case(want_type)
        {
            return false;
        }
        return true;
    }
    // Legacy remembered value: ISO language, optionally with region.
    locale_matches(locale, track_key)
}

pub fn matching_formats<'a>(formats: &'a [Format], track_key: &str) -> Vec<&'a Format> {
    if let Some(identity) = track_key.strip_prefix("hls:") {
        let (language, name) = match identity.split_once(':') {
            Some((lang, name)) => (lang, name),
            None => (identity, ""),
        };
        let candidates: Vec<&Format> = formats
            .iter()
            .filter(|f| {
                language.is_empty()
                    || f.audio_locale.as_deref().map_or(false, |loc| locale_matches(loc, language))
            })
            .collect();
        let named: Vec<&Format> = candidates
            .iter()
            .copied()
            .filter(|f| {
                !name.is_empty()
                    && f.audio_track_name.as_deref().map_or(false, |n| n.eq_ignore_ascii_case(name))
            })
            .collect();
        if !named.is_empty() {
            return named;
        }
        let typed: Vec<&Format> = if contains_original_label(name) {
            candidates.into_iter().filter(|f| is_original(f)).collect()
        } else {
            candidates
        };
        let mut keys: Vec<String> = typed.iter().map(|f| key(f)).collect();
        keys.sort();
        keys.dedup();
        return if keys.len() == 1 { typed } else { Vec::new() };
    }
    formats.iter().filter(|f| matches(f, track_key)).collect()
}

/// Blank when the rendition gave it no identity.
pub fn rendition_key(language: Option<&str>, label: Option<&str>) -> String {
    let lang = language.unwrap_or("").trim();
    let name = label.unwrap_or("").trim();
    if lang.is_empty() && name.is_empty() {
        return String::new();
    }
    format!("hls:{lang}:{name}")
}

fn type_label(track_type: Option<&str>) -> Option<&'static str> {
    match track_type.unwrap_or("").to_ascii_lowercase().as_str() {
        "dubbed" => Some("Dubbed"),
        "descriptive" => Some("Descriptive"),
        "secondary" => Some("Secondary"),
        "original" => Some("Original"),
        _ => None,
    }
}

pub fn label(format: &Format, show_type: bool) -> String {
    let lang = format
        .audio_locale
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| format.audio_track_name.clone())
        .unwrap_or_else(|| "Audio".to_string());
    if !show_type {
        return lang;
    }
    match type_label(format.audio_track_type.as_deref()) {
        Some(ty) => format!("{lang} · {ty}"),
        None => lang,
    }
}

pub fn choices(formats: &[Format]) -> Vec<AudioTrackChoice> {
    let mut unique: Vec<&Format> = Vec::new();
    for format in formats.iter().filter(|f| f.audio_only) {
        let dedupe = key(format);
        let dedupe = if dedupe.is_empty() { format.url.clone() } else { dedupe };
        if !unique.iter().any(|f| {
            let existing = key(f);
            (if existing.is_empty() { f.url.clone() } else { existing }) == dedupe
        }) {
            unique.push(format);
        }
    }
    let mut out = Vec::new();
    for format in &unique {
        let mut choice_key = key(format);
        if choice_key.is_empty() {
            choice_key = format.audio_locale.clone().unwrap_or_default();
        }
        let same_lang_count = unique
            .iter()
            .filter(|f| language_of(f.audio_locale.as_deref()) == language_of(format.audio_locale.as_deref()))
            .count();
        let track_type = format.audio_track_type.as_deref().unwrap_or("");
        let show_type = same_lang_count > 1 || (!track_type.is_empty() && track_type != "original");
        if choice_key.is_empty() {
            continue;
        }
        out.push(AudioTrackChoice {
            key: choice_key,
            label: label(format, show_type),
            language_tag: format.audio_locale.clone(),
            track_type: if show_type { format.audio_track_type.clone() } else { None },
            track_name: format.audio_track_name.clone(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use litube_extractor::model::Format;

    fn audio(locale: Option<&str>, track_type: Option<&str>) -> Format {
        Format {
            url: "https://x/audio".to_string(),
            audio_only: true,
            audio_locale: locale.map(str::to_string),
            audio_track_type: track_type.map(str::to_string),
            ..Format::new("https://x/audio")
        }
    }

    #[test]
    fn key_fallback_chain() {
        let mut f = audio(Some("en"), Some("original"));
        assert_eq!(key(&f), "loc:en|original");
        f.audio_track_id = Some("track-1".to_string());
        assert_eq!(key(&f), "id:track-1");
        let mut f = audio(None, Some("dubbed"));
        f.audio_track_name = Some("  Spanish  ".to_string());
        assert_eq!(key(&f), "name:Spanish|dubbed");
        let f = audio(None, Some("secondary"));
        assert_eq!(key(&f), "loc:|secondary");
        let f = audio(None, None);
        assert_eq!(key(&f), "");
    }

    #[test]
    fn is_original_checks_flag_and_type() {
        assert!(is_original(&audio(None, Some("Original"))));
        let mut f = audio(None, Some("dubbed"));
        f.audio_track_original = true;
        assert!(is_original(&f));
        assert!(!is_original(&audio(None, Some("dubbed"))));
    }

    #[test]
    fn matches_locale_and_legacy() {
        let f = audio(Some("en-US"), Some("original"));
        assert!(matches(&f, "loc:en|original"));
        assert!(matches(&f, "loc:en-US|original"));
        assert!(matches(&f, "en"));
        assert!(!matches(&f, "loc:es|original"));
        assert!(!matches(&f, "loc:en|dubbed"));
        assert!(!matches(&f, "id:other"));
        assert!(!matches(&f, ""));
    }

    #[test]
    fn matching_hls_renditions() {
        let mut named = audio(Some("en"), Some("original"));
        named.audio_track_name = Some("English original".to_string());
        let formats = vec![named.clone(), audio(Some("es"), Some("dubbed"))];
        let matched = matching_formats(&formats, "hls:en:English original");
        assert_eq!(matched.len(), 1);
        assert_eq!(matching_formats(&formats, "hls:en:missing").len(), 1);
        assert_eq!(rendition_key(Some("en"), Some("English")), "hls:en:English");
        assert_eq!(rendition_key(None, None), "");
        assert_eq!(rendition_key(Some("  "), Some("")), "");
    }

    #[test]
    fn choices_dedupe_and_label() {
        let mut a = audio(Some("en"), Some("original"));
        a.url = "https://x/1".to_string();
        let mut b = audio(Some("en"), Some("dubbed"));
        b.url = "https://x/2".to_string();
        let mut dup = a.clone();
        dup.url = "https://x/3".to_string();
        let choices = choices(&[a, b, dup]);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].label, "en · Original");
        assert_eq!(choices[1].label, "en · Dubbed");
        assert_eq!(label(&audio(None, None), false), "Audio");
    }

    #[test]
    fn locale_matching() {
        assert!(locale_matches("en-US", "en"));
        assert!(locale_matches("en", "en-US"));
        assert!(!locale_matches("es", "en"));
        assert!(locale_matches("EN", "en"));
    }
}
