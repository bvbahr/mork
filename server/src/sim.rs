//! The sim: one thread that owns the world and ticks at the content's rate against a monotonic
//! deadline (D-NQZOY45L24TQMRQ7). Everything that reaches the world is an input the sim takes at
//! a tick boundary: operator requests, joins, then each client's wants and leave, clients in an
//! order that rotates a place each tick so that none is always last, each client's in the order
//! it made them. A period the sim overran is counted, not simulated, and the sim never waits for
//! a thread or a task, so a slow client costs only its own datagrams.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use mork_core::content::ServerContent;
use mork_core::protocol::{ChunkDigest, MAX_DIGESTS, Message, Refusal};
use mork_core::world::ChunkPos;
use mork_core::world::store::{ChunkState, ChunkStore, EditEvent};
use mork_core::world::table::PosTable;
use mork_core::world::worldgen::Generator;

use crate::block::Shared;
use crate::desk::{Reply, Request};
use crate::generation::Job;
use crate::lane::{AnswerKind, Datagram, Lane, Phase, Want};

/// How often a sleeping sim looks up to see whether it has been asked to stop.
const STOP_POLL: Duration = Duration::from_millis(50);

/// The sim's periods against the wall clock (D-ACRGUUGY43XFEXGW): a tick's number is the count of
/// periods since the sim began, so a period the sim overran, which is skipped, still has a number
/// and game time keeps following wall time.
struct Clock {
    period: Duration,
    /// When the next tick to run is due.
    due: Instant,
    /// The number of the tick last begun, or of the last period skipped since.
    tick: u64,
}

impl Clock {
    fn new(start: Instant, period: Duration) -> Self {
        Self { period, due: start + period, tick: 0 }
    }

    fn is_due(&self, now: Instant) -> bool {
        now >= self.due
    }

    fn until_due(&self, now: Instant) -> Duration {
        self.due.saturating_duration_since(now)
    }

    /// Starts the due tick: its number, and how late it begins.
    fn begin(&mut self, now: Instant) -> (u64, Duration) {
        self.tick += 1;
        (self.tick, now.saturating_duration_since(self.due))
    }

    /// Ends the tick begun, at `finished`, and returns the whole periods its work ran past. The
    /// period is over whether or not the work fitted in it; the next is the one after, and the
    /// periods past are counted and numbered, not made up.
    fn end(&mut self, finished: Instant) -> u64 {
        self.due += self.period;
        let behind = finished.saturating_duration_since(self.due).as_nanos() / self.period.as_nanos();
        let missed = u64::try_from(behind).unwrap_or(u64::MAX);
        self.due += self.period * u32::try_from(missed).unwrap_or(u32::MAX);
        self.tick += missed;
        missed
    }
}

#[derive(Clone, Copy)]
struct Subscription {
    pos: ChunkPos,
    /// The hash of the chunk as generated, once known: the state of the chunk until it is edited.
    base_hash: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Seat {
    Vacant,
    Occupied,
    /// The client is gone; the seat is free once the generation threads have let go of its answers.
    Leaving,
}

/// What the sim knows of one seat's client.
struct Client {
    seat: Seat,
    /// The chunks it follows, the first `len` of the slice, in the order it asked.
    subscriptions: Box<[Subscription]>,
    len: usize,
    /// Where each followed chunk is in `subscriptions`.
    index: PosTable<u32>,
    /// Where the next digests start, so every subscription gets its turn.
    cursor: usize,
    /// A want taken from the ring that no answer slot was free for yet.
    held: Option<Want>,
}

impl Client {
    fn new(most_subscriptions: usize) -> Self {
        Self {
            seat: Seat::Vacant,
            subscriptions: vec![Subscription { pos: ChunkPos::new(0, 0, 0), base_hash: None }; most_subscriptions]
                .into_boxed_slice(),
            len: 0,
            index: PosTable::new(most_subscriptions),
            cursor: 0,
            held: None,
        }
    }

    const fn bytes(most_subscriptions: usize) -> usize {
        size_of::<Self>() + most_subscriptions * size_of::<Subscription>() + PosTable::<u32>::bytes(most_subscriptions)
    }

    fn vacate(&mut self) {
        self.seat = Seat::Vacant;
        self.len = 0;
        self.index.clear();
        self.cursor = 0;
        self.held = None;
    }

    /// Follows `pos`, or says why not: it is not in the world, or the client follows as many
    /// chunks as it may. A chunk it follows already is followed again at no cost.
    fn follow(&mut self, pos: ChunkPos) -> Result<(), Refusal> {
        if !pos.in_world() {
            return Err(Refusal::OutOfWorld);
        }
        if self.index.get(pos).is_some() {
            return Ok(());
        }
        let at = u32::try_from(self.len).map_err(|_| Refusal::TooManyChunks)?;
        let place = self.subscriptions.get_mut(self.len).ok_or(Refusal::TooManyChunks)?;
        self.index.insert(pos, at).map_err(|_| Refusal::TooManyChunks)?;
        *place = Subscription { pos, base_hash: None };
        self.len += 1;
        Ok(())
    }

    fn learn_base_hash(&mut self, pos: ChunkPos, hash: u64) {
        if let Some(at) = self.index.get(pos) {
            self.subscriptions[at as usize].base_hash = Some(hash);
        }
    }

    /// Writes the digests due this tick, at most `count`, into `out`, and returns how many.
    fn next_digests(&mut self, count: usize, store: &ChunkStore, out: &mut [ChunkDigest]) -> usize {
        let mut written = 0;
        for _ in 0..count.min(self.len) {
            let subscription = self.subscriptions[self.cursor];
            self.cursor = (self.cursor + 1) % self.len;
            let state = store
                .edited_state(subscription.pos)
                .or_else(|| subscription.base_hash.map(|hash| ChunkState { version: 0, hash }));
            if let Some(state) = state {
                out[written] = ChunkDigest { pos: subscription.pos, state };
                written += 1;
            }
        }
        written
    }
}

pub(crate) struct Sim {
    store: ChunkStore,
    generator: Generator,
    clients: Box<[Client]>,
    /// What a tick's digests are written into.
    digests: [ChunkDigest; MAX_DIGESTS],
    /// How many answers have been dispatched, which is the order they go out in.
    dispatched: u64,
}

impl Sim {
    pub(crate) fn new(content: &ServerContent) -> Self {
        let most = content.world.max_subscriptions() as usize;
        Self {
            store: ChunkStore::new(content.world.terrain_seed, content.world.max_edited_chunks as usize),
            generator: Generator::new(),
            clients: (0..content.capacity.players).map(|_| Client::new(most)).collect(),
            digests: [ChunkDigest { pos: ChunkPos::new(0, 0, 0), state: ChunkState { version: 0, hash: 0 } };
                MAX_DIGESTS],
            dispatched: 0,
        }
    }

    /// The heap a sim made for `content` holds, besides the struct itself, which lives in the
    /// block's owner.
    pub(crate) fn heap_bytes(content: &ServerContent) -> usize {
        content.capacity.players as usize * Client::bytes(content.world.max_subscriptions() as usize)
            + ChunkStore::bytes(content.world.max_edited_chunks as usize)
            + Generator::heap_bytes()
    }

    /// The sim thread's whole life.
    pub(crate) fn run(mut self, shared: &Arc<Shared>) {
        let mut clock = Clock::new(Instant::now(), Duration::from_secs(1) / shared.options.content.tick_hz);
        while !shared.is_stopping() {
            let started = Instant::now();
            if !clock.is_due(started) {
                thread::sleep(clock.until_due(started).min(STOP_POLL));
                continue;
            }
            let (tick, lateness) = clock.begin(started);
            self.run_tick(shared, tick);
            let finished = Instant::now();
            let missed = clock.end(finished);
            shared.stats.record_tick(lateness, finished - started, missed);
        }
    }

    fn run_tick(&mut self, shared: &Shared, tick: u64) {
        self.take_operator_requests(shared);
        self.admit_joins(shared, tick);
        let seats = self.clients.len();
        let first = usize::try_from(tick % seats as u64).expect("a seat count fits");
        let told = Datagram::of(&Message::Tick { tick });
        for turn in 0..seats {
            self.serve((first + turn) % seats, shared, &told);
        }
    }

    fn take_operator_requests(&mut self, shared: &Shared) {
        while let Some((id, request)) = shared.desk.take() {
            let reply = match request {
                Request::Edit { at, block } => {
                    let edit = self.store.edit(at, block, &mut self.generator);
                    if let Ok(Some(event)) = edit {
                        shared.stats.edit_applied();
                        self.announce_edit(event, shared);
                    }
                    Reply::Edit(edit)
                }
                Request::EditedState { pos } => Reply::EditedState(self.store.edited_state(pos)),
            };
            shared.desk.reply(id, reply);
        }
    }

    /// Tells every client that follows the chunk of an edit made to it.
    fn announce_edit(&self, event: EditEvent, shared: &Shared) {
        let datagram = Datagram::of(&Message::Edit(event));
        for (client, lane) in self.clients.iter().zip(&shared.lanes) {
            if client.seat == Seat::Occupied && client.index.get(event.pos).is_some() && send(lane, shared, &datagram) {
                lane.wake.notify_one();
            }
        }
    }

    /// Answers every join waiting at a gate: a seat, or a refusal when there is none. A client
    /// admitted hears every tick after the one before this, so its first tick is this one.
    fn admit_joins(&mut self, shared: &Shared, tick: u64) {
        let gates = shared.gates.len();
        let first = usize::try_from(tick % gates as u64).expect("a gate count fits");
        for turn in 0..gates {
            let gate = &shared.gates[(first + turn) % gates];
            if !gate.is_knocking() {
                continue;
            }
            match self.clients.iter().position(|client| client.seat == Seat::Vacant) {
                Some(seat) => {
                    self.clients[seat].seat = Seat::Occupied;
                    shared.stats.seat_taken();
                    gate.admit(seat, tick - 1);
                }
                None => gate.refuse(),
            }
        }
    }

    fn serve(&mut self, seat: usize, shared: &Shared, tick: &Datagram) {
        let lane = &shared.lanes[seat];
        if self.clients[seat].seat == Seat::Occupied && lane.has_left() {
            self.clients[seat].seat = Seat::Leaving;
        }
        match self.clients[seat].seat {
            Seat::Vacant => {}
            Seat::Leaving => self.release(seat, lane, shared),
            Seat::Occupied => {
                self.reclaim(seat, lane);
                self.apply_wants(seat, lane, shared);
                if self.tell_tick(seat, lane, shared, tick) {
                    lane.wake.notify_one();
                }
            }
        }
    }

    /// Takes back the answer slots the network task has delivered, noting what they learned of
    /// the chunks.
    fn reclaim(&mut self, seat: usize, lane: &Lane) {
        for slot in lane.answers.iter().filter(|slot| slot.phase() == Phase::Done) {
            {
                let answer = slot.answer();
                if matches!(answer.kind, AnswerKind::Generate { .. }) {
                    self.clients[seat].learn_base_hash(answer.pos, answer.state.hash);
                }
            }
            slot.pass_to(Phase::Free);
        }
    }

    /// A slot to answer a want in, taking back the delivered ones if none is free.
    fn free_answer(&mut self, seat: usize, lane: &Lane) -> Option<usize> {
        lane.free_answer().or_else(|| {
            self.reclaim(seat, lane);
            lane.free_answer()
        })
    }

    /// Applies what the client asked since the last tick, in the order it asked. A want with no
    /// answer slot to put its answer in waits for the next tick, and the ring behind it fills:
    /// the network task then stops reading the client's control stream.
    fn apply_wants(&mut self, seat: usize, lane: &Lane, shared: &Shared) {
        let mut popped = false;
        loop {
            let want = match self.clients[seat].held.take() {
                Some(want) => want,
                None => match lane.inputs.pop() {
                    Some(want) => {
                        popped = true;
                        want
                    }
                    None => break,
                },
            };
            let Some(answer) = self.free_answer(seat, lane) else {
                self.clients[seat].held = Some(want);
                break;
            };
            self.dispatch(seat, lane, answer, want, shared);
        }
        if popped {
            lane.room.notify_one();
        }
    }

    /// Follows the chunk and starts its answer in the slot: built by a generation thread, or
    /// delivered at once when the want is refused.
    fn dispatch(&mut self, seat: usize, lane: &Lane, at: usize, want: Want, shared: &Shared) {
        let Want { pos, full } = want;
        let slot = &lane.answers[at];
        self.dispatched += 1;
        slot.set_order(self.dispatched);
        let mut answer = slot.answer();
        answer.pos = pos;
        if let Err(reason) = self.clients[seat].follow(pos) {
            answer.kind = AnswerKind::Refused(reason);
            drop(answer);
            slot.pass_to(Phase::Deliver);
            lane.wake.notify_one();
            return;
        }
        if let Some(state) = self.store.copy_edited(pos, &mut answer.blocks) {
            answer.kind = AnswerKind::Edited;
            answer.state = state;
        } else {
            answer.kind = AnswerKind::Generate { full };
        }
        drop(answer);
        slot.pass_to(Phase::Queued);
        let (lane_at, answer_at) = (u32::try_from(seat), u32::try_from(at));
        shared.jobs.push(Job {
            lane: lane_at.expect("a seat number fits"),
            answer: answer_at.expect("an answer slot number fits"),
        });
    }

    /// Puts this tick and its digests in the client's outbox.
    fn tell_tick(&mut self, seat: usize, lane: &Lane, shared: &Shared, tick: &Datagram) -> bool {
        let mut told = send(lane, shared, tick);
        let per_tick = shared.options.content.world.digests_per_tick as usize;
        let count = self.clients[seat].next_digests(per_tick, &self.store, &mut self.digests);
        if count > 0 {
            told |= send(lane, shared, &Datagram::of_digests(&self.digests[..count]));
        }
        told
    }

    /// Frees the seat once no generation thread holds one of its answers: what is left in the
    /// seat's queues belongs to a client that is gone, and is dropped, whatever is in the ring.
    fn release(&mut self, seat: usize, lane: &Lane, shared: &Shared) {
        let mut building = false;
        for slot in &lane.answers {
            match slot.phase() {
                Phase::Queued => building = true,
                Phase::Deliver | Phase::Done => slot.pass_to(Phase::Free),
                Phase::Free => {}
            }
        }
        if building {
            return;
        }
        while lane.outbox.pop().is_some() {}
        while lane.inputs.pop().is_some() {}
        lane.forget_leaving();
        self.clients[seat].vacate();
        shared.stats.seat_freed();
    }
}

/// Puts a datagram in the client's outbox. A full outbox drops it, counted: what a lost datagram
/// leaves out, the digests make good.
fn send(lane: &Lane, shared: &Shared, datagram: &Datagram) -> bool {
    let sent = lane.outbox.push(*datagram);
    if !sent {
        shared.stats.outbox_dropped();
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD: Duration = Duration::from_millis(10);

    #[test]
    fn a_period_the_work_ran_past_is_skipped_and_still_numbered() {
        let start = Instant::now();
        let mut clock = Clock::new(start, PERIOD);
        assert!(!clock.is_due(start));

        let (first, lateness) = clock.begin(start + PERIOD);
        assert_eq!((first, lateness), (1, Duration::ZERO));
        // Work that took until 35 ms ran through the period that ended at 20.
        assert_eq!(clock.end(start + Duration::from_millis(35)), 1);

        let (next, lateness) = clock.begin(start + Duration::from_millis(35));
        assert_eq!(next, 3, "the 30 ms period is the third, as the wall clock counts");
        assert_eq!(lateness, Duration::from_millis(5));
        assert_eq!(clock.end(start + Duration::from_millis(36)), 0);
        assert_eq!(clock.begin(start + Duration::from_millis(40)).0, 4);
    }

    #[test]
    fn work_that_fits_its_period_skips_none() {
        let start = Instant::now();
        let mut clock = Clock::new(start, PERIOD);
        for number in 1..=5 {
            let at = start + PERIOD * number;
            assert_eq!(clock.begin(at).0, u64::from(number));
            assert_eq!(clock.end(at + Duration::from_millis(3)), 0);
        }
    }
}
