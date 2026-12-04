//! QUIC transport shared by the client's runtime and the server. Third-party networking code
//! (quinn, rustls, tokio) stays behind this module.

pub mod client;
pub mod conditioner;
pub mod counters;
pub mod server;
mod socket;
mod tls;

use quinn::{Connection, ReadExactError, RecvStream, SendStream, VarInt};

use crate::protocol::{CloseCode, FRAME_LEN, Frame};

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

async fn read_frame(stream: &mut RecvStream) -> Result<Frame, Failure> {
    let mut bytes = [0u8; FRAME_LEN];
    match stream.read_exact(&mut bytes).await {
        Ok(()) => Frame::decode(&bytes).ok_or(Failure(MorkFailure::Protocol)),
        Err(ReadExactError::FinishedEarly(_)) => Err(Failure(MorkFailure::Protocol)),
        Err(ReadExactError::ReadError(error)) => Err(error.into()),
    }
}

async fn write_frame(stream: &mut SendStream, frame: Frame) -> Result<(), Failure> {
    stream.write_all(&frame.encode()).await?;
    Ok(())
}
