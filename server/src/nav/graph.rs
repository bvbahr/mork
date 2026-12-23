//! A place's walkability graph for one body class, built from movement's own box.
//!
//! A cell is a voxel column's anchor (its centre or its low corner, by the class's lattice) at a rest height:
//! the height at which the class's box, centred there, rests on the highest support under its whole footprint
//! and overlaps nothing. A column holds one cell per
//! distinct rest height with clearance. An edge runs from a cell to a cell in one of the eight neighbouring
//! columns when the box swept between their anchors at quarter-voxel spacing, walked as movement walks it,
//! rests at every sample and gets there: a rise within the step, a drop within the class's limit. Edges are
//! directed, and a diagonal is legal only where both straight edges round it are.
//!
//! A cell stores its rest height, its eight out-edges as a mask, and for each edge the target's rest height
//! in the neighbouring column and which chunk layer it is in, so edges need no pool of their own. In-edges
//! are read as the neighbours' out-edges.
//!
//! A graph is built a column at a time, under a work budget, where a field or a follower asks. A column's cells and
//! edges are read from the voxels alone, never from another column's, so each stands by itself. A change of ground
//! marks the columns it can reach as stale, and a stale column is not read until it is built again.

use std::alloc::Layout;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{Collider, SKIN, Solids};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::class::{BodyClass, Lattice};
use super::{COLUMNS, DIRECTIONS, EDGE_I, ROUNDED, STRAIGHT};

/// The work units a graph's column scan or edge test costs, where a relaxation of a field costs one: a test
/// sweeps the box at quarter-voxel spacing and takes many times as long. A tick's budget bounds units and not time,
/// so this weight is set to have a unit of either take about the same time where the server's build was measured
/// (the owner, 2026-12-22, zombie-routes); it is a tuning weight, not a bound. `nav::tests::price` measures the two.
pub(crate) const GRAPH_UNIT: u32 = 16;

/// Spacing of the samples of a swept edge, in metres: a stair tread's run.
const SAMPLE_METRES: f32 = VOXEL_METRES / 4.0;

const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

/// A standing place and where it leads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The voxel layer of the place the box's feet rest at.
    pub rest: u8,
    /// Bit `d` is set when there is an edge in direction `d`.
    pub mask: u8,
    /// Per direction, the target's rest layer in its place (low four bits) and its chunk layer relative to
    /// this place's, plus one (the bits above).
    pub to: [u8; 8],
}

impl Cell {
    /// The target of an edge: its chunk layer offset, and its rest layer in that chunk.
    pub(crate) fn target(&self, direction: usize) -> Option<(i32, u8)> {
        (self.mask >> direction & 1 == 1).then(|| (i32::from(self.to[direction] >> 4) - 1, self.to[direction] & 0xf))
    }

    /// Whether the cell is in a passage one lane wide (DESIGN.md, Squeeze at a narrow passage): it has no
    /// diagonal edge, which a cell has where it stands in a square of the lattice the box crosses, and a straight
    /// edge is missing, which tells a passage from a stepped basin whose lifts alone take every diagonal.
    pub(crate) fn narrow(&self) -> bool {
        let straight = (1_u8 << STRAIGHT) - 1;
        self.mask >> STRAIGHT == 0 && self.mask & straight != straight
    }

    fn encode(layer_offset: i32, rest: i32) -> u8 {
        u8::try_from((layer_offset + 1) << 4 | rest).expect("a layer offset of one and a rest layer fit a byte")
    }
}

/// What a graph builder asks of residency: which place holds a chunk.
pub(crate) trait Places {
    fn slot(&self, chunk: ChunkPos) -> Option<usize>;
}

/// What a place's graph is of: the chunk it was last asked for, and which of its columns are as the world is.
#[derive(Clone, Copy)]
struct Place {
    chunk: Option<ChunkPos>,
    fresh: Columns,
}

const COLUMN_WORDS: usize = COLUMNS / 64;

const EMPTY_PLACE: Place = Place { chunk: None, fresh: Columns::NONE };

/// A set of a chunk's columns.
#[derive(Clone, Copy)]
pub(crate) struct Columns([u64; COLUMN_WORDS]);

// A row of a chunk's columns across x is within one word.
const _: () = assert!(64 % EDGE == 0);

impl Columns {
    pub(crate) const NONE: Self = Self([0; COLUMN_WORDS]);

    /// The columns of `chunk` whose voxel coordinates in the world lie from `low` to `high` across (x, z).
    pub(crate) fn within(chunk: ChunkPos, low: [i32; 2], high: [i32; 2]) -> Self {
        let span = |low: i32, high: i32, chunk: i32| {
            let first = (low - chunk * EDGE_I).max(0);
            let last = (high - chunk * EDGE_I).min(EDGE_I - 1);
            (first <= last).then_some((first, last))
        };
        let mut columns = Self::NONE;
        let (Some((west, east)), Some((north, south))) =
            (span(low[0], high[0], chunk.x), span(low[1], high[1], chunk.z))
        else {
            return columns;
        };
        let row = ((1u64 << (east - west + 1)) - 1) << west;
        for z in north..=south {
            let first = usize::try_from(z * EDGE_I).expect("a column");
            columns.0[first / 64] |= row << (first % 64);
        }
        columns
    }

    pub(crate) fn insert(&mut self, column: usize) {
        self.0[column / 64] |= 1 << (column % 64);
    }

    pub(crate) fn contains(&self, column: usize) -> bool {
        self.0[column / 64] >> (column % 64) & 1 == 1
    }

    /// Whether the two sets share a column.
    pub(crate) fn meets(&self, other: Self) -> bool {
        self.0.iter().zip(other.0).any(|(&own, theirs)| own & theirs != 0)
    }

    fn remove(&mut self, other: Self) {
        for (own, theirs) in self.0.iter_mut().zip(other.0) {
            *own &= !theirs;
        }
    }
}

/// A column part built, where the budget cut it short: whether its cells are found, the cell and direction next
/// tested, and the units already paid toward that step, of the `GRAPH_UNIT` it costs.
#[derive(Clone, Copy)]
struct Cut {
    place: usize,
    column: usize,
    scanned: bool,
    cell: u8,
    direction: u8,
    paid: u8,
}

impl Cut {
    fn start(place: usize, column: usize) -> Self {
        Self { place, column, scanned: false, cell: 0, direction: 0, paid: 0 }
    }
}

const _: () = assert!(GRAPH_UNIT <= u8::MAX as u32, "a part-paid step's units fit a byte");

/// One body class's graphs, one per residency place.
pub(crate) struct GraphPool {
    class: BodyClass,
    levels: usize,
    cells: Box<[Cell]>,
    counts: Box<[u8]>,
    places: Box<[Place]>,
    /// The one column the budget has cut short, which is finished before another is started.
    cut: Option<Cut>,
    /// The work units every step of this pool has been paid in all.
    paid_units: u64,
    /// The columns built in all.
    columns_built: u64,
}

impl GraphPool {
    pub(crate) fn new(class: BodyClass, places: usize) -> Self {
        let levels = class.levels();
        Self {
            class,
            levels,
            cells: vec![Cell::default(); places * COLUMNS * levels].into_boxed_slice(),
            counts: vec![0; places * COLUMNS].into_boxed_slice(),
            places: vec![EMPTY_PLACE; places].into_boxed_slice(),
            cut: None,
            paid_units: 0,
            columns_built: 0,
        }
    }

    /// The work units steps of this pool have been paid in all.
    pub(crate) fn paid_units(&self) -> u64 {
        self.paid_units
    }

    /// The columns this pool has built in all.
    pub(crate) fn columns_built(&self) -> u64 {
        self.columns_built
    }

    /// The bytes a pool of `places` slots of `class` allocates; `None` where a count overflows or a slab
    /// is more than a single allocation can hold (`isize::MAX` bytes), which would panic when made.
    pub(crate) fn bytes(class: &BodyClass, places: usize) -> Option<usize> {
        let columns = places.checked_mul(COLUMNS)?;
        Layout::array::<Cell>(columns.checked_mul(class.levels())?).ok()?;
        Layout::array::<u8>(columns).ok()?;
        Layout::array::<Place>(places).ok()?;
        places.checked_mul(Self::bytes_per_place(class))
    }

    /// The bytes one place's graph takes.
    pub(crate) fn bytes_per_place(class: &BodyClass) -> usize {
        COLUMNS * class.levels() * size_of::<Cell>() + COLUMNS + size_of::<Place>()
    }

    /// The bytes the slabs hold, counted from them, for the test that holds `bytes` to what is made.
    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        // Every field of the pool is named, so that a new table cannot go uncounted.
        let Self { class: _, levels: _, cells, counts, places, cut: _, paid_units: _, columns_built: _ } = self;
        cells.len() * size_of::<Cell>() + counts.len() + places.len() * size_of::<Place>()
    }

    pub(crate) fn class(&self) -> &BodyClass {
        &self.class
    }

    /// The chunk a place's graph is of, whatever columns of it are built.
    #[cfg(test)]
    pub(crate) fn chunk(&self, place: usize) -> Option<ChunkPos> {
        self.places[place].chunk
    }

    /// Whether `column` of `chunk`, held in `place`, is built as the world is.
    pub(crate) fn ready(&self, place: usize, chunk: ChunkPos, column: usize) -> bool {
        self.places[place].chunk == Some(chunk) && self.is_fresh(place, column)
    }

    fn is_fresh(&self, place: usize, column: usize) -> bool {
        self.places[place].fresh.contains(column)
    }

    /// The cells a place holds in its built columns.
    #[cfg(test)]
    pub(crate) fn cell_count(&self, place: usize) -> usize {
        (0..COLUMNS).filter(|&column| self.is_fresh(place, column)).map(|column| self.column(place, column).len()).sum()
    }

    /// Gives `place` to `chunk`, with no column built, dropping what it held.
    fn assign(&mut self, place: usize, chunk: ChunkPos) {
        self.release(place);
        self.places[place].chunk = Some(chunk);
    }

    /// Empties `place`.
    pub(crate) fn release(&mut self, place: usize) {
        self.places[place] = EMPTY_PLACE;
        self.cut = self.cut.filter(|cut| cut.place != place);
    }

    /// Marks stale the columns of `chunk`, held in `place`, whose voxel coordinates in the world lie from `low` to
    /// `high` across (x, z): a change of ground can reach them.
    pub(crate) fn mark_stale(&mut self, place: usize, chunk: ChunkPos, low: [i32; 2], high: [i32; 2]) {
        if self.places[place].chunk != Some(chunk) {
            return;
        }
        let reached = Columns::within(chunk, low, high);
        self.places[place].fresh.remove(reached);
        self.cut = self.cut.filter(|cut| cut.place != place || !reached.contains(cut.column));
    }

    /// The cells of a built column of a place, lowest first.
    pub(crate) fn column(&self, place: usize, column: usize) -> &[Cell] {
        debug_assert!(self.is_fresh(place, column), "a column is read only where it is built");
        let at = place * COLUMNS + column;
        &self.cells[at * self.levels..at * self.levels + usize::from(self.counts[at])]
    }

    /// The index of the cell of `column` resting at layer `rest`, among the column's.
    pub(crate) fn level_of(&self, place: usize, column: usize, rest: u8) -> Option<usize> {
        self.column(place, column).iter().position(|cell| cell.rest == rest)
    }

    /// Makes `column` of `chunk`, held in `place`, readable, building it while `budget` lasts; whether it is. A
    /// column the budget has cut short, this one or another, is finished first, so that no paid work is lost and no
    /// column waits on others' for good.
    pub(crate) fn ensure<S: Solids>(
        &mut self,
        place: usize,
        chunk: ChunkPos,
        column: usize,
        solids: &S,
        budget: &mut u32,
    ) -> bool {
        if self.places[place].chunk != Some(chunk) {
            self.assign(place, chunk);
        }
        if self.is_fresh(place, column) {
            return true;
        }
        if let Some(cut) = self.cut.take() {
            if (cut.place, cut.column) == (place, column) {
                return self.step(cut, solids, budget);
            }
            if !self.step(cut, solids, budget) {
                return false;
            }
        }
        self.step(Cut::start(place, column), solids, budget)
    }

    /// Builds on a column from where `cut` stands while `budget` lasts: `GRAPH_UNIT` work units for finding its
    /// cells and for each edge tested, paid before the work is done and across calls where a budget is short of
    /// one, so no call spends more than it is given. Whether it is built; where not, it is kept as the cut.
    fn step<S: Solids>(&mut self, mut cut: Cut, solids: &S, budget: &mut u32) -> bool {
        let chunk = self.places[cut.place].chunk.expect("a column is built in a place that holds its chunk");
        let class = self.class;
        let collider = Collider::of(&class.habitus, [chunk.x, chunk.y, chunk.z], solids);
        let at = cut.place * COLUMNS + cut.column;
        let base = at * self.levels;
        while !cut.scanned || cut.cell < self.counts[at] {
            let pay = (GRAPH_UNIT - u32::from(cut.paid)).min(*budget);
            *budget -= pay;
            self.paid_units += u64::from(pay);
            cut.paid += u8::try_from(pay).expect("a payment is within a graph unit");
            if u32::from(cut.paid) < GRAPH_UNIT {
                // One of which nothing is paid or done is not begun.
                self.cut = (cut.scanned || cut.paid > 0).then_some(cut);
                return false;
            }
            cut.paid = 0;
            if !cut.scanned {
                let found = &mut self.cells[base..base + self.levels];
                self.counts[at] = scan(&collider, &class, cut.column, found);
                cut.scanned = true;
                continue;
            }
            let cell = &mut self.cells[base + usize::from(cut.cell)];
            let direction = usize::from(cut.direction);
            if let Some(to) = transition(&collider, &class, cut.column, *cell, direction) {
                cell.mask |= 1 << direction;
                cell.to[direction] = to;
            }
            cut.direction += 1;
            if usize::from(cut.direction) == DIRECTIONS.len() {
                (cut.cell, cut.direction) = (cut.cell + 1, 0);
            }
        }
        self.places[cut.place].fresh.insert(cut.column);
        self.columns_built += 1;
        true
    }

    /// Takes `cells` as the built column `column` of `chunk`, held in `place`, for the tests' own whole build.
    #[cfg(test)]
    pub(super) fn put(&mut self, place: usize, chunk: ChunkPos, column: usize, cells: &[Cell]) {
        if self.places[place].chunk != Some(chunk) {
            self.assign(place, chunk);
        }
        let at = place * COLUMNS + column;
        self.cells[at * self.levels..at * self.levels + cells.len()].copy_from_slice(cells);
        self.counts[at] = u8::try_from(cells.len()).expect("a few cells");
        self.places[place].fresh.insert(column);
    }
}

/// The metres of a voxel layer's start in a place's frame.
#[allow(clippy::cast_precision_loss, reason = "a layer within a few chunks")]
fn layer_start(layer: i32) -> f32 {
    layer as f32 * VOXEL_METRES
}

/// Where a cell of `column` is anchored: the horizontal point, in metres from the place's low corner, the box
/// stands at when it rests there, which is the column's centre or its low corner as the class's lattice says.
/// The graph's sweeps, the goal lookup and the pursuers' steering all place a cell by this one function, so a
/// change of where cells are anchored is made here.
#[allow(clippy::cast_precision_loss, reason = "a column within a few chunks")]
pub(crate) fn anchor(class: &BodyClass, column: usize) -> [f32; 2] {
    let (x, z) = column_xz(column);
    let within = class.lattice().offset();
    [(x as f32 + within) * VOXEL_METRES, (z as f32 + within) * VOXEL_METRES]
}

/// Where a body stands in the cell of `column` resting at layer `rest` of `chunk`.
pub(crate) fn standing_at(class: &BodyClass, chunk: ChunkPos, column: usize, rest: u8) -> MorkPosition {
    let [x, z] = anchor(class, column);
    MorkPosition { chunk: [chunk.x, chunk.y, chunk.z], offset: [x, layer_start(i32::from(rest)) + SKIN, z] }
}

/// The voxel columns, by their voxel coordinates in the world, whose cells a body standing at `position` may be
/// in, the one whose anchor is nearest first (ties in a fixed order): with a centre lattice its own column, with
/// a corner lattice the four corners round its centre, one of which has a cell at any place the box stands.
/// How many are given is the second.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "a position within a chunk's reach")]
pub(crate) fn columns_near(class: &BodyClass, position: &MorkPosition) -> ([[i32; 2]; 4], usize) {
    let own = |axis: usize| position.chunk[axis] * EDGE_I + (position.offset[axis] / VOXEL_METRES).floor() as i32;
    let (x, z) = (own(0), own(2));
    let (mut found, count) = match class.lattice() {
        Lattice::Centre => ([[x, z]; 4], 1),
        Lattice::Corner => ([[x, z], [x + 1, z], [x, z + 1], [x + 1, z + 1]], 4),
    };
    let within = class.lattice().offset();
    // How far the anchor of a column is from the position, squared, in metres.
    let away = |column: [i32; 2]| {
        let along = |axis: usize, voxel: i32| {
            ((voxel - position.chunk[axis] * EDGE_I) as f32 + within) * VOXEL_METRES - position.offset[axis]
        };
        let (dx, dz) = (along(0, column[0]), along(2, column[1]));
        dx * dx + dz * dz
    };
    // Insertion sort: stable, so that a tie keeps the fixed order above.
    for at in 1..count {
        let mut to = at;
        while to > 0 && away(found[to]) < away(found[to - 1]) {
            found.swap(to, to - 1);
            to -= 1;
        }
    }
    (found, count)
}

/// Finds the cells of `column` of `chunk` as the graph does, into `found` (at least `class.levels()` long),
/// lowest first; how many.
pub(crate) fn column_cells<S: Solids>(
    class: &BodyClass,
    chunk: ChunkPos,
    column: usize,
    solids: &S,
    found: &mut [Cell],
) -> usize {
    let collider = Collider::of(&class.habitus, [chunk.x, chunk.y, chunk.z], solids);
    usize::from(scan(&collider, class, column, found))
}

#[allow(clippy::cast_possible_truncation, reason = "a rest height within a few chunks")]
fn layer_of(rest_metres: f32) -> i32 {
    ((rest_metres - SKIN) / VOXEL_METRES).round() as i32
}

fn column_xz(column: usize) -> (i32, i32) {
    (i32::try_from(column % EDGE).expect("a column"), i32::try_from(column / EDGE).expect("a column"))
}

/// Finds a column's cells into `found`, lowest first: the layers where the box, at the column's anchor,
/// overlaps nothing and rests on what is under it. Returns how many.
fn scan<S: Solids>(collider: &Collider<S>, class: &BodyClass, column: usize, found: &mut [Cell]) -> u8 {
    let [anchor_x, anchor_z] = anchor(class, column);
    let mut count = 0;
    for rest in 0..EDGE_I {
        let at = [anchor_x, layer_start(rest) + SKIN, anchor_z];
        let mut below = at;
        if collider.slide(&mut below, Y, -VOXEL_METRES) && !collider.overlaps(at) {
            let slot = found.get_mut(count).expect("a column holds no more cells than its class's levels");
            *slot = Cell { rest: u8::try_from(rest).expect("a layer of a place"), mask: 0, to: [0; 8] };
            count += 1;
        }
    }
    debug_assert!(count <= class.levels());
    u8::try_from(count).expect("a few cells")
}

/// The edge of `cell` in `direction`, as the byte its cell stores, if the box swept there rests and gets there.
pub(super) fn transition<S: Solids>(
    collider: &Collider<S>,
    class: &BodyClass,
    column: usize,
    cell: Cell,
    direction: usize,
) -> Option<u8> {
    if direction >= STRAIGHT && ROUNDED[direction - STRAIGHT].iter().any(|&straight| cell.mask >> straight & 1 == 0) {
        return None;
    }
    let [anchor_x, anchor_z] = anchor(class, column);
    let from_layer = i32::from(cell.rest);
    let [dx, dz] = DIRECTIONS[direction];
    let length = if direction < STRAIGHT { VOXEL_METRES } else { VOXEL_METRES * std::f32::consts::SQRT_2 };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a handful of samples")]
    let samples = (length / SAMPLE_METRES).ceil() as u32;
    #[allow(clippy::cast_precision_loss, reason = "a handful of samples")]
    let per_sample = [dx as f32 * VOXEL_METRES / samples as f32, dz as f32 * VOXEL_METRES / samples as f32];
    let drop_cap = layer_start(class.drop_layers()) + VOXEL_METRES;
    let mut at = [anchor_x, layer_start(from_layer) + SKIN, anchor_z];
    for _ in 0..samples {
        let before = at[Y];
        for (axis, delta) in [(X, per_sample[0]), (Z, per_sample[1])] {
            if delta != 0.0 && collider.walk(&mut at, axis, delta, Some(class.habitus.step_height)) {
                return None;
            }
        }
        // Each horizontal call may lift by the whole step, so a diagonal's two could climb twice the step in
        // one sample: a sample's lift as a whole is held to the step.
        if at[Y] - before > class.habitus.step_height {
            return None;
        }
        let mut rested = at;
        if !collider.slide(&mut rested, Y, -drop_cap) {
            return None;
        }
        at = rested;
    }
    let layer = layer_of(at[Y]);
    // A field builds the columns a cell can be reached from by these two bounds, so no edge passes either.
    if layer - from_layer > class.step_layers() || from_layer - layer > class.drop_layers() {
        return None;
    }
    let chunk_layer = layer.div_euclid(EDGE_I);
    (-1..=1).contains(&chunk_layer).then(|| Cell::encode(chunk_layer, layer.rem_euclid(EDGE_I)))
}
