//! QUIC transport shared by the client's runtime and the server. Third-party networking code
//! (quinn, rustls, tokio) stays behind this module.

pub mod client;
pub mod conditioner;
pub mod counters;
pub mod server;
mod socket;
mod tls;

use quinn::{Connection, ReadExactError, RecvStream, SendStream, VarInt};

use crate::protocol::{CloseCode, Message, Tag};

pub use conditioner::LinkConditions;
pub use counters::{LinkCounters, MorkLinkStats};

/// Closes the connection, saying why.
fn close(connection: &Connection, code: CloseCode) {
    connection.close(VarInt::from_u32(code as u32), &[]);
}

/// Why a session ended badly.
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
}

/// Anything that ends a session abnormally, with the failure to report.
#[derive(Debug)]
pub struct Failure(pub MorkFailure);

impl<E: std::error::Error> From<E> for Failure {
    fn from(_: E) -> Self {
        Self(MorkFailure::Transport)
    }
}

/// Reads one message off a stream: the tag, the fixed body the tag names, then the payload that
/// body says follows, so a message is never taken from a stream by guessing its length.
async fn read_message(stream: &mut RecvStream) -> Result<Message, Failure> {
    let protocol = || Failure(MorkFailure::Protocol);
    let mut bytes = vec![0u8; 1];
    read_exact(stream, &mut bytes).await?;
    let tag = Tag::from_byte(bytes[0]).ok_or_else(protocol)?;
    bytes.resize(1 + tag.fixed_body_len(), 0);
    read_exact(stream, &mut bytes[1..]).await?;
    let trailing = tag.trailing_len(&bytes[1..]).ok_or_else(protocol)?;
    let fixed = bytes.len();
    bytes.resize(fixed + trailing, 0);
    read_exact(stream, &mut bytes[fixed..]).await?;
    Message::decode(&bytes).ok_or_else(protocol)
}

async fn read_exact(stream: &mut RecvStream, buffer: &mut [u8]) -> Result<(), Failure> {
    match stream.read_exact(buffer).await {
        Ok(()) => Ok(()),
        Err(ReadExactError::FinishedEarly(_)) => Err(Failure(MorkFailure::Protocol)),
        Err(ReadExactError::ReadError(error)) => Err(error.into()),
    }
}

async fn write_message(stream: &mut SendStream, message: &Message) -> Result<(), Failure> {
    stream.write_all(&message.encode()).await?;
    Ok(())
}
