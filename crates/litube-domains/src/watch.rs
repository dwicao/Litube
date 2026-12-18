//! Watch-domain pure logic: `VideoRating`, the bounded provisional-summary
//! handoff store (port of `watch/domain/WatchProvisional.kt`), and the
//! live-chat routing predicate (port of `watch/chat/LiveChatRouting.kt`).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoRating {
    #[default]
    None,
    Like,
    Dislike,
}

/// Presentation-only summary a tapped card hands to Watch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WatchProvisional {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: String,
    pub avatar: Option<String>,
    pub artwork: String,
    pub views: String,
    pub age: String,
    pub duration: String,
    pub live: bool,
    pub progress: Option<f32>,
}

/// Bounded in-process handoff: entries are consumed on read, and the store
/// keeps at most `LIMIT` entries (least-recently-put evicted first).
pub struct WatchProvisionalStore {
    entries: Vec<WatchProvisional>,
}

impl WatchProvisionalStore {
    pub const LIMIT: usize = 24;

    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    pub fn put(&mut self, provisional: WatchProvisional) {
        self.entries.retain(|existing| existing.video_id != provisional.video_id);
        self.entries.push(provisional);
        while self.entries.len() > Self::LIMIT {
            self.entries.remove(0);
        }
    }

    pub fn consume(&mut self, video_id: &str) -> Option<WatchProvisional> {
        let index = self.entries.iter().position(|entry| entry.video_id == video_id)?;
        Some(self.entries.remove(index))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for WatchProvisionalStore {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveChatTarget {
    pub key: String,
    pub replay: bool,
    /// Filled by the shell from its chat-parameter builder; routing itself
    /// is decided here.
    pub message_params: Option<String>,
}

pub struct LiveChatVideo<'a> {
    pub live: bool,
    pub chat_key: Option<&'a str>,
}

/// Archived chat does not replace the video's comments.
pub fn live_chat_target(
    video: Option<&LiveChatVideo>,
    player_live: bool,
    comments_open: bool,
    search_open: bool,
    fullscreen: bool,
    pip: bool,
) -> Option<LiveChatTarget> {
    if !comments_open || search_open || fullscreen || pip {
        return None;
    }
    let video_live = video.map_or(false, |video| video.live);
    if !player_live && !video_live {
        return None;
    }
    let key = video.and_then(|video| video.chat_key).filter(|key| !key.trim().is_empty())?;
    Some(LiveChatTarget { key: key.to_string(), replay: false, message_params: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provisional(id: &str) -> WatchProvisional {
        WatchProvisional { video_id: id.to_string(), ..WatchProvisional::default() }
    }

    #[test]
    fn store_consumes_on_read_and_bounds() {
        let mut store = WatchProvisionalStore::new();
        store.put(provisional("a"));
        assert_eq!(store.consume("a").unwrap().video_id, "a");
        assert_eq!(store.consume("a"), None);
        for n in 0..30 {
            store.put(provisional(&format!("v{n}")));
        }
        assert_eq!(store.len(), WatchProvisionalStore::LIMIT);
        assert_eq!(store.consume("v0"), None);
        assert!(store.consume("v29").is_some());
        // Re-putting an existing id refreshes without growing the store.
        store.put(provisional("v10"));
        let before = store.len();
        store.put(provisional("v10"));
        assert_eq!(store.len(), before);
    }

    #[test]
    fn chat_routing_rules() {
        let live_video = LiveChatVideo { live: true, chat_key: Some("key-1") };
        let target = live_chat_target(Some(&live_video), true, true, false, false, false).unwrap();
        assert_eq!(target.key, "key-1");
        assert!(!target.replay);
        // Closed surfaces win.
        assert!(live_chat_target(Some(&live_video), true, false, false, false, false).is_none());
        assert!(live_chat_target(Some(&live_video), true, true, true, false, false).is_none());
        assert!(live_chat_target(Some(&live_video), true, true, false, true, false).is_none());
        assert!(live_chat_target(Some(&live_video), true, true, false, false, true).is_none());
        // Neither player nor video live: no chat.
        let vod = LiveChatVideo { live: false, chat_key: Some("key-1") };
        assert!(live_chat_target(Some(&vod), false, true, false, false, false).is_none());
        // Blank or missing chat key: no target.
        let keyless = LiveChatVideo { live: true, chat_key: Some("  ") };
        assert!(live_chat_target(Some(&keyless), true, true, false, false, false).is_none());
        assert!(live_chat_target(None, true, true, false, false, false).is_none());
        assert_eq!(VideoRating::default(), VideoRating::None);
    }
}
