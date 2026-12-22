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
use super::graph::{GraphPool, Places};
use super::proto::SWITCHES;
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

/// Prototype: the columns of the field's box the followers stood in as their build started, and what a column apart
/// costs their class at least. A search drawn to them settles by a cell's *key*: its cost and the least a walk from
/// there to it can cost, so a cell away from them comes later. Building and reading go by this one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Near {
    low: [i32; 2],
    high: [i32; 2],
    apart: [u32; 2],
}

impl Near {
    /// The bounds of the columns `stood`, each brought into `area`, which holds the key to its box; `None` for none.
    pub(crate) fn of(class: &BodyClass, area: FieldBox, stood: impl Iterator<Item = [i32; 2]>) -> Option<Self> {
        let first = [area.origin.x * EDGE_I, area.origin.z * EDGE_I];
        let sides = [area.extent[0] * EDGE_I, area.extent[2] * EDGE_I];
        let within = stood.map(|at| [0, 1].map(|axis| at[axis].clamp(first[axis], first[axis] + sides[axis] - 1)));
        within.map(|at| Self { low: at, high: at, apart: class.least_apart() }).reduce(|near, one| Self {
            low: [0, 1].map(|axis| near.low[axis].min(one.low[axis])),
            high: [0, 1].map(|axis| near.high[axis].max(one.high[axis])),
            apart: near.apart,
        })
    }

    /// The least a walk from there to `column` of `chunk` can cost.
    fn least(&self, chunk: ChunkPos, column: usize) -> u32 {
        let column = i32::try_from(column).expect("a column");
        let at = [chunk.x * EDGE_I + column % EDGE_I, chunk.z * EDGE_I + column / EDGE_I];
        let far = |axis: usize| (self.low[axis] - at[axis]).max(at[axis] - self.high[axis]).max(0).unsigned_abs();
        let (most, least) = (far(0).max(far(1)), far(0).min(far(1)));
        self.apart[0] * (most - least) + self.apart[1] * least
    }
}

/// The same; 0 for a search that is not drawn.
fn least_from(near: Option<Near>, chunk: ChunkPos, column: usize) -> u32 {
    near.map_or(0, |near| near.least(chunk, column))
}

/// A complete field: what a pursuer reads.
pub(crate) struct Field {
    pub(crate) near: Option<Near>,
    dims: Dims,
    area: Option<FieldBox>,
    goal: Option<CellRef>,
    cost: Box<[u32]>,
    /// Prototype: the cost its build stopped at, from which on it answers none, and the box's places it read.
    pub(crate) stopped_at: u32,
    pub(crate) read: u128,
}

/// Prototype: what a descent reads, a field or the settled part of a build.
pub(crate) trait Costs {
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32;
}

impl Costs for Field {
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        Field::cost(self, chunk, column, level)
    }
}

impl Costs for FieldBuild {
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        self.settled(chunk, column, level)
    }
}

/// Prototype: whether a change in the places from `low` to `high` meets a place of `area` that `read` holds.
pub(crate) fn meets_read(area: &FieldBox, read: u128, low: ChunkPos, high: ChunkPos) -> bool {
    if !area.meets(low, high) {
        return false;
    }
    if !SWITCHES.asked {
        return true;
    }
    (0..area.places().expect("a box")).filter(|place| read >> place & 1 == 1).any(|place| {
        let at = area.chunk_at(place);
        (low.x..=high.x).contains(&at.x) && (low.y..=high.y).contains(&at.y) && (low.z..=high.z).contains(&at.z)
    })
}

impl Field {
    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        Self {
            near: None,
            dims,
            area: None,
            goal: None,
            cost: vec![UNREACHED; dims.cells()].into_boxed_slice(),
            stopped_at: UNREACHED,
            read: 0,
        }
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

    /// Prototype: the cells it answers for, each with its cost.
    #[cfg(test)]
    pub(crate) fn answered(&self) -> impl Iterator<Item = (ChunkPos, usize, usize, u32)> + '_ {
        let area = self.area.expect("a placed field has its box");
        let (levels, per_place) = (self.dims.levels, self.dims.cells_per_place);
        let held = area.places().expect("a box") * per_place;
        self.cost[..held].iter().enumerate().filter(|(_, cost)| **cost != UNREACHED).filter_map(move |(index, _)| {
            let (chunk, rest) = (area.chunk_at(index / per_place), index % per_place);
            let (column, level) = (rest / levels, rest % levels);
            Some((chunk, column, level, self.cost(chunk, column, level))).filter(|found| found.3 != UNREACHED)
        })
    }

    /// Prototype: a field held for `goal`, whatever it costs, to time what goes by goals alone.
    pub(crate) fn hold(&mut self, area: FieldBox, goal: CellRef) {
        (self.area, self.goal) = (Some(area), Some(goal));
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
            .map(|place| self.cost[self.dims.index(place, column, level)])
            .filter(|&cost| cost != UNREACHED)
            .filter(|&cost| cost + least_from(self.near, chunk, column) < self.stopped_at)
            .unwrap_or(UNREACHED)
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
    /// Prototype: the box's places it has read, the key it stopped at, and the one it looks at next: once every cell
    /// of a lower key is settled, and before any of that key. The looks lie a plain step apart from the goal's key on.
    read: u128,
    stopped_at: u32,
    next_look: u32,
    /// Units of a look that the budget it was made on did not hold.
    debt: u32,
    near: Option<Near>,
    /// Looks for predecessors in all three layers whatever the switch: the whole field a stopped one is held to.
    pub(crate) all_layers: bool,
}

/// Prototype: what the next cell to settle is, or that a look is due.
enum Popped {
    Cell(Settling),
    Look,
    Empty,
}

/// Prototype: what a look came to: whether the build ends there, and the units it cost.
pub(crate) struct Looked {
    pub enough: bool,
    pub units: u32,
}

impl FieldBuild {
    /// Prototype: the cost of a cell the build in hand has settled; `UNREACHED` for any other.
    pub(crate) fn settled(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        if !matches!(self.phase, Phase::Running | Phase::Done) {
            return UNREACHED;
        }
        let whole = self.phase == Phase::Done && self.stopped_at == UNREACHED;
        self.area
            .index(chunk)
            .map(|place| self.cost[self.dims.index(place, column, level)])
            .filter(|&cost| whole || (cost != UNREACHED && cost + self.least(chunk, column) < self.now))
            .unwrap_or(UNREACHED)
    }

    /// Prototype: the least a walk from the followers to `column` of `chunk` can cost.
    pub(crate) fn least(&self, chunk: ChunkPos, column: usize) -> u32 {
        least_from(self.near, chunk, column)
    }

    /// Prototype: the key every cell below which is settled, and the goal's own.
    pub(crate) fn now(&self) -> u32 {
        self.now
    }

    pub(crate) fn first(&self) -> u32 {
        self.least(self.goal.chunk, usize::from(self.goal.column))
    }

    /// Prototype: the units its looks cost past the budgets they were made on, since they were last taken.
    pub(crate) fn debt(&self) -> u32 {
        self.debt
    }

    pub(crate) fn take_debt(&mut self) -> u32 {
        std::mem::take(&mut self.debt)
    }

    /// The queue's length: one more than the most a key can grow by along one edge, which is what the edge costs and
    /// what the step can add to the least.
    fn ring(class: &BodyClass) -> u32 {
        class.max_edge_cost() + class.least_apart()[1] + 1
    }

    /// Prototype: draws the build just started to those who stood in `near`.
    pub(crate) fn draw_to(&mut self, near: Option<Near>) {
        self.near = near;
    }

    pub(crate) fn read(&self) -> u128 {
        self.read
    }

    pub(crate) fn stopped_at(&self) -> u32 {
        self.stopped_at
    }

    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        let ring = Self::ring(class);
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
            read: 0,
            stopped_at: UNREACHED,
            next_look: 0,
            debt: 0,
            near: None,
            all_layers: false,
        }
    }

    /// The bytes a build of `class` over `box_places` places takes: the costs and the queue's links and ring;
    /// `None` where the count overflows.
    pub(crate) fn bytes(class: &BodyClass, box_places: usize) -> Option<usize> {
        let cells = Dims::of(class, box_places).checked_cells()?;
        let ring = usize::try_from(Self::ring(class)).ok()?;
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
        self.read = 0;
        self.stopped_at = UNREACHED;
        Ok(())
    }

    /// Takes a finished build into `field`, swapping their slabs, so the complete field stays in use until
    /// this moment.
    pub(crate) fn finish_into(&mut self, field: &mut Field) {
        assert_eq!(self.phase, Phase::Done, "a build is taken when it is done");
        std::mem::swap(&mut self.cost, &mut field.cost);
        field.area = Some(self.area);
        field.goal = Some(self.goal);
        field.stopped_at = self.stopped_at;
        field.read = self.read;
        field.near = self.near;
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
        self.advance_until(graphs, places, solids, budget, |_, _, _| Looked { enough: false, units: 0 })
    }

    /// Prototype: `advance`, with a `look` at each plain step, which says whether to stop there. None begins with
    /// nothing left of the budget. One begun is finished, and what it costs past the budget is owed.
    pub(crate) fn advance_until<S: Solids>(
        &mut self,
        graphs: &mut GraphPool,
        places: &impl Places,
        solids: &S,
        budget: &mut u32,
        mut look: impl FnMut(&Self, &mut GraphPool, &mut u32) -> Looked,
    ) -> Progress {
        if self.phase == Phase::Seeding {
            if !self.seed(graphs, places, solids, budget) {
                return if self.phase == Phase::NoGoal { Progress::NoGoal } else { Progress::Pending };
            }
            self.phase = Phase::Running;
        }
        while self.phase == Phase::Running {
            let popped = match self.settling {
                Some(settling) => Popped::Cell(settling),
                None => self.pop(graphs, places),
            };
            let settling = match popped {
                Popped::Cell(settling) => settling,
                Popped::Empty => {
                    self.phase = Phase::Done;
                    break;
                }
                Popped::Look if *budget == 0 => return Progress::Pending,
                Popped::Look => {
                    let looked = look(self, graphs, budget);
                    let paid = looked.units.min(*budget);
                    *budget -= paid;
                    self.debt += looked.units - paid;
                    if looked.enough {
                        self.stopped_at = self.now;
                        self.phase = Phase::Done;
                        break;
                    }
                    self.next_look += u32::from(self.class.costs.walk);
                    continue;
                }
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
        self.read |= 1 << self.area.index(goal.chunk).expect("start checked the goal's place");
        if !graphs.ensure(slot, goal.chunk, usize::from(goal.column), solids, budget) {
            return false;
        }
        let Some(level) = graphs.level_of(slot, usize::from(goal.column), goal.rest) else {
            self.phase = Phase::NoGoal;
            return false;
        };
        let place = self.area.index(goal.chunk).expect("start checked the goal's place");
        let at = self.dims.index(place, usize::from(goal.column), level);
        self.cost[at] = 0;
        self.now = self.least(goal.chunk, usize::from(goal.column));
        self.next_look = self.now + u32::from(self.class.costs.walk);
        self.link(at, self.now);
        true
    }

    /// The next cell to settle, the least key queued, if any, or the look that comes before it.
    fn pop(&mut self, graphs: &GraphPool, places: &impl Places) -> Popped {
        while self.queued > 0 {
            if self.now == self.next_look {
                return Popped::Look;
            }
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
            return Popped::Cell(Settling { cost: self.cost[at], chunk, column, rest, direction: 0 });
        }
        Popped::Empty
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
            let rest = i32::from(settling.rest);
            // The layers a cell that steps up to this one, or drops to it, can rest in.
            let layers = if SWITCHES.layers && !self.all_layers {
                (rest - self.class.step_layers()).div_euclid(EDGE_I)
                    ..=(rest + self.class.drop_layers()).div_euclid(EDGE_I)
            } else {
                -1..=1
            };
            for dy in layers.clone() {
                let chunk = layer(dy);
                let Some(place) = self.area.index(chunk) else { continue };
                self.read |= 1 << place;
                if let Some(slot) = places.slot(chunk)
                    && !graphs.ensure(slot, chunk, column, solids, budget)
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
            for dy in layers {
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
                        let least = self.least(chunk, column);
                        if self.cost[at] != UNREACHED {
                            self.unlink(u32::try_from(at).expect("cells fit"), self.cost[at] + least);
                        }
                        self.cost[at] = cost;
                        self.link(at, cost + least);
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

const _: () = assert!(COLUMNS == EDGE * EDGE);
