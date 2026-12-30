//! Steps one after another that share their gathering. Most steps of a way read the cells the step before read, and
//! gathering them again costs more than the step's sweeps.

use super::cells::Cells;
use super::step::{Gathering, gather};
use super::{Aabb, CELL, Ground, Reach, Replay};
use crate::movement::{ActorState, Ladders, MoveInput};
use crate::world::ChunkPos;

/// Cells lent to steps that follow one another on ground that stays as it is. A step whose bounds lie in what is
/// held reads it there, and ends on the same bits as one that gathered for itself.
///
/// The borrow keeps anything else from gathering into the cells. It does not borrow the ground: the caller drops this
/// before a block is set or broken or a held chunk or plant column comes to differ, as what is held are copies. A
/// chunk or a column that was not there may come meanwhile: chunks are held only where all were there, and a step that
/// reaches a column that was not there gathers again.
pub struct Along<'a> {
    cells: &'a mut Cells,
    pub(super) held: Held,
}

/// The chunk that places are measured from and the box, of whole cells, that the cells hold; none where the next step
/// is to gather.
#[derive(Default)]
pub(super) struct Held(pub(super) Option<(ChunkPos, Aabb)>);

impl Cells {
    /// Lends the cells to steps that share their gathering.
    pub fn along(&mut self) -> Along<'_> {
        Along { cells: self, held: Held::default() }
    }
}

impl Along<'_> {
    /// [`Replay::step_actor`] with a budget of `sweeps`, as [`Replay::with_budget`] has it, and the sweeps the step
    /// made.
    pub fn step_actor(
        &mut self,
        sweeps: u32,
        reach: &Reach,
        state: &ActorState,
        input: MoveInput,
        ground: &(impl Ground + Ladders),
    ) -> (Option<ActorState>, u32) {
        let mut replay = Replay::with_budget(self.cells, sweeps);
        let next = replay.step_gathering(&mut self.held, reach, state, input, ground);
        (next, replay.sweeps())
    }
}

/// `bounds` rounded out to whole cells: the cells a gathering of `bounds` takes. They end where chunks do, so it
/// takes no chunk that `bounds` does not. It may take plant columns that `bounds` do not, as those are read with a
/// margin: the ground is not to hand out one that is not as it is now.
fn whole_cells(bounds: &Aabb) -> Aabb {
    Aabb {
        low: bounds.low.map(|c| c.div_euclid(CELL) * CELL),
        high: bounds.high.map(|c| ((c - 1).div_euclid(CELL) + 1) * CELL),
    }
}

impl Gathering for Held {
    fn gather(&mut self, cells: &mut Cells, ground: &impl Ground, chunk: [i32; 3], bounds: Aabb) -> bool {
        let origin = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        let covers = self.0.is_some_and(|(held_chunk, held)| {
            held_chunk == origin && (0..3).all(|i| held.low[i] <= bounds.low[i] && bounds.high[i] <= held.high[i])
        });
        if covers && !cells.reaches_unread_plants(&bounds) {
            cells.confine(bounds);
            return true;
        }
        let wide = whole_cells(&bounds);
        // What is not there counts as solid and may come, and past the room for plants a sweep calls everything solid,
        // which a narrower gathering may not: neither is held.
        if cells.gather(ground, origin, &wide).is_ok() && cells.read_every_chunk() && !cells.plants_overflow {
            cells.confine(bounds);
            self.0 = Some((origin, wide));
            return true;
        }
        self.0 = None;
        gather(cells, ground, chunk, bounds)
    }
}
