//! The builds the player has sent and the server has not yet settled: what the client made of each
//! when it was judged, and where each stands. The table is the predictor's, beside its replay ring;
//! the replica is never written. An entry that writes the view lays its block over what the replica
//! holds, in the replay's collision, in the judge's reads and in the aim (`view`).
//!
//! The entries are kept sorted by chunk and then by sequence number, so that a query for a voxel
//! looks only at the entries of its chunk, and entries at one voxel apply in the order they were sent.
//! The table is as large as the content says (`world.predicted_builds`), at most `MAX_PREDICTED_BUILDS`:
//! it allocates nothing, and a build sent with the table full is not tracked.

use crate::build::{Build, Denied};
use crate::content::MAX_PREDICTED_BUILDS;
use crate::replica::ChunkHeld;
use crate::world::block::{AIR, MorkBlockId};
use crate::world::{ChunkPos, VoxelPos};

/// The table's room in entries.
const TABLE: usize = MAX_PREDICTED_BUILDS as usize;

/// Why a build was sent without the client's guess of what the server will make of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The server's pose was shown, so no replay judged the build where the server will.
    Fallback,
    /// The judge read a voxel the client cannot vouch for: judging it would say it is not held.
    Unready,
    /// A place, while the newest frame held as many actors as a frame can, so that it may have
    /// left one out.
    FullFrame,
    /// A place whose voxel lies where another actor may have moved to since the frame it was seen in.
    Crowded,
}

/// What the client's judge made of a build, which is the server's rules (`build::judge`) run on what the
/// client knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgement {
    /// The block lands.
    Landed,
    /// The build changes nothing, for the reason.
    Denied(Denied),
    /// Not guessed, for the cause.
    Unjudged(Cause),
}

/// Where a build stands with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// In the replay ring, not yet applied by the server: judged afresh in every replay.
    Pending,
    /// Retired from the ring by the server's word on the inputs it applied, its outcome not yet heard.
    Applied,
    /// The server said it landed, making the chunk's version `version`.
    Landed { version: u32 },
}

/// A build sent and not yet settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub seq: u32,
    pub build: Build,
    /// `None` until the replay has judged it, which a build the server's pose was shown for never is.
    pub judgement: Option<Judgement>,
    pub state: State,
    writes: bool,
}

impl Entry {
    /// Whether the entry's block is laid over the replica now.
    pub const fn writes(&self) -> bool {
        self.writes
    }

    /// The block a build that landed leaves where it was aimed.
    fn block(&self) -> MorkBlockId {
        match self.build {
            Build::Break { .. } => AIR,
            Build::Place { block, .. } => block,
        }
    }

    fn chunk(&self) -> ChunkPos {
        self.build.at().chunk()
    }
}

/// Pending entries' last judgements, saved before a replay starts so an aborted replay (`Why::Missing`)
/// can restore them and keep their blocks drawn while the walk falls back to the server's pose.
pub(super) struct SavedPending {
    judgements: [Option<Judgement>; TABLE],
}

/// The table of entries.
pub struct Builds {
    entries: [Option<Entry>; TABLE],
    len: usize,
    capacity: usize,
}

impl Builds {
    pub const fn new() -> Self {
        Self { entries: [None; TABLE], len: 0, capacity: 0 }
    }

    /// A world is held, and tracks at most `capacity` builds; nothing is kept of the last.
    pub fn open(&mut self, capacity: usize) {
        assert!(capacity <= TABLE, "the content check holds the table's ceiling");
        self.close();
        self.capacity = capacity;
    }

    /// The world is gone, and with it every entry and the room for one.
    pub fn close(&mut self) {
        self.entries = [None; TABLE];
        self.len = 0;
        self.capacity = 0;
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The entries, in table order.
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries[..self.len].iter().flatten()
    }

    /// The entry at `at`, which is below `len`.
    fn entry(&self, at: usize) -> &Entry {
        self.entries[at].as_ref().expect("an entry below the table's length")
    }

    fn entry_mut(&mut self, at: usize) -> &mut Entry {
        self.entries[at].as_mut().expect("an entry below the table's length")
    }

    fn position(&self, seq: u32) -> Option<usize> {
        (0..self.len).find(|&at| self.entry(at).seq == seq)
    }

    /// Makes an entry for the build of `seq`, pending; `false` for a table with no room.
    pub fn insert(&mut self, seq: u32, build: Build, judgement: Option<Judgement>) -> bool {
        if self.len >= self.capacity {
            return false;
        }
        let entry = Entry { seq, build, judgement, state: State::Pending, writes: false };
        let key = (build.at().chunk(), seq);
        let at = self.entries[..self.len].partition_point(|held| {
            let held = held.as_ref().expect("an entry below the table's length");
            (held.chunk(), held.seq) < key
        });
        self.entries.copy_within(at..self.len, at + 1);
        self.entries[at] = Some(entry);
        self.len += 1;
        true
    }

    /// The entry of `seq`.
    pub fn get(&self, seq: u32) -> Option<Entry> {
        self.position(seq).map(|at| *self.entry(at))
    }

    /// The block the newest entry that writes at `at` leaves there, if one does and is not already
    /// covered by the replica's contiguous `heard_version` for that chunk.
    pub fn written(&self, at: VoxelPos, heard_version: impl FnOnce() -> Option<u32>) -> Option<MorkBlockId> {
        if self.len == 0 {
            return None;
        }
        let chunk = at.chunk();
        let chunk_of = |held: &Option<Entry>| held.as_ref().expect("an entry below the table's length").chunk();
        let entries = &self.entries[..self.len];
        let first = entries.partition_point(|held| chunk_of(held) < chunk);
        if first == self.len || chunk_of(&entries[first]) != chunk {
            return None;
        }
        let rest = &entries[first..];
        let end = rest.partition_point(|held| chunk_of(held) == chunk);
        let entry = rest[..end].iter().flatten().rev().find(|entry| entry.writes && entry.build.at() == at)?;
        if let State::Landed { version } = entry.state
            && heard_version().is_some_and(|heard| version <= heard)
        {
            return None;
        }
        Some(entry.block())
    }

    /// A replay is about to run: untaken pending entries (`seq >= from`) write nothing until the
    /// replay has taken them, each in its own step. Returns every pending entry's judgement before
    /// the replay so `restore_pending` can put them back if the replay gives up over a gap.
    pub(super) fn start_replay(&mut self, from: Option<u32>) -> SavedPending {
        let mut judgements = [None; TABLE];
        for (at, saved) in judgements.iter_mut().enumerate().take(self.len) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                *saved = entry.judgement;
                if from.is_some_and(|seq| entry.seq >= seq) {
                    entry.writes = false;
                }
            }
        }
        SavedPending { judgements }
    }

    /// A replay finished without reaching the remaining untaken pending entries (`seq >= from`):
    /// restore `writes` from their last judgement so an overdue landed build stays visible.
    pub(super) fn restore_untaken(&mut self, from: Option<u32>) {
        let Some(from) = from else { return };
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending && entry.seq >= from {
                entry.writes = entry.judgement == Some(Judgement::Landed);
            }
        }
    }

    /// A replay gave up over a gap (`Why::Missing`): every pending entry keeps the judgement it had
    /// before that replay and stays writing if that judgement was landed.
    pub(super) fn restore_pending(&mut self, saved: &SavedPending) {
        for (at, &judgement) in saved.judgements.iter().enumerate().take(self.len) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                entry.judgement = judgement;
                entry.writes = judgement == Some(Judgement::Landed);
            }
        }
    }

    /// The replay judged the pending build of `seq`.
    pub fn judge(&mut self, seq: u32, judgement: Judgement) {
        if let Some(at) = self.position(seq) {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending {
                (entry.judgement, entry.writes) = (Some(judgement), judgement == Judgement::Landed);
            }
        }
    }

    /// The server has applied every input through `applied_seq`: the entries of those are no longer
    /// pending. One no replay ever took was never judged, and says so.
    pub fn retire(&mut self, applied_seq: u32) {
        for at in 0..self.len {
            let entry = self.entry_mut(at);
            if entry.state == State::Pending && entry.seq <= applied_seq {
                let judgement = *entry.judgement.get_or_insert(Judgement::Unjudged(Cause::Fallback));
                (entry.state, entry.writes) = (State::Applied, judgement == Judgement::Landed);
            }
        }
    }

    /// The server said the build of `seq` landed, making its chunk's version `version`; whether there is
    /// an entry for it. The entry writes from now on, whatever the client judged.
    pub fn land(&mut self, seq: u32, version: u32) -> bool {
        let Some(at) = self.position(seq) else { return false };
        let entry = self.entry_mut(at);
        entry.judgement.get_or_insert(Judgement::Unjudged(Cause::Fallback));
        (entry.state, entry.writes) = (State::Landed { version }, true);
        true
    }

    /// Keeps the entries `keep` says, in their order.
    fn retain(&mut self, mut keep: impl FnMut(&Entry) -> bool) {
        let mut kept = 0;
        for at in 0..self.len {
            let entry = *self.entry(at);
            if keep(&entry) {
                self.entries[kept] = Some(entry);
                kept += 1;
            }
        }
        self.entries[kept..self.len].fill(None);
        self.len = kept;
    }

    /// Lets go of the entries whose chunk the replica no longer tracks, and of the landed ones whose
    /// version it holds resident now.
    pub fn leave(&mut self, mut held: impl FnMut(ChunkPos) -> ChunkHeld) {
        self.retain(|entry| match (held(entry.chunk()), entry.state) {
            (ChunkHeld::Absent, _) => false,
            (ChunkHeld::Resident(resident), State::Landed { version }) => resident < version,
            (ChunkHeld::Loading | ChunkHeld::Resident(_), _) => true,
        });
    }

    /// Lets go of every entry belonging to `chunk`.
    pub fn leave_chunk(&mut self, chunk: ChunkPos) {
        self.retain(|entry| entry.chunk() != chunk);
    }

    /// The player was put somewhere else: what was sent was of the place left, so the pending entries go.
    pub fn drop_pending(&mut self) {
        self.retain(|entry| entry.state != State::Pending);
    }
}

impl Default for Builds {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Look;
    use crate::content::tests_support::test_block;

    fn look() -> Look {
        Look::new([0, 0, 1]).expect("a look")
    }

    /// A break of the voxel `at`.
    fn breaking(at: [i32; 3]) -> Build {
        Build::Break { at: VoxelPos::new(at[0], at[1], at[2]), look: look() }
    }

    /// A placing of stone at the voxel `at`.
    fn placing(at: [i32; 3]) -> Build {
        Build::Place { at: VoxelPos::new(at[0], at[1], at[2]), block: test_block("stone"), look: look() }
    }

    /// Voxels in the chunk `x` chunks along, `y` and `z` zero: a chunk is 16 voxels across.
    fn in_chunk(x: i32, voxel: i32) -> [i32; 3] {
        [16 * x + voxel, 0, 0]
    }

    fn table(capacity: usize) -> Builds {
        let mut table = Builds::new();
        table.open(capacity);
        table
    }

    /// The table with the entry of `seq` judged as `judgement`, as a replay does.
    fn judged(table: &mut Builds, seq: u32, judgement: Judgement) {
        table.judge(seq, judgement);
    }

    fn order(table: &Builds) -> Vec<u32> {
        table.iter().map(|entry| entry.seq).collect()
    }

    #[test]
    fn the_entries_are_kept_by_chunk_and_then_by_sequence_whatever_order_they_come_in() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(1, 0)), None));
        assert!(table.insert(2, breaking(in_chunk(0, 0)), None));
        assert!(table.insert(3, placing(in_chunk(1, 1)), None));
        assert!(table.insert(4, placing(in_chunk(0, 1)), None));
        assert_eq!(order(&table), [2, 4, 1, 3], "the chunk before, then the sequence");
        assert_eq!(table.len(), 4);
        assert_eq!(table.get(3).map(|entry| entry.seq), Some(3));
        assert_eq!(table.get(9), None);
    }

    #[test]
    fn a_voxel_reads_the_newest_entry_that_writes_at_it_and_no_entry_of_another_chunk() {
        let mut table = table(8);
        let voxel = |at: [i32; 3]| VoxelPos::new(at[0], at[1], at[2]);
        for (seq, build) in [(1, breaking(in_chunk(0, 5))), (2, placing(in_chunk(0, 5))), (3, placing(in_chunk(1, 5)))]
        {
            assert!(table.insert(seq, build, None));
        }
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            None,
            "nothing writes before a judgement says it lands"
        );
        judged(&mut table, 1, Judgement::Landed);
        assert_eq!(table.written(voxel(in_chunk(0, 5)), || None), Some(AIR), "a break leaves air");
        judged(&mut table, 2, Judgement::Landed);
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            Some(test_block("stone")),
            "the newer applies over the older"
        );
        judged(&mut table, 3, Judgement::Denied(Denied::Taken));
        assert_eq!(table.written(voxel(in_chunk(1, 5)), || None), None, "a denied build writes nothing");
        assert_eq!(table.written(voxel(in_chunk(0, 6)), || None), None, "another voxel of the chunk");
        assert_eq!(table.written(voxel(in_chunk(2, 5)), || None), None, "a chunk with no entry");
        judged(&mut table, 2, Judgement::Denied(Denied::Floating));
        assert_eq!(
            table.written(voxel(in_chunk(0, 5)), || None),
            Some(AIR),
            "the older is what is left when the newer is denied"
        );
    }

    #[test]
    fn a_landed_entry_yields_to_a_heard_version_at_or_past_it_without_falling_back_to_older_entries() {
        let mut table = table(8);
        let at = VoxelPos::new(5, 0, 0);
        assert!(table.insert(1, placing(in_chunk(0, 5)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 5)), Some(Judgement::Landed)));
        table.retire(1);
        assert!(table.land(2, 11));
        assert_eq!(table.written(at, || Some(10)), Some(AIR), "heard behind V: landed entry still writes");
        assert_eq!(
            table.written(at, || Some(11)),
            None,
            "heard at V: yields without falling back to older Applied seq 1"
        );
        assert_eq!(
            table.written(at, || Some(12)),
            None,
            "heard past V: yields without falling back to older Applied seq 1"
        );
        // A newer writing pending entry after seq 2 still applies over the heard version.
        assert!(table.insert(3, placing(in_chunk(0, 5)), None));
        judged(&mut table, 3, Judgement::Landed);
        assert_eq!(table.written(at, || Some(12)), Some(test_block("stone")));
    }

    #[test]
    fn a_table_with_no_room_takes_no_entry_and_a_capacity_of_none_takes_none() {
        let mut full = table(2);
        assert!(full.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(full.insert(2, breaking(in_chunk(0, 1)), None));
        assert!(!full.insert(3, breaking(in_chunk(0, 2)), None), "no room");
        assert_eq!(order(&full), [1, 2]);
        let mut none = table(0);
        assert!(!none.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(none.is_empty());
    }

    #[test]
    fn opening_the_table_forgets_the_last_world_and_closing_it_takes_the_room_away() {
        let mut table = table(4);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), None));
        table.open(2);
        assert!(table.is_empty(), "nothing of the last world");
        assert!(table.insert(1, breaking(in_chunk(0, 0)), None));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), None));
        assert!(!table.insert(3, breaking(in_chunk(0, 2)), None), "the new capacity");
        table.close();
        assert!(table.is_empty());
        assert!(!table.insert(1, breaking(in_chunk(0, 0)), None), "no world, no room");
    }

    #[test]
    fn a_pending_entry_writes_only_in_the_replay_that_took_it_and_the_others_from_the_base() {
        let mut table = table(8);
        for seq in 1_u32..=3 {
            assert!(table.insert(seq, breaking(in_chunk(0, seq.cast_signed())), None));
            judged(&mut table, seq, Judgement::Landed);
        }
        table.retire(1);
        table.land(2, 7);
        assert_eq!(
            table.iter().map(|entry| (entry.state, entry.writes())).collect::<Vec<_>>(),
            [(State::Applied, true), (State::Landed { version: 7 }, true), (State::Pending, true)]
        );
        let _ = table.start_replay(Some(1));
        assert_eq!(
            table.iter().map(Entry::writes).collect::<Vec<_>>(),
            [true, true, false],
            "applied and landed entries are in the server's world at the base, the pending one is not yet"
        );
        table.restore_untaken(Some(3));
        assert_eq!(
            table.iter().map(Entry::writes).collect::<Vec<_>>(),
            [true, true, true],
            "an untaken landed pending entry writes again once the replay ends"
        );
        let saved = table.start_replay(Some(3));
        judged(&mut table, 3, Judgement::Denied(Denied::OutOfReach));
        table.restore_pending(&saved);
        assert_eq!(table.get(3).map(|entry| (entry.judgement, entry.writes())), Some((Some(Judgement::Landed), true)));
    }

    #[test]
    fn the_server_applying_an_input_retires_its_entry_and_an_unjudged_one_is_said_to_be_for_want_of_a_replay() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), Some(Judgement::Denied(Denied::Empty))));
        assert!(table.insert(3, breaking(in_chunk(0, 2)), None));
        assert!(table.insert(4, breaking(in_chunk(0, 3)), None));
        table.retire(3);
        let states: Vec<_> = table.iter().map(|entry| (entry.seq, entry.state)).collect();
        assert_eq!(
            states,
            [(1, State::Applied), (2, State::Applied), (3, State::Applied), (4, State::Pending)],
            "through the sequence the server applied"
        );
        assert_eq!(table.get(1).and_then(|entry| entry.judgement), Some(Judgement::Landed), "a judgement is kept");
        assert_eq!(table.get(2).and_then(|entry| entry.judgement), Some(Judgement::Denied(Denied::Empty)));
        assert_eq!(
            table.get(3).and_then(|entry| entry.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "never judged, applied before any replay took it"
        );
        assert_eq!(table.get(4).and_then(|entry| entry.judgement), None, "still waiting for its turn");
        assert_eq!(table.iter().map(Entry::writes).collect::<Vec<_>>(), [true, false, false, false]);
    }

    #[test]
    fn a_landed_word_is_the_servers_and_writes_whatever_the_client_judged() {
        let mut table = table(8);
        assert!(table.insert(1, placing(in_chunk(0, 0)), Some(Judgement::Denied(Denied::Floating))));
        assert!(table.insert(2, placing(in_chunk(0, 1)), Some(Judgement::Unjudged(Cause::Crowded))));
        assert!(table.insert(3, placing(in_chunk(0, 2)), None));
        assert!(table.land(1, 5));
        assert!(table.land(2, 6));
        assert!(table.land(3, 7));
        assert!(!table.land(9, 6), "no entry of that build");
        let landed: Vec<_> = table.iter().map(|entry| (entry.state, entry.writes())).collect();
        assert_eq!(
            landed,
            [
                (State::Landed { version: 5 }, true),
                (State::Landed { version: 6 }, true),
                (State::Landed { version: 7 }, true)
            ]
        );
        assert_eq!(
            table.written(VoxelPos::new(1, 0, 0), || None),
            Some(test_block("stone")),
            "the block the build places, as the server's word has it"
        );
        assert_eq!(
            table.get(1).and_then(|entry| entry.judgement),
            Some(Judgement::Denied(Denied::Floating)),
            "what the client judged stays, for what the outcome says of it"
        );
        assert_eq!(
            table.get(3).and_then(|entry| entry.judgement),
            Some(Judgement::Unjudged(Cause::Fallback)),
            "a build that landed before any replay reached it is marked unjudged for want of a replay"
        );
    }

    #[test]
    fn an_entry_leaves_with_its_chunk_and_a_landed_one_when_the_replica_holds_its_version() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(1, 0)), Some(Judgement::Landed)));
        assert!(table.insert(3, breaking(in_chunk(2, 0)), Some(Judgement::Landed)));
        assert!(table.insert(4, breaking(in_chunk(3, 0)), None));
        table.retire(2);
        table.land(2, 5);
        table.land(3, 5);
        let at = |x: i32| ChunkPos::new(x, 0, 0);
        // Every chunk is resident at 4, except chunk 2 (at 5), chunk 3 (gone) and chunk 4 (loading).
        assert!(table.insert(5, breaking(in_chunk(4, 0)), Some(Judgement::Unjudged(Cause::Unready))));
        table.leave(|chunk| match chunk.x {
            2 => ChunkHeld::Resident(5),
            3 => ChunkHeld::Absent,
            4 => ChunkHeld::Loading,
            _ => ChunkHeld::Resident(4),
        });
        assert_eq!(
            order(&table),
            [1, 2, 5],
            "a landed entry goes when its version is held, a pending one when its chunk goes, and a loading chunk keeps its entry"
        );
        table.leave(|chunk| if chunk == at(1) { ChunkHeld::Absent } else { ChunkHeld::Resident(9) });
        assert_eq!(order(&table), [1, 5], "chunk 1 is gone; pending and applied entries wait for their outcome");
    }

    #[test]
    fn the_player_put_elsewhere_loses_what_was_pending_and_keeps_what_the_server_has_applied() {
        let mut table = table(8);
        assert!(table.insert(1, breaking(in_chunk(0, 0)), Some(Judgement::Landed)));
        assert!(table.insert(2, breaking(in_chunk(0, 1)), Some(Judgement::Landed)));
        assert!(table.insert(3, breaking(in_chunk(0, 2)), Some(Judgement::Landed)));
        table.retire(1);
        table.land(2, 3);
        table.drop_pending();
        assert_eq!(order(&table), [1, 2]);
    }
}
