//! The wire protocol. A session is one QUIC connection:
//!
//! - control stream (reliable, ordered): client `Hello`, server `Welcome`, later client `Bye`;
//! - datagrams (unreliable): server `Tick`, one per server tick.
//!
//! Every message is one fixed-size frame, so a reader never parses lengths from the wire. The
//! protocol version rides in the TLS handshake's ALPN, so a peer of another version never gets as
//! far as a frame: its connection attempt fails, and the client reports it as a connect failure.

pub const PROTOCOL_VERSION: u32 = 1;
pub const ALPN: &[u8] = b"mork/1";
pub const FRAME_LEN: usize = 16;

/// Why a connection was closed, as the closer says it: the code travels in the QUIC close frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum CloseCode {
    /// The session is over in an orderly way: a goodbye was answered, or the server is stopping.
    Done = 0,
    /// The peer broke the protocol.
    Violation = 1,
}

impl CloseCode {
    #[must_use]
    pub fn from_code(code: u64) -> Option<Self> {
        [Self::Done, Self::Violation].into_iter().find(|known| u64::from(*known as u32) == code)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Tag {
    Hello = 1,
    /// `a`: ticks per second, `b`: the server's tick number now.
    Welcome = 2,
    Bye = 3,
    /// `b`: the tick number.
    Tick = 4,
}

impl Tag {
    fn from_u32(value: u32) -> Option<Self> {
        [Self::Hello, Self::Welcome, Self::Bye, Self::Tick].into_iter().find(|tag| *tag as u32 == value)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    pub tag: Tag,
    pub a: u32,
    pub b: u64,
}

impl Frame {
    pub fn hello() -> Self {
        Self { tag: Tag::Hello, a: 0, b: 0 }
    }

    pub fn welcome(tick_hz: u32, tick: u64) -> Self {
        Self { tag: Tag::Welcome, a: tick_hz, b: tick }
    }

    pub fn bye() -> Self {
        Self { tag: Tag::Bye, a: 0, b: 0 }
    }

    pub fn tick(tick: u64) -> Self {
        Self { tag: Tag::Tick, a: 0, b: tick }
    }

    pub fn encode(&self) -> [u8; FRAME_LEN] {
        let mut out = [0u8; FRAME_LEN];
        out[0..4].copy_from_slice(&(self.tag as u32).to_le_bytes());
        out[4..8].copy_from_slice(&self.a.to_le_bytes());
        out[8..16].copy_from_slice(&self.b.to_le_bytes());
        out
    }

    /// `None` for an unknown tag or a wrong length.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; FRAME_LEN] = bytes.try_into().ok()?;
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let mut long = [0u8; 8];
        long.copy_from_slice(&bytes[8..16]);
        Some(Self { tag: Tag::from_u32(word(0))?, a: word(4), b: u64::from_le_bytes(long) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        for frame in [Frame::hello(), Frame::welcome(30, u64::MAX), Frame::bye(), Frame::tick(7)] {
            assert_eq!(Frame::decode(&frame.encode()), Some(frame));
        }
    }

    #[test]
    fn unknown_tag_and_wrong_length_are_refused() {
        let mut bytes = Frame::hello().encode();
        bytes[0] = 99;
        assert_eq!(Frame::decode(&bytes), None);
        assert_eq!(Frame::decode(&bytes[..FRAME_LEN - 1]), None);
    }

    #[test]
    fn close_codes_round_trip_and_unknown_ones_are_none() {
        for code in [CloseCode::Done, CloseCode::Violation] {
            assert_eq!(CloseCode::from_code(u64::from(code as u32)), Some(code));
        }
        assert_eq!(CloseCode::from_code(99), None);
    }

    #[test]
    fn alpn_names_the_protocol_version() {
        assert_eq!(ALPN, format!("mork/{PROTOCOL_VERSION}").as_bytes());
    }
}
