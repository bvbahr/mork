//! The server's own process talking to the sim: edits and state reads, from threads that are not
//! the sim's. Each is a request the sim takes at a tick boundary and answers, so that no thread
//! but the sim's touches the edited chunks. The desk's room is content, and a caller that finds
//! it full waits for a place.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};

use mork_core::actors::position::MorkPosition;
use mork_core::world::block::MorkBlockId;
#[cfg(feature = "test-hooks")]
use mork_core::world::block::MorkBlockTable;
#[cfg(feature = "test-hooks")]
use mork_core::world::map::square_of;
use mork_core::world::perception::Verdict;
use mork_core::world::sky::ColumnState;
#[cfg(feature = "test-hooks")]
use mork_core::world::store::ChunkStore;
use mork_core::world::store::{ChunkState, EditError, EditEvent};
use mork_core::world::voxel::RampMode;
use mork_core::world::{ChunkPos, ColumnPos, VoxelPos};

use crate::actors::{ActorHandle, SearchTally};
use crate::mobs::MobIdle;

/// How many voxel columns, side by side along x, one read of their tops takes.
#[cfg(feature = "test-hooks")]
pub const TOPS_IN_A_ROW: usize = 16;

/// What the sim finds of one voxel column, from a height down to another.
#[cfg(feature = "test-hooks")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Top {
    /// Its topmost solid voxel.
    At(i32),
    /// From `from` down to the first voxel of an edited chunk, `edited`, or to the end of the walk where there is
    /// none, the voxels are as generated and their map square is not made: the sim cannot say what they hold.
    Unmade {
        from: i32,
        edited: Option<i32>,
    },
    None,
}

/// The tops of the `TOPS_IN_A_ROW` voxel columns from `[x, z]` on along x, each from `from` down to `to`, as the
/// world has them. It only reads: no chunk is made or held for it and no square asked for.
#[cfg(feature = "test-hooks")]
pub(crate) fn column_tops(
    store: &ChunkStore,
    table: &MorkBlockTable,
    [x, z]: [i32; 2],
    from: i32,
    to: i32,
) -> [Top; TOPS_IN_A_ROW] {
    std::array::from_fn(|column| {
        let x = x + i32::try_from(column).expect("a row's column");
        let mut unmade = None;
        for y in (to..=from).rev() {
            let at = VoxelPos::new(x, y, z);
            let edited = store.edited_voxel(at);
            if let (Some(from), Some(_)) = (unmade, edited) {
                return Top::Unmade { from, edited: Some(y) };
            }
            if edited.is_none() && !store.square_there(square_of(at.chunk())) {
                unmade.get_or_insert(y);
                continue;
            }
            if table.solid(edited.unwrap_or_else(|| store.voxel(at)).block()) {
                return Top::At(y);
            }
        }
        unmade.map_or(Top::None, |from| Top::Unmade { from, edited: None })
    })
}

/// The handle of a mob spawned through the desk, where it stands, and the search tally of standing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnedMob {
    pub handle: ActorHandle,
    pub position: MorkPosition,
    pub tally: SearchTally,
}

/// Why a desk request to spawn a mob was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnMobError {
    /// The kind number is not one of the loaded actor kinds.
    UnknownKind,
    /// The kind is the one every player is, which no mob is of.
    PlayersKind,
    /// The mobs' room (`capacity.actors - capacity.players`) is full.
    NoRoom,
    /// Every free actor slot was freed too lately to be given to another actor (the told wire's
    /// hold, D-PLHL4VJV6T22U665): asking again on a later tick may find one.
    Held,
    /// No place to stand within the stand search, or a column outside the world.
    NoPlace(SearchTally),
    /// The server has no square of the map at the place: a mob is put only where players or mobs are.
    NoSquare,
}

/// Why a desk request to remove a mob was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DespawnMobError {
    /// The id is out of range or the slot is free.
    NotFound,
    /// The slot holds a player's actor rather than a mob.
    NotAMob,
    /// The slot holds another actor than the handle names.
    StaleHandle,
}

/// What the server's perception table holds for `(mob, target)` as of the last completed tick. A mob looks at a player
/// on one tick of every `world.look_every_ticks` that the sim runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerceptionState {
    NoSuchMob,
    NoSuchTarget,
    NotEvaluated,
    /// The mob's verdict at the target's last look, which was on tick `look`.
    Evaluated {
        look: u64,
        verdict: Verdict,
        lit_voxels: u16,
    },
}

/// Reply to `Server::perception(mob, target)`: the last completed tick and that pair's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerceptionReply {
    pub tick: u64,
    pub state: PerceptionState,
}

/// An edit asked of a desk whose reply is not yet taken (`Server::ask_edit`). It holds one of that desk's places
/// until `reply` takes it. Dropped instead, it waits for the reply and throws it away, so no place is lost.
#[must_use = "a drop waits for the sim, as `reply` does, and loses the reply"]
pub struct EditAsked<'a> {
    desk: &'a Desk,
    id: u64,
}

impl EditAsked<'_> {
    /// Waits for the sim's reply to the edit.
    pub fn reply(self) -> Result<Option<EditEvent>, EditError> {
        let (desk, id) = (self.desk, self.id);
        // The reply is taken here, so the drop has nothing left to take.
        std::mem::forget(self);
        match desk.answer(id) {
            Reply::Edit(result) => result,
            _ => unreachable!("the sim answers an edit with an edit's reply"),
        }
    }
}

impl Drop for EditAsked<'_> {
    fn drop(&mut self) {
        self.desk.answer(self.id);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Request {
    Ticks {
        after: u64,
        through: u64,
    },
    Edit {
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
    },
    EditedState {
        pos: ChunkPos,
    },
    ColumnState {
        column: ColumnPos,
    },
    SpawnMob {
        kind: u8,
        x: i32,
        z: i32,
        heading_deg: f32,
    },
    DespawnMob {
        handle: ActorHandle,
    },
    Occupant {
        id: u16,
        incarnation: u8,
    },
    MobIdle {
        handle: ActorHandle,
    },
    Perception {
        mob: ActorHandle,
        target: ActorHandle,
    },
    DamageWithin {
        low: VoxelPos,
        high: VoxelPos,
    },
    #[cfg(feature = "test-hooks")]
    ColumnTops {
        at: [i32; 2],
        from: i32,
        to: i32,
    },
}

/// What each kind of request weighs against a tick's budget, in edits: a spawn's search costs
/// several edits (`world.desk_spawn_weight`), every other request one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weights {
    pub(crate) spawn: u32,
}

impl Weights {
    fn of(self, request: &Request) -> u32 {
        match request {
            Request::SpawnMob { .. } => self.spawn,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reply {
    Ticks(Option<u64>),
    Edit(Result<Option<EditEvent>, EditError>),
    EditedState(Option<ChunkState>),
    ColumnState(ColumnState),
    SpawnMob(Result<SpawnedMob, SpawnMobError>),
    DespawnMob(Result<(), DespawnMobError>),
    Occupant(Option<ActorHandle>),
    MobIdle(Option<MobIdle>),
    Perception(PerceptionReply),
    DamageWithin(u64),
    #[cfg(feature = "test-hooks")]
    ColumnTops([Top; TOPS_IN_A_ROW]),
}

struct Inner {
    requests: VecDeque<(u64, Request)>,
    /// Replies not yet taken. Each request holds one place until its reply is taken, so a free one
    /// always exists for the sim's reply.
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
        let id = self.ask(request);
        self.answer(id)
    }

    /// Queues a request for the next tick, waiting while every place is taken. The place is held until `answer`
    /// takes the reply.
    fn ask(&self, request: Request) -> u64 {
        let mut inner = self.lock();
        while inner.held == inner.replies.len() {
            inner = self.wait_for_change(inner);
        }
        let id = inner.next;
        inner.next += 1;
        inner.held += 1;
        inner.requests.push_back((id, request));
        id
    }

    /// Waits for the sim's reply to the request `ask` numbered `id`, and gives its place up.
    fn answer(&self, id: u64) -> Reply {
        let mut inner = self.lock();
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

    pub(crate) fn ticks(&self, after: u64, through: u64) -> Option<u64> {
        match self.call(Request::Ticks { after, through }) {
            Reply::Ticks(count) => count,
            _ => unreachable!("the sim answers a tick count with a tick count"),
        }
    }

    /// Sets a voxel's block and mode at the sim's next tick.
    pub(crate) fn edit(
        &self,
        at: VoxelPos,
        block: MorkBlockId,
        mode: RampMode,
    ) -> Result<Option<EditEvent>, EditError> {
        self.ask_edit(at, block, mode).reply()
    }

    /// `edit`, without waiting for the reply.
    pub(crate) fn ask_edit(&self, at: VoxelPos, block: MorkBlockId, mode: RampMode) -> EditAsked<'_> {
        EditAsked { desk: self, id: self.ask(Request::Edit { at, block, mode }) }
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

    /// Spawns a mob of `kind` at column `(x, z)` facing `heading_deg`, at the sim's next tick.
    pub(crate) fn spawn_mob(&self, kind: u8, x: i32, z: i32, heading_deg: f32) -> Result<SpawnedMob, SpawnMobError> {
        match self.call(Request::SpawnMob { kind, x, z, heading_deg }) {
            Reply::SpawnMob(result) => result,
            _ => unreachable!("the sim answers a spawn with a spawn's reply"),
        }
    }

    /// Removes the mob `handle` names, at the sim's next tick.
    pub(crate) fn despawn_mob(&self, handle: ActorHandle) -> Result<(), DespawnMobError> {
        match self.call(Request::DespawnMob { handle }) {
            Reply::DespawnMob(result) => result,
            _ => unreachable!("the sim answers a despawn with a despawn's reply"),
        }
    }

    /// The handle of the actor in slot `id` that clients are told as `incarnation`, as of the sim's
    /// next tick: what a peer that knows only the wire's identity needs to name an actor here.
    pub(crate) fn occupant(&self, id: u16, incarnation: u8) -> Option<ActorHandle> {
        match self.call(Request::Occupant { id, incarnation }) {
            Reply::Occupant(handle) => handle,
            _ => unreachable!("the sim answers an occupant read with an occupant's reply"),
        }
    }

    /// How long the mob `handle` names has stood unstepped, as of the sim's next tick.
    pub(crate) fn mob_idle(&self, handle: ActorHandle) -> Option<MobIdle> {
        match self.call(Request::MobIdle { handle }) {
            Reply::MobIdle(idle) => idle,
            _ => unreachable!("the sim answers a mob's read with a mob's reply"),
        }
    }

    /// The damage the blocks from `low` to `high` have, as of the sim's next tick.
    pub(crate) fn damage_within(&self, low: VoxelPos, high: VoxelPos) -> u64 {
        match self.call(Request::DamageWithin { low, high }) {
            Reply::DamageWithin(taken) => taken,
            _ => unreachable!("the sim answers a read of damage with damage"),
        }
    }

    /// [`column_tops`], as of the sim's next tick.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn column_tops(&self, at: [i32; 2], from: i32, to: i32) -> [Top; TOPS_IN_A_ROW] {
        match self.call(Request::ColumnTops { at, from, to }) {
            Reply::ColumnTops(tops) => tops,
            _ => unreachable!("the sim answers a read of tops with tops"),
        }
    }

    /// Reads the last completed tick's perception verdict for `(mob, target)`, at the sim's next tick.
    pub(crate) fn perception(&self, mob: ActorHandle, target: ActorHandle) -> PerceptionReply {
        match self.call(Request::Perception { mob, target }) {
            Reply::Perception(reply) => reply,
            _ => unreachable!("the sim answers a perception read with a perception reply"),
        }
    }

    /// Sim side: takes the requests waiting, oldest first, while their weights (`Weights`) fit
    /// `budget`, and replies to each with what `answer` makes of it. The first request that does
    /// not fit ends the tick's take and waits for the next, so none is passed over. The desk is
    /// held from the first to the last, so a tick takes the requests made before it began, and a
    /// caller waiting for each reply gets at most one answer a tick. When a caller holds the desk at
    /// that moment the tick takes none, and they are taken at the next, since the sim does not
    /// wait. A request that outweighs the whole budget would never be taken: content validation
    /// keeps `Weights::spawn` within it.
    pub(crate) fn serve(&self, budget: u32, weights: Weights, mut answer: impl FnMut(Request) -> Reply) {
        let Ok(mut guard) = self.inner.try_lock() else { return };
        let inner = &mut *guard;
        let mut left = budget;
        let mut taken = 0;
        for (_, request) in &inner.requests {
            let Some(rest) = left.checked_sub(weights.of(request)) else { break };
            left = rest;
            taken += 1;
        }
        if taken == 0 {
            return;
        }
        for (id, request) in inner.requests.drain(..taken) {
            let place = inner.replies.iter_mut().find(|place| place.is_none()).expect("each request holds one place");
            *place = Some((id, answer(request)));
        }
        drop(guard);
        self.changed.notify_all();
    }

    /// Test-only: enqueues `batch` in order without blocking (asserting room in the desk) and
    /// returns their request ids so a single-threaded sim tick can serve them through its
    /// production desk path.
    #[cfg(test)]
    pub(crate) fn enqueue_batch_for_test(&self, batch: &[Request]) -> Vec<u64> {
        let mut inner = self.lock();
        assert!(
            inner.held + batch.len() <= inner.replies.len(),
            "test batch of {} exceeds desk room ({} held of {})",
            batch.len(),
            inner.held,
            inner.replies.len()
        );
        let mut ids = Vec::with_capacity(batch.len());
        for &request in batch {
            let id = inner.next;
            inner.next += 1;
            inner.held += 1;
            inner.requests.push_back((id, request));
            ids.push(id);
        }
        ids
    }

    /// Test-only: takes the replies for `ids` in order, asserting every request was answered and
    /// none remain queued.
    #[cfg(test)]
    pub(crate) fn take_replies_for_test(&self, ids: &[u64]) -> Vec<Reply> {
        let mut inner = self.lock();
        assert!(inner.requests.is_empty(), "{} requests still queued after one tick", inner.requests.len());
        let mut replies = Vec::with_capacity(ids.len());
        for &id in ids {
            let place = inner
                .replies
                .iter_mut()
                .find(|place| place.is_some_and(|(made, _)| made == id))
                .unwrap_or_else(|| panic!("no reply for queued request {id}"));
            let (_, reply) = place.take().expect("found with a reply in it");
            inner.held -= 1;
            replies.push(reply);
        }
        replies
    }
}

#[cfg(test)]
mod tests {
    use mork_test_support::wall::HangGuard;

    use super::*;

    /// Unblocks callers still waiting on `desk` when a scoped-thread test panics, so
    /// `thread::scope` joins instead of hanging behind the panic.
    struct DrainOnPanic<'a>(&'a Desk);

    impl Drop for DrainOnPanic<'_> {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                return;
            }
            let mut guard = self.0.lock();
            while let Some((id, req)) = guard.requests.pop_front() {
                let reply = match req {
                    Request::Ticks { .. } => Reply::Ticks(None),
                    Request::Edit { .. } => Reply::Edit(Ok(None)),
                    Request::EditedState { .. } => Reply::EditedState(None),
                    Request::ColumnState { .. } => Reply::ColumnState(mork_core::world::sky::UNTOUCHED),
                    Request::SpawnMob { .. } => Reply::SpawnMob(Err(SpawnMobError::NoRoom)),
                    Request::DespawnMob { .. } => Reply::DespawnMob(Err(DespawnMobError::NotFound)),
                    Request::Occupant { .. } => Reply::Occupant(None),
                    Request::MobIdle { .. } => Reply::MobIdle(None),
                    Request::DamageWithin { .. } => Reply::DamageWithin(0),
                    #[cfg(feature = "test-hooks")]
                    Request::ColumnTops { .. } => Reply::ColumnTops([Top::None; TOPS_IN_A_ROW]),
                    Request::Perception { .. } => {
                        Reply::Perception(PerceptionReply { tick: 0, state: PerceptionState::NotEvaluated })
                    }
                };
                if let Some(place) = guard.replies.iter_mut().find(|place| place.is_none()) {
                    *place = Some((id, reply));
                }
            }
            drop(guard);
            self.0.changed.notify_all();
        }
    }

    fn queued(desk: &Desk) -> usize {
        desk.lock().requests.len()
    }

    fn wait_until_queued(desk: &Desk, requests: usize) {
        let mut guard = HangGuard::start();
        while queued(desk) < requests {
            guard.saw((queued(desk) as u64, requests as u64));
            guard.check(format_args!("{requests} desk requests to queue"));
            std::thread::yield_now();
        }
    }

    /// Every request weighs one, as a spawn does where it weighs no more than an edit.
    const UNIT: Weights = Weights { spawn: 1 };

    /// A tick of the sim's that serves at most `most` unit requests and counts the requests it
    /// answered. A tick that finds a caller holding the desk takes none, and the callers the tick
    /// before woke may hold it: such a tick is made again, bounded by `HangGuard`.
    fn serve_tick(desk: &Desk, most: u32, mut answer: impl FnMut(Request) -> Reply) -> usize {
        let guard = HangGuard::start();
        loop {
            let mut answered = 0;
            desk.serve(most, UNIT, |req| {
                answered += 1;
                answer(req)
            });
            if answered > 0 {
                return answered;
            }
            guard.check(format_args!("desk to serve up to {most} requests"));
            std::thread::yield_now();
        }
    }

    fn tick(desk: &Desk, most: u32) -> usize {
        serve_tick(desk, most, |_| Reply::EditedState(None))
    }

    #[test]
    fn an_unknown_block_is_refused_before_anything_is_written() {
        let options = crate::block::test_options(|_| {});
        let crate::block::Block { shared, mut sim, .. } = crate::block::Block::allocate(&options, &[], &[]);
        let past = u16::try_from(options.blocks.kinds).expect("a small palette");
        let at = VoxelPos::new(1, 100, 1);
        std::thread::scope(|scope| {
            let desk = &shared.desk;
            // 0x0801 packed as it stands would read as block 1 with a mark on it.
            let caller = scope.spawn(move || {
                let refused = [past, 0x0801].map(|block| desk.edit(at, block, RampMode::Default));
                (refused, desk.edited_state(at.chunk()))
            });
            let _drain = DrainOnPanic(desk);
            let guard = HangGuard::start();
            let mut tick = 0;
            while !caller.is_finished() {
                tick += 1;
                sim.run_tick(&shared, tick);
                guard.check(format_args!("the desk's edits to be answered"));
                std::thread::yield_now();
            }
            let (refused, state) = caller.join().expect("the caller does not panic");
            assert_eq!(refused, [Err(EditError::UnknownBlock); 2]);
            assert_eq!(state, None, "nothing was written");
        });
    }

    #[test]
    fn a_tick_answers_at_most_its_cap_of_the_requests_waiting_and_the_rest_wait_for_the_next() {
        let desk = Desk::new(8);
        std::thread::scope(|scope| {
            let callers: Vec<_> = (0..5)
                .map(|x| {
                    let desk = &desk;
                    scope.spawn(move || desk.edited_state(ChunkPos::new(x, 0, 0)))
                })
                .collect();
            let _drain = DrainOnPanic(&desk);
            wait_until_queued(&desk, 5);
            assert_eq!((tick(&desk, 3), queued(&desk)), (3, 2), "the cap's worth answered, the rest still waiting");
            assert_eq!((tick(&desk, 3), queued(&desk)), (2, 0));
            for caller in callers {
                assert_eq!(caller.join().expect("a caller does not panic"), None, "each caller has its reply");
            }
        });
    }

    #[test]
    fn a_waiting_callers_next_request_goes_to_the_next_tick() {
        let desk = Desk::new(8);
        std::thread::scope(|scope| {
            for x in 0..2 {
                let desk = &desk;
                scope.spawn(move || {
                    for z in 0..2 {
                        assert_eq!(desk.edited_state(ChunkPos::new(x, 0, z)), None, "each call has its reply");
                    }
                });
            }
            let _drain = DrainOnPanic(&desk);
            wait_until_queued(&desk, 2);
            assert_eq!(tick(&desk, 8), 2, "a tick answers each waiting caller once, though its cap has room for more");
            wait_until_queued(&desk, 2);
            assert_eq!(tick(&desk, 8), 2);
        });
    }

    #[test]
    fn an_edit_asked_and_dropped_gives_its_place_up() {
        let desk = Desk::new(1);
        std::thread::scope(|scope| {
            let caller = scope.spawn(|| {
                drop(desk.ask_edit(VoxelPos::new(0, 0, 0), 0, RampMode::Default));
                desk.edited_state(ChunkPos::new(0, 0, 0))
            });
            let _drain = DrainOnPanic(&desk);
            wait_until_queued(&desk, 1);
            assert_eq!(serve_tick(&desk, 1, |_| Reply::Edit(Ok(None))), 1);
            // The desk has one place: the next request is queued only once the drop has given it up.
            wait_until_queued(&desk, 1);
            assert_eq!(tick(&desk, 1), 1);
            assert_eq!(caller.join().expect("the caller does not panic"), None);
        });
    }

    fn a_spawn() -> Request {
        Request::SpawnMob { kind: 0, x: 0, z: 0, heading_deg: 0.0 }
    }

    fn a_read() -> Request {
        Request::EditedState { pos: ChunkPos::new(0, 0, 0) }
    }

    /// A tick over a batch already queued: the requests it took, spawns as `true`, in order.
    fn serve_batch(desk: &Desk, budget: u32, weights: Weights) -> Vec<bool> {
        let mut taken = Vec::new();
        desk.serve(budget, weights, |request| {
            taken.push(matches!(request, Request::SpawnMob { .. }));
            match request {
                Request::SpawnMob { .. } => Reply::SpawnMob(Err(SpawnMobError::NoRoom)),
                _ => Reply::EditedState(None),
            }
        });
        taken
    }

    #[test]
    fn a_tick_takes_requests_while_their_weights_fit_its_budget() {
        let desk = Desk::new(8);
        let ids = desk.enqueue_batch_for_test(&[a_spawn(), a_read(), a_spawn(), a_read(), a_read()]);
        let weights = Weights { spawn: 4 };
        assert_eq!(serve_batch(&desk, 9, weights), [true, false, true], "4 + 1 + 4 fit 9, one more would not");
        assert_eq!(queued(&desk), 2);
        assert_eq!(serve_batch(&desk, 9, weights), [false, false], "the rest weighs two");
        assert_eq!(desk.take_replies_for_test(&ids).len(), 5);
    }

    #[test]
    fn a_spawn_that_does_not_fit_ends_the_take_and_nothing_behind_it_is_taken_ahead() {
        let desk = Desk::new(8);
        let ids = desk.enqueue_batch_for_test(&[a_spawn(), a_spawn(), a_read(), a_read()]);
        let weights = Weights { spawn: 4 };
        assert_eq!(serve_batch(&desk, 6, weights), [true], "the second spawn leaves 2 and does not fit");
        assert_eq!(queued(&desk), 3, "the reads behind it wait their turn");
        assert_eq!(serve_batch(&desk, 6, weights), [true, false, false], "4 + 1 + 1 fit 6, in order");
        assert_eq!(desk.take_replies_for_test(&ids).len(), 4);
    }

    #[test]
    fn a_spawn_that_weighs_the_whole_budget_is_taken_alone() {
        let desk = Desk::new(8);
        let ids = desk.enqueue_batch_for_test(&[a_spawn(), a_read()]);
        let weights = Weights { spawn: 5 };
        assert_eq!(serve_batch(&desk, 5, weights), [true]);
        assert_eq!(serve_batch(&desk, 5, weights), [false]);
        assert_eq!(desk.take_replies_for_test(&ids).len(), 2);
    }

    #[test]
    fn perception_read_takes_a_desk_place_and_counts_against_the_cap() {
        let desk = Desk::new(8);
        let handle = ActorHandle { id: 0, generation: 1 };
        let answer_perception = |tick_num: u64| {
            move |_: Request| {
                Reply::Perception(PerceptionReply { tick: tick_num, state: PerceptionState::NotEvaluated })
            }
        };
        std::thread::scope(|scope| {
            let callers: Vec<_> = (0..4)
                .map(|_| {
                    let desk = &desk;
                    scope.spawn(move || desk.perception(handle, handle))
                })
                .collect();
            let _drain = DrainOnPanic(&desk);
            wait_until_queued(&desk, 4);
            assert_eq!(
                (serve_tick(&desk, 2, answer_perception(7)), queued(&desk)),
                (2, 2),
                "perception reads count against the cap"
            );
            assert_eq!((serve_tick(&desk, 2, answer_perception(8)), queued(&desk)), (2, 0));
            for caller in callers {
                let reply = caller.join().expect("no panic");
                assert_eq!(reply.state, PerceptionState::NotEvaluated);
            }
        });
    }
}
