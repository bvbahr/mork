//! QUIC transport shared by the client's runtime and the server. Third-party allocation
//! (quinn, rustls, tokio) happens here, behind the boundary: see `alloc_track`.

pub mod client;
pub mod server;
mod socket;
mod tls;

use quinn::{ReadExactError, RecvStream};

use crate::protocol::{FRAME_LEN, Frame};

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
pub(crate) struct Failure(pub MorkFailure);

impl<E: std::error::Error> From<E> for Failure {
    fn from(_: E) -> Self {
        Self(MorkFailure::Transport)
    }
}

pub(crate) async fn read_frame(stream: &mut RecvStream) -> Result<Frame, Failure> {
    let mut bytes = [0u8; FRAME_LEN];
    match stream.read_exact(&mut bytes).await {
        Ok(()) => Frame::decode(&bytes).ok_or(Failure(MorkFailure::Protocol)),
        Err(ReadExactError::FinishedEarly(_)) => Err(Failure(MorkFailure::Protocol)),
        Err(ReadExactError::ReadError(error)) => Err(error.into()),
    }
}
