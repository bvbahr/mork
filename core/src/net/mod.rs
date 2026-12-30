//! QUIC transport shared by the client's runtime and the server. Third-party networking code
//! (quinn, rustls) stays behind this module; tokio, the runtime it runs on, is its callers' too.

pub mod client;
pub mod conditioner;
pub mod counters;
#[cfg(feature = "test-hooks")]
mod cut;
mod outgoing;
pub mod server;
mod socket;
#[cfg(feature = "test-hooks")]
pub mod test_peers;
mod tls;
pub mod trust;

use quinn::{Connection, ReadError, ReadExactError, RecvStream, SendStream, VarInt};

use crate::protocol::{CloseCode, Message, Tag};

pub use conditioner::LinkConditions;
pub use counters::{LinkCounters, MorkLinkStats};

/// Closes the connection, saying why.
fn close(connection: &Connection, code: CloseCode) {
    connection.close(VarInt::from_u32(code as u32), &[]);
}

/// Why a session, or a forget between sessions, ended badly.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MorkFailure {
    None = 0,
    /// The connection could not be established.
    Connect = 1,
    /// The peer sent something the protocol does not allow.
    Protocol = 2,
    /// The connection broke after it was up.
    Transport = 3,
    /// The servers the player trusts could not be read or written: no server could be judged, or
    /// the key asked to be forgotten is still trusted.
    Pins = 4,
    /// The content cache could not be written or read during a join: the server sent what it
    /// announced, and the client could not keep it. The view's `decline_detail` names the folder or
    /// file and the system's error.
    Cache = 5,
}

/// Anything that ends a session abnormally, with the failure to report.
#[derive(Debug)]
pub struct Failure(pub MorkFailure);

impl<E: std::error::Error> From<E> for Failure {
    fn from(_: E) -> Self {
        Self(MorkFailure::Transport)
    }
}

/// Reads the bytes of one message off a stream into `bytes`, which the reader keeps and reuses:
/// the tag, the fixed body the tag names, then the payload that body says follows, so a message is
/// never taken from a stream by guessing its length.
async fn read_frame(stream: &mut RecvStream, bytes: &mut Vec<u8>) -> Result<(), Failure> {
    read_frame_if(stream, bytes, |_| true).await
}

/// `read_frame`, for a stream that carries only the messages whose tags `carries` takes: any other
/// is refused at its tag byte, before its body is read.
async fn read_frame_if(
    stream: &mut RecvStream,
    bytes: &mut Vec<u8>,
    carries: impl Fn(Tag) -> bool,
) -> Result<(), Failure> {
    let protocol = || Failure(MorkFailure::Protocol);
    bytes.clear();
    bytes.resize(1, 0);
    read_exact(stream, bytes).await?;
    let tag = Tag::from_byte(bytes[0]).filter(|tag| carries(*tag)).ok_or_else(protocol)?;
    bytes.resize(1 + tag.fixed_body_len(), 0);
    read_exact(stream, &mut bytes[1..]).await?;
    let trailing = tag.trailing_len(&bytes[1..]).ok_or_else(protocol)?;
    let fixed = bytes.len();
    bytes.resize(fixed + trailing, 0);
    read_exact(stream, &mut bytes[fixed..]).await
}

/// `read_frame`, decoded: for the test peers, as the server reads only what a client sends
/// (`read_frame_if`).
#[cfg(feature = "test-hooks")]
async fn read_message(stream: &mut RecvStream, bytes: &mut Vec<u8>) -> Result<Message, Failure> {
    read_frame(stream, bytes).await?;
    Message::decode(bytes).ok_or(Failure(MorkFailure::Protocol))
}

/// Reads exactly `buffer`'s length. No stream of the protocol ends while its session goes on, so
/// one the peer finished or reset is a breach; only a connection that ends is the transport's.
async fn read_exact(stream: &mut RecvStream, buffer: &mut [u8]) -> Result<(), Failure> {
    match stream.read_exact(buffer).await {
        Ok(()) => Ok(()),
        Err(ReadExactError::FinishedEarly(_) | ReadExactError::ReadError(ReadError::Reset(_))) => {
            Err(Failure(MorkFailure::Protocol))
        }
        Err(ReadExactError::ReadError(error)) => Err(error.into()),
    }
}

/// Writes a message, encoding it into `bytes`, which the writer keeps and reuses.
/// Returns how many bytes the message took.
async fn write_message(stream: &mut SendStream, message: &Message, bytes: &mut Vec<u8>) -> Result<usize, Failure> {
    bytes.clear();
    message.encode_into(bytes);
    stream.write_all(bytes).await?;
    Ok(bytes.len())
}
