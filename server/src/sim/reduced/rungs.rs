//! The ladders of a chunk, noted when its ground is built. A step asks voxel by voxel whether it
//! stands at one, and the voxels of a house that nothing has edited are kept nowhere: the store
//! works each out from the house's plan, and finds none while the map's square is not there.

use mork_core::world::block::{AIR, Facing, MorkBlockTable};
use mork_core::world::chunk::Blocks;
use mork_core::world::coords::AREA;

/// The most upright runs of ladder that are noted of a chunk. The shipped houses have two at most.
const RUNS: usize = 8;

/// Ladder voxels of one facing, one above the other in a voxel column of a chunk.
#[derive(Clone, Copy, Debug)]
struct Run {
    column: u8,
    low: u8,
    high: u8,
    facing: Facing,
}

/// The runs of a chunk that has no more than [`RUNS`].
#[derive(Debug)]
pub(super) struct Runs([Option<Run>; RUNS]);

impl Runs {
    /// The facing of the ladder at `index` of the chunk's blocks, if one is there.
    pub(super) fn facing(&self, index: usize) -> Option<Facing> {
        let (column, y) = place(index);
        self.0.iter().flatten().find(|run| run.column == column && (run.low..=run.high).contains(&y)).map(|r| r.facing)
    }
}

/// The voxel column and the layer of the voxel at `index` of a chunk's blocks.
#[allow(clippy::cast_possible_truncation, reason = "a chunk is a handful of voxels")]
fn place(index: usize) -> (u8, u8) {
    ((index % AREA) as u8, (index / AREA) as u8)
}

/// What a cached chunk knows of its ladders.
#[derive(Debug)]
pub(super) enum Rungs {
    Noted(Runs),
    /// More runs than are noted: each voxel is asked of the store.
    Many,
}

impl Rungs {
    /// Those of a chunk with nothing built in it.
    pub(super) const NONE: Self = Self::Noted(Runs([None; RUNS]));

    pub(super) fn of(blocks: &Blocks, table: &MorkBlockTable) -> Self {
        let mut runs = [None::<Run>; RUNS];
        // The blocks go up layer by layer, so a run grows at its upper end.
        for (index, voxel) in blocks.iter().enumerate() {
            if voxel.block() == AIR {
                continue;
            }
            let Some(facing) = table.ladder(voxel.block()) else {
                continue;
            };
            let (column, y) = place(index);
            let below =
                runs.iter_mut().flatten().find(|run| run.column == column && run.facing == facing && run.high + 1 == y);
            if let Some(run) = below {
                run.high = y;
            } else if let Some(free) = runs.iter_mut().find(|run| run.is_none()) {
                *free = Some(Run { column, low: y, high: y, facing });
            } else {
                return Self::Many;
            }
        }
        Self::Noted(Runs(runs))
    }
}

#[cfg(test)]
mod tests {
    use mork_core::world::block::Facing;
    use mork_core::world::chunk::{Blocks, air};

    use super::{AREA, RUNS, Rungs};
    use crate::block::test_shared;

    fn ladder(turns: usize) -> mork_core::world::block::MorkBlockId {
        test_shared().blocks().facing_id("mork.test:ladder", turns).expect("the test pack has a ladder")
    }

    /// Whether `rungs` answers every voxel of `blocks` as its block does.
    fn answers(rungs: &Rungs, blocks: &Blocks) -> bool {
        let table = test_shared().table();
        let Rungs::Noted(noted) = rungs else { return false };
        blocks.iter().enumerate().all(|(i, voxel)| noted.facing(i) == table.ladder(voxel.block()))
    }

    fn set(blocks: &mut Blocks, column: usize, layer: usize, turns: usize) {
        blocks[layer * AREA + column] = mork_core::world::voxel::Voxel::bare(ladder(turns)).expect("a ladder");
    }

    #[test]
    fn as_many_runs_as_are_noted_answer_each_voxel_and_one_more_is_many() {
        let table = test_shared().table();
        let mut blocks = air();
        // A tall run, two of one column that do not meet, and two facings one above the other.
        for layer in 0..5 {
            set(&mut blocks, 0, layer, 0);
        }
        set(&mut blocks, 1, 0, 0);
        set(&mut blocks, 1, 2, 0);
        set(&mut blocks, 2, 0, 0);
        set(&mut blocks, 2, 1, 1);
        // With these, as many as are noted.
        for column in 3..RUNS - 2 {
            set(&mut blocks, column, 7, 2);
        }
        let rungs = Rungs::of(&blocks, &table);
        assert!(answers(&rungs, &blocks), "{rungs:?}");
        set(&mut blocks, 40, 9, 3);
        assert!(matches!(Rungs::of(&blocks, &table), Rungs::Many));
        assert_eq!(table.ladder(ladder(1)), Some(Facing::of_turns(1).expect("a facing")));
    }
}
