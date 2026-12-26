//! What the server and the client both hold to about cracks in damaged blocks (slice/bashing, section 6):
//! how many a player is shown, and which of two is the nearer. The server picks the nearest and a client's
//! full table gives up the farthest, so both rank by one measure.
//!
//! The server never says that a crack is gone, so a client keeps one only while it is told of it again.

use crate::protocol::CrackWord;
use crate::world::{ChunkPos, VoxelPos};

/// The most cracked blocks a player is shown.
pub const CRACKS_SHOWN: usize = 64;
/// The server ticks a client keeps a crack it has heard no more of: well past the longest the server
/// lets one wait, so that a few lost datagrams do not make it flicker.
pub const CRACK_TICKS: u64 = 120;

/// What ranks the block at `at` for a player standing in the voxel `from`, the nearer the smaller: the
/// square of the distance in voxels, and the position between two as far off.
pub fn nearness(from: VoxelPos, at: VoxelPos) -> (u64, [i32; 3]) {
    let square = |a: i32, b: i32| u64::from(a.abs_diff(b)).saturating_pow(2);
    let apart = square(from.x, at.x).saturating_add(square(from.y, at.y)).saturating_add(square(from.z, at.z));
    (apart, [at.x, at.y, at.z])
}

/// A cracked block as a client knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crack {
    pub at: VoxelPos,
    pub stage: u8,
    /// The server tick it was last told of as of.
    pub tick: u64,
}

/// A crack held, and the version of its chunk at which the server told of it.
#[derive(Clone, Copy)]
struct Held {
    crack: Crack,
    version: u32,
}

/// The cracks a client has been told of, the first `len` places taken, in no order.
pub struct CrackTable {
    cracks: [Held; CRACKS_SHOWN],
    len: usize,
}

impl Default for CrackTable {
    fn default() -> Self {
        Self::new()
    }
}

impl CrackTable {
    pub const fn new() -> Self {
        let none = Held { crack: Crack { at: VoxelPos { x: 0, y: 0, z: 0 }, stage: 0, tick: 0 }, version: 0 };
        Self { cracks: [none; CRACKS_SHOWN], len: 0 }
    }

    pub fn iter(&self) -> impl Iterator<Item = Crack> + '_ {
        self.cracks[..self.len].iter().map(|held| held.crack)
    }

    /// Takes `word`, said as of `tick`, for a player in the voxel `from`. One older than what is held of
    /// its block says nothing. Into a full table it goes in the place of the farthest, unless it is the
    /// farthest itself.
    pub fn take(&mut self, word: CrackWord, tick: u64, from: VoxelPos) {
        let CrackWord { at, stage, version } = word;
        let new = Held { crack: Crack { at, stage, tick }, version };
        if let Some(held) = self.cracks[..self.len].iter_mut().find(|held| held.crack.at == at) {
            if held.crack.tick <= tick {
                *held = new;
            }
        } else if self.len < CRACKS_SHOWN {
            self.cracks[self.len] = new;
            self.len += 1;
        } else {
            let farthest = self.cracks.iter_mut().max_by_key(|held| nearness(from, held.crack.at));
            let farthest = farthest.expect("a full table is not empty");
            if nearness(from, at) < nearness(from, farthest.crack.at) {
                *farthest = new;
            }
        }
    }

    /// Takes the edit of the block at `at` that made its chunk's version `version`: it drops the crack of
    /// the block, unless that was told at this version or a later one, and so of what the edit made. Such
    /// an edit was heard before and is said again.
    pub fn drop_edited(&mut self, at: VoxelPos, version: u32) {
        self.keep(|held| held.crack.at != at || held.version >= version);
    }

    /// Drops the cracks of the blocks of `chunk`.
    pub(crate) fn drop_chunk(&mut self, chunk: ChunkPos) {
        self.keep(|held| held.crack.at.chunk() != chunk);
    }

    /// Drops what has gone unheard for `CRACK_TICKS` by the server tick `now`.
    pub fn expire(&mut self, now: u64) {
        self.keep(|held| now.saturating_sub(held.crack.tick) < CRACK_TICKS);
    }

    fn keep(&mut self, wanted: impl Fn(&Held) -> bool) {
        let mut at = 0;
        while at < self.len {
            if wanted(&self.cracks[at]) {
                at += 1;
            } else {
                self.len -= 1;
                self.cracks[at] = self.cracks[self.len];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: VoxelPos = VoxelPos { x: 0, y: 0, z: 0 };

    fn word(x: i32, stage: u8) -> CrackWord {
        CrackWord { at: VoxelPos { x, y: 0, z: 0 }, stage, version: 0 }
    }

    fn stage(table: &CrackTable, x: i32) -> Option<u8> {
        table.iter().find(|crack| crack.at.x == x).map(|crack| crack.stage)
    }

    #[test]
    fn a_crack_unheard_for_120_ticks_is_gone_and_not_at_119() {
        let mut table = CrackTable::new();
        table.take(word(1, 1), 1000, HOME);
        table.take(word(2, 1), 1001, HOME);
        table.expire(1119);
        assert_eq!((stage(&table, 1), stage(&table, 2)), (Some(1), Some(1)), "119 ticks on");
        table.expire(1120);
        assert_eq!((stage(&table, 1), stage(&table, 2)), (None, Some(1)), "120 ticks on");
    }

    #[test]
    fn an_older_word_than_the_one_held_says_nothing() {
        let mut table = CrackTable::new();
        table.take(word(1, 2), 10, HOME);
        table.take(word(1, 1), 9, HOME);
        assert_eq!(stage(&table, 1), Some(2));
        table.take(word(1, 3), 10, HOME);
        assert_eq!(stage(&table, 1), Some(3), "one of the same tick is not older");
    }

    #[test]
    fn a_full_table_gives_up_its_farthest_for_a_nearer_one() {
        let mut table = CrackTable::new();
        for x in 1..=64 {
            table.take(word(x * 2, 1), 1, HOME);
        }
        table.take(word(200, 1), 2, HOME);
        assert_eq!((table.iter().count(), stage(&table, 200)), (64, None), "the farthest is the new one");
        table.take(word(3, 1), 2, HOME);
        assert_eq!((table.iter().count(), stage(&table, 3), stage(&table, 128)), (64, Some(1), None));
        // As far off as the farthest held: the position says which stays.
        table.take(word(-126, 1), 2, HOME);
        assert_eq!((stage(&table, -126), stage(&table, 126)), (Some(1), None));
    }
}
