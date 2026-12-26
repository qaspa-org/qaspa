//! Authenticate a contiguous suffix of the queue, starting at the committed tail.
//! Only the position between complete frames survives a peer change or restart.

use super::{LINK_SIZE, open_link};
use crate::{Cursor, Event, Frame, Hash384, frame_root};
use alloc::vec::Vec;
use zerocopy::FromBytes;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub cursor: Cursor,
    pub verified_frames: u64,
    pub expected_tail: Hash384,
    pub remaining_events: u64,
}

impl Position {
    /// Start at an authenticated cursor, rebased to the receiver's local ordinals.
    pub fn new(cursor: Cursor) -> Self {
        Self {
            cursor,
            verified_frames: 0,
            expected_tail: cursor.tail_hash,
            remaining_events: cursor.length.checked_add(cursor.skip).expect("invalid authenticated event count"),
        }
    }

    pub fn complete(&self) -> bool {
        self.verified_frames == self.cursor.frame_count
    }

    pub fn remaining_bytes(&self) -> Option<u64> {
        let links = self.cursor.frame_count.checked_sub(self.verified_frames)?.checked_mul(LINK_SIZE as u64)?;
        links.checked_add(self.remaining_events.checked_mul(size_of::<Event>() as u64)?)
    }
}

pub struct VerifiedFrame {
    pub seq: u64,
    pub tail: Hash384,
    pub frame: Frame,
    /// Only the oldest frame can have a consumed prefix.
    pub skip: usize,
}

struct PendingLink {
    prev_tail: Hash384,
    root: Hash384,
    payload_size: usize,
    skip: usize,
}

/// Reassemble arbitrary byte chunks. The scratch space grows only with bytes
/// received, and a link must authenticate before we buffer its payload.
#[derive(Default)]
pub struct FrameDecoder {
    bytes: Vec<u8>,
    pending: Option<PendingLink>,
}

impl FrameDecoder {
    fn fill(&mut self, input: &mut &[u8], size: usize) -> bool {
        let (part, rest) = input.split_at(input.len().min(size.checked_sub(self.bytes.len()).expect("decoder buffer exceeds target")));
        *input = rest;
        self.bytes.extend_from_slice(part);
        self.bytes.len() == size
    }

    /// Consume at most one frame. On a partial read, the position is unchanged.
    ///
    /// Use one decoder per position. Until this frame is complete, keep the same
    /// decoder, unchanged position and fixed `max_events` across all chunks. The
    /// decoder checks the position and cap when it authenticates the link, then
    /// buffers the payload without repeating those checks.
    ///
    /// After an error, discard this decoder and resume at the saved position
    /// with a fresh decoder and the entire frame, including its link.
    pub fn read(&mut self, input: &mut &[u8], pos: &mut Position, max_events: u64) -> Result<Option<VerifiedFrame>, &'static str> {
        if pos.complete() {
            return Err("surplus frame data");
        }
        if self.pending.is_none() {
            if !self.fill(input, LINK_SIZE) {
                return Ok(None);
            }
            let (prev_tail, count, root) = open_link(&self.bytes, pos.expected_tail).ok_or("invalid frame link")?;
            let n = count as u64;
            if n > max_events {
                return Err("frame exceeds the event limit");
            }
            let older = pos
                .cursor
                .frame_count
                .checked_sub(pos.verified_frames)
                .and_then(|n| n.checked_sub(1))
                .ok_or("invalid verified frame count")?;
            let skip = if older == 0 {
                if n != pos.remaining_events || n <= pos.cursor.skip || prev_tail != pos.cursor.head_hash {
                    return Err("oldest frame disagrees with the cursor");
                }
                pos.cursor.skip as usize
            } else {
                // Every older frame has at least one active event, in addition to the skipped prefix.
                let required = older.checked_add(pos.cursor.skip).ok_or("remaining event count overflow")?;
                if pos.remaining_events.checked_sub(n).is_none_or(|left| left < required) {
                    return Err("too few events for the remaining frames");
                }
                0
            };
            self.pending = Some(PendingLink {
                prev_tail,
                root,
                payload_size: count.checked_mul(size_of::<Event>()).ok_or("frame size overflow")?,
                skip,
            });
            self.bytes.clear();
        }

        if !self.fill(input, self.pending.as_ref().unwrap().payload_size) {
            return Ok(None);
        }
        let link = self.pending.take().unwrap();
        let events = <[Event]>::ref_from_bytes(&self.bytes).unwrap();
        if frame_root(events) != Some(link.root) {
            return Err("frame root mismatch");
        }
        let frame = Frame::from_storage(link.prev_tail, link.root, events);
        let tail = pos.expected_tail;
        let remaining_events = pos.remaining_events.checked_sub(events.len() as u64).ok_or("invalid remaining events")?;
        let verified_frames = pos.verified_frames.checked_add(1).ok_or("verified frame count overflow")?;
        let seq = pos.cursor.next_seq.checked_sub(verified_frames).ok_or("invalid frame ordinal")?;
        *pos = Position { cursor: pos.cursor, expected_tail: link.prev_tail, remaining_events, verified_frames };
        self.bytes.clear();
        Ok(Some(VerifiedFrame { seq, tail, frame, skip: link.skip }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::encode_link;
    use kaspa_hashes::Hash;

    fn sample() -> (Position, Vec<u8>) {
        let create = Event::create(Hash::default(), Hash384::from_bytes([1; Hash384::SIZE]));
        let mut cursor = Cursor::initial();
        cursor.next_seq = 73;
        let old = cursor.append_frame(alloc::vec![create, create]).unwrap();
        let new = cursor.append_frame(alloc::vec![create]).unwrap();
        cursor.skip = 1;
        cursor.length = 2;
        let mut bytes = Vec::new();
        for frame in [new, old] {
            bytes.extend(encode_link(&frame));
            bytes.extend(frame.event_bytes());
        }
        (Position::new(cursor), bytes)
    }

    #[test]
    fn invalid_persisted_position_does_not_advance() {
        let (initial, bytes) = sample();
        for mut pos in [
            Position { verified_frames: u64::MAX, ..initial },
            Position { cursor: Cursor { skip: u64::MAX, ..initial.cursor }, ..initial },
            Position { cursor: Cursor { next_seq: 0, ..initial.cursor }, ..initial },
        ] {
            let saved = pos;
            assert!(FrameDecoder::default().read(&mut bytes.as_slice(), &mut pos, 2).is_err());
            assert_eq!(pos, saved);
        }
    }

    #[test]
    fn every_split_and_restart() {
        let (initial, bytes) = sample();
        for split in 0..=bytes.len() {
            let mut pos = initial;
            let mut decoder = FrameDecoder::default();
            for mut input in [&bytes[..split], &bytes[split..]] {
                while !input.is_empty() {
                    if let Some(frame) = decoder.read(&mut input, &mut pos, 2).unwrap() {
                        assert_eq!((frame.seq, frame.skip), if pos.verified_frames == 1 { (74, 0) } else { (73, 1) });
                        decoder = FrameDecoder::default();
                    }
                }
            }
            assert!(pos.complete());
            assert_eq!(pos.expected_tail, initial.cursor.head_hash);
            assert_eq!(pos.remaining_bytes(), Some(0));
            assert!(decoder.read(&mut &bytes[..1], &mut pos, 2).is_err());
        }
    }

    #[test]
    fn bad_event_in_skipped_prefix_does_not_advance() {
        let (mut pos, mut bytes) = sample();
        let mut input = bytes.as_slice();
        let mut decoder = FrameDecoder::default();
        decoder.read(&mut input, &mut pos, 2).unwrap().unwrap();
        let saved = pos;
        let offset = bytes.len().checked_sub(input.len()).unwrap();
        assert_eq!(pos.remaining_bytes(), Some(input.len() as u64));
        let first_event = offset.checked_add(LINK_SIZE).unwrap();
        bytes[first_event] ^= 1;
        assert!(decoder.read(&mut &bytes[offset..], &mut pos, 2).is_err());
        assert_eq!(pos, saved);

        bytes[first_event] ^= 1;
        assert!(FrameDecoder::default().read(&mut &bytes[offset..], &mut pos, 1).is_err());
        assert_eq!(pos, saved);

        let mut retry = &bytes[offset..];
        let mut resumed = saved;
        let verified = FrameDecoder::default().read(&mut retry, &mut resumed, 2).unwrap().unwrap();
        assert_eq!((verified.seq, verified.skip), (73, 1));
        assert_eq!(verified.tail, saved.expected_tail);
        assert_eq!(verified.frame.event_bytes(), &bytes[first_event..]);
        assert!(retry.is_empty());
        assert!(resumed.complete());
        assert_eq!(resumed.expected_tail, saved.cursor.head_hash);
        assert_eq!(resumed.remaining_bytes(), Some(0));
    }
}
