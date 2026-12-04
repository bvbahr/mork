//! What one client has asked for and not yet been answered: at most one want per chunk, so the
//! queue cannot outgrow the chunks the client may follow, however often it asks.

use std::collections::{HashMap, VecDeque};

use mork_core::world::ChunkPos;

#[derive(Default)]
pub(crate) struct WantQueue {
    order: VecDeque<ChunkPos>,
    /// Whether the chunk is wanted whole, for each chunk waiting.
    full: HashMap<ChunkPos, bool>,
}

impl WantQueue {
    /// Queues the chunk. One already waiting keeps its place, and is answered whole when either
    /// ask was for the whole chunk.
    pub(crate) fn push(&mut self, pos: ChunkPos, full: bool) {
        if let Some(waiting) = self.full.get_mut(&pos) {
            *waiting |= full;
        } else {
            self.full.insert(pos, full);
            self.order.push_back(pos);
        }
    }

    /// The oldest want, and whether it is for the whole chunk.
    pub(crate) fn pop(&mut self) -> Option<(ChunkPos, bool)> {
        let pos = self.order.pop_front()?;
        let full = self.full.remove(&pos).expect("every queued chunk has its entry");
        Some((pos, full))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_again_neither_queues_twice_nor_loses_the_ask_for_the_whole_chunk() {
        let (a, b) = (ChunkPos::new(0, 0, 0), ChunkPos::new(1, 0, 0));
        let mut queue = WantQueue::default();
        queue.push(a, false);
        queue.push(b, false);
        queue.push(a, true);
        queue.push(a, false);
        assert_eq!(queue.pop(), Some((a, true)));
        assert_eq!(queue.pop(), Some((b, false)));
        assert_eq!(queue.pop(), None);
        assert!(queue.is_empty());
        queue.push(a, false);
        assert_eq!(queue.pop(), Some((a, false)), "a answered chunk can be wanted again");
    }
}
