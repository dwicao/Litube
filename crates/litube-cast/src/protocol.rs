//! Cast v2 message and media-status models.
//! Ports of `cast/protocol/CastMessage.kt` and `cast/protocol/MediaStatus.kt`
//! (adapted upstream from NewTube, MIT). JSON/protobuf wire codecs stay in
//! the shell; these are the value types and conversions.

use std::fmt;

pub const PROTOCOL_VERSION_CASTV2_1_0: i32 = 0;
pub const PAYLOAD_TYPE_STRING: i32 = 0;
pub const PAYLOAD_TYPE_BINARY: i32 = 1;

/// One CASTV2 protocol message — the single protobuf type the Cast v2 wire
/// protocol uses (field numbers are the wire contract; see the Kotlin doc).
#[derive(Clone, Debug, PartialEq)]
pub struct CastMessage {
    pub protocol_version: i32,
    /// Cast v2 addresses are never null on the wire; missing ids collapse
    /// to the empty string.
    pub source_id: String,
    pub destination_id: String,
    pub namespace: String,
    pub payload_type: i32,
    pub payload_utf8: Option<String>,
    pub payload_binary: Option<Vec<u8>>,
}

impl CastMessage {
    pub fn utf8(source_id: &str, destination_id: &str, namespace: &str, payload_utf8: &str) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION_CASTV2_1_0,
            source_id: source_id.to_string(),
            destination_id: destination_id.to_string(),
            namespace: namespace.to_string(),
            payload_type: PAYLOAD_TYPE_STRING,
            payload_utf8: Some(payload_utf8.to_string()),
            payload_binary: None,
        }
    }
}

impl fmt::Display for CastMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let payload = if self.payload_type == PAYLOAD_TYPE_STRING {
            self.payload_utf8.clone().unwrap_or_default()
        } else {
            format!("<{} bytes>", self.payload_binary.as_ref().map_or(0, Vec::len))
        };
        write!(
            f,
            "CastMessage{{{} -> {} [{}] {}}}",
            self.source_id, self.destination_id, self.namespace, payload
        )
    }
}

/// The one seconds-to-ms conversion for the whole Cast v2 stack.
pub fn seconds_to_ms(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

fn empty_to_null(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.is_empty())
}

/// Parsed snapshot of one Cast MEDIA_STATUS entry. The wire format uses
/// seconds as doubles; conversion to milliseconds happens at this boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaStatus {
    /// `mediaSessionId` — required on every transport command; -1 until assigned.
    pub media_session_id: i32,
    /// "PLAYING", "PAUSED", "BUFFERING" or "IDLE"; null when absent.
    pub player_state: Option<String>,
    /// Playback position in ms; -1 when the entry carried no `currentTime`.
    pub position_ms: i64,
    /// Media duration in ms; -1 when unknown.
    pub duration_ms: i64,
    /// Why the player is IDLE ("FINISHED", "CANCELLED", "ERROR", "INTERRUPTED").
    pub idle_reason: Option<String>,
}

/// JSON-entry fields the shell extracts from one MEDIA_STATUS object.
#[derive(Clone, Debug, Default)]
pub struct MediaStatusInput {
    pub media_session_id: i32,
    pub player_state: Option<String>,
    pub idle_reason: Option<String>,
    pub current_time_seconds: Option<f64>,
    pub media_duration_seconds: Option<f64>,
}

impl MediaStatus {
    pub fn parse(input: &MediaStatusInput) -> Self {
        let position_ms = input.current_time_seconds.map_or(-1, seconds_to_ms);
        let duration_ms = match input.media_duration_seconds {
            Some(duration) if duration >= 0.0 => seconds_to_ms(duration),
            _ => -1,
        };
        Self {
            media_session_id: input.media_session_id,
            player_state: empty_to_null(input.player_state.clone()),
            position_ms,
            duration_ms,
            idle_reason: empty_to_null(input.idle_reason.clone()),
        }
    }
}

impl fmt::Display for MediaStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MediaStatus{{session={}, {}", self.media_session_id, self.player_state.as_deref().unwrap_or(""))?;
        if let Some(reason) = &self.idle_reason {
            write!(f, "/{reason}")?;
        }
        write!(f, ", {}/{}ms}}", self.position_ms, self.duration_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_message_defaults_and_display() {
        let message = CastMessage::utf8("sender", "receiver", "urn:x-cast:com.example", "{\"type\":\"PING\"}");
        assert_eq!(message.protocol_version, 0);
        assert_eq!(message.payload_type, PAYLOAD_TYPE_STRING);
        assert_eq!(
            message.to_string(),
            "CastMessage{sender -> receiver [urn:x-cast:com.example] {\"type\":\"PING\"}}"
        );
        let binary = CastMessage {
            protocol_version: 0,
            source_id: "a".to_string(),
            destination_id: "b".to_string(),
            namespace: "ns".to_string(),
            payload_type: PAYLOAD_TYPE_BINARY,
            payload_utf8: None,
            payload_binary: Some(vec![1, 2, 3]),
        };
        assert_eq!(binary.to_string(), "CastMessage{a -> b [ns] <3 bytes>}");
        let empty_binary = CastMessage { payload_binary: None, ..binary.clone() };
        assert!(empty_binary.to_string().contains("<0 bytes>"));
    }

    #[test]
    fn media_status_parse_and_display() {
        let status = MediaStatus::parse(&MediaStatusInput {
            media_session_id: 42,
            player_state: Some("PLAYING".to_string()),
            idle_reason: Some("".to_string()),
            current_time_seconds: Some(12.3456),
            media_duration_seconds: Some(61.0),
        });
        assert_eq!(status.position_ms, 12_346);
        assert_eq!(status.duration_ms, 61_000);
        assert_eq!(status.idle_reason, None);
        assert_eq!(status.to_string(), "MediaStatus{session=42, PLAYING, 12346/61000ms}");

        let idle = MediaStatus::parse(&MediaStatusInput {
            media_session_id: -1,
            player_state: Some("IDLE".to_string()),
            idle_reason: Some("FINISHED".to_string()),
            current_time_seconds: None,
            media_duration_seconds: Some(-1.0),
        });
        assert_eq!(idle.position_ms, -1);
        assert_eq!(idle.duration_ms, -1);
        assert_eq!(idle.to_string(), "MediaStatus{session=-1, IDLE/FINISHED, -1/-1ms}");
        assert_eq!(seconds_to_ms(0.0004), 0);
        assert_eq!(seconds_to_ms(1.5), 1_500);
    }
}
