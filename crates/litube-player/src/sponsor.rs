//! SponsorBlock segment parsing, category preferences and the countdown-gated
//! skip state machine. Ports of `player/sponsor/SponsorBlockParser.kt`, the
//! category mapping in `SponsorBlockManager.kt` and
//! `SponsorSkipController.kt` (HTTP fetch and Media3 seeks stay shell-side).

use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Segment {
    pub start_ms: i64,
    pub end_ms: i64,
    pub category: String,
}

impl Segment {
    pub fn new(start_ms: i64, end_ms: i64, category: &str) -> Self {
        Self { start_ms, end_ms, category: category.to_string() }
    }

    fn key(&self) -> SegKey {
        (self.start_ms, self.end_ms, self.category.clone())
    }

    fn is_skippable(&self) -> bool {
        self.end_ms > self.start_ms
    }

    fn is_highlight(&self) -> bool {
        self.end_ms == self.start_ms
    }
}

type SegKey = (i64, i64, String);

/// (preference key, SponsorBlock category) in the Kotlin manager's order;
/// mask bit N enables CATEGORY_PREFS[N].
pub const CATEGORY_PREFS: [(&str, &str); 9] = [
    ("skip_sponsors", "sponsor"),
    ("skip_self_promo", "selfpromo"),
    ("skip_interaction", "interaction"),
    ("skip_intro", "intro"),
    ("skip_outro", "outro"),
    ("skip_preview", "preview"),
    ("skip_music_offtopic", "music_offtopic"),
    ("skip_filler", "filler"),
    ("skip_poi_highlight", "poi_highlight"),
];

pub fn category_names(mask: u32) -> Vec<&'static str> {
    CATEGORY_PREFS
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1u32 << i) != 0)
        .map(|(_, pref)| pref.1)
        .collect()
}

pub fn filter_segments(segments: &[Segment], mask: u32) -> Vec<Segment> {
    let allowed: HashSet<&str> = category_names(mask).into_iter().collect();
    segments
        .iter()
        .filter(|segment| allowed.contains(segment.category.as_str()))
        .cloned()
        .collect()
}

#[derive(serde::Deserialize)]
struct Response {
    #[serde(rename = "videoID", default)]
    video_id: String,
    #[serde(default)]
    segments: Vec<SegmentData>,
}

#[derive(serde::Deserialize)]
struct SegmentData {
    #[serde(default)]
    category: String,
    #[serde(default)]
    segment: Vec<f64>,
}

/// Mirror of the Kotlin parser: rows for other videos are dropped, malformed
/// rows are skipped, malformed JSON is an error.
pub fn parse_response(text: &str, video_id: &str) -> Result<Vec<Segment>, serde_json::Error> {
    let responses: Vec<Response> = serde_json::from_str(text)?;
    let mut out = Vec::new();
    for response in responses {
        if response.video_id != video_id {
            continue;
        }
        for data in response.segments {
            if data.segment.len() < 2 {
                continue;
            }
            let (start_s, end_s) = (data.segment[0], data.segment[1]);
            if !start_s.is_finite() || !end_s.is_finite() || start_s < 0.0 || end_s < start_s {
                continue;
            }
            if end_s == start_s && data.category != "poi_highlight" {
                continue;
            }
            out.push(Segment {
                start_ms: (start_s * 1000.0) as i64,
                end_ms: (end_s * 1000.0) as i64,
                category: data.category,
            });
        }
    }
    Ok(out)
}

pub const DEFAULT_COUNTDOWN_MS: i64 = 5_000;
pub const HIGHLIGHT_CHIP_WINDOW_MS: i64 = 15_000;

/// One tick's outcome: seek target when the skip fires, the pre-skip card
/// countdown (whole seconds), chip state for the snapshot, and the next
/// position at which output can change — the boundary the shell wakes on,
/// so steady playback does not need a call per position poll.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub seek_to: Option<i64>,
    pub countdown_sec: Option<i64>,
    pub chip_active: bool,
    pub chip_is_highlight: bool,
    pub next_boundary_ms: Option<i64>,
}

/// Countdown-gated sponsor skipping (pure state machine). Default: pre-skip
/// card counts down; skip fires at the deadline. Cancel or manual seek into
/// a segment suppresses it for the rest of the video (the manual chip covers
/// that). Countdown off: first frame inside a segment skips to its end.
/// Zero-length poi_highlight markers never auto-skip; a jump chip appears
/// within HIGHLIGHT_CHIP_WINDOW_MS and retires the point on tap. Suppression
/// keys on segment identity (start/end/category), not list index, so a later
/// refetch keeps the user's opt-out.
pub struct SkipController {
    segments: Vec<Segment>,
    suppressed: HashSet<SegKey>,
    retired_highlights: HashSet<SegKey>,
    pending: Option<SegKey>,
    countdown_deadline_ms: i64,
    highlight_chip: Option<SegKey>,
    countdown_ms: i64,
    pub countdown_sec: Option<i64>,
    pub chip_active: bool,
    pub chip_is_highlight: bool,
}

impl SkipController {
    pub fn new(countdown_ms: i64) -> Self {
        Self {
            segments: Vec::new(),
            suppressed: HashSet::new(),
            retired_highlights: HashSet::new(),
            pending: None,
            countdown_deadline_ms: -1,
            highlight_chip: None,
            countdown_ms,
            countdown_sec: None,
            chip_active: false,
            chip_is_highlight: false,
        }
    }

    pub fn load_segments(&mut self, segments: Vec<Segment>) {
        self.segments = segments;
    }

    /// Advances state by [pos_ms]; the tick carries a seek target when the
    /// skip should fire.
    pub fn tick(&mut self, pos_ms: i64, countdown_enabled: bool) -> Tick {
        self.countdown_sec = None;
        self.chip_active = false;
        self.chip_is_highlight = false;
        self.highlight_chip = self.highlight_at(pos_ms);
        if let Some(inside) = self.segment_at(pos_ms) {
            let key = inside.key();
            if self.suppressed.contains(&key) {
                self.chip_active = true;
                self.pending = None;
                return self.finish(pos_ms, None);
            }
            if !countdown_enabled {
                self.pending = None;
                self.suppressed.insert(key);
                let end = inside.end_ms;
                return self.finish(pos_ms, Some(end));
            }
            if self.pending.as_ref() != Some(&key) {
                self.pending = Some(key.clone());
                self.countdown_deadline_ms = pos_ms + self.countdown_ms;
            }
            if pos_ms >= self.countdown_deadline_ms {
                self.pending = None;
                self.suppressed.insert(key);
                let end = inside.end_ms;
                return self.finish(pos_ms, Some(end));
            }
            self.countdown_sec = Some(remaining_seconds(self.countdown_deadline_ms - pos_ms));
            return self.finish(pos_ms, None);
        }
        // API order is not guaranteed; the earliest segment in the window
        // owns the card.
        let upcoming = self
            .segments
            .iter()
            .filter(|s| {
                s.is_skippable() && pos_ms < s.start_ms && pos_ms >= s.start_ms - self.countdown_ms
            })
            .min_by_key(|s| s.start_ms)
            .cloned();
        let upcoming_key = upcoming.as_ref().map(|s| s.key());
        let show_upcoming = match &upcoming {
            Some(seg) => countdown_enabled && !self.suppressed.contains(&seg.key()),
            None => false,
        };
        if show_upcoming {
            let seg = upcoming.expect("checked above");
            if self.pending != upcoming_key {
                self.pending = upcoming_key.clone();
                self.countdown_deadline_ms = seg.start_ms;
            }
            self.countdown_sec = Some(remaining_seconds(seg.start_ms - pos_ms));
        } else if self.pending.is_some() && self.pending != upcoming_key {
            self.pending = None;
        }
        // Highlight chip only when no segment chip shows; official semantics:
        // manual, never auto.
        if self.highlight_chip.is_some() {
            self.chip_active = true;
            self.chip_is_highlight = true;
        }
        self.finish(pos_ms, None)
    }

    /// User pressed "cancel" on the pre-skip card: suppress that segment.
    pub fn cancel_pending(&mut self) {
        if let Some(key) = self.pending.take() {
            self.suppressed.insert(key);
        }
        self.countdown_sec = None;
    }

    pub fn skip_pending(&mut self) -> Option<i64> {
        let key = self.pending.take();
        self.countdown_sec = None;
        let key = key?;
        let target = self.segments.iter().find(|s| s.key() == key).map(|s| s.end_ms);
        self.suppressed.insert(key);
        target
    }

    /// A deliberate seek: landing inside a segment opts out of skipping it.
    pub fn on_user_seek(&mut self, pos_ms: i64) {
        if let Some(seg) = self.segment_at(pos_ms) {
            self.suppressed.insert(seg.key());
        }
        self.pending = None;
        self.countdown_sec = None;
    }

    /// Manual chip target: highlight point, or segment end at [pos_ms].
    pub fn chip_target(&self, pos_ms: i64) -> Option<i64> {
        if self.chip_is_highlight {
            let key = self.highlight_chip.as_ref()?;
            return self
                .segments
                .iter()
                .find(|s| &s.key() == key)
                .map(|s| s.start_ms);
        }
        self.segment_at(pos_ms).map(|s| s.end_ms)
    }

    /// Highlight chip tapped: retire that point for the rest of the video.
    pub fn dismiss_highlight_chip(&mut self) {
        if let Some(key) = self.highlight_chip.take() {
            self.retired_highlights.insert(key);
        }
        self.chip_active = false;
        self.chip_is_highlight = false;
    }

    /// New video: drop suppression state from the previous one. The loaded
    /// segment list itself is replaced via load_segments.
    pub fn reset(&mut self) {
        self.suppressed.clear();
        self.retired_highlights.clear();
        self.pending = None;
        self.highlight_chip = None;
        self.countdown_deadline_ms = -1;
        self.countdown_sec = None;
        self.chip_active = false;
        self.chip_is_highlight = false;
    }

    fn segment_at(&self, pos_ms: i64) -> Option<Segment> {
        self.segments
            .iter()
            .find(|s| pos_ms >= s.start_ms && pos_ms < s.end_ms)
            .cloned()
    }

    /// Highlight point whose chip window covers [pos_ms]; the ±window avoids
    /// frame-perfect timing.
    fn highlight_at(&self, pos_ms: i64) -> Option<SegKey> {
        self.segments
            .iter()
            .find(|s| {
                s.end_ms == s.start_ms
                    && s.end_ms > 0
                    && !self.retired_highlights.contains(&s.key())
                    && pos_ms >= s.start_ms - HIGHLIGHT_CHIP_WINDOW_MS
                    && pos_ms < s.start_ms + HIGHLIGHT_CHIP_WINDOW_MS
            })
            .map(|s| s.key())
    }

    fn finish(&self, pos_ms: i64, seek_to: Option<i64>) -> Tick {
        Tick {
            seek_to,
            countdown_sec: self.countdown_sec,
            chip_active: self.chip_active,
            chip_is_highlight: self.chip_is_highlight,
            next_boundary_ms: self.compute_boundary(pos_ms),
        }
    }

    /// Smallest position after [pos_ms] at which tick output can change:
    /// segment starts/ends, pre-skip window entries, highlight window edges
    /// and the pending countdown deadline.
    fn compute_boundary(&self, pos_ms: i64) -> Option<i64> {
        let mut best: Option<i64> = None;
        let mut consider = |value: i64| {
            if value > pos_ms && best.map_or(true, |current| value < current) {
                best = Some(value);
            }
        };
        for segment in &self.segments {
            consider(segment.start_ms);
            consider(segment.end_ms);
            if segment.is_skippable() {
                consider(segment.start_ms - self.countdown_ms);
            }
            if segment.is_highlight() {
                consider(segment.start_ms - HIGHLIGHT_CHIP_WINDOW_MS);
                consider(segment.start_ms + HIGHLIGHT_CHIP_WINDOW_MS);
            }
        }
        if self.pending.is_some() {
            consider(self.countdown_deadline_ms);
        }
        best
    }
}

/// Ms remaining → whole seconds, rounding up, never negative.
fn remaining_seconds(ms: i64) -> i64 {
    ((ms + 999) / 1000).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sponsor_segments() -> Vec<Segment> {
        vec![
            Segment::new(10_000, 20_000, "sponsor"),
            Segment::new(60_000, 70_000, "sponsor"),
        ]
    }

    fn loaded() -> SkipController {
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(sponsor_segments());
        c
    }

    #[test]
    fn countdown_shows_before_segment_then_skips_at_entry() {
        let mut c = loaded();
        assert_eq!(c.tick(7_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, Some(3));
        assert_eq!(c.tick(10_000, true).seek_to, Some(20_000));
    }

    #[test]
    fn landing_mid_segment_counts_down_before_skipping() {
        let mut c = loaded();
        assert_eq!(c.tick(12_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, Some(5));
        assert_eq!(c.tick(15_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, Some(2));
        assert_eq!(c.tick(17_000, true).seek_to, Some(20_000));
    }

    #[test]
    fn cancel_suppresses_segment_and_offers_chip() {
        let mut c = loaded();
        c.tick(12_000, true);
        c.cancel_pending();
        assert_eq!(c.tick(13_000, true).seek_to, None);
        assert!(c.chip_active);
        assert_eq!(c.chip_target(13_000), Some(20_000));
    }

    #[test]
    fn skip_pending_skips_now_and_suppresses() {
        let mut c = loaded();
        c.tick(12_000, true);
        assert_eq!(c.skip_pending(), Some(20_000));
        assert_eq!(c.tick(13_000, true).seek_to, None);
        assert!(c.chip_active);
        assert_eq!(SkipController::new(DEFAULT_COUNTDOWN_MS).skip_pending(), None);
    }

    #[test]
    fn user_seek_into_segment_suppresses_it() {
        let mut c = loaded();
        c.on_user_seek(15_000);
        assert_eq!(c.tick(16_000, true).seek_to, None);
        assert!(c.chip_active);
    }

    #[test]
    fn countdown_off_skips_instantly() {
        let mut c = loaded();
        assert_eq!(c.tick(11_000, false).seek_to, Some(20_000));
        assert_eq!(c.countdown_sec, None);
    }

    #[test]
    fn suppression_survives_refetch_with_equal_segments() {
        let mut c = loaded();
        c.tick(12_000, true);
        c.cancel_pending();
        c.load_segments(sponsor_segments());
        assert_eq!(c.tick(13_000, true).seek_to, None);
        assert!(c.chip_active);
    }

    #[test]
    fn reset_clears_suppression() {
        let mut c = loaded();
        c.on_user_seek(15_000);
        c.reset();
        assert_eq!(c.tick(16_000, true).seek_to, None);
        assert!(!c.chip_active);
    }

    #[test]
    fn no_countdown_outside_pre_window() {
        let mut c = loaded();
        assert_eq!(c.tick(2_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, None);
    }

    #[test]
    fn fired_skip_does_not_rearm_on_snapback() {
        let mut c = loaded();
        c.tick(7_000, true);
        assert_eq!(c.tick(10_000, true).seek_to, Some(20_000));
        assert_eq!(c.tick(19_000, true).seek_to, None);
        assert!(c.chip_active);
        assert_eq!(c.chip_target(19_000), Some(20_000));
        let mut legacy = loaded();
        assert_eq!(legacy.tick(11_000, false).seek_to, Some(20_000));
        assert_eq!(legacy.tick(19_000, false).seek_to, None);
    }

    #[test]
    fn zero_length_poi_never_arms_countdown() {
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(vec![Segment::new(10_000, 10_000, "poi_highlight")]);
        assert_eq!(c.tick(8_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, None);
        assert_eq!(c.tick(10_000, true).seek_to, None);
        assert_eq!(c.countdown_sec, None);
    }

    fn highlights() -> Vec<Segment> {
        vec![Segment::new(60_000, 60_000, "poi_highlight")]
    }

    #[test]
    fn highlight_chip_shows_within_window_and_jumps_to_point() {
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(highlights());
        assert_eq!(c.tick(50_000, true).seek_to, None);
        assert!(c.chip_active);
        assert!(c.chip_is_highlight);
        assert_eq!(c.chip_target(50_000), Some(60_000));
        assert_eq!(c.tick(0, true).seek_to, None);
        assert!(!c.chip_active);
    }

    #[test]
    fn dismissed_highlight_stays_retired() {
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(highlights());
        c.tick(55_000, true);
        c.dismiss_highlight_chip();
        assert!(!c.chip_active);
        assert_eq!(c.tick(59_000, true).seek_to, None);
        assert!(!c.chip_active);
        assert!(!c.chip_is_highlight);
    }

    #[test]
    fn segment_chip_wins_over_highlight_chip() {
        let mut mixed = sponsor_segments();
        mixed.push(Segment::new(65_000, 65_000, "poi_highlight"));
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(mixed);
        c.on_user_seek(66_000);
        assert_eq!(c.tick(66_500, true).seek_to, None);
        assert!(c.chip_active);
        assert_eq!(c.chip_target(66_500), Some(70_000));
        assert!(!c.chip_is_highlight);
    }

    #[test]
    fn reset_clears_retired_highlights() {
        let mut c = SkipController::new(DEFAULT_COUNTDOWN_MS);
        c.load_segments(highlights());
        c.tick(55_000, true);
        c.dismiss_highlight_chip();
        c.reset();
        assert_eq!(c.tick(55_000, true).seek_to, None);
        assert!(c.chip_active);
        assert!(c.chip_is_highlight);
    }

    #[test]
    fn boundary_wakes_at_window_entries_and_deadline() {
        let mut c = loaded();
        assert_eq!(c.tick(0, true).next_boundary_ms, Some(5_000));
        assert_eq!(c.tick(7_000, true).next_boundary_ms, Some(10_000));
        let mut mid = loaded();
        assert_eq!(mid.tick(12_000, true).next_boundary_ms, Some(17_000));
        let mut between = loaded();
        assert_eq!(between.tick(30_000, true).next_boundary_ms, Some(55_000));
        let mut empty = SkipController::new(DEFAULT_COUNTDOWN_MS);
        assert_eq!(empty.tick(1_000, true).next_boundary_ms, None);
    }

    #[test]
    fn parse_filters_by_video_id_and_converts_to_ms() {
        let sample = r#"[
          {"videoID":"abc12345678","segments":[
            {"category":"sponsor","segment":[12.5,30.0]},
            {"category":"selfpromo","segment":[60.0,75.25]}]},
          {"videoID":"other000000","segments":[
            {"category":"sponsor","segment":[1.0,2.0]}]}
        ]"#;
        let segments = parse_response(sample, "abc12345678").unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_ms, 12_500);
        assert_eq!(segments[0].end_ms, 30_000);
        assert_eq!(segments[0].category, "sponsor");
        assert_eq!(segments[1].end_ms, 75_250);
        assert!(parse_response(sample, "nomatch0000").unwrap().is_empty());
    }

    #[test]
    fn parse_rejects_malformed_bodies() {
        for json in ["not json", "{}", "null"] {
            assert!(parse_response(json, "abc12345678").is_err(), "{json}");
        }
    }

    #[test]
    fn parse_drops_invalid_rows_keeps_poi_points() {
        let json = r#"[{"videoID":"v","segments":[
            {"category":"sponsor","segment":[1.0]},
            {"category":"sponsor","segment":[-1.0,2.0]},
            {"category":"sponsor","segment":[5.0,4.0]},
            {"category":"sponsor","segment":[5.0,5.0]},
            {"category":"poi_highlight","segment":[5.0,5.0]},
            {"category":"music_offtopic","segment":[0.0,51.5]}
        ]}]"#;
        let segments = parse_response(json, "v").unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].category, "poi_highlight");
        assert_eq!(segments[1].category, "music_offtopic");
        assert_eq!(segments[1].end_ms, 51_500);
    }

    #[test]
    fn category_mask_and_filter() {
        assert!(category_names(0).is_empty());
        assert_eq!(category_names(0b0000_0001), vec!["sponsor"]);
        assert_eq!(category_names(0x1FF).len(), 9);
        assert_eq!(category_names(0x1FF)[8], "poi_highlight");
        let segments = vec![
            Segment::new(0, 1000, "sponsor"),
            Segment::new(2000, 3000, "intro"),
        ];
        assert_eq!(filter_segments(&segments, 0b0000_0001).len(), 1);
        assert!(filter_segments(&segments, 0).is_empty());
    }
}
