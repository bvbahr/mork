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

    pub fn get_mut(&mut self, at: usize) -> &mut T {
        assert!(at < self.len, "item {at} is past the stack's {}", self.len);
        &mut self.items[at]
    }

    pub fn push(&mut self, item: T) {
        assert!(self.len < self.items.len(), "the stack was made with room for everything pushed");
        self.items[self.len] = item;
        self.len += 1;
    }

    /// Puts `item` in its place in a stack whose items ascend, unless it is among them.
    pub fn insert_ascending(&mut self, item: T)
    where
        T: Ord,
    {
        if let Err(at) = self.as_slice().binary_search(&item) {
            self.push(item);
            self.items[at..self.len].rotate_right(1);
        }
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

/// Records, by their numbers below a bound, that have work waiting: each is listed once however
/// often it is put down, so the list has room for every record and taking it is bounded by them.
pub struct Worklist<'a> {
    stack: Stack<'a, u32>,
    listed: &'a mut [bool],
}

impl<'a> Worklist<'a> {
    /// An empty list of the records numbered below `records`.
    pub fn new(arena: &Arena<'a>, records: usize) -> Result<Self, Full> {
        Ok(Self { stack: Stack::new(arena, records, 0)?, listed: arena.slice(records, false)? })
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn contains(&self, record: u32) -> bool {
        self.listed[record as usize]
    }

    /// Lists the record, unless it is listed already.
    pub fn put(&mut self, record: u32) {
        if !std::mem::replace(&mut self.listed[record as usize], true) {
            self.stack.push(record);
        }
    }

    /// The record put down last, which is listed no longer.
    pub fn take(&mut self) -> Option<u32> {
        let record = self.stack.pop()?;
        self.listed[record as usize] = false;
        Some(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;

    #[test]
    fn a_record_is_listed_once_until_it_is_taken() {
        let mut block = OwnedBlock::new(256);
        let arena = block.arena();
        let mut list = Worklist::new(&arena, 4).expect("room");
        for record in [2, 3, 2, 3, 2] {
            list.put(record);
        }
        assert_eq!((list.len(), list.contains(2), list.contains(0)), (2, true, false));
        assert_eq!((list.take(), list.contains(3)), (Some(3), false));
        list.put(3);
        assert_eq!((list.take(), list.take(), list.take()), (Some(3), Some(2), None));
        assert!(list.is_empty());
    }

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
    fn items_put_in_their_places_ascend_and_stand_once() {
        let mut block = OwnedBlock::new(256);
        let arena = block.arena();
        let mut stack = Stack::new(&arena, 4, 0u32).expect("room");
        for item in [5, 2, 9, 5, 2, 7, 9] {
            stack.insert_ascending(item);
        }
        assert_eq!(stack.as_slice(), [2, 5, 7, 9], "full, and what stands already takes no room");
        stack.insert_ascending(7);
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
