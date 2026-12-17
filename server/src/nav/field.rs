//! The flow field: for every reachable cell of a box of places, the least route cost from it to a goal cell.
//!
//! It is built backwards over directed edges, Dijkstra from the goal: each cell A that has a legal edge
//! A -> B into a settled B takes B's cost plus that edge's cost, so a drop is followed down and never offered
//! up. Costs are integers in a bucket queue and neighbours are read in a fixed order, so a field is the same
//! on every run and over every split of the work. A build spends at most the units it is given and keeps its
//! place between calls; the goal is the snapshot it started with. A field is keyed by its goal, a place to go
//! to, and knows nothing of who asked for it.
//!
//! Graphs are built on demand when the build reaches a place, from the same budget.

use std::alloc::Layout;

use mork_core::movement::Solids;
use mork_core::world::ChunkPos;
use mork_core::world::coords::EDGE;

use super::class::BodyClass;
use super::graph::{GraphPool, Places, SlotState};
use super::{COLUMNS, DIRECTIONS, EDGE_I};

/// The cost of a cell the goal cannot be reached from.
pub(crate) const UNREACHED: u32 = u32::MAX;

const NIL: u32 = u32::MAX;

/// A cell by what names it: its place, its column, and its rest layer in the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellRef {
    pub chunk: ChunkPos,
    pub column: u8,
    pub rest: u8,
}

/// The chunks a field covers: a box of places from `origin` for `extent` places along each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FieldBox {
    pub origin: ChunkPos,
    pub extent: [i32; 3],
}

impl FieldBox {
    /// How many places the box holds (none along a side that is not positive); `None` where the count
    /// overflows.
    pub(crate) fn places(&self) -> Option<usize> {
        self.extent
            .iter()
            .try_fold(1usize, |places, &side| places.checked_mul(usize::try_from(side.max(0)).expect("a count")))
    }

    /// The place's number in the box, if the chunk is in it.
    pub(crate) fn index(&self, chunk: ChunkPos) -> Option<usize> {
        let at = [chunk.x - self.origin.x, chunk.y - self.origin.y, chunk.z - self.origin.z];
        if at.iter().zip(self.extent).any(|(&a, side)| !(0..side).contains(&a)) {
            return None;
        }
        let flat = (at[1] * self.extent[2] + at[2]) * self.extent[0] + at[0];
        Some(usize::try_from(flat).expect("inside the box"))
    }

    /// Whether the box holds any place of the box of places from `low` to `high`, both included.
    pub(crate) fn meets(&self, low: ChunkPos, high: ChunkPos) -> bool {
        let (origin, low, high) =
            ([self.origin.x, self.origin.y, self.origin.z], [low.x, low.y, low.z], [high.x, high.y, high.z]);
        (0..3).all(|axis| low[axis] < origin[axis] + self.extent[axis] && origin[axis] <= high[axis])
    }

    pub(crate) fn chunk_at(&self, index: usize) -> ChunkPos {
        let flat = i32::try_from(index).expect("a box's places fit");
        let x = flat % self.extent[0];
        let z = flat / self.extent[0] % self.extent[2];
        let y = flat / (self.extent[0] * self.extent[2]);
        ChunkPos::new(self.origin.x + x, self.origin.y + y, self.origin.z + z)
    }
}

/// The dimensions of a class's field slabs.
#[derive(Clone, Copy, Debug)]
struct Dims {
    levels: usize,
    cells_per_place: usize,
    box_places: usize,
}

impl Dims {
    fn of(class: &BodyClass, box_places: usize) -> Self {
        Self { levels: class.levels(), cells_per_place: class.cells_per_place(), box_places }
    }

    /// The cells of the slabs; sizing has checked that this does not overflow.
    fn cells(&self) -> usize {
        self.checked_cells().expect("sizing checked the cell count")
    }

    fn checked_cells(&self) -> Option<usize> {
        self.box_places.checked_mul(self.cells_per_place)
    }

    fn index(&self, place: usize, column: usize, level: usize) -> usize {
        place * self.cells_per_place + column * self.levels + level
    }
}

/// A complete field: what a pursuer reads.
pub(crate) struct Field {
    dims: Dims,
    area: Option<FieldBox>,
    goal: Option<CellRef>,
    cost: Box<[u32]>,
}

impl Field {
    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        Self { dims, area: None, goal: None, cost: vec![UNREACHED; dims.cells()].into_boxed_slice() }
    }

    /// The bytes a field of `class` over `box_places` places takes; `None` where the count overflows.
    pub(crate) fn bytes(class: &BodyClass, box_places: usize) -> Option<usize> {
        let cells = Dims::of(class, box_places).checked_cells()?;
        Some(Layout::array::<u32>(cells).ok()?.size())
    }

    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        self.cost.len() * size_of::<u32>()
    }

    #[cfg(test)]
    pub(crate) fn costs(&self) -> &[u32] {
        &self.cost
    }

    /// The goal the field was built for; `None` until a build has completed into it.
    pub(crate) fn goal(&self) -> Option<CellRef> {
        self.goal
    }

    /// The places the field covers; `None` until a build has completed into it.
    pub(crate) fn area(&self) -> Option<FieldBox> {
        self.area
    }

    /// Takes the field back to what it was before a build completed into it: no goal, no area.
    pub(crate) fn clear(&mut self) {
        self.area = None;
        self.goal = None;
    }

    /// The cost from the cell at `level` of `column` in `chunk`; `UNREACHED` when it cannot reach the goal or
    /// the field does not cover it.
    pub(crate) fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        self.area
            .and_then(|area| area.index(chunk))
            .map_or(UNREACHED, |place| self.cost[self.dims.index(place, column, level)])
    }
}

/// How far a build got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    /// Not finished: the budget ran out.
    Pending,
    /// Finished: the field is ready to be taken.
    Done,
    /// The goal is not a cell of its place's graph: there is nothing to route to.
    NoGoal,
    /// No build is running.
    Idle,
}

/// Why a build did not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartError {
    /// The box holds more places than the field's slabs were sized for.
    BoxTooLarge,
    /// The goal's place is not in the box.
    GoalOutside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    /// Waiting for the goal's graph.
    Seeding,
    Running,
    Done,
    NoGoal,
}

/// The cell being settled and the direction its predecessors are read in next.
#[derive(Clone, Copy)]
struct Settling {
    cost: u32,
    chunk: ChunkPos,
    column: usize,
    rest: u8,
    direction: usize,
}

/// The build in progress: one runs at a time, and a complete one is taken into a `Field`.
pub(crate) struct FieldBuild {
    dims: Dims,
    class: BodyClass,
    ring: u32,
    cost: Box<[u32]>,
    /// The bucket queue: each queued cell is in the list of its cost's bucket, linked through `next` and `prev`.
    next: Box<[u32]>,
    prev: Box<[u32]>,
    head: Box<[u32]>,
    queued: u32,
    now: u32,
    phase: Phase,
    area: FieldBox,
    goal: CellRef,
    settling: Option<Settling>,
}

impl FieldBuild {
    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        let ring = class.max_edge_cost() + 1;
        let origin = ChunkPos::new(0, 0, 0);
        Self {
            dims,
            class: *class,
            ring,
            cost: vec![UNREACHED; dims.cells()].into_boxed_slice(),
            next: vec![NIL; dims.cells()].into_boxed_slice(),
            prev: vec![NIL; dims.cells()].into_boxed_slice(),
            head: vec![NIL; ring as usize].into_boxed_slice(),
            queued: 0,
            now: 0,
            phase: Phase::Idle,
            area: FieldBox { origin, extent: [0; 3] },
            goal: CellRef { chunk: origin, column: 0, rest: 0 },
            settling: None,
        }
    }

    /// The bytes a build of `class` over `box_places` places takes: the costs and the queue's links and ring;
    /// `None` where the count overflows.
    pub(crate) fn bytes(class: &BodyClass, box_places: usize) -> Option<usize> {
        let cells = Dims::of(class, box_places).checked_cells()?;
        let ring = usize::try_from(class.max_edge_cost() + 1).ok()?;
        // Three slabs of a cell each (the costs and the queue's links), and the ring.
        let slab = Layout::array::<u32>(cells).ok()?.size();
        slab.checked_mul(3)?.checked_add(Layout::array::<u32>(ring).ok()?.size())
    }

    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        (self.cost.len() + self.next.len() + self.prev.len() + self.head.len()) * size_of::<u32>()
    }

    /// The places the build covers; meaningful while it is running or done.
    pub(crate) fn area(&self) -> FieldBox {
        self.area
    }

    /// Drops the build in progress, or a finished one not yet taken.
    pub(crate) fn cancel(&mut self) {
        self.phase = Phase::Idle;
        self.settling = None;
    }

    /// Starts building the field of `area` for `goal`, dropping a build in progress.
    pub(crate) fn start(&mut self, area: FieldBox, goal: CellRef) -> Result<(), StartError> {
        let Some(places) = area.places().filter(|&places| places <= self.dims.box_places) else {
            return Err(StartError::BoxTooLarge);
        };
        if area.index(goal.chunk).is_none() {
            return Err(StartError::GoalOutside);
        }
        self.cost[..places * self.dims.cells_per_place].fill(UNREACHED);
        self.head.fill(NIL);
        self.queued = 0;
        self.now = 0;
        self.settling = None;
        self.area = area;
        self.goal = goal;
        self.phase = Phase::Seeding;
        Ok(())
    }

    /// Takes a finished build into `field`, swapping their slabs, so the complete field stays in use until
    /// this moment.
    pub(crate) fn finish_into(&mut self, field: &mut Field) {
        assert_eq!(self.phase, Phase::Done, "a build is taken when it is done");
        std::mem::swap(&mut self.cost, &mut field.cost);
        field.area = Some(self.area);
        field.goal = Some(self.goal);
        self.phase = Phase::Idle;
    }

    /// Spends at most `budget` units on the build: the graphs it needs, and one for each direction a settled
    /// cell's predecessors are read in.
    pub(crate) fn advance<S: Solids>(
        &mut self,
        graphs: &mut GraphPool,
        places: &impl Places,
        solids: &S,
        budget: &mut u32,
    ) -> Progress {
        if self.phase == Phase::Seeding {
            if !self.seed(graphs, places, solids, budget) {
                return if self.phase == Phase::NoGoal { Progress::NoGoal } else { Progress::Pending };
            }
            self.phase = Phase::Running;
        }
        while self.phase == Phase::Running {
            let Some(settling) = self.settling.or_else(|| self.pop(graphs, places)) else {
                self.phase = Phase::Done;
                break;
            };
            self.settling = Some(settling);
            if !self.read_predecessors(graphs, places, solids, budget) {
                return Progress::Pending;
            }
            self.settling = None;
        }
        match self.phase {
            Phase::Done => Progress::Done,
            Phase::NoGoal => Progress::NoGoal,
            _ => Progress::Idle,
        }
    }

    /// Builds the goal's graph and queues the goal; whether the build can go on.
    fn seed<S: Solids>(&mut self, graphs: &mut GraphPool, places: &impl Places, solids: &S, budget: &mut u32) -> bool {
        let goal = self.goal;
        let Some(slot) = places.slot(goal.chunk) else {
            self.phase = Phase::NoGoal;
            return false;
        };
        if !ensure(graphs, slot, goal.chunk, solids, budget) {
            return false;
        }
        let Some(level) = graphs.level_of(slot, usize::from(goal.column), goal.rest) else {
            self.phase = Phase::NoGoal;
            return false;
        };
        let place = self.area.index(goal.chunk).expect("start checked the goal's place");
        let at = self.dims.index(place, usize::from(goal.column), level);
        self.cost[at] = 0;
        self.link(at, 0);
        true
    }

    /// The next cell to settle, the least cost queued, if any.
    fn pop(&mut self, graphs: &GraphPool, places: &impl Places) -> Option<Settling> {
        while self.queued > 0 {
            let bucket = (self.now % self.ring) as usize;
            let at = self.head[bucket];
            if at == NIL {
                self.now += 1;
                continue;
            }
            self.unlink(at, self.now);
            let at = at as usize;
            let place = at / self.dims.cells_per_place;
            let rest_of = at % self.dims.cells_per_place;
            let (column, level) = (rest_of / self.dims.levels, rest_of % self.dims.levels);
            let chunk = self.area.chunk_at(place);
            let slot = places.slot(chunk).expect("a queued cell's place is held");
            let rest = graphs.column(slot, column)[level].rest;
            return Some(Settling { cost: self.now, chunk, column, rest, direction: 0 });
        }
        None
    }

    /// Reads the settled cell's predecessors in each direction, relaxing them; whether it finished, or ran out
    /// of budget.
    fn read_predecessors<S: Solids>(
        &mut self,
        graphs: &mut GraphPool,
        places: &impl Places,
        solids: &S,
        budget: &mut u32,
    ) -> bool {
        let mut settling = self.settling.expect("a cell is being settled");
        while settling.direction < DIRECTIONS.len() {
            let direction = settling.direction;
            let [dx, dz] = DIRECTIONS[direction];
            let (bx, bz) = (
                i32::try_from(settling.column % EDGE).expect("a column"),
                i32::try_from(settling.column / EDGE).expect("a column"),
            );
            let (ax, az) = (bx - dx, bz - dz);
            let (fx, fz) = (ax.div_euclid(EDGE_I), az.div_euclid(EDGE_I));
            let column = usize::try_from(az.rem_euclid(EDGE_I) * EDGE_I + ax.rem_euclid(EDGE_I)).expect("a column");
            let layer = |dy: i32| ChunkPos::new(settling.chunk.x + fx, settling.chunk.y + dy, settling.chunk.z + fz);
            for dy in -1..=1 {
                let chunk = layer(dy);
                if self.area.index(chunk).is_none() {
                    continue;
                }
                if let Some(slot) = places.slot(chunk)
                    && !ensure(graphs, slot, chunk, solids, budget)
                {
                    self.settling = Some(settling);
                    return false;
                }
            }
            if *budget == 0 {
                self.settling = Some(settling);
                return false;
            }
            *budget -= 1;
            for dy in -1..=1 {
                let chunk = layer(dy);
                let Some(place) = self.area.index(chunk) else { continue };
                let Some(slot) = places.slot(chunk) else { continue };
                let abs = |rest: u8, chunk_y: i32| chunk_y * EDGE_I + i32::from(rest);
                for (level, cell) in graphs.column(slot, column).iter().enumerate() {
                    if cell.target(direction) != Some((-dy, settling.rest)) {
                        continue;
                    }
                    let rise = abs(settling.rest, settling.chunk.y) - abs(cell.rest, chunk.y);
                    let cost = settling.cost + self.class.edge_cost(direction, rise);
                    let at = self.dims.index(place, column, level);
                    if cost < self.cost[at] {
                        if self.cost[at] != UNREACHED {
                            self.unlink(u32::try_from(at).expect("cells fit"), self.cost[at]);
                        }
                        self.cost[at] = cost;
                        self.link(at, cost);
                    }
                }
            }
            settling.direction += 1;
        }
        true
    }

    fn link(&mut self, at: usize, cost: u32) {
        let bucket = (cost % self.ring) as usize;
        let at32 = u32::try_from(at).expect("cells fit");
        let old = self.head[bucket];
        self.next[at] = old;
        self.prev[at] = NIL;
        if old != NIL {
            self.prev[old as usize] = at32;
        }
        self.head[bucket] = at32;
        self.queued += 1;
    }

    fn unlink(&mut self, at: u32, cost: u32) {
        let (next, prev) = (self.next[at as usize], self.prev[at as usize]);
        if prev == NIL {
            self.head[(cost % self.ring) as usize] = next;
        } else {
            self.next[prev as usize] = next;
        }
        if next != NIL {
            self.prev[next as usize] = prev;
        }
        self.queued -= 1;
    }
}

/// Makes sure `slot` holds `chunk`'s finished graph, building it on the budget; whether it does.
fn ensure<S: Solids>(graphs: &mut GraphPool, slot: usize, chunk: ChunkPos, solids: &S, budget: &mut u32) -> bool {
    if graphs.chunk(slot) != Some(chunk) || graphs.state(slot) == SlotState::Empty {
        graphs.assign(slot, chunk);
    }
    graphs.step(slot, solids, budget) == SlotState::Built
}

const _: () = assert!(COLUMNS == EDGE * EDGE);
