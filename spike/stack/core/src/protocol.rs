//! The spike's wire protocol: one bidirectional QUIC stream of fixed 24-byte frames.
//!
//! client: Hello -> server: Announce | Refused -> client: Ack -> server: Digest* End

use crate::state::MORK_API_VERSION;

pub const ALPN: &[u8] = b"mork/1";
pub const FRAME_LEN: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Tag {
    Hello = 1,
    Announce = 2,
    Refused = 3,
    Ack = 4,
    Digest = 5,
    End = 6,
}

impl Tag {
    fn from_u32(value: u32) -> Option<Self> {
        [Self::Hello, Self::Announce, Self::Refused, Self::Ack, Self::Digest, Self::End]
            .into_iter()
            .find(|tag| *tag as u32 == value)
    }
}

/// Every message is a tag and three untyped fields; their meaning is per tag.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    pub tag: Tag,
    pub a: u32,
    pub b: u64,
    pub c: u64,
}

impl Frame {
    pub fn new(tag: Tag, a: u32, b: u64, c: u64) -> Self {
        Self { tag, a, b, c }
    }

    pub fn hello() -> Self {
        Self::new(Tag::Hello, MORK_API_VERSION, 0, 0)
    }

    pub fn announce(chunk_slots: u32, actor_slots: u32, seed: u64) -> Self {
        Self::new(Tag::Announce, chunk_slots, seed, u64::from(actor_slots))
    }

    pub fn encode(&self) -> [u8; FRAME_LEN] {
        let mut out = [0u8; FRAME_LEN];
        out[0..4].copy_from_slice(&(self.tag as u32).to_le_bytes());
        out[4..8].copy_from_slice(&self.a.to_le_bytes());
        out[8..16].copy_from_slice(&self.b.to_le_bytes());
        out[16..24].copy_from_slice(&self.c.to_le_bytes());
        out
    }

    /// `None` for an unknown tag.
    pub fn decode(bytes: &[u8; FRAME_LEN]) -> Option<Self> {
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let long = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        Some(Self { tag: Tag::from_u32(word(0))?, a: word(4), b: long(8), c: long(16) })
    }
}

/// Capacities a server announces for a session.
pub const MAX_CHUNK_SLOTS: u32 = 4096;
pub const MAX_ACTOR_SLOTS: u32 = 65536;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let frame = Frame::new(Tag::Digest, 7, u64::MAX, 3);
        assert_eq!(Frame::decode(&frame.encode()), Some(frame));
    }

    #[test]
    fn unknown_tag_is_refused() {
        let mut bytes = Frame::hello().encode();
        bytes[0] = 99;
        assert_eq!(Frame::decode(&bytes), None);
    }
}
