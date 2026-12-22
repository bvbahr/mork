//! Reading a flow field downhill: the one descent a pursuer's heading and its look-ahead for a narrow passage share
//! (DESIGN.md, Squeeze at a narrow passage), so that what a pursuer looks ahead at is the route it takes.

use mork_core::world::ChunkPos;
use mork_core::world::coords::EDGE;

use super::field::{Costs, UNREACHED};
use super::graph::{GraphPool, Places};
use super::{DIRECTIONS, EDGE_I};

/// A cell of a built graph: its chunk, the place that holds it, its column and its level in the column.
#[derive(Clone, Copy, Debug)]
pub(super) struct Standing {
    pub(super) chunk: ChunkPos,
    pub(super) place: usize,
    pub(super) column: usize,
    pub(super) level: usize,
}

/// The cell a descent goes to, and the rest layer it stands at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub(super) at: Standing,
    pub(super) rest: u8,
}

/// Where a descent from a cell goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Descent {
    /// The neighbour of least edge cost plus field cost, ties to the first direction; `None` where no neighbour's
    /// field cost is lower.
    pub(super) step: Option<Step>,
    /// An edge led to a place or cell that is not built (or held), and was passed over.
    pub(super) gone: bool,
}

/// Prototype: the chunk and column each edge of the cell `from` leads to.
pub(super) fn around(graphs: &GraphPool, from: Standing) -> [Option<(ChunkPos, usize)>; DIRECTIONS.len()] {
    let cell = graphs.column(from.place, from.column)[from.level];
    let (x, z) =
        (i32::try_from(from.column % EDGE).expect("a column"), i32::try_from(from.column / EDGE).expect("a column"));
    std::array::from_fn(|direction| {
        let (layer_offset, _) = cell.target(direction)?;
        let [dx, dz] = DIRECTIONS[direction];
        let (nx, nz) = (x + dx, z + dz);
        let chunk = ChunkPos::new(
            from.chunk.x + nx.div_euclid(EDGE_I),
            from.chunk.y + layer_offset,
            from.chunk.z + nz.div_euclid(EDGE_I),
        );
        let column = usize::try_from(nz.rem_euclid(EDGE_I) * EDGE_I + nx.rem_euclid(EDGE_I)).expect("a column");
        Some((chunk, column))
    })
}

/// The descent of `field` from `from`, along the edges `graphs` has now: a cell the field reaches.
pub(super) fn descend(graphs: &GraphPool, field: &impl Costs, places: &impl Places, from: Standing) -> Descent {
    let class = graphs.class();
    let here = field.cost(from.chunk, from.column, from.level);
    let cell = graphs.column(from.place, from.column)[from.level];
    let (x, z) =
        (i32::try_from(from.column % EDGE).expect("a column"), i32::try_from(from.column / EDGE).expect("a column"));
    let mut best: Option<(u32, Step)> = None;
    let mut gone = false;
    for (direction, [dx, dz]) in DIRECTIONS.iter().enumerate() {
        let Some((layer_offset, rest)) = cell.target(direction) else { continue };
        let (nx, nz) = (x + dx, z + dz);
        let next = ChunkPos::new(
            from.chunk.x + nx.div_euclid(EDGE_I),
            from.chunk.y + layer_offset,
            from.chunk.z + nz.div_euclid(EDGE_I),
        );
        let column = usize::try_from(nz.rem_euclid(EDGE_I) * EDGE_I + nx.rem_euclid(EDGE_I)).expect("a column");
        let Some(place) = places.slot(next).filter(|&place| graphs.ready(place, next, column)) else {
            gone = true;
            continue;
        };
        let Some(level) = graphs.level_of(place, column, rest) else {
            gone = true;
            continue;
        };
        let cost = field.cost(next, column, level);
        if cost >= here {
            continue;
        }
        let rise = layer_offset * EDGE_I + i32::from(rest) - i32::from(cell.rest);
        let total = class.edge_cost(direction, rise) + cost;
        if best.is_none_or(|(least, _)| total < least) {
            best = Some((total, Step { at: Standing { chunk: next, place, column, level }, rest }));
        }
    }
    Descent { step: best.map(|(_, step)| step), gone }
}

/// Whether a narrow cell is among `from` and the next `lead` cells of the descent of `field` from it: where a
/// pursuer reading `field` is within `lead` cells of a passage one lane wide. The descent ends at the goal, at a
/// cell the field does not reach, and where no neighbour is lower.
pub(super) fn narrow_within(
    graphs: &GraphPool,
    field: &impl Costs,
    places: &impl Places,
    from: Standing,
    lead: u8,
) -> bool {
    let mut at = from;
    for ahead in 0..=lead {
        if graphs.column(at.place, at.column)[at.level].narrow() {
            return true;
        }
        let here = field.cost(at.chunk, at.column, at.level);
        if ahead == lead || here == 0 || here == UNREACHED {
            break;
        }
        match descend(graphs, field, places, at).step {
            Some(step) => at = step.at,
            None => break,
        }
    }
    false
}
