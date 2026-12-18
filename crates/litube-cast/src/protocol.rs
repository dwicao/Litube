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

// --- Protobuf wire codec (port of `cast/protocol/CastMessageCodec.kt`) ---
// Unknown fields are skipped so receiver-side additions cannot break
// parsing; malformed or truncated input is rejected. Stream framing
// (4-byte big-endian length prefix) stays in the shell channel.

const WIRE_VARINT: u64 = 0;
const WIRE_FIXED64: u64 = 1;
const WIRE_LENGTH_DELIMITED: u64 = 2;
const WIRE_FIXED32: u64 = 5;

const FIELD_PROTOCOL_VERSION: u64 = 1;
const FIELD_SOURCE_ID: u64 = 2;
const FIELD_DESTINATION_ID: u64 = 3;
const FIELD_NAMESPACE: u64 = 4;
const FIELD_PAYLOAD_TYPE: u64 = 5;
const FIELD_PAYLOAD_UTF8: u64 = 6;
const FIELD_PAYLOAD_BINARY: u64 = 7;

fn field_key(field: u64, wire_type: u64) -> u64 {
    (field << 3) | wire_type
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        if value & !0x7F == 0 {
            out.push(value as u8);
            return;
        }
        out.push(((value & 0x7F) as u8) | 0x80);
        value >>= 7;
    }
}

fn write_bytes_field(out: &mut Vec<u8>, field: u64, bytes: &[u8]) {
    write_varint(out, field_key(field, WIRE_LENGTH_DELIMITED));
    write_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn write_string_field(out: &mut Vec<u8>, field: u64, value: &str) {
    write_bytes_field(out, field, value.as_bytes());
}

/// Encode to protobuf bytes (no length prefix).
pub fn encode(message: &CastMessage) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    write_varint(&mut out, field_key(FIELD_PROTOCOL_VERSION, WIRE_VARINT));
    write_varint(&mut out, message.protocol_version as u64);
    write_string_field(&mut out, FIELD_SOURCE_ID, &message.source_id);
    write_string_field(&mut out, FIELD_DESTINATION_ID, &message.destination_id);
    write_string_field(&mut out, FIELD_NAMESPACE, &message.namespace);
    write_varint(&mut out, field_key(FIELD_PAYLOAD_TYPE, WIRE_VARINT));
    write_varint(&mut out, message.payload_type as u64);
    if message.payload_type == PAYLOAD_TYPE_STRING {
        write_string_field(
            &mut out,
            FIELD_PAYLOAD_UTF8,
            message.payload_utf8.as_deref().unwrap_or(""),
        );
    } else if let Some(binary) = &message.payload_binary {
        write_bytes_field(&mut out, FIELD_PAYLOAD_BINARY, binary);
    }
    out
}

struct Cursor<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn has_remaining(&self) -> bool {
        self.position < self.data.len()
    }

    fn read_varint(&mut self) -> Option<u64> {
        let mut result: u64 = 0;
        let mut shift = 0u32;
        while shift < 64 {
            let byte = *self.data.get(self.position)?;
            self.position += 1;
            if shift == 63 && byte & 0xFE != 0 {
                return None;
            }
            result |= ((byte & 0x7F) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(result);
            }
            shift += 7;
        }
        None
    }

    fn read_bytes(&mut self) -> Option<Vec<u8>> {
        let length = self.read_varint()? as i64;
        let remaining = (self.data.len() - self.position) as i64;
        if length < 0 || length > remaining {
            return None;
        }
        let length = length as usize;
        let bytes = self.data[self.position..self.position + length].to_vec();
        self.position += length;
        Some(bytes)
    }

    fn read_string(&mut self) -> Option<String> {
        // Kotlin's String(bytes, UTF_8) lossy-decodes instead of throwing.
        Some(String::from_utf8_lossy(&self.read_bytes()?).into_owned())
    }

    fn skip_field(&mut self, wire_type: u64) -> Option<()> {
        match wire_type {
            WIRE_VARINT => {
                self.read_varint()?;
            }
            WIRE_FIXED64 => self.skip(8)?,
            WIRE_LENGTH_DELIMITED => {
                self.read_bytes()?;
            }
            WIRE_FIXED32 => self.skip(4)?,
            _ => return None,
        }
        Some(())
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        if count > self.data.len() - self.position {
            return None;
        }
        self.position += count;
        Some(())
    }
}

/// Decode protobuf bytes (no length prefix); None on malformed input.
pub fn decode(data: &[u8]) -> Option<CastMessage> {
    let mut cursor = Cursor::new(data);
    let mut protocol_version: i32 = 0;
    let mut source_id = String::new();
    let mut destination_id = String::new();
    let mut namespace = String::new();
    let mut payload_type: i32 = PAYLOAD_TYPE_STRING;
    let mut payload_utf8: Option<String> = None;
    let mut payload_binary: Option<Vec<u8>> = None;

    while cursor.has_remaining() {
        let tag = cursor.read_varint()?;
        let field = tag >> 3;
        let wire_type = tag & 0x7;
        if field == 0 {
            return None;
        }
        match field {
            FIELD_PROTOCOL_VERSION => {
                if wire_type == WIRE_VARINT {
                    protocol_version = cursor.read_varint()? as i32;
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_SOURCE_ID => {
                if wire_type == WIRE_LENGTH_DELIMITED {
                    source_id = cursor.read_string()?;
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_DESTINATION_ID => {
                if wire_type == WIRE_LENGTH_DELIMITED {
                    destination_id = cursor.read_string()?;
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_NAMESPACE => {
                if wire_type == WIRE_LENGTH_DELIMITED {
                    namespace = cursor.read_string()?;
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_PAYLOAD_TYPE => {
                if wire_type == WIRE_VARINT {
                    payload_type = cursor.read_varint()? as i32;
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_PAYLOAD_UTF8 => {
                if wire_type == WIRE_LENGTH_DELIMITED {
                    payload_utf8 = Some(cursor.read_string()?);
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            FIELD_PAYLOAD_BINARY => {
                if wire_type == WIRE_LENGTH_DELIMITED {
                    payload_binary = Some(cursor.read_bytes()?);
                } else {
                    cursor.skip_field(wire_type)?;
                }
            }
            _ => cursor.skip_field(wire_type)?,
        }
    }
    Some(CastMessage {
        protocol_version,
        source_id,
        destination_id,
        namespace,
        payload_type,
        payload_utf8,
        payload_binary,
    })
}

#[cfg(test)]
mod codec_tests {
    use super::*;

    #[test]
    fn encoding_matches_wire_fields() {
        let message = CastMessage::utf8("s", "d", "n", "{}");
        let expected: Vec<u8> = vec![8, 0, 18, 1, 115, 26, 1, 100, 34, 1, 110, 40, 0, 50, 2, 123, 125];
        assert_eq!(encode(&message), expected);
        assert_eq!(decode(&expected), Some(message));
    }

    #[test]
    fn unicode_and_binary_payloads_round_trip() {
        let text = CastMessage::utf8(
            "sender-1",
            "receiver-0",
            "urn:x-cast:test",
            "{\"title\":\"Café 日本語\"}",
        );
        assert_eq!(decode(&encode(&text)), Some(text));
        let binary = CastMessage {
            protocol_version: 0,
            source_id: "receiver-0".to_string(),
            destination_id: "sender-1".to_string(),
            namespace: "urn:x-cast:test".to_string(),
            payload_type: PAYLOAD_TYPE_BINARY,
            payload_utf8: None,
            payload_binary: Some(vec![0, 255, 128, 1, 127]),
        };
        assert_eq!(decode(&encode(&binary)), Some(binary));
    }

    #[test]
    fn unknown_fields_are_skipped_for_every_supported_wire_type() {
        let message = CastMessage::utf8("s", "d", "n", "{}");
        let mut unknown: Vec<u8> = vec![64, 150, 1, 73, 0, 1, 2, 3, 4, 5, 6, 7, 82, 2, 10, 11, 93, 0, 1, 2, 3];
        unknown.extend_from_slice(&encode(&message));
        assert_eq!(decode(&unknown), Some(message));
    }

    #[test]
    fn malformed_fields_are_rejected() {
        assert_eq!(decode(&[0]), None);
        assert_eq!(decode(&[18, 3, 1]), None);
        assert_eq!(decode(&[64, 128]), None);
        assert_eq!(decode(&[73, 0]), None);
        assert_eq!(decode(&[91]), None);
        assert_eq!(decode(&vec![128u8; 11]), None);
        let mut overlong: Vec<u8> = vec![64];
        overlong.extend_from_slice(&[128u8; 9]);
        overlong.push(2);
        assert_eq!(decode(&overlong), None);
    }

    #[test]
    fn absent_binary_payload_decodes_as_none() {
        let message = CastMessage {
            protocol_version: 0,
            source_id: "a".to_string(),
            destination_id: "b".to_string(),
            namespace: "ns".to_string(),
            payload_type: PAYLOAD_TYPE_BINARY,
            payload_utf8: None,
            payload_binary: None,
        };
        let decoded = decode(&encode(&message)).unwrap();
        assert_eq!(decoded.payload_binary, None);
        assert_eq!(decoded.payload_utf8, None);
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
