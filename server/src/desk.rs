//! The server's own process talking to the sim: edits and state reads, from threads that are not
//! the sim's. Each is a request the sim takes at a tick boundary and answers, so that no thread
//! but the sim's touches the edited chunks. The desk's room is content, and a caller that finds
//! it full waits for a place.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};

use mork_core::world::block::MorkBlockId;
use mork_core::world::sky::ColumnState;
use mork_core::world::store::{ChunkState, EditError, EditEvent};
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Request {
    Edit { at: VoxelPos, block: MorkBlockId },
    EditedState { pos: ChunkPos },
    ColumnState { column: ColumnPos },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reply {
    Edit(Result<Option<EditEvent>, EditError>),
    EditedState(Option<ChunkState>),
    ColumnState(ColumnState),
}

struct Inner {
    requests: VecDeque<(u64, Request)>,
    /// Replies the callers have not taken yet. A caller holds at most one place, from its request
    /// to its reply, so a free one always exists for the sim's reply.
    replies: Vec<Option<(u64, Reply)>>,
    next: u64,
    /// Requests made and not yet answered to their caller.
    held: usize,
}

pub(crate) struct Desk {
    inner: Mutex<Inner>,
    changed: Condvar,
}

impl Desk {
    pub(crate) fn new(capacity: usize) -> Self {
        let inner =
            Inner { requests: VecDeque::with_capacity(capacity), replies: vec![None; capacity], next: 0, held: 0 };
        Self { inner: Mutex::new(inner), changed: Condvar::new() }
    }

    /// The bytes a desk of `capacity` requests allocates.
    pub(crate) const fn bytes(capacity: usize) -> usize {
        capacity * (size_of::<(u64, Request)>() + size_of::<Option<(u64, Reply)>>())
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("a panic aborts the process, so no lock is ever poisoned")
    }

    fn wait_for_change<'a>(&self, inner: MutexGuard<'a, Inner>) -> MutexGuard<'a, Inner> {
        self.changed.wait(inner).expect("a panic aborts the process, so no lock is ever poisoned")
    }

    /// Queues a request for the next tick, waiting while every place is taken, and waits for the
    /// sim's reply.
    fn call(&self, request: Request) -> Reply {
        let mut inner = self.lock();
        while inner.held == inner.replies.len() {
            inner = self.wait_for_change(inner);
        }
        let id = inner.next;
        inner.next += 1;
        inner.held += 1;
        inner.requests.push_back((id, request));
        loop {
            let taken = inner.replies.iter_mut().find(|place| place.is_some_and(|(made, _)| made == id));
            if let Some(place) = taken {
                let (_, reply) = place.take().expect("found with a reply in it");
                inner.held -= 1;
                self.changed.notify_all();
                return reply;
            }
            inner = self.wait_for_change(inner);
        }
    }

    /// Sets a voxel at the sim's next tick.
    pub(crate) fn edit(&self, at: VoxelPos, block: MorkBlockId) -> Result<Option<EditEvent>, EditError> {
        match self.call(Request::Edit { at, block }) {
            Reply::Edit(result) => result,
            _ => unreachable!("the sim answers an edit with an edit's reply"),
        }
    }

    /// The state of the chunk when it has been edited, as of the sim's next tick.
    pub(crate) fn edited_state(&self, pos: ChunkPos) -> Option<ChunkState> {
        match self.call(Request::EditedState { pos }) {
            Reply::EditedState(state) => state,
            _ => unreachable!("the sim answers a read with a read's reply"),
        }
    }

    /// The state of the column's heights, as of the sim's next tick.
    pub(crate) fn column_state(&self, column: ColumnPos) -> ColumnState {
        match self.call(Request::ColumnState { column }) {
            Reply::ColumnState(state) => state,
            _ => unreachable!("the sim answers a read with a read's reply"),
        }
    }

    /// Sim side: the oldest request, unless a caller holds the desk this moment: it is then taken
    /// at the next tick, since the sim does not wait.
    pub(crate) fn take(&self) -> Option<(u64, Request)> {
        self.inner.try_lock().ok()?.requests.pop_front()
    }

    /// Sim side: replies to a request taken. The sim does wait for this lock, which a caller
    /// holds only to put a request or a reply in or out.
    pub(crate) fn reply(&self, id: u64, reply: Reply) {
        let mut inner = self.lock();
        let place = inner.replies.iter_mut().find(|place| place.is_none()).expect("a caller holds at most one place");
        *place = Some((id, reply));
        self.changed.notify_all();
    }
}
