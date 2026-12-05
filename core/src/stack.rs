//! A stack of fixed capacity over memory it is lent: the replica's free lists and work lists live
//! in the session block, so they never grow (D-VJ4AJBXXRDPTBKNA). Whoever pushes knows the stack
//! has room, by what it counts; a push past the room is a bug, not a policy.

use crate::actors::arena::{Arena, Full};

pub struct Stack<'a, T: Copy> {
    items: &'a mut [T],
    len: usize,
}

impl<'a, T: Copy> Stack<'a, T> {
    /// An empty stack with room for `capacity` items; `filler` is what the unused places hold.
    pub fn new(arena: &Arena<'a>, capacity: usize, filler: T) -> Result<Self, Full> {
        Ok(Self { items: arena.slice(capacity, filler)?, len: 0 })
    }

    /// A stack holding `items`, the last of them on top, with no room for more than they are.
    pub fn of(arena: &Arena<'a>, items: impl ExactSizeIterator<Item = T>, filler: T) -> Result<Self, Full> {
        let mut stack = Self::new(arena, items.len(), filler)?;
        items.for_each(|item| stack.push(item));
        Ok(stack)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items[..self.len]
    }

    pub fn push(&mut self, item: T) {
        assert!(self.len < self.items.len(), "the stack was made with room for everything pushed");
        self.items[self.len] = item;
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        self.len = self.len.checked_sub(1)?;
        Some(self.items[self.len])
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Takes out the item at `at`, which the top one replaces.
    pub fn swap_remove(&mut self, at: usize) -> T {
        assert!(at < self.len, "item {at} is past the stack's {}", self.len);
        self.len -= 1;
        let top = self.items[self.len];
        std::mem::replace(&mut self.items[at], top)
    }

    /// Keeps the items `keep` says to, in their order.
    pub fn retain(&mut self, mut keep: impl FnMut(T) -> bool) {
        let mut kept = 0;
        for at in 0..self.len {
            let item = self.items[at];
            if keep(item) {
                self.items[kept] = item;
                kept += 1;
            }
        }
        self.len = kept;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;

    #[test]
    fn gives_back_the_last_pushed_and_keeps_order_through_removals() {
        let mut block = OwnedBlock::new(256);
        let arena = block.arena();
        let mut stack = Stack::of(&arena, 0..6u32, 0).expect("room");
        assert_eq!(stack.pop(), Some(5));
        assert_eq!(stack.swap_remove(1), 1);
        assert_eq!(stack.as_slice(), [0, 4, 2, 3]);
        stack.retain(|item| item != 4);
        assert_eq!(stack.as_slice(), [0, 2, 3]);
        stack.push(9);
        stack.clear();
        assert!(stack.is_empty() && stack.pop().is_none());
    }

    #[test]
    #[should_panic(expected = "room for everything pushed")]
    fn a_push_past_its_room_is_a_bug() {
        let mut block = OwnedBlock::new(64);
        let arena = block.arena();
        let mut stack = Stack::new(&arena, 1, 0u8).expect("room");
        stack.push(1);
        stack.push(2);
    }
}
