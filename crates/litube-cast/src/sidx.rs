//! `sidx` parsing adapted from media3's FragmentedMp4Extractor.parseSidx
//! (Apache 2.0), as in the Kotlin original. Builds a DASH SegmentList so the
//! Chromecast receiver fetches per-segment byte ranges instead of the entire
//! stream as one byte-range request.
//! Port of `com.hhst.youtubelite.cast.SidxParser`.

#[derive(Clone, Debug, PartialEq)]
pub struct ChunkIndex {
    pub sizes: Vec<i32>,
    pub offsets: Vec<i64>,
    pub durations_us: Vec<i64>,
    pub times_us: Vec<i64>,
}

const HEADER_SIZE: usize = 8;
const TYPE_SIDX: u32 = 0x7369_6478; // "sidx"
const MICROS_PER_SECOND: i64 = 1_000_000;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    fn read_u32(&mut self) -> Option<u32> {
        let end = self.pos.checked_add(4)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_i32(&mut self) -> Option<i32> {
        self.read_u32().map(|v| v as i32)
    }

    fn read_u16(&mut self) -> Option<u16> {
        let end = self.pos.checked_add(2)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(u16::from_be_bytes([slice[0], slice[1]]))
    }

    /// Unsigned 64-bit read into signed bits; never throws on the high bit
    /// (such values appear as negative longs, as in the Kotlin port).
    fn read_u64_bits(&mut self) -> Option<i64> {
        let high = self.read_u32()? as i64;
        let low = self.read_u32()? as i64;
        Some((high << 32) | low)
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        let end = self.pos.checked_add(count)?;
        self.data.get(self.pos..end)?;
        self.pos = end;
        Some(())
    }
}

/// `sidx_data` may carry other boxes before the sidx (scanned at four-byte
/// boundaries); `data_start_offset` is the absolute offset of its first
/// byte. None when no sidx box is found or the data is malformed.
pub fn parse(sidx_data: &[u8], data_start_offset: i64) -> Option<ChunkIndex> {
    let sidx_offset = find_sidx_box_offset(sidx_data)?;
    let mut sidx_size = read_uint32(sidx_data, sidx_offset)? as i64;
    let mut header_size = HEADER_SIZE;
    if sidx_size == 1 {
        // ISO 14496-12: size == 1 means a 64-bit largesize follows the type.
        if sidx_offset + 16 > sidx_data.len() {
            return None;
        }
        sidx_size = read_uint64(sidx_data, sidx_offset + 8)? as i64;
        header_size = 16;
    } else if sidx_size == 0 {
        sidx_size = (sidx_data.len() - sidx_offset) as i64;
    }
    let mut offset = data_start_offset + sidx_offset as i64 + sidx_size;

    let mut atom = Reader::new(sidx_data, sidx_offset + header_size);
    let full_atom = atom.read_u32()?;
    let version = full_atom >> 24;
    atom.skip(4)?; // reference_ID
    let timescale = atom.read_u32()? as i64;
    if timescale == 0 {
        return None;
    }
    let earliest_presentation_time: i64;
    if version == 0 {
        earliest_presentation_time = atom.read_u32()? as i64;
        offset += atom.read_u32()? as i64;
    } else {
        earliest_presentation_time = atom.read_u64_bits()?;
        offset += atom.read_u64_bits()?;
    }
    let earliest_us = earliest_presentation_time.wrapping_mul(MICROS_PER_SECOND) / timescale;
    atom.skip(2)?; // reserved
    let reference_count = atom.read_u16()? as usize;
    if reference_count == 0 {
        return None;
    }

    let mut sizes = Vec::with_capacity(reference_count);
    let mut offsets = Vec::with_capacity(reference_count);
    let mut durations_us = Vec::with_capacity(reference_count);
    let mut times_us = Vec::with_capacity(reference_count);

    let mut time = earliest_presentation_time;
    let mut time_us = earliest_us;
    for _ in 0..reference_count {
        let first_int = atom.read_i32()?;
        // Bit 31 is the reference type (1 = indirect, 0 = media); indirect
        // references unsupported.
        if first_int < 0 {
            return None;
        }
        let reference_duration = atom.read_u32()? as i64;
        let size = first_int & 0x7fff_ffff;
        sizes.push(size);
        offsets.push(offset);
        times_us.push(time_us);
        time = time.wrapping_add(reference_duration);
        let next_time_us = time.wrapping_mul(MICROS_PER_SECOND) / timescale;
        durations_us.push(next_time_us - time_us);
        time_us = next_time_us;
        atom.skip(4)?; // startsWithSAP / SAPType / SAPDeltaTime
        offset += size as i64;
    }
    Some(ChunkIndex { sizes, offsets, durations_us, times_us })
}

/// Offset of the box size field (not the type), or None if not found.
fn find_sidx_box_offset(data: &[u8]) -> Option<usize> {
    if data.len() < HEADER_SIZE {
        return None;
    }
    let mut position = 0usize;
    while position + HEADER_SIZE <= data.len() {
        let mut size = read_uint32(data, position)? as i64;
        let box_type = read_int32(data, position + 4)?;
        if box_type as u32 == TYPE_SIDX {
            return Some(position);
        }
        if size == 1 && position + 16 <= data.len() {
            size = read_uint64(data, position + 8)? as i64;
        }
        if size <= 0 || position as i64 + size > data.len() as i64 {
            break;
        }
        position += size as usize;
    }
    // Last resort: scan for "sidx" at four-byte boundaries; accept only
    // matches with a plausible box size before them.
    let mut index = 4usize;
    while index + 4 <= data.len() {
        if &data[index..index + 4] == b"sidx" {
            let size_offset = index - 4;
            let size = read_uint32(data, size_offset)? as i64;
            if size >= HEADER_SIZE as i64 && size_offset as i64 + size <= data.len() as i64 {
                return Some(size_offset);
            }
        }
        index += 4;
    }
    None
}

fn read_uint32(data: &[u8], offset: usize) -> Option<u32> {
    let slice = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_uint64(data: &[u8], offset: usize) -> Option<u64> {
    let high = read_uint32(data, offset)? as u64;
    let low = read_uint32(data, offset.checked_add(4)?)? as u64;
    Some((high << 32) | low)
}

fn read_int32(data: &[u8], offset: usize) -> Option<i32> {
    read_uint32(data, offset).map(|v| v as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_be_bytes());
    }
    fn push_u16(out: &mut Vec<u8>, value: u16) {
        out.extend_from_slice(&value.to_be_bytes());
    }
    fn push_u64(out: &mut Vec<u8>, value: u64) {
        out.extend_from_slice(&value.to_be_bytes());
    }

    /// Build a version-0 sidx box with the given timescale and references.
    fn sidx_v0(timescale: u32, refs: &[(u32, u32)]) -> Vec<u8> {
        let mut body = Vec::new();
        push_u32(&mut body, 0); // fullbox flags, version 0
        push_u32(&mut body, 1); // reference_ID
        push_u32(&mut body, timescale);
        push_u32(&mut body, 0); // earliest_presentation_time
        push_u32(&mut body, 0); // first_offset
        push_u16(&mut body, 0); // reserved
        push_u16(&mut body, refs.len() as u16);
        for (size, duration) in refs {
            push_u32(&mut body, *size);
            push_u32(&mut body, *duration);
            push_u32(&mut body, 0); // SAP fields
        }
        let mut out = Vec::new();
        push_u32(&mut out, (body.len() + 8) as u32);
        out.extend_from_slice(b"sidx");
        out.extend_from_slice(&body);
        out
    }

    fn free_box(payload_len: usize) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, (8 + payload_len) as u32);
        out.extend_from_slice(b"free");
        out.resize(out.len() + payload_len, 0);
        out
    }

    #[test]
    fn parses_v0_with_preceding_box() {
        let mut data = free_box(4);
        data.extend_from_slice(&sidx_v0(1000, &[(100, 500), (50, 500)]));
        let index = parse(&data, 0).unwrap();
        assert_eq!(index.sizes, vec![100, 50]);
        let sidx_start = 12;
        assert_eq!(index.offsets[0], (data.len()) as i64);
        assert_eq!(index.offsets[0], (sidx_start + (data.len() - sidx_start)) as i64);
        assert_eq!(index.offsets[1], index.offsets[0] + 100);
        assert_eq!(index.times_us, vec![0, 500_000]);
        assert_eq!(index.durations_us, vec![500_000, 500_000]);
    }

    #[test]
    fn parses_v1_64bit_times() {
        let mut body = Vec::new();
        push_u32(&mut body, 1 << 24); // version 1
        push_u32(&mut body, 1);
        push_u32(&mut body, 90000);
        push_u64(&mut body, 90000);
        push_u64(&mut body, 0);
        push_u16(&mut body, 0);
        push_u16(&mut body, 1);
        push_u32(&mut body, 200);
        push_u32(&mut body, 45000);
        push_u32(&mut body, 0);
        let mut data = Vec::new();
        push_u32(&mut data, (body.len() + 8) as u32);
        data.extend_from_slice(b"sidx");
        data.extend_from_slice(&body);
        let index = parse(&data, 1000).unwrap();
        assert_eq!(index.times_us, vec![1_000_000]);
        assert_eq!(index.durations_us, vec![500_000]);
        assert_eq!(index.offsets, vec![1000 + data.len() as i64]);
    }

    #[test]
    fn rejects_malformed() {
        assert_eq!(parse(&[], 0), None);
        assert_eq!(parse(&[0u8; 4], 0), None);
        assert_eq!(parse(&free_box(8), 0), None);
        // timescale 0
        assert_eq!(parse(&sidx_v0(0, &[(10, 10)]), 0), None);
        // zero references
        assert_eq!(parse(&sidx_v0(1000, &[]), 0), None);
        // indirect reference (bit 31 set)
        assert_eq!(parse(&sidx_v0(1000, &[(0x8000_0010, 10)]), 0), None);
        // truncated mid-reference
        let mut truncated = sidx_v0(1000, &[(10, 10)]);
        truncated.truncate(truncated.len() - 2);
        assert_eq!(parse(&truncated, 0), None);
    }

    #[test]
    fn largesize_header() {
        let mut body = Vec::new();
        push_u32(&mut body, 0);
        push_u32(&mut body, 1);
        push_u32(&mut body, 1000);
        push_u32(&mut body, 0);
        push_u32(&mut body, 0);
        push_u16(&mut body, 0);
        push_u16(&mut body, 1);
        push_u32(&mut body, 10);
        push_u32(&mut body, 1000);
        push_u32(&mut body, 0);
        let total = 16 + body.len();
        let mut data = Vec::new();
        push_u32(&mut data, 1); // largesize marker
        data.extend_from_slice(b"sidx");
        push_u64(&mut data, total as u64);
        data.extend_from_slice(&body);
        let index = parse(&data, 0).unwrap();
        assert_eq!(index.sizes, vec![10]);
        assert_eq!(index.offsets, vec![total as i64]);
    }
}
