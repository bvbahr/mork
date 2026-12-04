//! Fixed-capacity single-producer single-consumer rings: the allocation-free queues between two
//! threads. `Ring` has its capacity in its type and lives inside the client's block; `Spsc` has
//! its capacity from content and is allocated once by its owner, before that owner freezes.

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

impl<T: Copy, const N: usize> Default for Ring<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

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

/// A ring whose capacity is a value, not a type: the server's per-client queues are as deep as its
/// content says. The slots are allocated by `new` and never again.
pub struct Spsc<T: Copy> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// Next slot to read; written by the consumer only.
    head: AtomicUsize,
    /// Next slot to write; written by the producer only.
    tail: AtomicUsize,
}

// SAFETY: one producer and one consumer, ordered through head and tail.
unsafe impl<T: Copy + Send> Sync for Spsc<T> {}

impl<T: Copy> Spsc<T> {
    /// A ring of `capacity` slots, at least one.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "a ring holds at least one value");
        Self {
            slots: (0..capacity).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// The bytes a ring of `capacity` slots of `T` allocates.
    pub const fn bytes(capacity: usize) -> usize {
        capacity * size_of::<UnsafeCell<MaybeUninit<T>>>()
    }

    /// How many values the producer may push now; the consumer can only make it more.
    pub fn room(&self) -> usize {
        self.capacity() - self.tail.load(Relaxed).wrapping_sub(self.head.load(Acquire))
    }

    /// Producer side; false when full.
    pub fn push(&self, value: T) -> bool {
        let tail = self.tail.load(Relaxed);
        if tail.wrapping_sub(self.head.load(Acquire)) == self.capacity() {
            return false;
        }
        // SAFETY: the slot is past the consumer's head, so only the producer touches it.
        unsafe { (*self.slots[tail % self.capacity()].get()).write(value) };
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
        let value = unsafe { (*self.slots[head % self.capacity()].get()).assume_init() };
        self.head.store(head.wrapping_add(1), Release);
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_of_a_chosen_depth_keeps_order_and_reports_room() {
        let ring = Spsc::<u32>::new(3);
        assert_eq!(ring.room(), 3);
        assert!((0..3).all(|i| ring.push(i)));
        assert_eq!(ring.room(), 0);
        assert!(!ring.push(9));
        assert_eq!((ring.pop(), ring.pop()), (Some(0), Some(1)));
        assert!(ring.push(3) && ring.push(4));
        assert_eq!([ring.pop(), ring.pop(), ring.pop(), ring.pop()], [Some(2), Some(3), Some(4), None]);
        assert_eq!(ring.room(), 3);
    }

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
