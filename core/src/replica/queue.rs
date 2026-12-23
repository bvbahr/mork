//! The edits heard of and not yet built into their chunks, linked through pools that the whole
//! replica shares, so a burst on a few chunks takes the room the quiet ones leave: each chunk's run,
//! in order, which is built, and in a pool apart those no run holds, which are only read, so that
//! they never take a run's room.

use crate::actors::arena::{Arena, Full};
use crate::stack::Stack;
use crate::world::voxel::Voxel;

use super::Word;

/// The edits that may wait across the whole replica, queued or in a job: sixteen ticks of the
/// heaviest building the rules allow (`MAX_RUN_EDITS`). An edit that finds the pool full costs its
/// chunk a fetch of the whole of it.
pub(super) const POOLED_EDITS: usize = 512;

/// The loose edits (`LooseEdits`) that may be kept across the whole replica, which bounds what the
/// aim reads beyond the runs: four ticks of the heaviest building (`MAX_RUN_EDITS`), as they wait
/// only for the chunk asked for over their gap. A chunk whose edit finds no room keeps none until
/// it is held anew (`LooseEdits::lost_through`).
pub(super) const LOOSE_EDITS: usize = 128;

const NO_NODE: u32 = u32::MAX;

/// An edit waiting for its job, and when it arrived, which how soon it shows is measured from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Queued {
    pub version: u32,
    pub index: u16,
    pub voxel: Voxel,
    /// The server's check of the chunk as this edit leaves it, which it says of the last edit of
    /// each section and of no other.
    pub check: Option<u32>,
    pub arrived_ns: u64,
}

#[derive(Clone, Copy)]
struct Node {
    queued: Option<Queued>,
    next: u32,
}

/// A run of one chunk's edits, each a version on from the one before it, whole sections or their
/// ends, so that it ends one; its nodes are the pool's.
#[derive(Clone, Copy, Debug)]
pub(super) struct EditQueue {
    head: u32,
    tail: u32,
    len: u32,
    first: u32,
    last: Word,
}

impl EditQueue {
    pub(super) const EMPTY: Self =
        Self { head: NO_NODE, tail: NO_NODE, len: 0, first: 0, last: Word { version: 0, check: 0 } };

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// The version the first edit makes its chunk.
    pub fn first_version(&self) -> Option<u32> {
        (self.len > 0).then_some(self.first)
    }

    /// The chunk as the last edit leaves it.
    pub fn last(&self) -> Option<Word> {
        (self.len > 0).then_some(self.last)
    }

    /// Whether the edit that makes its chunk `version` is of the run.
    pub fn holds(&self, version: u32) -> bool {
        self.len > 0 && (self.first..=self.last.version).contains(&version)
    }

    /// The version a chunk at `base` is at once the run is built into it; `None` where edits between
    /// the two are missing.
    pub fn reach_from(&self, base: u32) -> Option<u32> {
        match self.first_version() {
            None => Some(base),
            Some(first) => (first <= base.saturating_add(1)).then(|| self.last.version.max(base)),
        }
    }
}

/// A chunk's edits heard that no run holds and the chunk held has not got, in no order and with gaps
/// among them: those heard after a newer one had taken the run past them, and those of a run let go
/// before it was built in. No job builds them; until a chunk that has them is held they are what the
/// player aims at. Its nodes are those of a pool of `LOOSE_EDITS`.
#[derive(Clone, Copy, Debug)]
pub(super) struct LooseEdits {
    head: u32,
    /// No edit is kept here that is older than one of the chunk heard and not kept: this is at or
    /// past every one not kept that the chunk held has not got, and while the chunk held is behind it
    /// the list is closed, keeping nothing.
    lost_through: u32,
}

impl LooseEdits {
    pub(super) const EMPTY: Self = Self { head: NO_NODE, lost_through: 0 };

    /// Whether nothing is kept of the chunk held at `held`.
    #[cfg(test)]
    pub(super) fn is_closed(self, held: u32) -> bool {
        held < self.lost_through
    }
}

pub(super) struct EditPool<'a> {
    nodes: &'a mut [Node],
    pub(super) free: Stack<'a, u32>,
}

impl<'a> EditPool<'a> {
    pub fn lay(arena: &Arena<'a>, size: usize) -> Result<Self, Full> {
        let numbers = (0..u32::try_from(size).expect("the pool is small")).rev();
        Ok(Self {
            nodes: arena.slice(size, Node { queued: None, next: NO_NODE })?,
            free: Stack::of(arena, numbers, 0)?,
        })
    }

    /// Adds `queued` to the end of `queue`; false when the pool is full.
    pub fn push(&mut self, queue: &mut EditQueue, queued: Queued) -> bool {
        debug_assert!(queue.last().is_none_or(|last| last.version + 1 == queued.version), "a run has no gap");
        let Some(node) = self.free.pop() else { return false };
        self.nodes[node as usize] = Node { queued: Some(queued), next: NO_NODE };
        if queue.len == 0 {
            (queue.head, queue.first) = (node, queued.version);
        } else {
            self.nodes[queue.tail as usize].next = node;
        }
        queue.tail = node;
        queue.len += 1;
        queue.last = Word { version: queued.version, check: queued.check.unwrap_or_default() };
        true
    }

    /// Keeps `queued` among `loose`, those of a chunk held at `held`; goes without it where they
    /// are closed or the pool is full.
    pub fn keep_loose(&mut self, loose: &mut LooseEdits, held: u32, queued: Queued) {
        if held >= loose.lost_through
            && let Some(node) = self.free.pop()
        {
            self.nodes[node as usize] = Node { queued: Some(queued), next: loose.head };
            loose.head = node;
        } else {
            self.go_without(loose, held, queued.version);
        }
    }

    /// Takes note that an edit of `version` is not kept. Where the chunk held at `held` has not got
    /// it, `loose` closes and drops what it has, which the newer of those holds it closed for.
    pub fn go_without(&mut self, loose: &mut LooseEdits, held: u32, version: u32) {
        loose.lost_through = loose.lost_through.max(version);
        if held < loose.lost_through {
            let through = loose.lost_through;
            loose.lost_through = self.loose(*loose).fold(through, |newest, queued| newest.max(queued.version));
            self.forget_loose(loose, |_| true);
        }
    }

    pub fn loose(&self, loose: LooseEdits) -> impl Iterator<Item = &Queued> {
        let mut at = loose.head;
        std::iter::from_fn(move || {
            let node = self.nodes.get(at as usize)?;
            at = node.next;
            node.queued.as_ref()
        })
    }

    /// Lets go of `run` unbuilt, giving back its nodes. Its edits are kept among `loose`, a list of
    /// the pool `spare` of a chunk held at `held`, as any edit is (`keep_loose`): a run that does
    /// not all fit closes the list, which then has none of it.
    pub fn let_go(&mut self, run: &mut EditQueue, spare: &mut Self, loose: &mut LooseEdits, held: u32) {
        for &queued in self.iter(*run) {
            spare.keep_loose(loose, held, queued);
        }
        self.clear(run);
    }

    /// Lets go, as `let_go` does, of the edits of `run` that a chunk at `version` has.
    pub fn let_go_through(
        &mut self,
        run: &mut EditQueue,
        version: u32,
        spare: &mut Self,
        loose: &mut LooseEdits,
        held: u32,
    ) {
        if let Some(first) = run.first_version().filter(|&first| first <= version) {
            let mut had = self.split(run, (version - first) as usize + 1);
            self.let_go(&mut had, spare, loose, held);
        }
    }

    /// Gives back the nodes of those of `loose` whose version `gone` picks.
    pub fn forget_loose(&mut self, loose: &mut LooseEdits, gone: impl Fn(u32) -> bool) {
        let (mut at, mut kept) = (loose.head, NO_NODE);
        while at != NO_NODE {
            let Node { queued, next } = self.nodes[at as usize];
            if gone(queued.expect("a list's nodes hold edits").version) {
                self.nodes[at as usize].queued = None;
                self.free.push(at);
            } else {
                self.nodes[at as usize].next = kept;
                kept = at;
            }
            at = next;
        }
        loose.head = kept;
    }

    /// The edits of `queue`, the oldest first.
    pub fn iter(&self, queue: EditQueue) -> impl Iterator<Item = &Queued> {
        let mut at = queue.head;
        (0..queue.len).map(move |_| {
            let node = &self.nodes[at as usize];
            at = node.next;
            node.queued.as_ref().expect("a queue's nodes hold edits")
        })
    }

    /// Takes the first `count` edits of `queue` as a run of their own.
    pub fn split(&mut self, queue: &mut EditQueue, count: usize) -> EditQueue {
        let count = u32::try_from(count).expect("a run is short").min(queue.len);
        if count == queue.len {
            return std::mem::replace(queue, EditQueue::EMPTY);
        }
        if count == 0 {
            return EditQueue::EMPTY;
        }
        let mut tail = queue.head;
        for _ in 1..count {
            tail = self.nodes[tail as usize].next;
        }
        let last = self.nodes[tail as usize].queued.expect("a queue's nodes hold edits");
        let run = EditQueue {
            head: queue.head,
            tail,
            len: count,
            first: queue.first,
            last: Word { version: last.version, check: last.check.unwrap_or_default() },
        };
        queue.head = self.nodes[tail as usize].next;
        queue.len -= count;
        queue.first = last.version + 1;
        run
    }

    pub fn clear(&mut self, queue: &mut EditQueue) {
        let mut at = queue.head;
        for _ in 0..queue.len {
            let next = self.nodes[at as usize].next;
            self.nodes[at as usize].queued = None;
            self.free.push(at);
            at = next;
        }
        *queue = EditQueue::EMPTY;
    }

    /// Forgets the edits that a chunk at `version` has already got.
    pub fn drop_through(&mut self, queue: &mut EditQueue, version: u32) {
        if let Some(first) = queue.first_version().filter(|&first| first <= version) {
            let mut had = self.split(queue, (version - first) as usize + 1);
            self.clear(&mut had);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;

    fn queued(version: u32) -> Queued {
        Queued { version, index: 0, voxel: Voxel::default(), check: Some(version * 7), arrived_ns: 0 }
    }

    fn versions(pool: &EditPool, queue: EditQueue) -> Vec<u32> {
        pool.iter(queue).map(|queued| queued.version).collect()
    }

    #[test]
    fn runs_share_one_pool_and_give_their_nodes_back() {
        let mut block = OwnedBlock::new(128 * POOLED_EDITS);
        let arena = block.arena();
        let mut pool = EditPool::lay(&arena, POOLED_EDITS).expect("the memory is large enough");
        let (mut one, mut other) = (EditQueue::EMPTY, EditQueue::EMPTY);
        for version in 1..=5 {
            assert!(pool.push(&mut one, queued(version)));
        }
        assert!(pool.push(&mut other, queued(9)));
        assert_eq!((one.reach_from(0), one.reach_from(3), one.reach_from(9)), (Some(5), Some(5), Some(9)));
        assert_eq!((other.reach_from(8), other.reach_from(7)), (Some(9), None), "a version is missing");

        let run = pool.split(&mut one, 2);
        assert_eq!((versions(&pool, run), versions(&pool, one)), (vec![1, 2], vec![3, 4, 5]));
        assert_eq!((run.last().expect("two edits").check, one.first_version()), (14, Some(3)));
        pool.drop_through(&mut one, 3);
        assert_eq!(versions(&pool, one), [4, 5]);
        pool.drop_through(&mut one, 2);
        assert_eq!(versions(&pool, one), [4, 5], "nothing as old as that is left");

        let mut full = EditQueue::EMPTY;
        let room = pool.free.len();
        assert_eq!(room, POOLED_EDITS - 5, "two dropped and one spent are free again");
        for version in 1..=u32::try_from(room).expect("small") {
            assert!(pool.push(&mut full, queued(version)));
        }
        assert!(!pool.push(&mut other, queued(10)), "a full pool takes no more");
        assert_eq!(versions(&pool, other), [9], "and the run is as it was");
        for mut queue in [full, run, one, other] {
            pool.clear(&mut queue);
        }
        assert_eq!(pool.free.len(), POOLED_EDITS);
    }
}
