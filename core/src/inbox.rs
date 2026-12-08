//! Where chunks and column heights the server sent whole wait for a worker. The network task
//! writes one into a free buffer, the API thread hands the buffer to a worker with the job that
//! installs it, and frees it again once that job is delivered. Buffers live in the process block,
//! so receiving allocates nothing, and the number of them is how many may be in flight between the
//! network and the workers: when none is free the network task stops reading.

// Buffers are written by one thread and read by another, ordered by the rings that pass their indices.
#![allow(unsafe_code)]

use std::cell::UnsafeCell;

use crate::ring::Ring;
use crate::world::codec::MAX_ENCODED_BYTES;

/// How many buffers. A power of two, as the ring that frees them requires.
pub const INBOX_BUFFERS: usize = 16;

pub struct Inbox {
    buffers: [UnsafeCell<[u8; MAX_ENCODED_BYTES]>; INBOX_BUFFERS],
    /// Indices of free buffers: the API thread frees, the network task claims.
    free: Ring<u32, INBOX_BUFFERS>,
}

// SAFETY: a buffer belongs to whoever holds its index: the network task from claim to the event
// that carries the index, the API thread and the worker it hands the index to from there to
// `free`. The rings that pass the index order the accesses.
unsafe impl Sync for Inbox {}

/// A chunk in the inbox: which buffer, and how many bytes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parcel {
    pub buffer: u32,
    pub len: u32,
}

impl Default for Inbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Inbox {
    pub fn new() -> Self {
        let inbox =
            Self { buffers: std::array::from_fn(|_| UnsafeCell::new([0; MAX_ENCODED_BYTES])), free: Ring::new() };
        for buffer in 0..u32::try_from(INBOX_BUFFERS).expect("a handful of buffers") {
            assert!(inbox.free.push(buffer), "the ring holds one index per buffer");
        }
        inbox
    }

    /// Network task: copies `bytes` into a free buffer; `None` when none is free or `bytes` is
    /// more than a chunk can take.
    pub fn put(&self, bytes: &[u8]) -> Option<Parcel> {
        if bytes.len() > MAX_ENCODED_BYTES {
            return None;
        }
        let buffer = self.free.pop()?;
        // SAFETY: the index came off the free ring, so this thread owns the buffer.
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.buffers[buffer as usize].get().cast::<u8>(),
                bytes.len(),
            );
        }
        Some(Parcel { buffer, len: u32::try_from(bytes.len()).expect("a chunk fits a u32") })
    }

    /// The bytes of `parcel`, for the API thread that took it from the event ring, or the worker
    /// it handed it to.
    ///
    /// # Safety
    /// The parcel was delivered to the API thread, and is not freed until the reader is done.
    pub unsafe fn read(&self, parcel: Parcel) -> &[u8] {
        // SAFETY: from the caller; nobody writes a buffer that is claimed.
        unsafe {
            std::slice::from_raw_parts(self.buffers[parcel.buffer as usize].get().cast::<u8>(), parcel.len as usize)
        }
    }

    /// API thread: reads the parcel's bytes with `read` and gives the buffer back, for a parcel
    /// that is no worker's. The parcel is not used again.
    pub fn consume<R>(&self, parcel: Parcel, read: impl FnOnce(&[u8]) -> R) -> R {
        // SAFETY: the parcel was delivered to the API thread, which holds it until the free below.
        let result = read(unsafe { self.read(parcel) });
        self.free(parcel.buffer);
        result
    }

    /// API thread: gives the buffer back to the network task.
    pub fn free(&self, buffer: u32) {
        assert!(self.free.push(buffer), "a buffer is freed once, so the ring has room");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_is_not_reused_until_it_is_freed() {
        let inbox = Inbox::new();
        let parcels: Vec<Parcel> = (0..INBOX_BUFFERS)
            .map(|i| inbox.put(&[u8::try_from(i).expect("few"); 3]).expect("a free buffer"))
            .collect();
        assert!(inbox.put(&[0]).is_none());
        // SAFETY: nothing frees or reuses the buffers during the test.
        assert_eq!(unsafe { inbox.read(parcels[5]) }, [5, 5, 5]);
        inbox.free(parcels[5].buffer);
        assert_eq!(inbox.put(&[9]).map(|parcel| parcel.buffer), Some(parcels[5].buffer));
    }

    #[test]
    fn more_than_a_chunk_is_refused() {
        assert!(Inbox::new().put(&vec![0; MAX_ENCODED_BYTES + 1]).is_none());
    }
}
