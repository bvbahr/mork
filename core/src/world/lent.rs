//! Room that is taken whole beforehand, on the heap or as a piece of a client's block, and lists filled into
//! it (D-PSG42SGCEEZ762OS).

use std::ops::{Deref, DerefMut};

/// Room for `T`s, each of them a value from the start.
pub(crate) enum Lent<'a, T> {
    Heap(Box<[T]>),
    Block(&'a mut [T]),
}

impl<T: Copy> Lent<'_, T> {
    /// `count` copies of `empty` on the heap.
    pub(crate) fn heap(count: usize, empty: T) -> Self {
        Self::Heap(vec![empty; count].into_boxed_slice())
    }
}

impl<T> Deref for Lent<'_, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        match self {
            Self::Heap(room) => room,
            Self::Block(room) => room,
        }
    }
}

impl<T> DerefMut for Lent<'_, T> {
    fn deref_mut(&mut self) -> &mut [T] {
        match self {
            Self::Heap(room) => room,
            Self::Block(room) => room,
        }
    }
}

/// A list in lent room: what has been pushed, at the room's start.
pub struct Filling<'a, T> {
    room: &'a mut [T],
    len: usize,
    /// What to say where the room has no place left.
    full: &'static str,
}

impl<'a, T: Copy> Filling<'a, T> {
    /// An empty list in `room`.
    pub(crate) fn new(room: &'a mut [T], full: &'static str) -> Self {
        Self { room, len: 0, full }
    }

    /// The list of the first `len` that `room` holds already, for a test that keeps it in a `Vec`.
    #[cfg(test)]
    pub(crate) fn holding(room: &'a mut [T], len: usize, full: &'static str) -> Self {
        Self { room, len, full }
    }

    /// Puts `item` at the end.
    ///
    /// # Panics
    ///
    /// Where the room is full. Whoever takes the room and whoever fills it stop at the same numbers, so that is
    /// a fault of ours.
    pub(crate) fn push(&mut self, item: T) {
        *self.room.get_mut(self.len).expect(self.full) = item;
        self.len += 1;
    }

    pub(crate) fn clear(&mut self) {
        self.truncate(0);
    }

    /// Cuts the list back to its first `len`, where it has more.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }
}

impl<T> Deref for Filling<'_, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.room[..self.len]
    }
}

impl<T> DerefMut for Filling<'_, T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.room[..self.len]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails if a list in lent room holds anything but what was pushed and not cut away again.
    #[test]
    fn a_list_in_lent_room_fills_and_is_cut_back() {
        let mut room = Lent::heap(3, 0_u32);
        let mut list = Filling::new(&mut room, "no room left for a number");
        assert!(list.is_empty(), "what the room holds is not in the list");
        for n in [1, 2, 3] {
            list.push(n);
        }
        assert_eq!(*list, [1, 2, 3], "full");
        list.truncate(5);
        assert_eq!(*list, [1, 2, 3], "a cut to more than it has leaves it");
        list.truncate(1);
        list.push(4);
        assert_eq!(*list, [1, 4], "cut back");
        list.clear();
        assert!(list.is_empty(), "cleared");
        list.push(5);
        assert_eq!(*list, [5]);
    }

    /// Fails if a push without room does not say what was full.
    #[test]
    #[should_panic(expected = "no room left for a number")]
    fn a_push_without_room_names_what_was_full() {
        let mut room = [0_u32; 1];
        let mut list = Filling::new(&mut room, "no room left for a number");
        list.push(1);
        list.push(2);
    }
}
