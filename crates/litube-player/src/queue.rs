//! Play-queue list transitions: sanitize untrusted items, add / add-next /
//! remove / move / upsert-playing with the bounded overflow eviction.
//! Port of the pure parts of `player/QueueRepository.kt`; persistence,
//! owner swapping, and StateFlow publication stay in the Kotlin shell,
//! which owns the item list and passes it in per call.

use litube_extractor::video_id;

pub const MAX_ITEMS: usize = 50;
const MAX_TITLE_CHARS: usize = 200;
const MAX_AUTHOR_CHARS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueItem {
    pub video_id: String,
    pub url: String,
    pub title: String,
    pub author: Option<String>,
    pub thumbnail_url: Option<String>,
}

/// Stable queue owner id: this device, or one signed-in account (plus its
/// delegated channel). Derived from session identity fields only — never
/// rotating access tokens — so a stored queue survives restarts.
pub fn owner_id(signed_in: bool, account_id: Option<&str>, on_behalf_of_user: Option<&str>) -> String {
    // Blank ids fall back to the device owner, but a non-blank id is used
    // verbatim (matching Kotlin's QueueOwner.account), never trimmed.
    let account_id = account_id.filter(|id| !id.trim().is_empty());
    match (signed_in, account_id) {
        (true, Some(id)) => match on_behalf_of_user {
            Some(channel) if !channel.trim().is_empty() => format!("a:{id}:c:{channel}"),
            _ => format!("a:{id}"),
        },
        _ => "device".to_string(),
    }
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Page JS and persisted cache are untrusted: keep a real video id, a
/// canonical watch URL, bounded text, and the canonical thumbnail URL.
pub fn sanitize(item: &QueueItem) -> Option<QueueItem> {
    let id = video_id::parse(Some(&item.url))
        .or_else(|| video_id::parse(Some(&item.video_id)))?;
    Some(QueueItem {
        video_id: id.clone(),
        url: video_id::watch_url(&id),
        title: truncate_chars(item.title.trim(), MAX_TITLE_CHARS),
        author: item
            .author
            .as_deref()
            .map(|author| truncate_chars(author.trim(), MAX_AUTHOR_CHARS))
            .filter(|author| !author.is_empty()),
        thumbnail_url: Some(video_id::thumbnail_url(&id)),
    })
}

fn with_title_fallback(mut item: QueueItem) -> QueueItem {
    if item.title.trim().is_empty() {
        item.title = item.video_id.clone();
    }
    item
}

fn evict_overflow(
    mut items: Vec<QueueItem>,
    keep_video_id: Option<&str>,
    drop_from_head: bool,
) -> Vec<QueueItem> {
    while items.len() > MAX_ITEMS {
        let drop = if drop_from_head {
            items
                .iter()
                .position(|item| Some(item.video_id.as_str()) != keep_video_id)
        } else {
            items
                .iter()
                .rposition(|item| Some(item.video_id.as_str()) != keep_video_id)
        };
        match drop {
            Some(index) => {
                items.remove(index);
            }
            None => break,
        }
    }
    items
}

/// Append unless already queued. Assumes an already-sanitized item.
pub fn add(items: &[QueueItem], item: &QueueItem, playing: Option<&str>) -> Vec<QueueItem> {
    if items.iter().any(|existing| existing.video_id == item.video_id) {
        return items.to_vec();
    }
    let mut next = items.to_vec();
    next.push(with_title_fallback(item.clone()));
    evict_overflow(next, playing, true)
}

/// "Play next": insert after the playing entry, or move it there when
/// already queued; the playing item itself is never moved. With no playing
/// entry the target lands at the head. Insert-after-current orders targets
/// newest-first, so overflow drops from the tail (oldest targets).
pub fn add_next(items: &[QueueItem], item: &QueueItem, playing: Option<&str>) -> Vec<QueueItem> {
    if Some(item.video_id.as_str()) == playing {
        return items.to_vec();
    }
    let mut next: Vec<QueueItem> = items
        .iter()
        .filter(|existing| existing.video_id != item.video_id)
        .cloned()
        .collect();
    let after = playing.and_then(|id| next.iter().position(|existing| existing.video_id == id));
    let at = after.map_or(0, |index| index + 1);
    next.insert(at.min(next.len()), with_title_fallback(item.clone()));
    evict_overflow(next, playing, false)
}

pub fn remove(items: &[QueueItem], video_id: &str) -> Vec<QueueItem> {
    items
        .iter()
        .filter(|item| item.video_id != video_id)
        .cloned()
        .collect()
}

pub fn move_item(items: &[QueueItem], from_index: i32, to_index: i32) -> Vec<QueueItem> {
    let mut next = items.to_vec();
    let len = next.len() as i32;
    if from_index < 0 || from_index >= len || to_index < 0 || to_index >= len {
        return next;
    }
    let item = next.remove(from_index as usize);
    next.insert(to_index as usize, item);
    next
}

/// Marks [item] as the playing entry: merges into the existing row when
/// queued (blank title / missing author keep the old values), else appends.
pub fn upsert_playing(items: &[QueueItem], item: &QueueItem) -> Vec<QueueItem> {
    let mut next = items.to_vec();
    match next.iter().position(|existing| existing.video_id == item.video_id) {
        Some(index) => {
            let old = next[index].clone();
            next[index] = QueueItem {
                video_id: old.video_id.clone(),
                url: item.url.clone(),
                title: if item.title.trim().is_empty() {
                    old.title.clone()
                } else {
                    item.title.clone()
                },
                author: item.author.clone().or(old.author),
                thumbnail_url: item.thumbnail_url.clone(),
            };
        }
        None => next.push(item.clone()),
    }
    evict_overflow(next, Some(&item.video_id), true)
}

/// Without wrapping: null at the tail and when the current video is not
/// queued the head resumes. Navigation stops at the tail.
pub fn next_strict(items: &[QueueItem], current: Option<&str>) -> Option<QueueItem> {
    if items.is_empty() {
        return None;
    }
    match current.and_then(|id| items.iter().position(|item| item.video_id == id)) {
        Some(index) => items.get(index + 1).cloned(),
        None => items.first().cloned(),
    }
}

pub fn previous(items: &[QueueItem], current: &str) -> Option<QueueItem> {
    let index = items.iter().position(|item| item.video_id == current)?;
    if index > 0 {
        Some(items[index - 1].clone())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> QueueItem {
        QueueItem {
            video_id: id.to_string(),
            url: format!("https://www.youtube.com/watch?v={id}"),
            title: format!("T{id}"),
            author: None,
            thumbnail_url: None,
        }
    }

    fn ids(items: &[QueueItem]) -> Vec<&str> {
        items.iter().map(|item| item.video_id.as_str()).collect()
    }

    #[test]
    fn owner_id_shapes() {
        assert_eq!(owner_id(false, Some("acc"), None), "device");
        assert_eq!(owner_id(true, None, None), "device");
        assert_eq!(owner_id(true, Some("  "), None), "device");
        assert_eq!(owner_id(true, Some("acc"), None), "a:acc");
        assert_eq!(owner_id(true, Some("acc"), Some("")), "a:acc");
        assert_eq!(owner_id(true, Some("acc"), Some("chan")), "a:acc:c:chan");
    }

    #[test]
    fn sanitize_canonicalizes_and_bounds() {
        let raw = QueueItem {
            video_id: "junk".to_string(),
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            title: format!("  {}  ", "t".repeat(300)),
            author: Some("   ".to_string()),
            thumbnail_url: Some("https://evil.example/x.jpg".to_string()),
        };
        let clean = sanitize(&raw).unwrap();
        assert_eq!(clean.video_id, "dQw4w9WgXcQ");
        assert_eq!(clean.url, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(clean.title.chars().count(), 200);
        assert_eq!(clean.author, None);
        assert_eq!(
            clean.thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
        );
        let bogus = QueueItem {
            video_id: "nope".to_string(),
            url: "https://example.com/".to_string(),
            ..QueueItem::default()
        };
        assert_eq!(sanitize(&bogus), None);
    }

    #[test]
    fn add_dedupes_and_caps_keeping_playing() {
        let mut items = vec![item("playing00")];
        items = add(&items, &item("playing00"), Some("playing00"));
        assert_eq!(items.len(), 1);
        for n in 0..60 {
            items = add(&items, &item(&format!("v{n:09}")), Some("playing00"));
        }
        assert_eq!(items.len(), MAX_ITEMS);
        assert!(items.iter().any(|i| i.video_id == "playing00"));
    }

    #[test]
    fn add_next_positions_and_tail_eviction() {
        let items = vec![item("aaa00000001"), item("bbb00000002"), item("ccc00000003")];
        // Lands after the playing entry.
        let next = add_next(&items, &item("new00000009"), Some("bbb00000002"));
        assert_eq!(ids(&next), vec!["aaa00000001", "bbb00000002", "new00000009", "ccc00000003"]);
        // Already queued: moves next to playing.
        let moved = add_next(&items, &item("ccc00000003"), Some("aaa00000001"));
        assert_eq!(ids(&moved), vec!["aaa00000001", "ccc00000003", "bbb00000002"]);
        // The playing item itself is never moved.
        let same = add_next(&items, &item("bbb00000002"), Some("bbb00000002"));
        assert_eq!(same, items);
        // No playing entry: lands at the head.
        let head = add_next(&items, &item("new00000009"), None);
        assert_eq!(head.first().unwrap().video_id, "new00000009");
    }

    #[test]
    fn add_next_overflow_drops_oldest_target_not_playing() {
        let mut items: Vec<QueueItem> = (0..MAX_ITEMS)
            .map(|n| item(&format!("v{n:09}")))
            .collect();
        items = add_next(&items, &item("new00000009"), Some("v000000000"));
        assert_eq!(items.len(), MAX_ITEMS);
        assert!(items.iter().any(|i| i.video_id == "new00000009"));
        assert!(items.iter().any(|i| i.video_id == "v000000000"));
        assert!(!items.iter().any(|i| i.video_id == "v000000049"));
    }

    #[test]
    fn move_and_remove_bounds() {
        let items = vec![item("aaa00000001"), item("bbb00000002"), item("ccc00000003")];
        assert_eq!(
            ids(&move_item(&items, 0, 2)),
            vec!["bbb00000002", "ccc00000003", "aaa00000001"]
        );
        assert_eq!(move_item(&items, 0, 3), items);
        assert_eq!(move_item(&items, -1, 0), items);
        assert_eq!(ids(&remove(&items, "bbb00000002")), vec!["aaa00000001", "ccc00000003"]);
        assert_eq!(remove(&items, "missing0000"), items);
    }

    #[test]
    fn upsert_merges_without_clobbering() {
        let mut existing = item("aaa00000001");
        existing.title = "Old title".to_string();
        existing.author = Some("Old author".to_string());
        let items = vec![existing];
        let mut update = item("aaa00000001");
        update.url = "https://www.youtube.com/watch?v=aaa00000001".to_string();
        update.title = "  ".to_string();
        update.thumbnail_url = Some("https://i.ytimg.com/vi/aaa00000001/hqdefault.jpg".to_string());
        let merged = upsert_playing(&items, &update);
        assert_eq!(merged[0].title, "Old title");
        assert_eq!(merged[0].author.as_deref(), Some("Old author"));
        assert_eq!(
            merged[0].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/aaa00000001/hqdefault.jpg")
        );
        let appended = upsert_playing(&items, &item("bbb00000002"));
        assert_eq!(appended.len(), 2);
    }

    #[test]
    fn navigation_rules() {
        let items = vec![item("aaa00000001"), item("bbb00000002"), item("ccc00000003")];
        assert_eq!(
            next_strict(&items, Some("bbb00000002")).unwrap().video_id,
            "ccc00000003"
        );
        assert_eq!(next_strict(&items, Some("ccc00000003")), None);
        assert_eq!(
            next_strict(&items, Some("unknown0000")).unwrap().video_id,
            "aaa00000001"
        );
        assert_eq!(next_strict(&[], Some("x")), None);
        assert_eq!(
            previous(&items, "bbb00000002").unwrap().video_id,
            "aaa00000001"
        );
        assert_eq!(previous(&items, "aaa00000001"), None);
        assert_eq!(previous(&items, "unknown0000"), None);
    }
}
