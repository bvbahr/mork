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
//! are read as the neighbours' out-edges. A graph is built a column at a time under a work budget.

use std::alloc::Layout;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{Collider, SKIN, Solids};
use mork_core::world::ChunkPos;
use mork_core::world::coords::{EDGE, VOXEL_METRES};

use super::class::{BodyClass, Lattice};
use super::price::{Part, timed};
use super::proto::SWITCHES;
use super::{COLUMNS, DIRECTIONS, EDGE_I, ROUNDED, STRAIGHT};

/// The work units a graph's column scan or edge test costs, where a relaxation of a field costs one: a test
/// sweeps the box at quarter-voxel spacing, and over held chunks a step took about 4.7 us where a relaxation took
/// 130 ns (the zombie's class, in the test profile, measured by `nav::tests::price`), a ratio of about 36 where
/// one unit each made it one. It is a tuning weight that aims a tick's budget at the time it is meant to take,
/// set above the measured ratio, not a bound on either.
pub(crate) const GRAPH_UNIT: u32 = 64;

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

/// Where a place's graph stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlotState {
    /// No chunk's graph: free, or emptied.
    Empty,
    /// Built a column at a time, not finished.
    Building,
    Built,
}

#[derive(Clone, Copy)]
struct Slot {
    chunk: Option<ChunkPos>,
    state: SlotState,
    /// Where the build stands: the column, whether its cells are found, and the cell and direction next tested.
    column: u16,
    scanned: bool,
    cell: u8,
    direction: u8,
    /// Work units already paid toward the scan or edge test next, of the `GRAPH_UNIT` it costs.
    paid: u8,
    /// Prototype: a build asked for it, and no change of ground.
    for_build: bool,
}

const _: () = assert!(GRAPH_UNIT <= u8::MAX as u32, "a part-paid step's units fit a byte");

const EMPTY_SLOT: Slot = Slot {
    chunk: None,
    state: SlotState::Empty,
    column: 0,
    scanned: false,
    cell: 0,
    direction: 0,
    paid: 0,
    for_build: false,
};

/// Prototype: where a column's scan was cut short.
#[derive(Clone, Copy)]
struct Cursor {
    slot: usize,
    column: usize,
    scanned: bool,
    cell: u8,
    direction: u8,
    paid: u32,
}

/// One body class's graph slots, one per residency place.
pub(crate) struct GraphPool {
    class: BodyClass,
    levels: usize,
    cells: Box<[Cell]>,
    counts: Box<[u8]>,
    slots: Box<[Slot]>,
    /// The work units every step of this pool has been paid in all.
    paid_units: u64,
    /// Prototype: the columns of each place that are as the world is, and the scan under way.
    fresh: Box<[[u64; 4]]>,
    cursor: Option<Cursor>,
    pub(crate) graphs_done: u32,
    pub(crate) columns_done: u32,
}

impl GraphPool {
    pub(crate) fn new(class: BodyClass, places: usize) -> Self {
        let levels = class.levels();
        Self {
            class,
            levels,
            cells: vec![Cell::default(); places * COLUMNS * levels].into_boxed_slice(),
            counts: vec![0; places * COLUMNS].into_boxed_slice(),
            slots: vec![EMPTY_SLOT; places].into_boxed_slice(),
            paid_units: 0,
            fresh: vec![[0; 4]; places].into_boxed_slice(),
            cursor: None,
            graphs_done: 0,
            columns_done: 0,
        }
    }

    /// Prototype: whether `column` of `chunk`, held in `slot`, can be read.
    pub(crate) fn ready(&self, slot: usize, chunk: ChunkPos, column: usize) -> bool {
        if SWITCHES.columns {
            self.slots[slot].chunk == Some(chunk) && self.fresh[slot][column >> 6] >> (column & 63) & 1 == 1
        } else {
            self.is_built(slot, chunk)
        }
    }

    /// Prototype: makes `column` of `chunk` readable, on the budget; whether it is.
    pub(crate) fn ensure<S: Solids>(
        &mut self,
        slot: usize,
        chunk: ChunkPos,
        column: usize,
        solids: &S,
        budget: &mut u32,
    ) -> bool {
        if !SWITCHES.columns {
            if self.chunk(slot) != Some(chunk) || self.state(slot) == SlotState::Empty {
                self.assign(slot, chunk);
                self.slots[slot].for_build = true;
            }
            return self.step(slot, solids, budget) == SlotState::Built;
        }
        if self.slots[slot].chunk != Some(chunk) {
            self.assign(slot, chunk);
        }
        if self.ready(slot, chunk, column) {
            return true;
        }
        // What is part paid for another column is kept for whoever asked for that one.
        if *budget == 0 {
            return false;
        }
        let at = slot * COLUMNS + column;
        let base = at * self.levels;
        let cursor = self.cursor.take().filter(|cursor| cursor.slot == slot && cursor.column == column);
        let class = self.class;
        let collider = Collider::of(&class.habitus, [chunk.x, chunk.y, chunk.z], solids);
        let mut now = cursor.unwrap_or(Cursor { slot, column, scanned: false, cell: 0, direction: 0, paid: 0 });
        loop {
            if now.scanned && now.cell >= self.counts[at] {
                break;
            }
            if now.scanned && now.direction == 8 {
                now.cell += 1;
                now.direction = 0;
                continue;
            }
            let pay = (SWITCHES.graph_unit - now.paid).min(*budget);
            *budget -= pay;
            self.paid_units += u64::from(pay);
            now.paid += pay;
            if now.paid < SWITCHES.graph_unit {
                self.cursor = Some(now);
                return false;
            }
            now.paid = 0;
            if now.scanned {
                let cell = &mut self.cells[base + usize::from(now.cell)];
                let direction = usize::from(now.direction);
                if let Some(to) = timed(Part::Edge, || transition(&collider, &class, column, *cell, direction)) {
                    cell.mask |= 1 << direction;
                    cell.to[direction] = to;
                }
                now.direction += 1;
            } else {
                let found = &mut self.cells[base..base + self.levels];
                self.counts[at] = timed(Part::Scan, || scan(&collider, &class, column, found));
                now.scanned = true;
            }
        }
        self.fresh[slot][column >> 6] |= 1 << (column & 63);
        self.columns_done += 1;
        true
    }

    /// Prototype: the columns of `chunk`, held in `slot`, from `low` to `high` in the world's voxels are stale.
    pub(crate) fn mark_stale(&mut self, slot: usize, chunk: ChunkPos, low: [i32; 2], high: [i32; 2]) {
        if self.slots[slot].chunk != Some(chunk) {
            return;
        }
        let within = |low: i32, high: i32, chunk: i32| (low - chunk * EDGE_I).max(0)..=(high - chunk * EDGE_I).min(15);
        for z in within(low[1], high[1], chunk.z) {
            for x in within(low[0], high[0], chunk.x) {
                let column = usize::try_from(z * EDGE_I + x).expect("a column");
                self.fresh[slot][column >> 6] &= !(1 << (column & 63));
                if self.cursor.is_some_and(|cursor| cursor.slot == slot && cursor.column == column) {
                    self.cursor = None;
                }
            }
        }
    }

    /// Prototype: whether a build asked for the graph being built in `slot`.
    pub(crate) fn for_build(&self, slot: usize) -> bool {
        self.slots[slot].for_build
    }

    /// The work units steps of this pool have been paid in all.
    pub(crate) fn paid_units(&self) -> u64 {
        self.paid_units
    }

    /// The bytes a pool of `places` slots of `class` allocates; `None` where a count overflows or a slab
    /// is more than a single allocation can hold (`isize::MAX` bytes), which would panic when made.
    pub(crate) fn bytes(class: &BodyClass, places: usize) -> Option<usize> {
        let columns = places.checked_mul(COLUMNS)?;
        Layout::array::<Cell>(columns.checked_mul(class.levels())?).ok()?;
        Layout::array::<u8>(columns).ok()?;
        Layout::array::<Slot>(places).ok()?;
        places.checked_mul(Self::bytes_per_place(class))
    }

    /// The bytes one place's graph takes.
    pub(crate) fn bytes_per_place(class: &BodyClass) -> usize {
        COLUMNS * class.levels() * size_of::<Cell>() + COLUMNS + size_of::<Slot>()
    }

    /// The bytes the slabs hold, counted from them, for the test that holds `bytes` to what is made.
    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        self.cells.len() * size_of::<Cell>() + self.counts.len() + self.slots.len() * size_of::<Slot>()
    }

    pub(crate) fn class(&self) -> &BodyClass {
        &self.class
    }

    pub(crate) fn state(&self, slot: usize) -> SlotState {
        self.slots[slot].state
    }

    /// The chunk a slot's graph is of, built or building.
    pub(crate) fn chunk(&self, slot: usize) -> Option<ChunkPos> {
        self.slots[slot].chunk
    }

    /// The cells a place holds.
    #[cfg(test)]
    pub(crate) fn cell_count(&self, slot: usize) -> usize {
        self.counts[slot * COLUMNS..(slot + 1) * COLUMNS].iter().map(|&count| usize::from(count)).sum()
    }

    /// Whether `slot` holds `chunk`'s finished graph.
    pub(crate) fn is_built(&self, slot: usize, chunk: ChunkPos) -> bool {
        let meta = &self.slots[slot];
        meta.state == SlotState::Built && meta.chunk == Some(chunk)
    }

    /// Starts `slot` building `chunk`'s graph, dropping what it held.
    pub(crate) fn assign(&mut self, slot: usize, chunk: ChunkPos) {
        self.slots[slot] = Slot { chunk: Some(chunk), state: SlotState::Building, ..EMPTY_SLOT };
        self.counts[slot * COLUMNS..(slot + 1) * COLUMNS].fill(0);
        self.fresh[slot] = [0; 4];
        self.cursor = self.cursor.filter(|cursor| cursor.slot != slot);
    }

    /// Empties `slot`.
    pub(crate) fn release(&mut self, slot: usize) {
        self.slots[slot] = EMPTY_SLOT;
        self.counts[slot * COLUMNS..(slot + 1) * COLUMNS].fill(0);
        self.fresh[slot] = [0; 4];
        self.cursor = self.cursor.filter(|cursor| cursor.slot != slot);
    }

    /// The cells of a column of a place, lowest first.
    pub(crate) fn column(&self, slot: usize, column: usize) -> &[Cell] {
        let at = slot * COLUMNS + column;
        &self.cells[at * self.levels..at * self.levels + usize::from(self.counts[at])]
    }

    /// The index of the cell of `column` resting at layer `rest`, among the column's.
    pub(crate) fn level_of(&self, slot: usize, column: usize, rest: u8) -> Option<usize> {
        self.column(slot, column).iter().position(|cell| cell.rest == rest)
    }

    /// Builds on `slot`'s graph while `budget` lasts: `GRAPH_UNIT` work units for finding a column's cells and
    /// for each edge tested, paid before the work is done and across calls where a budget is short of one, so
    /// no call spends more than it is given. Returns where the slot stands.
    pub(crate) fn step<S: Solids>(&mut self, slot: usize, solids: &S, budget: &mut u32) -> SlotState {
        let mut meta = self.slots[slot];
        let Some(chunk) = meta.chunk.filter(|_| meta.state == SlotState::Building) else { return meta.state };
        let class = self.class;
        let collider = Collider::of(&class.habitus, [chunk.x, chunk.y, chunk.z], solids);
        while usize::from(meta.column) < COLUMNS {
            let column = usize::from(meta.column);
            let at = slot * COLUMNS + column;
            let base = at * self.levels;
            // A scan or an edge test is paid for before it is run, over as many ticks as the budget takes.
            let costs = !meta.scanned || (usize::from(meta.cell) < usize::from(self.counts[at]) && meta.direction < 8);
            if costs {
                let pay = (SWITCHES.graph_unit - u32::from(meta.paid)).min(*budget);
                *budget -= pay;
                self.paid_units += u64::from(pay);
                meta.paid += u8::try_from(pay).expect("a payment is within a graph unit");
                if u32::from(meta.paid) < SWITCHES.graph_unit {
                    break;
                }
                meta.paid = 0;
            }
            if !meta.scanned {
                let found = &mut self.cells[base..base + self.levels];
                self.counts[at] = scan(&collider, &class, column, found);
                meta.scanned = true;
            } else if usize::from(meta.cell) >= usize::from(self.counts[at]) {
                meta.column += 1;
                meta.scanned = false;
                meta.cell = 0;
                meta.direction = 0;
            } else if meta.direction == 8 {
                meta.cell += 1;
                meta.direction = 0;
            } else {
                let cell = &mut self.cells[base + usize::from(meta.cell)];
                let direction = usize::from(meta.direction);
                if let Some(to) = transition(&collider, &class, column, *cell, direction) {
                    cell.mask |= 1 << direction;
                    cell.to[direction] = to;
                }
                meta.direction += 1;
            }
        }
        if usize::from(meta.column) == COLUMNS {
            meta.state = SlotState::Built;
            self.graphs_done += 1;
        }
        self.slots[slot] = meta;
        meta.state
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
    let within = lattice_offset(class);
    [(x as f32 + within) * VOXEL_METRES, (z as f32 + within) * VOXEL_METRES]
}

/// How far into a voxel, as a fraction of it, the class's anchors lie.
fn lattice_offset(class: &BodyClass) -> f32 {
    match class.lattice() {
        Lattice::Centre => 0.5,
        Lattice::Corner => 0.0,
    }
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
    let within = lattice_offset(class);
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
fn transition<S: Solids>(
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
    if from_layer - layer > class.drop_layers() {
        return None;
    }
    let chunk_layer = layer.div_euclid(EDGE_I);
    (-1..=1).contains(&chunk_layer).then(|| Cell::encode(chunk_layer, layer.rem_euclid(EDGE_I)))
}
