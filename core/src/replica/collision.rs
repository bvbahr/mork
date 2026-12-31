//! What a client may read of the world to predict its own player's steps. The server judges a step by
//! the chunks it holds as the edits make them, so a prediction reads what the client has made of the
//! same, and only where it is sure the client has it: a chunk that is behind the server's word on it,
//! or whose repair is not done, answers nothing, and the prediction gives way to the server's own
//! pose, never to invented ground.

use super::{Entry, Replica, Word};
use crate::world::chunk;
use crate::world::voxel::Voxel;
use crate::world::{ChunkPos, VoxelPos};

/// What the replica can say of one voxel for a prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    /// The voxel there, as the server's edits heard so far make it.
    Voxel(Voxel),
    /// Outside the world, which stops an actor as the server's residency does.
    Outside,
    /// In the world, but not known to be what the server judges by: not held, behind, or in repair.
    Unready,
}

/// Whether the replica tracks a chunk, and the version it holds resident if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkHeld {
    /// Not tracked: never wanted, let go (`Replica::unwant`), or the session is ending.
    Absent,
    /// Wanted and not yet resident.
    Loading,
    /// Resident at this chunk version.
    Resident(u32),
}

/// A chunk as `Replica::collision` reads it, borrowed from a replica that does not change meanwhile.
#[derive(Clone, Copy)]
pub(crate) struct ChunkCollision<'a> {
    pub(crate) chunk: ChunkPos,
    /// Its entry and the bytes of the chunk held, or what every voxel of it answers.
    found: Result<(&'a Entry, Option<&'a [u8]>), Collision>,
}

impl Entry {
    /// Whether the chunk held is, with the edits that are in flight or queued behind it, exactly the
    /// state the server last told: a verified chunk, then edits that follow it one version at a time,
    /// ending on the version and the hash of the server's word. A job may build several of them at
    /// once, and any number may wait behind it while the pool has room. A gap, a chunk that needs
    /// fetching whole, a fetched one not yet installed and a job that is not an edit all say it
    /// is not, unless what they bring is what is held: a chunk sent again as it stands (a want made
    /// twice) is replaced with itself, and what is held is read until it is. `head` would call a
    /// chunk ready that only waits for a whole chunk to be installed, and no answer is owed once the
    /// reply that is yet to be built has come, so neither says.
    pub(super) fn is_current(&self) -> bool {
        let (Some(server), Some(held)) = (self.server, self.resident) else { return false };
        if self.needs_full || self.refused.is_some() || self.parcel.is_some_and(|(_, sent)| sent != held.state) {
            return false;
        }
        let mut tip = Word::from(held.state);
        let follows = |tip: Word, first: u32| first == tip.version.wrapping_add(1);
        if let Some(job) = self.inflight {
            match job.run.first_version() {
                None if job.target == tip => {}
                Some(first) if follows(tip, first) => tip = job.target,
                _ => return false,
            }
        }
        if let (Some(first), Some(last)) = (self.queued.first_version(), self.queued.last()) {
            if !follows(tip, first) {
                return false;
            }
            tip = last;
        }
        tip == server
    }

    /// The highest chunk version contiguously heard from `resident` across `inflight` and `queued.edits`.
    pub(super) fn heard_version(&self) -> Option<u32> {
        let mut tip = self.resident?.state.version;
        if let Some(job) = self.inflight
            && let Some(first) = job.run.first_version()
        {
            if first == tip.wrapping_add(1) {
                tip = job.target.version;
            } else {
                return Some(tip);
            }
        }
        Some(self.queued.reach_from(tip).unwrap_or(tip))
    }
}

impl Replica {
    /// Whether `pos` is tracked by the replica, and its resident version if one has arrived: distinguishes a
    /// chunk still loading (whose predicted entries wait for it) from one let go (whose entries leave).
    pub fn chunk_held(&self, pos: ChunkPos) -> ChunkHeld {
        if self.ending {
            return ChunkHeld::Absent;
        }
        let Some(entry) = self.entry_of(pos).map(|index| &self.tables.entries[index]) else {
            return ChunkHeld::Absent;
        };
        entry.resident.map_or(ChunkHeld::Loading, |held| ChunkHeld::Resident(held.state.version))
    }

    /// The version of `pos` through which what is read of it has everything that happened: that of the chunk
    /// held and of the edits in flight or queued that follow it one version at a time; `None` when the chunk
    /// is not resident or ending. A build that landed at or below it is in what is read, wherever in the
    /// chunk. An edit past a gap is not counted, though `voxel` gives it (`heard`): it says nothing of
    /// the other voxels the versions between changed, a landed build's among them.
    pub fn heard_version(&self, pos: ChunkPos) -> Option<u32> {
        if self.ending {
            return None;
        }
        let entry = self.entry_of(pos).map(|index| &self.tables.entries[index])?;
        entry.heard_version()
    }

    /// Whether the chunk held of `pos` is what the server told (`Entry::is_current`), and that at
    /// `version`: edits heard and not yet drawn are counted.
    pub fn is_current_at(&self, pos: ChunkPos, version: u32) -> bool {
        !self.ending
            && self
                .entry_of(pos)
                .map(|index| &self.tables.entries[index])
                .is_some_and(|entry| entry.is_current() && entry.server.is_some_and(|word| word.version == version))
    }

    /// What `collision` reads of `chunk`, found once for the many voxels asked of one.
    pub(crate) fn chunk_collision(&self, chunk: ChunkPos) -> ChunkCollision<'_> {
        let found = if self.ending {
            Err(Collision::Unready)
        } else if !chunk.in_world() {
            Err(Collision::Outside)
        } else {
            self.entry_of(chunk)
                .map(|index| &self.tables.entries[index])
                .and_then(|entry| {
                    let held = entry.resident.filter(|_| entry.is_current())?;
                    Some((entry, self.api.held_chunk(held.slot)))
                })
                .ok_or(Collision::Unready)
        };
        ChunkCollision { chunk, found }
    }

    /// `collision` at a voxel of `of`'s chunk.
    pub(crate) fn collision_in(&self, of: &ChunkCollision<'_>, at: VoxelPos) -> Collision {
        let (entry, held) = match of.found {
            Ok(found) => found,
            Err(nothing) => return nothing,
        };
        // The runs alone, which `is_current` holds contiguous from the chunk held: not the loose
        // edits the aim reads besides them (`heard`), which may have gaps before them.
        self.of_runs(entry, at)
            .map(|queued| queued.voxel)
            .or_else(|| held.map(|bytes| chunk::voxel(bytes, at.index())))
            .map_or(Collision::Unready, Collision::Voxel)
    }

    /// The voxel a prediction reads at `at`: what the chunk held and the edits heard of it make, where
    /// that is the server's own word (`Entry::is_current`), the world's edge where there is no world,
    /// and `Unready` for anything else, which the prediction treats as a reason to show the server's
    /// pose, not as ground.
    pub fn collision(&self, at: VoxelPos) -> Collision {
        self.collision_in(&self.chunk_collision(at.chunk()), at)
    }

    /// Visits every voxel in a resident chunk that has an authoritative server edit queued or in
    /// flight ahead of the chunk's resident slot and [`ChunkGround`] marks (and loose edits when
    /// `include_loose` is true, for aiming). Returns in O(1) when no edits are queued, and else visits the entries
    /// listed as having edits (`Tables::editing`), in their order, not every chunk held.
    pub fn for_each_queued_edit(&self, include_loose: bool, mut visit: impl FnMut(VoxelPos)) {
        if self.ending {
            return;
        }
        let runs_empty = self.tables.edits.free.len() == super::queue::POOLED_EDITS;
        let loose_empty = !include_loose || self.tables.loose_edits.free.len() == super::queue::LOOSE_EDITS;
        if runs_empty && loose_empty {
            return;
        }
        // An entry with edits that is not listed would have a prediction read older ground than was heard.
        #[cfg(test)]
        for (index, entry) in (0..).zip(self.tables.entries.iter()) {
            assert!(
                !entry.has_edits(&self.tables.loose_edits) || self.tables.editing.as_slice().contains(&index),
                "entry {index}, of {:?}, has edits waiting and is not listed",
                entry.pos
            );
        }
        for &index in self.tables.editing.as_slice() {
            #[cfg(test)]
            self.walked.set(self.walked.get() + 1);
            self.visit_queued_edits(&self.tables.entries[index as usize], include_loose, &mut visit);
        }
    }

    /// What `for_each_queued_edit` visits of one entry.
    fn visit_queued_edits(&self, entry: &Entry, include_loose: bool, visit: &mut impl FnMut(VoxelPos)) {
        let Some(held) = entry.resident else { return };
        let resident_ver = held.state.version;
        if include_loose || entry.is_current() {
            if let Some(job) = entry.inflight {
                for edit in self.tables.edits.iter(job.run) {
                    if edit.version > resident_ver {
                        visit(entry.pos.voxel(usize::from(edit.index)));
                    }
                }
            }
            for edit in self.tables.edits.iter(entry.queued) {
                if edit.version > resident_ver {
                    visit(entry.pos.voxel(usize::from(edit.index)));
                }
            }
        }
        if include_loose {
            for edit in self.tables.loose_edits.loose(entry.loose) {
                if edit.version > resident_ver {
                    visit(entry.pos.voxel(usize::from(edit.index)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replica::Event;
    use crate::replica::tests::{
        Orders, SPEC, bare, drain_loose, exhaust_edit_pool, generated_at_origin, give_back_loose, replica_and_pool,
    };
    use crate::session::{Outcome, Task};
    use crate::world::block::AIR;
    use crate::world::chunk::Blocks;
    use crate::world::codec::chunk_hash;
    use crate::world::store::{ChunkState, EditEvent};
    use crate::world::voxel::{PLAYER_WORK, Voxel};
    use mork_test_support::thread_allocations;

    /// What the walk over every entry visits, which the walk over the listed ones must give, in its order.
    fn over_every_entry(replica: &Replica, include_loose: bool) -> Vec<VoxelPos> {
        let mut seen = Vec::new();
        for entry in replica.tables.entries.iter() {
            replica.visit_queued_edits(entry, include_loose, &mut |at| seen.push(at));
        }
        seen
    }

    fn walked(replica: &Replica, include_loose: bool) -> Vec<VoxelPos> {
        let mut seen = Vec::new();
        replica.for_each_queued_edit(include_loose, |at| seen.push(at));
        seen
    }

    fn with_edits(replica: &Replica) -> Vec<u32> {
        let entries = (0..).zip(replica.tables.entries.iter());
        entries.filter(|(_, entry)| entry.has_edits(&replica.tables.loose_edits)).map(|(index, _)| index).collect()
    }

    const PLACES: [ChunkPos; 5] = [
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(1, 0, 0),
        ChunkPos::new(0, 1, 0),
        ChunkPos::new(0, 0, 1),
        ChunkPos::new(1, 0, 1),
    ];
    const VERSIONS: u32 = 20;

    /// The server's edits of one chunk and the chunk after each of them, and the newest it has sent.
    struct Served {
        chunks: Vec<Box<Blocks>>,
        edits: Vec<EditEvent>,
        newest: u32,
    }

    impl Served {
        fn new(pos: ChunkPos, orders: &mut Orders) -> Self {
            let worldgen = crate::content::tests_support::test_shared().worldgen();
            let mut blocks = crate::world::chunk::air();
            crate::world::worldgen::Generator::new().generate_chunk(&worldgen, 1, pos, &mut blocks);
            let (mut chunks, mut edits) = (vec![blocks.clone()], Vec::new());
            for version in 1..=VERSIONS {
                let index = u16::try_from(orders.below(64)).expect("a voxel index");
                let held = blocks[usize::from(index)];
                let voxel = bare(if held.block() == 1 { 2 } else { 1 });
                blocks[usize::from(index)] = voxel;
                chunks.push(blocks.clone());
                let hash = chunk_hash(blocks.iter().copied());
                edits.push(EditEvent { pos, version, index, voxel, hash });
            }
            Self { chunks, edits, newest: 0 }
        }

        fn state(&self, version: u32) -> ChunkState {
            ChunkState { version, hash: chunk_hash(self.chunks[version as usize].iter().copied()) }
        }

        /// Answers a want with the chunk at `version`, whole unless it was never edited; nothing where the inbox is
        /// full.
        fn answer(&self, replica: &mut Replica, version: u32) {
            let (pos, state) = (self.edits[0].pos, self.state(version));
            let mut parcel = None;
            if version > 0 {
                let mut bytes = Vec::new();
                crate::world::codec::encode(&self.chunks[version as usize], &mut bytes);
                let Some(put) = replica.shared.inbox.put(&bytes) else { return };
                parcel = Some(put);
            }
            replica.on_event(Event::ChunkState { pos, state, parcel });
        }
    }

    /// Edits heard in turn, late, twice and past gaps, jobs that finish out of order, chunks let go and wanted again,
    /// refusals, pools that run out and loose edits: after each, the walk over the listed entries visits what the walk
    /// over all of them does, and after a pump the list holds exactly those with edits.
    #[test]
    #[allow(clippy::too_many_lines, reason = "one drawn run, its events side by side")]
    fn the_listed_entries_are_visited_as_every_entry_would_be() {
        crate::clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let mut orders = Orders(7);
        let mut served: Vec<Served> = PLACES.iter().map(|&pos| Served::new(pos, &mut orders)).collect();
        // Visits from queued runs, from jobs' runs and of loose edits; chunks let go with edits; jobs run before one
        // taken earlier.
        let (mut queued, mut in_jobs, mut loose_met, mut let_go, mut overtaken) = (0, 0, 0, 0, 0);
        crate::workers::by_hand(|hand| {
            for round in 0..120 {
                for place in &mut served {
                    let pos = place.edits[0].pos;
                    replica.unwant(pos).expect("queue room");
                    replica.want(pos).expect("room");
                    place.newest = 0;
                    place.answer(&mut replica, 0);
                }
                let (mut jobs, mut spent, mut kept) = (Vec::new(), Vec::new(), Vec::new());
                for step in 0..120 {
                    while replica.shared.try_next_command().is_some() {}
                    let at = orders.below(5) as usize;
                    let place = &mut served[at];
                    let pos = place.edits[0].pos;
                    let what = format!("round {round} step {step}");
                    match orders.below(20) {
                        // A section near the newest: in turn, late, again or past a gap.
                        0..=6 => {
                            let first = (place.newest + orders.below(7)).saturating_sub(3).clamp(1, VERSIONS);
                            let last = (first + orders.below(3)).min(VERSIONS);
                            place.newest = place.newest.max(last);
                            let mut encoder = crate::protocol::EditsEncoder::new();
                            assert!(encoder.chunk_run(&place.edits[first as usize - 1..last as usize]));
                            replica.hear_datagram(&mut encoder);
                        }
                        7 => {
                            if replica.entry_of(pos).is_some() {
                                let entry = &replica.tables.entries[replica.entry_of(pos).expect("wanted")];
                                let_go += usize::from(entry.has_edits(&replica.tables.loose_edits));
                                replica.unwant(pos).expect("queue room");
                            } else {
                                replica.want(pos).expect("room");
                                place.answer(&mut replica, place.newest);
                            }
                        }
                        8 => {
                            let version = orders.below(place.newest + 1);
                            place.answer(&mut replica, version);
                        }
                        9 => {
                            let state = place.state(orders.below(place.newest + 1));
                            replica.on_event(Event::Digest { pos, state });
                        }
                        10 if orders.below(3) == 0 => {
                            replica.on_event(Event::Refused { pos, reason: crate::protocol::Refusal::TooManyFollowed });
                        }
                        11 => {
                            for node in spent.drain(..) {
                                replica.tables.edits.free.push(node);
                            }
                            give_back_loose(&mut replica, std::mem::take(&mut kept));
                            match orders.below(6) {
                                0 => spent = exhaust_edit_pool(&mut replica),
                                1 => kept = drain_loose(&mut replica, orders.below(3) as usize),
                                _ => {}
                            }
                        }
                        // Some of the jobs under way, in any order: one in eight comes out wrong.
                        12..=15 => {
                            jobs.extend(std::iter::from_fn(|| pool.take_for_test()));
                            for _ in 0..orders.below(3) {
                                if jobs.is_empty() {
                                    break;
                                }
                                let which = orders.below(u32::try_from(jobs.len()).expect("few")) as usize;
                                overtaken += usize::from(which > 0);
                                let task: Task = jobs.remove(which);
                                if let Task::Chunk(slot) = task
                                    && orders.below(8) == 0
                                {
                                    // SAFETY: the job was taken from the queue, so no worker has it.
                                    #[allow(unsafe_code, reason = "a failed job, which no worker here makes")]
                                    unsafe { replica.api.worker_side(Task::Chunk(slot)) }
                                        .finish(Outcome::Mismatch { hash: 0 });
                                    pool.finish_for_test(task);
                                } else {
                                    hand(pool, &replica.shared.inbox, task);
                                }
                            }
                        }
                        _ => {
                            replica.advance();
                            assert_eq!(replica.tables.editing.as_slice(), with_edits(&replica), "{what}: after a pump");
                        }
                    }
                    for include_loose in [false, true] {
                        let seen = walked(&replica, include_loose);
                        assert_eq!(seen, over_every_entry(&replica, include_loose), "{what}: loose {include_loose}");
                    }
                    for entry in replica.tables.entries.iter().filter(|entry| entry.resident.is_some()) {
                        queued += usize::from(entry.queued.first_version().is_some() && entry.is_current());
                        in_jobs += usize::from(entry.inflight.is_some_and(|job| job.run.first_version().is_some()));
                        loose_met += usize::from(replica.tables.loose_edits.loose(entry.loose).next().is_some());
                    }
                }
                for node in spent {
                    replica.tables.edits.free.push(node);
                }
                give_back_loose(&mut replica, kept);
                for task in jobs {
                    hand(pool, &replica.shared.inbox, task);
                }
                replica.advance();
            }
        });
        let met = [queued, in_jobs, loose_met, let_go, overtaken];
        assert!(met.iter().all(|&times| times > 100), "each state is met: {met:?}");
    }

    /// Holds `PLACES`, as the server made them, without a worker's thread.
    fn holding_places() -> (Replica, Vec<Served>) {
        crate::clock::start();
        let (mut replica, pool) = replica_and_pool(&SPEC);
        let mut orders = Orders(3);
        let served: Vec<Served> = PLACES.iter().map(|&pos| Served::new(pos, &mut orders)).collect();
        crate::workers::by_hand(|hand| {
            for place in &served {
                replica.want(place.edits[0].pos).expect("room");
                place.answer(&mut replica, 0);
                while let Some(task) = pool.take_for_test() {
                    hand(pool, &replica.shared.inbox, task);
                }
                replica.advance();
            }
        });
        for &pos in &PLACES {
            assert_eq!(replica.chunk_held(pos), ChunkHeld::Resident(0));
        }
        (replica, served)
    }

    /// An aim visits the chunks with edits, however many are held.
    #[test]
    fn a_walk_visits_the_listed_entries_only() {
        let (mut replica, served) = holding_places();
        let visits = |replica: &Replica| {
            let before = replica.walked.get();
            walked(replica, true);
            replica.walked.get() - before
        };
        assert_eq!(visits(&replica), 0);
        // No pump between them, so the edits stay waiting.
        replica.hear_edit(served[3].edits[0]);
        assert_eq!(visits(&replica), 1, "one of five held");
        replica.hear_edit(served[1].edits[0]);
        replica.hear_edit(served[1].edits[1]);
        assert_eq!(visits(&replica), 2, "each once");
        replica.unwant(PLACES[3]).expect("queue room");
        replica.advance();
        assert_eq!(visits(&replica), 1, "one let go is visited no more after a pump");
    }

    /// Listing, walking and unlisting allocate nothing, with as many listed as the replica holds chunks.
    #[test]
    fn the_list_of_entries_with_edits_allocates_nothing() {
        let (mut replica, served) = holding_places();
        let mut seen = 0;
        let before = thread_allocations();
        for place in served.iter().rev() {
            replica.hear_edit(place.edits[0]);
        }
        replica.for_each_queued_edit(true, |_| seen += 1);
        replica.unlist_edited();
        assert_eq!(thread_allocations() - before, 0);
        assert_eq!((seen, replica.tables.editing.len()), (PLACES.len(), PLACES.len()));

        // As many as the replica has entries for, each with an edit, one of them past a gap: room for all.
        let mut blocks = generated_at_origin();
        blocks[0] = Voxel::new(AIR, PLAYER_WORK).expect("dug air");
        let edit = served[0].edits[4];
        let more: Vec<ChunkPos> =
            (2..).map(|x| ChunkPos::new(x, 0, 0)).take(SPEC.resident_chunks as usize - 5).collect();
        for &pos in &more {
            replica.want(pos).expect("room");
        }
        let before = thread_allocations();
        for &pos in &more {
            replica.hear_edit(EditEvent { pos, ..edit });
        }
        assert_eq!(thread_allocations() - before, 0);
        assert_eq!(replica.tables.editing.len(), SPEC.resident_chunks as usize);
    }

    /// Guards `c2-review.md` point 2 on a real `Replica`: contiguous queued/in-flight server
    /// edits ahead of the resident slot are visited by `for_each_queued_edit` while the chunk is
    /// current, and disappear once the edit job installs them into the resident slot.
    #[test]
    #[allow(unsafe_code, reason = "unit test finishes chunk jobs directly without worker threads")]
    fn for_each_queued_edit_reports_pending_server_edits_ahead_of_resident_slot() {
        let origin = ChunkPos::new(0, 0, 0);
        let (mut replica, _) = replica_and_pool(&SPEC);
        replica.want(origin).expect("room");
        let blocks = generated_at_origin();
        let initial_hash = chunk_hash(blocks.iter().copied());
        replica.on_event(Event::ChunkState {
            pos: origin,
            state: ChunkState { version: 0, hash: initial_hash },
            parcel: None,
        });
        let index = replica.entry_of(origin).expect("wanted");
        let gen_slot = replica.tables.entries[index].inflight.expect("generate job queued").slot;
        // SAFETY: no worker thread runs in this unit test, and `gen_slot` was just dispatched.
        unsafe { replica.api.worker_side(Task::Chunk(gen_slot)) }.finish(Outcome::Ready { hash: initial_hash });
        replica.complete(gen_slot);
        assert_eq!(replica.chunk_held(origin), ChunkHeld::Resident(0));

        // No queued edits yet -> O(1) empty.
        let mut seen = Vec::new();
        replica.for_each_queued_edit(false, |v| seen.push(v));
        assert_eq!(seen, Vec::<VoxelPos>::new());

        // Deliver a contiguous authoritative server edit (version 1) while the worker has not yet
        // built it into the resident slot.
        let edit_pos = VoxelPos::new(4, 7, 4);
        let dug = Voxel::new(AIR, PLAYER_WORK).expect("dug air");
        let mut edited = blocks.clone();
        edited[edit_pos.index()] = dug;
        let hash = chunk_hash(edited.iter().copied());
        replica.hear_edit(EditEvent {
            pos: origin,
            version: 1,
            index: u16::try_from(edit_pos.index()).expect("index"),
            voxel: dug,
            hash,
        });

        assert_eq!(replica.collision(edit_pos), Collision::Voxel(dug), "chunk is current with queued edit");
        assert_eq!(replica.chunk_held(origin), ChunkHeld::Resident(0), "resident slot is still v0");

        seen.clear();
        replica.for_each_queued_edit(false, |v| seen.push(v));
        assert_eq!(seen, vec![edit_pos], "pending server edit is reported before resident marks catch up");

        // Once the edit job completes, resident catches up to v1 and nothing remains pending.
        let edit_slot = replica.tables.entries[index].inflight.expect("edit job queued").slot;
        // SAFETY: no worker thread runs in this unit test, and `edit_slot` was just dispatched.
        unsafe { replica.api.worker_side(Task::Chunk(edit_slot)) }.finish(Outcome::Ready { hash });
        replica.complete(edit_slot);
        assert_eq!(replica.chunk_held(origin), ChunkHeld::Resident(1));
        seen.clear();
        replica.for_each_queued_edit(false, |v| seen.push(v));
        assert_eq!(seen, Vec::<VoxelPos>::new(), "caught-up chunk reports no pending edits");
    }
}
