//! A message on its way to a stream, written a piece at a time as the peer gives credit, so that
//! one who also reads and waits for other things never stands in a write.

use quinn::{SendStream, WriteError};

use super::Failure;
use crate::protocol::Message;

/// One stream's message on its way. Its buffer is kept for the next one.
#[derive(Default)]
pub(super) struct Outgoing {
    bytes: Vec<u8>,
    /// How many of `bytes` the stream has taken.
    written: usize,
}

impl Outgoing {
    /// Whether nothing is left to write: only then is there room for the next message.
    pub fn is_through(&self) -> bool {
        self.written == self.bytes.len()
    }

    /// Takes `message`, once the one before it is through.
    pub fn put(&mut self, message: &Message) {
        assert!(self.is_through(), "a message cut off would take the stream's framing with it");
        self.bytes.clear();
        message.encode_into(&mut self.bytes);
        self.written = 0;
    }

    /// Writes as much as `stream` has credit for, waiting until it has some. Cancellation safe,
    /// as `SendStream::write` has written nothing unless it resolves.
    ///
    /// A message the connection's end cuts off is let go and is no failure here: the datagram
    /// side reports that end, as it says how the session ended.
    pub async fn write_some(&mut self, stream: &mut SendStream) -> Result<(), Failure> {
        match stream.write(&self.bytes[self.written..]).await {
            Ok(written) => self.written += written,
            Err(WriteError::ConnectionLost(_)) => self.written = self.bytes.len(),
            Err(error) => return Err(error.into()),
        }
        Ok(())
    }

    /// Writes all that is left, waiting for the credit it takes. Not cancellation safe in what it
    /// means: a caller that gives up leaves a message cut off.
    pub async fn flush(&mut self, stream: &mut SendStream) -> Result<(), Failure> {
        while !self.is_through() {
            self.write_some(stream).await?;
        }
        Ok(())
    }
}
