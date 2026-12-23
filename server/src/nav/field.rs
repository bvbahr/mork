//! The flow field: for every reachable cell of a box of places, the least route cost from it to a goal cell.
//!
//! It is built backwards over directed edges, Dijkstra from the goal: each cell A that has a legal edge
//! A -> B into a settled B takes B's cost plus that edge's cost, so a drop is followed down and never offered
//! up. Costs are integers in a bucket queue and neighbours are read in a fixed order, so a field is the same
//! on every run and over every split of the work. A build spends at most the units it is given and keeps its
//! place between calls; the goal is the snapshot it started with. A field is keyed by its goal, a place to go
//! to, and knows nothing of who asked for it.
//!
//! A build may be drawn to where its followers stood (`FieldBuild::draw`): cells are then settled by their *key*, the
//! cost and the least a walk from there to those columns can cost. No edge costs less than it brings that down, so a
//! cell is still settled at its final cost. Such a build halts at every plain step past its goal's key for its
//! followers to be looked for, and may end there, short of its box; its field then answers only for keys under the
//! one it ended at, all of which are settled.
//!
//! Graphs are built on demand when the build reaches a place, from the same budget.
//!
//! A build keeps the columns it has read, those it met as not held included, so that a change of ground starts it
//! over only where it reaches one of them. Its owner notes what its followers are looked for in.

use std::alloc::Layout;

use mork_core::movement::Solids;
use mork_core::world::ChunkPos;
use mork_core::world::coords::EDGE;

use super::class::BodyClass;
use super::graph::{Columns, GraphPool, Places};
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

/// The bounds of the columns a build is drawn to, in voxels across (x, z).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    low: [i32; 2],
    high: [i32; 2],
}

impl Near {
    /// Every column: nothing is any way from it, so a key is its cost.
    pub(crate) const NONE: Self = Self { low: [i32::MIN; 2], high: [i32::MAX; 2] };

    /// The bounds of the columns `stood`, each brought into `area`, which holds a key to what the queue's ring and
    /// a field's cost have room for; `NONE` for none.
    pub(crate) fn of(area: FieldBox, stood: impl Iterator<Item = [i32; 2]>) -> Self {
        let first = [area.origin.x * EDGE_I, area.origin.z * EDGE_I];
        let sides = [area.extent[0] * EDGE_I, area.extent[2] * EDGE_I];
        stood
            .map(|at| [0, 1].map(|axis| at[axis].clamp(first[axis], first[axis] + sides[axis] - 1)))
            .map(|at| Self { low: at, high: at })
            .reduce(|near, one| Self {
                low: [0, 1].map(|axis| near.low[axis].min(one.low[axis])),
                high: [0, 1].map(|axis| near.high[axis].max(one.high[axis])),
            })
            .unwrap_or(Self::NONE)
    }

    /// The least a walk from `column` of `chunk` to the bounds can cost, `apart` being the class's `least_apart`.
    fn least(&self, apart: [u32; 2], chunk: ChunkPos, column: usize) -> u32 {
        let column = i32::try_from(column).expect("a column");
        let at = [chunk.x * EDGE_I + column % EDGE_I, chunk.z * EDGE_I + column / EDGE_I];
        let far = |axis: usize| {
            let under = self.low[axis].saturating_sub(at[axis]);
            under.max(at[axis].saturating_sub(self.high[axis])).max(0).unsigned_abs()
        };
        let (most, least) = (far(0).max(far(1)), far(0).min(far(1)));
        apart[0] * (most - least) + apart[1] * least
    }
}

/// What a descent reads costs from: a field, or what a build has settled.
pub(super) trait Costs {
    /// The cost from the cell at `level` of `column` in `chunk`; `UNREACHED` where it does not say.
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32;
}

impl Costs for Field {
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        Field::cost(self, chunk, column, level)
    }
}

impl Costs for FieldBuild {
    fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        self.settled(chunk, column, level).map_or(UNREACHED, |(cost, _)| cost)
    }
}

/// The dimensions of a class's field slabs.
#[derive(Clone, Copy, Debug)]
struct Dims {
    levels: usize,
    cells_per_place: usize,
    box_places: usize,
    /// The class's `least_apart`, which the keys go by.
    apart: [u32; 2],
}

impl Dims {
    fn of(class: &BodyClass, box_places: usize) -> Self {
        let (levels, cells_per_place) = (class.levels(), class.cells_per_place());
        Self { levels, cells_per_place, box_places, apart: class.least_apart() }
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
    /// What its build was drawn to, and the key it stopped at; `UNREACHED` where it searched its whole box.
    near: Near,
    stopped_at: u32,
}

impl Field {
    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        let cost = vec![UNREACHED; dims.cells()].into_boxed_slice();
        Self { dims, area: None, goal: None, cost, near: Near::NONE, stopped_at: UNREACHED }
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

    /// The field a search of the ground as it is makes, for this one's goal, over its box, drawn and stopped as it
    /// was; `None` where the goal is no cell now.
    #[cfg(test)]
    pub(crate) fn rebuilt<S: Solids>(&self, graphs: &mut GraphPool, places: &impl Places, solids: &S) -> Option<Self> {
        let (area, goal) = (self.area?, self.goal?);
        let mut build = FieldBuild::new(graphs.class(), self.dims.box_places);
        build.start(area, goal).expect("the goal is in its box");
        build.draw(self.near);
        loop {
            match build.advance(graphs, places, solids, &mut u32::MAX.clone()) {
                Progress::Look => {
                    let stop = build.now() == self.stopped_at;
                    build.looked(stop);
                }
                Progress::Done => break,
                Progress::Pending => {}
                Progress::NoGoal | Progress::Idle => return None,
            }
        }
        let mut field = Self::new(graphs.class(), self.dims.box_places);
        build.finish_into(&mut field);
        Some(field)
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

    /// Whether its build stopped short of its box, so that a cell it gives no cost for may yet reach the goal.
    pub(crate) fn stopped(&self) -> bool {
        self.stopped_at != UNREACHED
    }

    /// The key its build stopped at, where it stopped.
    #[cfg(test)]
    pub(crate) fn stopped_at(&self) -> Option<u32> {
        self.stopped().then_some(self.stopped_at)
    }

    /// The cost from the cell at `level` of `column` in `chunk`; `UNREACHED` when it cannot reach the goal or
    /// the field does not cover it, by its box or by where its build stopped: a cost past that may be tentative,
    /// and a descent probes neighbours of any cost.
    pub(crate) fn cost(&self, chunk: ChunkPos, column: usize, level: usize) -> u32 {
        let Some(place) = self.area.and_then(|area| area.index(chunk)) else { return UNREACHED };
        let cost = self.cost[self.dims.index(place, column, level)];
        let key = cost.saturating_add(self.near.least(self.dims.apart, chunk, column));
        if key < self.stopped_at { cost } else { UNREACHED }
    }
}

/// How far a build got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    /// Not finished: the budget ran out.
    Pending,
    /// A drawn build is where its followers are looked for (`FieldBuild::looked` says what was found); budget is
    /// left, and nothing of this key or past it is settled.
    Look,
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

/// What the queue gives next.
enum Popped {
    Cell(Settling),
    Look,
    Empty,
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
    near: Near,
    /// The key at which the followers are looked for next, `UNREACHED` for a build that is not drawn.
    next_look: u32,
    /// The key it stopped at, `UNREACHED` until it does.
    stopped_at: u32,
    /// By place of the box, the columns the build has read.
    read: Box<[Columns]>,
}

impl FieldBuild {
    pub(crate) fn new(class: &BodyClass, box_places: usize) -> Self {
        let dims = Dims::of(class, box_places);
        let ring = ring_of(class);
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
            near: Near::NONE,
            next_look: UNREACHED,
            stopped_at: UNREACHED,
            read: vec![Columns::NONE; box_places].into_boxed_slice(),
        }
    }

    /// The bytes a build of `class` over `box_places` places takes: the costs, the queue's links and ring, and the
    /// columns read; `None` where the count overflows.
    pub(crate) fn bytes(class: &BodyClass, box_places: usize) -> Option<usize> {
        let cells = Dims::of(class, box_places).checked_cells()?;
        let ring = usize::try_from(ring_of(class)).ok()?;
        // Three slabs of a cell each (the costs and the queue's links), the ring, and a set of columns a place.
        let slab = Layout::array::<u32>(cells).ok()?.size();
        let beside = Layout::array::<u32>(ring).ok()?.size();
        let beside = beside.checked_add(Layout::array::<Columns>(box_places).ok()?.size())?;
        slab.checked_mul(3)?.checked_add(beside)
    }

    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        (self.cost.len() + self.next.len() + self.prev.len() + self.head.len()) * size_of::<u32>()
            + size_of_val(&*self.read)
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
        self.near = Near::NONE;
        self.next_look = UNREACHED;
        self.stopped_at = UNREACHED;
        self.read[..places].fill(Columns::NONE);
        self.area = area;
        self.goal = goal;
        self.phase = Phase::Seeding;
        Ok(())
    }

    /// Notes that `column` of `chunk` has been read, where it is in the box: held or not, what the build does from
    /// here on rests on it.
    pub(crate) fn note_read(&mut self, chunk: ChunkPos, column: usize) {
        if let Some(place) = self.area.index(chunk) {
            self.read[place].insert(column);
        }
    }

    /// Whether a column that holds any of the voxels from `low` to `high`, both included, has been read since the
    /// build was started.
    pub(crate) fn has_read(&self, low: [i32; 3], high: [i32; 3]) -> bool {
        // A change that does not meet the box is turned away first. Columns are counted from each place's corner, and a
        // change at the far edge of the world is further from one than an `i32` holds; a change that meets the box is no
        // further from it than the box and the change, a chunk and its reach at most, are wide.
        let chunk = |[x, y, z]: [i32; 3]| ChunkPos::new(x, y, z);
        if !self.area.meets(chunk(low.map(|at| at.div_euclid(EDGE_I))), chunk(high.map(|at| at.div_euclid(EDGE_I)))) {
            return false;
        }
        let layers = low[1].div_euclid(EDGE_I)..=high[1].div_euclid(EDGE_I);
        (0..self.area.places().expect("a started build's box")).any(|place| {
            let chunk = self.area.chunk_at(place);
            layers.contains(&chunk.y)
                && self.read[place].meets(Columns::within(chunk, [low[0], low[2]], [high[0], high[2]]))
        })
    }

    /// Draws the build just started to `near`: cells are settled by their keys, and it halts for a look at every
    /// plain step past its goal's.
    pub(crate) fn draw(&mut self, near: Near) {
        assert_eq!(self.phase, Phase::Seeding, "a build is drawn before it is advanced");
        self.near = near;
        self.next_look = 0;
    }

    /// Ends the look `advance` halted for: the build stops here, or goes on to the next.
    pub(crate) fn looked(&mut self, stop: bool) {
        if stop {
            self.stopped_at = self.now;
            self.phase = Phase::Done;
        } else {
            self.next_look += u32::from(self.class.costs.walk);
        }
    }

    /// The key the build has come to: every cell of a lesser one is settled.
    pub(crate) fn now(&self) -> u32 {
        self.now
    }

    /// The goal's key, the least there is.
    pub(crate) fn goal_key(&self) -> u32 {
        let goal = self.goal;
        self.near.least(self.dims.apart, goal.chunk, usize::from(goal.column))
    }

    /// Whether it stopped at a look, short of its box.
    pub(crate) fn stopped(&self) -> bool {
        self.stopped_at != UNREACHED
    }

    /// The cost and key of the cell at `level` of `column` in `chunk`, where that is final: the key is under the one
    /// the build has come to, or the whole box is searched.
    pub(crate) fn settled(&self, chunk: ChunkPos, column: usize, level: usize) -> Option<(u32, u32)> {
        let limit = match self.phase {
            Phase::Running => self.now,
            Phase::Done => self.stopped_at,
            Phase::Idle | Phase::Seeding | Phase::NoGoal => return None,
        };
        let cost = self.cost[self.dims.index(self.area.index(chunk)?, column, level)];
        let key = cost.saturating_add(self.near.least(self.dims.apart, chunk, column));
        (key < limit).then_some((cost, key))
    }

    /// Takes a finished build into `field`, swapping their slabs, so the complete field stays in use until
    /// this moment.
    pub(crate) fn finish_into(&mut self, field: &mut Field) {
        assert_eq!(self.phase, Phase::Done, "a build is taken when it is done");
        std::mem::swap(&mut self.cost, &mut field.cost);
        field.area = Some(self.area);
        field.goal = Some(self.goal);
        field.near = self.near;
        field.stopped_at = self.stopped_at;
        self.phase = Phase::Idle;
    }

    /// Spends at most `budget` units on the build: the columns it needs, and one for each direction a settled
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
            let popped = match self.settling {
                Some(settling) => Popped::Cell(settling),
                None => self.pop(graphs, places),
            };
            let settling = match popped {
                Popped::Cell(settling) => settling,
                // No look begins with the budget spent.
                Popped::Look if *budget == 0 => return Progress::Pending,
                Popped::Look => return Progress::Look,
                Popped::Empty => {
                    self.phase = Phase::Done;
                    break;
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

    /// Builds the goal's column and queues the goal; whether the build can go on.
    fn seed<S: Solids>(&mut self, graphs: &mut GraphPool, places: &impl Places, solids: &S, budget: &mut u32) -> bool {
        let goal = self.goal;
        let Some(slot) = places.slot(goal.chunk) else {
            self.phase = Phase::NoGoal;
            return false;
        };
        if !graphs.ensure(slot, goal.chunk, usize::from(goal.column), solids, budget) {
            return false;
        }
        self.note_read(goal.chunk, usize::from(goal.column));
        let Some(level) = graphs.level_of(slot, usize::from(goal.column), goal.rest) else {
            self.phase = Phase::NoGoal;
            return false;
        };
        let place = self.area.index(goal.chunk).expect("start checked the goal's place");
        let at = self.dims.index(place, usize::from(goal.column), level);
        self.cost[at] = 0;
        self.now = self.goal_key();
        if self.next_look != UNREACHED {
            self.next_look = self.now + u32::from(self.class.costs.walk);
        }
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
            // The layers of chunks a cell that steps up to this one, or drops to it, can rest in: the column is
            // built in each before any is read.
            let rest = i32::from(settling.rest);
            let layers = (rest - self.class.step_layers()).div_euclid(EDGE_I)
                ..=(rest + self.class.drop_layers()).div_euclid(EDGE_I);
            for dy in layers.clone() {
                let chunk = layer(dy);
                if self.area.index(chunk).is_none() {
                    continue;
                }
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
                self.read[place].insert(column);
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
                        let least = self.near.least(self.dims.apart, chunk, column);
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

    fn link(&mut self, at: usize, key: u32) {
        let bucket = (key % self.ring) as usize;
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

    fn unlink(&mut self, at: u32, key: u32) {
        let (next, prev) = (self.next[at as usize], self.prev[at as usize]);
        if prev == NIL {
            self.head[(key % self.ring) as usize] = next;
        } else {
            self.next[prev as usize] = next;
        }
        if next != NIL {
            self.prev[next as usize] = prev;
        }
        self.queued -= 1;
    }
}

/// The buckets a class's queue needs: a queued key is at most an edge past the one being settled, and past it by what
/// the edge leads away from where the build is drawn to, at most the least a diagonal column costs.
fn ring_of(class: &BodyClass) -> u32 {
    class.max_edge_cost() + class.least_apart()[1] + 1
}

const _: () = assert!(COLUMNS == EDGE * EDGE);
