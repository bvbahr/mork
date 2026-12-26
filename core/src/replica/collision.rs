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
    /// `include_loose` is true, for aiming). Returns in O(1) when no edits are queued.
    pub fn for_each_queued_edit(&self, include_loose: bool, mut visit: impl FnMut(VoxelPos)) {
        if self.ending {
            return;
        }
        let runs_empty = self.tables.edits.free.len() == super::queue::POOLED_EDITS;
        let loose_empty = !include_loose || self.tables.loose_edits.free.len() == super::queue::LOOSE_EDITS;
        if runs_empty && loose_empty {
            return;
        }
        for entry in self.tables.entries.iter() {
            let Some(held) = entry.resident else { continue };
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replica::Event;
    use crate::replica::tests::{SPEC, generated_at_origin, replica_and_pool};
    use crate::session::{Outcome, Task};
    use crate::world::block::AIR;
    use crate::world::codec::chunk_hash;
    use crate::world::store::{ChunkState, EditEvent};
    use crate::world::voxel::{PLAYER_WORK, Voxel};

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
