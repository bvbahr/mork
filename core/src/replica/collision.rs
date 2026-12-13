//! What a client may read of the world to predict its own player's steps. The server judges a step by
//! the chunks it holds as the edits make them, so a prediction reads what the client has made of the
//! same, and only where it is sure the client has it: a chunk that is behind the server's word on it,
//! or whose repair is not done, answers nothing, and the prediction gives way to the server's own
//! pose, never to invented ground.

use super::{Entry, Replica};
use crate::world::VoxelPos;
use crate::world::block::MorkBlockId;
use crate::world::store::ChunkState;

/// What the replica can say of one voxel for a prediction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    /// The block there, as the server's edits heard so far make it.
    Block(MorkBlockId),
    /// Outside the world, which stops an actor as the server's residency does.
    Outside,
    /// In the world, but not known to be what the server judges by: not held, behind, or in repair.
    Unready,
}

impl Entry {
    /// Whether the chunk held is, with the edits that are in flight or queued behind it, exactly the
    /// state the server last told: a verified chunk, then edits that follow it one version at a time,
    /// ending on the version and the hash of the server's word. A gap, a chunk that needs fetching
    /// whole, a fetched one not yet installed and a job that is not an edit all say it is not, unless
    /// what they bring is what is held: a chunk sent again as it stands (a want made twice) is replaced
    /// with itself, and what is held is read until it is. `head` would call a chunk ready that only
    /// waits for a whole chunk to be installed, and `asked_full` is cleared by the reply that is yet to
    /// be built, so neither says.
    pub(super) fn is_current(&self) -> bool {
        let (Some(server), Some(held)) = (self.server, self.resident) else { return false };
        if self.needs_full || self.refused.is_some() || self.parcel.is_some_and(|(_, sent)| sent != held.state) {
            return false;
        }
        let mut tip = held.state;
        let follows = |tip: ChunkState, next: ChunkState| next.version == tip.version.wrapping_add(1);
        if let Some(job) = self.inflight {
            match job.edit {
                None if job.target == tip => {}
                Some(_) if follows(tip, job.target) => tip = job.target,
                _ => return false,
            }
        }
        for queued in &self.queued.edits[..self.queued.len] {
            let Some(queued) = queued else { return false };
            let next = ChunkState { version: queued.edit.version, hash: queued.edit.hash };
            if !follows(tip, next) {
                return false;
            }
            tip = next;
        }
        tip == server
    }
}

impl Replica {
    /// The block a prediction reads at `at`: what the chunk held and the edits heard of it make, where
    /// that is the server's own word (`Entry::is_current`), the world's edge where there is no world,
    /// and `Unready` for anything else, which the prediction treats as a reason to show the server's
    /// pose, not as ground.
    pub fn collision(&self, at: VoxelPos) -> Collision {
        if self.ending {
            return Collision::Unready;
        }
        let chunk = at.chunk();
        if !chunk.in_world() {
            return Collision::Outside;
        }
        let Some(entry) = self.entry_of(chunk).map(|index| &self.tables.entries[index]) else {
            return Collision::Unready;
        };
        let Some(held) = entry.resident.filter(|_| entry.is_current()) else { return Collision::Unready };
        self.heard(at)
            .or_else(|| self.api.chunk_block(held.slot, at.index()))
            .map_or(Collision::Unready, Collision::Block)
    }
}
