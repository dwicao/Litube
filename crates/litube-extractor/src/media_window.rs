//! Media response-window validation: prove a CDN response is exactly the
//! byte range that was requested before any of it reaches the player.
//! Port of `YoutubeMediaRequests.window` plus the Content-Range parsing in
//! `downloader/net/DownloadRangeParser`. On the Kotlin side a rejection is
//! an `IOException` carrying the same message returned here.

/// `plan.range` in Kotlin (`MediaRange { HEADER, QUERY, NONE }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaRangeKind {
    Header,
    Query,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentRange {
    pub start: i64,
    pub end: i64,
    pub total: Option<i64>,
}

/// Port of `DownloadRangeParser.parse`: the whole trimmed header must be
/// `bytes <start>-<end>/<total|*>` (case-insensitive), with `end >= start`
/// and, when present, `0 < total` and `end < total`.
pub fn parse_content_range(header: Option<&str>) -> Option<ContentRange> {
    let raw = header?.trim();
    let bytes = raw.as_bytes();
    if bytes.len() < 5 || !bytes[..5].eq_ignore_ascii_case(b"bytes") {
        return None;
    }
    let mut index = 5;
    let ws_start = index;
    while index < bytes.len()
        && matches!(bytes[index], b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
    {
        index += 1;
    }
    if index == ws_start {
        return None;
    }
    let read_number = |bytes: &[u8], index: &mut usize| -> Option<i64> {
        let start = *index;
        while *index < bytes.len() && bytes[*index].is_ascii_digit() {
            *index += 1;
        }
        if *index == start {
            return None;
        }
        std::str::from_utf8(&bytes[start..*index]).ok()?.parse::<i64>().ok()
    };
    let start = read_number(bytes, &mut index)?;
    if bytes.get(index) != Some(&b'-') {
        return None;
    }
    index += 1;
    let end = read_number(bytes, &mut index)?;
    if bytes.get(index) != Some(&b'/') {
        return None;
    }
    index += 1;
    let total = if bytes.get(index) == Some(&b'*') {
        index += 1;
        None
    } else {
        Some(read_number(bytes, &mut index)?)
    };
    if index != bytes.len() {
        return None;
    }
    if end < start {
        return None;
    }
    if let Some(total) = total {
        if total <= 0 || end >= total {
            return None;
        }
    }
    Some(ContentRange { start, end, total })
}

pub struct MediaWindowInput<'a> {
    /// `range` query parameter of the response request URL, when present.
    pub query_range: Option<&'a str>,
    /// `Range` header of the response request (`bytes=...`), when present.
    pub range_header: Option<&'a str>,
    /// `Content-Range` header of the response.
    pub content_range: Option<&'a str>,
    /// Response body length; -1 when unknown.
    pub body_content_length: i64,
    pub code: i32,
    pub kind: MediaRangeKind,
    pub chunk_limit: i64,
    pub resource_length: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaWindow {
    pub expected_bytes: i64,
    pub total: Option<i64>,
}

/// Validates the response window. Err carries the exact IOException message
/// the Kotlin implementation throws.
pub fn evaluate(input: &MediaWindowInput) -> Result<MediaWindow, &'static str> {
    let raw: &str = match input.query_range.or_else(|| {
        input
            .range_header
            .map(|header| header.strip_prefix("bytes=").unwrap_or(header))
    }) {
        Some(raw) => raw,
        None => {
            if input.kind == MediaRangeKind::None {
                return Ok(MediaWindow {
                    expected_bytes: input.body_content_length,
                    total: None,
                });
            }
            return Err("MEDIA_RANGE_MISSING");
        }
    };

    let mut bounds = raw.split('-');
    let start: i64 = bounds
        .next()
        .and_then(|part| part.parse::<i64>().ok())
        .ok_or("MEDIA_RANGE_INVALID")?;
    let end: i64 = bounds
        .next()
        .and_then(|part| part.parse::<i64>().ok())
        .ok_or("MEDIA_RANGE_INVALID")?;
    let wanted = end.wrapping_sub(start).wrapping_add(1);
    if wanted <= 0 || wanted > input.chunk_limit {
        return Err("MEDIA_RANGE_INVALID");
    }

    let cr = parse_content_range(input.content_range);
    let length = input.body_content_length;
    let cropped = input.query_range.is_some()
        && cr.as_ref().map_or(false, |cr| {
            cr.start == 0
                && cr.total == Some(cr.end.wrapping_add(1))
                && cr.total.unwrap() <= wanted
        });

    if input.code == 206 && cr.is_none() {
        return Err("MEDIA_RANGE_MISSING");
    }
    if let Some(cr) = &cr {
        if !cropped && (cr.start != start || cr.end < cr.start || cr.end > end) {
            return Err("MEDIA_RANGE_MISMATCH");
        }
    }

    let count = cr
        .as_ref()
        .map_or(length, |cr| cr.end.wrapping_sub(cr.start).wrapping_add(1));
    // Range.NONE names the whole object. A player-added Range header is
    // optional, so a 200 without Content-Range is that object and the
    // caller skips to the requested offset.
    let whole_object = input.code == 200
        && input.query_range.is_none()
        && cr.is_none()
        && input.kind == MediaRangeKind::None;
    if count == 0 || (!whole_object && (count > wanted || length > wanted)) {
        return Err("MEDIA_RANGE_IGNORED");
    }
    if input.code == 200
        && input.query_range.is_none()
        && cr.is_none()
        && input.resource_length > 0
        && length != input.resource_length
    {
        return Err("MEDIA_OBJECT_CHANGED");
    }
    if !whole_object
        && input.code == 200
        && input.query_range.is_none()
        && cr.is_none()
        && (start != 0 || length < 0 || length > wanted)
    {
        return Err("MEDIA_RANGE_IGNORED");
    }
    if let Some(cr) = &cr {
        if length >= 0 && length != count {
            return Err("MEDIA_LENGTH_MISMATCH");
        }
    }

    let total = if cropped { None } else { cr.and_then(|cr| cr.total) };
    if input.resource_length > 0 && total.is_some() && total != Some(input.resource_length) {
        return Err("MEDIA_OBJECT_CHANGED");
    }
    Ok(MediaWindow {
        expected_bytes: count,
        total: if input.resource_length > 0 {
            Some(input.resource_length)
        } else {
            total
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input<'a>() -> MediaWindowInput<'a> {
        MediaWindowInput {
            query_range: None,
            range_header: None,
            content_range: None,
            body_content_length: -1,
            code: 206,
            kind: MediaRangeKind::Header,
            chunk_limit: 1_000_000,
            resource_length: -1,
        }
    }

    #[test]
    fn content_range_parsing() {
        let cr = parse_content_range(Some("bytes 0-99/200")).unwrap();
        assert_eq!((cr.start, cr.end, cr.total), (0, 99, Some(200)));
        let star = parse_content_range(Some("BYTES  5-9/*")).unwrap();
        assert_eq!(star.total, None);
        assert!(parse_content_range(Some("bytes 9-5/200")).is_none());
        assert!(parse_content_range(Some("bytes 0-200/200")).is_none());
        assert!(parse_content_range(Some("bytes 0-99/0")).is_none());
        assert!(parse_content_range(Some("bytes 0-99/200 ")).is_some());
        assert!(parse_content_range(Some("bytes0-99/200")).is_none());
        assert!(parse_content_range(Some("items 0-99/200")).is_none());
        assert!(parse_content_range(None).is_none());
    }

    #[test]
    fn unranged_plan_accepts_whole_body() {
        let mut input = sample_input();
        input.kind = MediaRangeKind::None;
        input.code = 200;
        input.body_content_length = 1234;
        let window = evaluate(&input).unwrap();
        assert_eq!(window.expected_bytes, 1234);
        assert_eq!(window.total, None);
    }

    #[test]
    fn missing_range_for_ranged_plan_is_rejected() {
        assert_eq!(evaluate(&sample_input()), Err("MEDIA_RANGE_MISSING"));
    }

    #[test]
    fn partial_content_proves_position_and_length() {
        let mut input = sample_input();
        input.range_header = Some("bytes=1000-1999");
        input.content_range = Some("bytes 1000-1999/5000");
        input.body_content_length = 1000;
        let window = evaluate(&input).unwrap();
        assert_eq!(window.expected_bytes, 1000);
        assert_eq!(window.total, Some(5000));
    }

    #[test]
    fn partial_without_content_range_is_rejected() {
        let mut input = sample_input();
        input.range_header = Some("bytes=0-99");
        input.body_content_length = 100;
        assert_eq!(evaluate(&input), Err("MEDIA_RANGE_MISSING"));
    }

    #[test]
    fn mismatched_content_range_is_rejected() {
        let mut input = sample_input();
        input.range_header = Some("bytes=100-199");
        input.content_range = Some("bytes 0-99/5000");
        input.body_content_length = 100;
        assert_eq!(evaluate(&input), Err("MEDIA_RANGE_MISMATCH"));
    }

    #[test]
    fn query_cropped_view_keeps_no_total() {
        let mut input = sample_input();
        input.kind = MediaRangeKind::Query;
        input.query_range = Some("0-999");
        input.content_range = Some("bytes 0-199/200");
        input.body_content_length = 200;
        let window = evaluate(&input).unwrap();
        assert_eq!(window.expected_bytes, 200);
        assert_eq!(window.total, None);
    }

    #[test]
    fn ignored_range_on_200_is_rejected() {
        let mut input = sample_input();
        input.code = 200;
        input.range_header = Some("bytes=500-1499");
        input.body_content_length = 5000;
        assert_eq!(evaluate(&input), Err("MEDIA_RANGE_IGNORED"));
    }

    #[test]
    fn changed_object_identity_is_rejected() {
        let mut input = sample_input();
        input.range_header = Some("bytes=0-99");
        input.content_range = Some("bytes 0-99/5000");
        input.body_content_length = 100;
        input.resource_length = 6000;
        assert_eq!(evaluate(&input), Err("MEDIA_OBJECT_CHANGED"));

        // Whole-object (NONE) plans return at once in the Kotlin original,
        // before any identity validation.
        let mut whole = sample_input();
        whole.kind = MediaRangeKind::None;
        whole.code = 200;
        whole.body_content_length = 42;
        whole.resource_length = 43;
        assert_eq!(evaluate(&whole).unwrap().expected_bytes, 42);
    }

    #[test]
    fn invalid_range_bounds_are_rejected() {
        let mut input = sample_input();
        input.range_header = Some("bytes=abc-def");
        assert_eq!(evaluate(&input), Err("MEDIA_RANGE_INVALID"));
        let mut input = sample_input();
        input.range_header = Some("bytes=200-100");
        assert_eq!(evaluate(&input), Err("MEDIA_RANGE_INVALID"));
    }
}
