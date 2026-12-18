//! DeArrow display helpers. Port of the pure parts of
//! `dearrow/DeArrowDisplay.kt`: originals stay canonical; a replacement is
//! shown only when it arrived (and, for titles, is non-blank).

pub fn thumbnail_url(video_id: &str, thumb_time: Option<f64>) -> Option<String> {
    let time = thumb_time?;
    Some(format!(
        "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID={video_id}&time={}",
        format_time(time)
    ))
}

fn format_time(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

/// Title rule: a non-blank replacement wins, otherwise the original.
pub fn display_title(replaced: Option<&str>, original: &str) -> String {
    replaced.filter(|text| !text.is_blank()).unwrap_or(original).to_string()
}

/// Artwork rule: any arrived replacement wins, otherwise the original.
pub fn display_artwork(replaced: Option<&str>, original: &str) -> String {
    replaced.unwrap_or(original).to_string()
}

trait BlankCheck {
    fn is_blank(&self) -> bool;
}

impl BlankCheck for str {
    fn is_blank(&self) -> bool {
        self.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_url_formatting() {
        assert_eq!(
            thumbnail_url("abc", Some(12.5)).unwrap(),
            "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=abc&time=12.5"
        );
        assert_eq!(
            thumbnail_url("abc", Some(12.0)).unwrap(),
            "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=abc&time=12.0"
        );
        assert_eq!(thumbnail_url("abc", None), None);
    }

    #[test]
    fn display_fallbacks() {
        assert_eq!(display_title(Some("New"), "Old"), "New");
        assert_eq!(display_title(Some("  "), "Old"), "Old");
        assert_eq!(display_title(None, "Old"), "Old");
        assert_eq!(display_artwork(Some("https://new"), "https://old"), "https://new");
        assert_eq!(display_artwork(None, "https://old"), "https://old");
    }
}
