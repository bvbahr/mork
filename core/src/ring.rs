//! Fixed-capacity single-producer single-consumer ring: the allocation-free queue between the
//! API thread and the runtime. It lives inside the client's block.

// Slots are written and read through `UnsafeCell` under the ring's single-producer, single-consumer protocol.
#![allow(unsafe_code)]

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

pub struct Ring<T: Copy, const N: usize> {
    slots: [UnsafeCell<MaybeUninit<T>>; N],
    /// Next slot to read; written by the consumer only.
    head: AtomicUsize,
    /// Next slot to write; written by the producer only.
    tail: AtomicUsize,
}

// SAFETY: one producer and one consumer, ordered through head and tail.
unsafe impl<T: Copy + Send, const N: usize> Sync for Ring<T, N> {}

impl<T: Copy, const N: usize> Ring<T, N> {
    const POWER_OF_TWO: () = assert!(N.is_power_of_two());

    pub fn new() -> Self {
        let () = Self::POWER_OF_TWO;
        Self {
            slots: std::array::from_fn(|_| UnsafeCell::new(MaybeUninit::uninit())),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Producer side; false when full.
    pub fn push(&self, value: T) -> bool {
        let tail = self.tail.load(Relaxed);
        if tail.wrapping_sub(self.head.load(Acquire)) == N {
            return false;
        }
        // SAFETY: the slot is past the consumer's head, so only the producer touches it.
        unsafe { (*self.slots[tail % N].get()).write(value) };
        self.tail.store(tail.wrapping_add(1), Release);
        true
    }

    /// Consumer side.
    pub fn pop(&self) -> Option<T> {
        let head = self.head.load(Relaxed);
        if head == self.tail.load(Acquire) {
            return None;
        }
        // SAFETY: the producer published the slot with its release store of `tail`.
        let value = unsafe { (*self.slots[head % N].get()).assume_init() };
        self.head.store(head.wrapping_add(1), Release);
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_order_and_reports_full() {
        let ring = Ring::<u32, 4>::new();
        assert!((0..4).all(|i| ring.push(i)));
        assert!(!ring.push(9));
        assert_eq!((0..4).map(|_| ring.pop().unwrap()).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert!(ring.pop().is_none());
        assert!(ring.push(5));
    }
}
