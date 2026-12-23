//! Who follows which flow field: the policy that turns pursuers' remembered places into routes (DESIGN.md, Flow
//! fields per remembered place), over 1a's graphs and builds.
//!
//! A pursuer's goal is the cell its remembered place falls in. Each body class keeps a bounded pool of field
//! slots, each a complete field for one goal, and builds one field at a time into a slab of its own, so a
//! complete field stays in use until its replacement is finished. A pursuer asks for its goal in a fixed order: a
//! complete slot with that goal, then the build in progress (joining its cohort, which adopts the field when it
//! is complete), then the table of wanted goals, which the next build is taken from: the one whose pursuers have
//! together waited longest for a route to it. A build that its whole cohort has left is dropped. A finished build is placed
//! by four rules, in order: a slot already holding the goal, a free slot, a slot whose followers are all in the
//! cohort, else the slot with the fewest followers outside it, which lose their route (counted) and steer until
//! they are given another.
//!
//! A build is drawn to where its cohort stood as it started, and looks for them as it goes, at every plain step past
//! its goal's key. It ends once it has settled six plain steps past its farthest follower's key, with all found, or
//! with some found while a pursuer without a route waits for another goal (DESIGN.md, A field stops at its
//! followers). A member of the cohort reads the build where its cell is settled, ahead of any field it follows. A
//! pursuer whom a stopped field of its goal gives no heading marks that slot, which is then built again in its turn.
//!
//! A follower's cell is looked up within its field's box, among built columns. Where the lookup comes first to a
//! held column that is not built, it asks for it, and the column is built on the budget before the builds go on.
//!
//! A change of ground makes stale the columns it can reach, marks dirty the fields over it (a dirty slot is
//! rebuilt, and followed in the meantime) and restarts a build that has read one of them: an edit reaches by its
//! footprint across corners and layers, a place given to another chunk by that of each chunk's whole box. The tick
//! works in a fixed order, by index and id, from a work budget the content sets, and allocates nothing
//! (D-PSG42SGCEEZ762OS, D-276Z5EFVMZJ73CIW).

use std::cmp::Reverse;

use crate::actors::ActorHandle;
use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntTable, MORK_MAX_ACTOR_KINDS, MorkHabitusTable, ServerConfig};
use mork_core::movement::{MoveInput, Solids};
use mork_core::world::ChunkPos;

use super::class::{BodyClass, BodyClasses, EdgeCosts};
use super::descent::{Standing, descend, narrow_within, target};
use super::field::{CellRef, Costs, Field, FieldBox, FieldBuild, Near, Progress, UNREACHED};
use super::graph::{Cell, GraphPool, Places, column_cells, columns_near, standing_at};
use super::separation::{Crowd, Spacing, moved};
use super::sizing::{NavLimits, NavSizing, SizingError};
use super::{COLUMNS, DIRECTIONS, EDGE_I};
use crate::stats::NavStats;

/// What routing asks of residency beyond `Places`: how many places it holds, and which chunk each holds.
pub(crate) trait Held: Places + Solids {
    fn places(&self) -> usize;
    fn chunk_at(&self, place: usize) -> Option<ChunkPos>;
}

/// The most cells a column holds, for the stack buffer a goal's lookup finds them in.
const MOST_LEVELS: usize = 8;

/// The plain steps a build settles past its farthest follower's key before it ends, for what they walk meanwhile.
const STEPS_PAST: u32 = 6;

/// A mob that wants a route: its kind, the actor it hunts, the place it remembers it at, and where it stands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Want {
    pub(crate) kind: u8,
    /// The hunted actor, by its generational handle: a mob that turns to another has no use for the route it had.
    pub(crate) target: ActorHandle,
    pub(crate) place: MorkPosition,
    pub(crate) at: MorkPosition,
}

/// A pursuer's hold on a route: the tick it was given its field, where it follows one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pursuing {
    pub(crate) route_since: Option<u64>,
}

/// Where a pursuer's route says to go next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Heading {
    /// To this cell's anchor: the next on the route.
    Toward(MorkPosition),
    /// The pursuer stands in its route's goal: it goes on as a steerer does.
    Arrived,
    /// There is no route to follow, the way it names is not there, or the ground that says where it stands is not
    /// built yet: it steers straight, and the case is counted.
    Lost,
}

/// The sizes and classes of a world's navigation, decided once from the content (`Routes::new` makes the slabs
/// from it, and the block's accounting counts them from it).
#[derive(Debug)]
pub(crate) struct Plan {
    classes: BodyClasses,
    class_of_kind: [Option<u8>; MORK_MAX_ACTOR_KINDS],
    sizing: NavSizing,
    work_per_tick: u32,
    /// What each navigating kind asks of its pack, and the widest of the distances: the grid's cell.
    spacing: [Option<Spacing>; MORK_MAX_ACTOR_KINDS],
    cell_m: f32,
}

impl Plan {
    /// The plan for `content` over `places` residency places, or `None` where no kind navigates; fails where
    /// the content's bodies or sizes pass a bound of the mechanism.
    pub(crate) fn of(
        content: &ServerConfig,
        places: usize,
        habitus: &MorkHabitusTable,
        hunt: &HuntTable,
    ) -> Result<Option<Self>, SizingError> {
        if !hunt.navigates() {
            return Ok(None);
        }
        let limits = content.navigation().ok_or(SizingError::Empty)?;
        let mut bodies = Vec::new();
        let mut spacing = [None; MORK_MAX_ACTOR_KINDS];
        for kind in 0..MORK_MAX_ACTOR_KINDS {
            let kind = u8::try_from(kind).expect("a kind number is a byte");
            if let (Some(navigation), Some(habitus)) = (hunt.navigation(kind), habitus.of(kind)) {
                spacing[usize::from(kind)] = Some(Spacing::of(&navigation));
                let costs = EdgeCosts {
                    walk: navigation.walk_cost,
                    diagonal: navigation.diagonal_cost,
                    rise: navigation.rise_cost,
                    drop: navigation.drop_cost,
                };
                bodies.push((kind, BodyClass { habitus: *habitus, drop_limit_m: navigation.drop_limit_m, costs }));
            }
        }
        let classes = BodyClasses::of(bodies.iter().map(|&(_, body)| body));
        let mut class_of_kind = [None; MORK_MAX_ACTOR_KINDS];
        for (kind, body) in &bodies {
            let class = classes.class_of(body).expect("a body is in the classes made of it");
            class_of_kind[usize::from(*kind)] = Some(u8::try_from(class).map_err(|_| SizingError::TooManyClasses)?);
        }
        let side = |side: u32| i32::try_from(side).map_err(|_| SizingError::TooLarge);
        let field_box = [side(limits.field_box[0])?, side(limits.field_box[1])?, side(limits.field_box[2])?];
        let fields = usize::try_from(limits.fields).map_err(|_| SizingError::TooLarge)?;
        let sizing = NavSizing::new(&classes, NavLimits { places, field_box, fields })?;
        if sizing.limits().fields > usize::from(u8::MAX) {
            return Err(SizingError::TooLarge);
        }
        let cell_m = spacing.iter().flatten().map(Spacing::distance_m).fold(0.0, f32::max);
        Ok(Some(Self { classes, class_of_kind, sizing, work_per_tick: limits.work_per_tick, spacing, cell_m }))
    }

    /// A plan for the bodies `bodies`, the kinds numbered as they stand, over `places` places, without a pack.
    #[cfg(test)]
    pub(crate) fn of_bodies(bodies: &[BodyClass], places: usize) -> Self {
        let classes = BodyClasses::of(bodies.iter().copied());
        let sizing = NavSizing::new(&classes, NavLimits { places, field_box: [3, 3, 3], fields: 2 }).expect("small");
        let mut class_of_kind = [None; MORK_MAX_ACTOR_KINDS];
        for (kind, body) in bodies.iter().enumerate() {
            class_of_kind[kind] = classes.class_of(body).map(|class| u8::try_from(class).expect("a few classes"));
        }
        Self {
            classes,
            class_of_kind,
            sizing,
            work_per_tick: 1 << 20,
            spacing: [None; MORK_MAX_ACTOR_KINDS],
            cell_m: 1.0,
        }
    }

    /// The bytes `Routes::new` allocates for `actors` actor slots: the slabs sizing counts and the tables beside
    /// them.
    pub(crate) fn bytes(&self, actors: usize) -> usize {
        let limits = self.sizing.limits();
        self.sizing.bytes()
            + self.classes.len()
                * (size_of::<Pool>() + limits.fields * size_of::<Slot>() + actors * size_of::<Wanted>())
            + actors * (size_of::<Pursuer>() + size_of::<Found>())
            + Crowd::bytes(actors)
            + limits.places * size_of::<Option<ChunkPos>>()
    }
}

/// A lookup's answer for a place, by the class it was asked for.
#[derive(Clone, Copy)]
struct Found {
    class: u8,
    place: MorkPosition,
    goal: Option<CellRef>,
}

/// A complete field and who follows it.
struct Slot {
    field: Field,
    /// The tick the world changed under the field, until a build replaces it.
    dirty_since: Option<u64>,
    /// The tick a pursuer of its goal first had no heading from it, its build having stopped short of its box.
    missed_since: Option<u64>,
    followers: u32,
}

/// The build in progress, or finished and not yet placed.
#[derive(Clone, Copy)]
struct Run {
    goal: CellRef,
    /// The tick it was started on.
    started: u64,
    done: bool,
    /// The world changed under it: it starts again.
    dirty: bool,
}

/// A goal that pursuers wait for a build of, and since when.
#[derive(Clone, Copy)]
struct Wanted {
    goal: CellRef,
    since: u64,
    live: bool,
}

/// One body class's graphs, field slots, build and table of wanted goals.
struct Pool {
    graphs: GraphPool,
    slots: Box<[Slot]>,
    build: FieldBuild,
    run: Option<Run>,
    wanted: Box<[Wanted]>,
    wanted_len: usize,
    field_box: [i32; 3],
    /// The greatest key at which the build in hand has found a follower.
    farthest: Option<u32>,
    /// The units looks have cost past a tick's budget, which the ticks after pay before other work.
    debt: u32,
}

/// What routing knows of a mob that has a target.
#[derive(Clone, Copy)]
struct Pursuer {
    active: bool,
    class: u8,
    /// The actor it hunts: its route and cohort are for that actor's places, and are dropped for another's.
    target: ActorHandle,
    /// The place `goal` was looked up for.
    place: MorkPosition,
    /// `goal` is what a lookup of `place` finds now, none included: false once a change of ground reaches it.
    current: bool,
    goal: Option<CellRef>,
    route: Option<u8>,
    route_since: u64,
    /// Whether it is in the cohort of the build in progress.
    cohort: Cohort,
    /// The tick its heading found a narrow cell within its kind's `squeeze_cells`: it is bound for a passage one
    /// lane wide on that tick (a tick it read no heading is not).
    bound_at: Option<u64>,
    /// The tick `separated` last left its push out because it was bound, the pack pushing it.
    spared_at: Option<u64>,
    /// The ticks it has had no route to its goal. A route to that goal ends the wait, and so does a turn that was
    /// given to it and that it left: one in a build's cohort whose goal becomes none, or who turns to another
    /// target whose goal is not the build's.
    waited: u32,
    /// Where it stands this tick.
    at: MorkPosition,
    /// The box its heading came to ground not built in, until that ground is asked of the budget.
    asks: Option<Ask>,
    /// What the hunts read, which the server keeps nothing of: the ticks its heading was asked and gave a way.
    #[cfg(test)]
    asked_at: u64,
    #[cfg(test)]
    headed_at: u64,
}

const IDLE: Pursuer = Pursuer {
    active: false,
    class: 0,
    target: ActorHandle::NONE,
    place: MorkPosition { chunk: [0; 3], offset: [0.0; 3] },
    current: false,
    goal: None,
    route: None,
    route_since: 0,
    cohort: Cohort::Out,
    bound_at: None,
    spared_at: None,
    waited: 0,
    at: MorkPosition { chunk: [0; 3], offset: [0.0; 3] },
    asks: None,
    #[cfg(test)]
    asked_at: 0,
    #[cfg(test)]
    headed_at: 0,
};

/// The box a lookup came to ground not built in: that of a slot's field, or of the build in hand.
#[derive(Clone, Copy)]
enum Ask {
    Slot(u8),
    Build,
}

/// A pursuer's part in the build in hand. A member of its cohort takes the field when it is placed, as a route to go
/// by until the goal it has now is built for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cohort {
    Out,
    /// A member the build, as it was last started, has not found: it is looked for.
    Sought,
    /// A member it has found: it is not looked for again, wherever it walks.
    Found,
}

impl Pursuer {
    fn in_cohort(&self) -> bool {
        self.cohort != Cohort::Out
    }

    /// Takes it into the cohort of the build in hand, or out of it. One who joins is not found yet.
    fn set_cohort(&mut self, member: bool) {
        self.cohort = match (member, self.cohort) {
            (false, _) => Cohort::Out,
            (true, Cohort::Out) => Cohort::Sought,
            (true, held) => held,
        };
    }
}

/// Navigation's state for a block: the pools of the body classes, a record of each mob's route, and the places'
/// chunks as last seen.
pub(crate) struct Routes {
    pools: Box<[Pool]>,
    class_of_kind: [Option<u8>; MORK_MAX_ACTOR_KINDS],
    work_per_tick: u32,
    pursuers: Box<[Pursuer]>,
    /// The pack's places this tick, and what each kind asks of its pack.
    crowd: Crowd,
    spacing: [Option<Spacing>; MORK_MAX_ACTOR_KINDS],
    /// The chunk each place held when routing last looked, to find what was given to another.
    mirror: Box<[Option<ChunkPos>]>,
    /// The goals looked up this tick, which pursuers of one class and one place share: room for each pursuer to
    /// remember a place of its own, so nothing is put out. The first `found_len` are this tick's.
    found: Box<[Found]>,
    found_len: usize,
    now: u64,
    stats: NavStats,
}

impl Routes {
    pub(crate) fn new(plan: &Plan, actors: usize) -> Self {
        let limits = *plan.sizing.limits();
        let box_places = plan.sizing.box_places();
        let pools = (0..plan.classes.len())
            .map(|class| {
                let body = *plan.classes.get(class);
                Pool {
                    graphs: GraphPool::new(body, limits.places),
                    slots: (0..limits.fields)
                        .map(|_| Slot {
                            field: Field::new(&body, box_places),
                            dirty_since: None,
                            missed_since: None,
                            followers: 0,
                        })
                        .collect(),
                    build: FieldBuild::new(&body, box_places),
                    run: None,
                    wanted: vec![Wanted { goal: NO_GOAL, since: 0, live: false }; actors].into_boxed_slice(),
                    wanted_len: 0,
                    field_box: limits.field_box,
                    farthest: None,
                    debt: 0,
                }
            })
            .collect();
        Self {
            pools,
            class_of_kind: plan.class_of_kind,
            work_per_tick: plan.work_per_tick,
            pursuers: vec![IDLE; actors].into_boxed_slice(),
            crowd: Crowd::new(actors, plan.cell_m),
            spacing: plan.spacing,
            mirror: vec![None; limits.places].into_boxed_slice(),
            found: vec![Found { class: 0, place: IDLE.place, goal: None }; actors].into_boxed_slice(),
            found_len: 0,
            now: 0,
            stats: NavStats::default(),
        }
    }

    /// Whether mobs of `kind` follow routes.
    pub(crate) fn navigates(&self, kind: u8) -> bool {
        self.class_of_kind.get(usize::from(kind)).is_some_and(Option::is_some)
    }

    pub(crate) fn stats(&self) -> NavStats {
        NavStats { separation_candidates: self.crowd.reads(), ..self.stats }
    }

    /// Starts a tick's pack: the pursuers that join it, from where they stand now, are the ones that push and are
    /// pushed this tick.
    pub(crate) fn gather_pack(&mut self) {
        self.crowd.clear();
    }

    /// Adds mob `id`, of `kind`, standing at `position`, to the pack, if its kind navigates.
    pub(crate) fn join_pack(&mut self, kind: u8, id: u16, position: &MorkPosition) {
        if self.navigates(kind) {
            self.crowd.join(id, *position);
        }
    }

    /// `wish`, the move mob `id` of `kind` at `position` wants, with the push of the pack's others joined to it.
    pub(crate) fn separated(&mut self, kind: u8, id: u16, position: &MorkPosition, wish: MoveInput) -> MoveInput {
        let Some(spacing) =
            self.spacing.get(usize::from(kind)).copied().flatten().filter(|spacing| spacing.weight() > 0.0)
        else {
            return wish;
        };
        let push = self.crowd.push(id, position, &spacing);
        // A pursuer bound for a passage one lane wide moves by its wish alone where the pack pushes it, so that the
        // pack queues at the door by place and goes through it in file.
        let pursuer = &mut self.pursuers[usize::from(id)];
        let (moved, spared) = moved(wish, push, spacing.weight(), pursuer.bound_at == Some(self.now));
        if spared {
            pursuer.spared_at = Some(self.now);
            self.stats.separation_spared += 1;
        }
        moved
    }

    /// The first part of routing's tick, before the mobs step: sees which places were given to other chunks,
    /// and finds the goal of each pursuer in `wants` (by actor id).
    pub(crate) fn find_goals<W: Held>(&mut self, world: &W, tick: u64, wants: impl Fn(usize) -> Option<Want>) {
        self.now = tick;
        self.sense_places(world);
        self.refresh(world, &wants);
    }

    /// The rest of the tick: class by class from a place that turns each tick, builds what its followers have asked
    /// for, places what builds have finished, gives each pursuer the route its goal asks for, and spends
    /// what is left of the budget on the next build. It goes by the goals `find_goals` left, so no edit may be
    /// told between the two.
    pub(crate) fn build<W: Held>(&mut self, world: &W) {
        let tick = self.now;
        let start = self.work_per_tick;
        let mut budget = start;
        let classes = self.pools.len();
        let first = usize::try_from(tick % classes as u64).expect("a class number");
        for turn in 0..classes {
            let class = (first + turn) % classes;
            let pool = &mut self.pools[class];
            let class = u8::try_from(class).expect("a class number is a byte");
            step_class(pool, &mut self.pursuers, class, world, tick, &mut budget, &mut self.stats);
        }
        self.stats.work_units += u64::from(start - budget);
        self.stats.graph_units = self.pools.iter().map(|pool| pool.graphs.paid_units()).sum();
        self.stats.columns_built = self.pools.iter().map(|pool| pool.graphs.columns_built()).sum();
        self.gauge(tick);
    }

    fn gauge(&mut self, tick: u64) {
        self.stats.tick = tick;
        let slots = self.pools.iter().flat_map(|pool| pool.slots.iter());
        self.stats.slots_in_use =
            u32::try_from(slots.filter(|slot| slot.field.goal().is_some()).count()).unwrap_or(u32::MAX);
        self.stats.wanted_goals =
            u32::try_from(self.pools.iter().map(|pool| pool.wanted_len).sum::<usize>()).unwrap_or(u32::MAX);
        self.stats.oldest_route_ticks = self
            .pursuers
            .iter()
            .filter(|pursuer| pursuer.active && pursuer.route.is_some())
            .map(|pursuer| tick - pursuer.route_since)
            .max()
            .unwrap_or(0);
    }

    /// Finds the places that now hold another chunk (or none) and drops what was built over the old: the place's
    /// own graph, the columns of the chunks around either chunk that reach into it, and the fields that cover
    /// them.
    fn sense_places<W: Held>(&mut self, world: &W) {
        for at in 0..self.mirror.len().min(world.places()) {
            let now = world.chunk_at(at);
            let before = std::mem::replace(&mut self.mirror[at], now);
            if now == before {
                continue;
            }
            for pool in &mut self.pools {
                pool.graphs.release(at);
            }
            for chunk in [before, now].into_iter().flatten() {
                let low = [chunk.x, chunk.y, chunk.z].map(|at| at * EDGE_I);
                self.changed(world, low, low.map(|at| at + EDGE_I - 1));
            }
        }
    }

    /// Notes that the voxel at `voxel` was edited: the columns that read it are stale, the fields that cover them
    /// are dirty, and the goals found in them are looked up again. Each class reaches as far as its box does,
    /// around corners and over and under layers.
    pub(crate) fn edited<W: Held>(&mut self, world: &W, voxel: [i32; 3]) {
        self.changed(world, voxel, voxel);
    }

    /// The voxels from `low` to `high` may be other than they were.
    fn changed<W: Held>(&mut self, world: &W, low: [i32; 3], high: [i32; 3]) {
        for (class, pool) in self.pools.iter_mut().enumerate() {
            let (low, high) = reach_of(pool.graphs.class(), low, high);
            pool.invalidate(world, low, high, self.now);
            forget_goals(&mut self.pursuers, class, pool.graphs.class(), chunk_of(low), chunk_of(high));
        }
    }

    /// The cell a fresh lookup finds for the place `place` of a mob of `kind`.
    #[cfg(test)]
    pub(crate) fn fresh_goal<W: Held>(&self, world: &W, kind: u8, place: &MorkPosition) -> Option<CellRef> {
        let class = self.class_of_kind[usize::from(kind)].expect("a navigating kind");
        goal_cell(self.pools[usize::from(class)].graphs.class(), place, world)
    }

    /// The cells of the graph of class `class` in `column` of `chunk`, if that column is built.
    #[cfg(test)]
    pub(crate) fn cells_of<W: Held>(
        &self,
        world: &W,
        class: usize,
        chunk: ChunkPos,
        column: usize,
    ) -> Option<Vec<Cell>> {
        let graphs = &self.pools[class].graphs;
        let place = world.slot(chunk).filter(|&place| graphs.ready(place, chunk, column))?;
        Some(graphs.column(place, column).to_vec())
    }

    /// What mob `id` holds of a route, where it pursues.
    pub(crate) fn pursuit(&self, id: usize) -> Option<Pursuing> {
        let pursuer = self.pursuers[id];
        pursuer.active.then(|| Pursuing { route_since: pursuer.route.map(|_| pursuer.route_since) })
    }

    /// For each of `mobs`, by its id and where it stands, whether a whole field of the goal it holds, built aside
    /// and on no budget, gives it a heading; `None` where it holds none. Routing and its graphs are left as they
    /// are.
    #[cfg(test)]
    pub(crate) fn would_head<W: Held>(&self, world: &W, mobs: &[(usize, MorkPosition)]) -> Vec<Option<bool>> {
        let mut graphs: Vec<Option<GraphPool>> = self.pools.iter().map(|_| None).collect();
        let mut whole: Vec<(u8, CellRef, FieldBuild)> = Vec::new();
        mobs.iter()
            .map(|(id, position)| {
                let pursuer = &self.pursuers[*id];
                let goal = pursuer.goal?;
                let pool = &self.pools[usize::from(pursuer.class)];
                let graphs = graphs[usize::from(pursuer.class)]
                    .get_or_insert_with(|| GraphPool::new(*pool.graphs.class(), world.places()));
                let area = pool.box_around(&goal);
                let held = |(class, held, _): &(u8, CellRef, FieldBuild)| (*class, *held) == (pursuer.class, goal);
                let at = whole.iter().position(held).unwrap_or_else(|| {
                    let mut build = FieldBuild::new(graphs.class(), area.places().expect("a box"));
                    build.start(area, goal).expect("the goal is in its box");
                    while build.advance(graphs, world, world, &mut u32::MAX.clone()) == Progress::Pending {}
                    whole.push((pursuer.class, goal, build));
                    whole.len() - 1
                });
                build_asked(graphs, area, position, world, &mut u32::MAX.clone());
                let build = &whole[at].2;
                Some(match stands(graphs, area, position, world) {
                    Stands::In(from) => build.cost(from.chunk, from.column, from.level) != UNREACHED,
                    Stands::Unbuilt { .. } | Stands::Nowhere => false,
                })
            })
            .collect()
    }

    /// The route mob `id` follows: the slot's number.
    #[cfg(test)]
    pub(crate) fn route_of(&self, id: usize) -> Option<u8> {
        self.pursuers[id].route
    }

    /// The cell mob `id` wants a route to now.
    #[cfg(test)]
    pub(crate) fn goal_of(&self, id: usize) -> Option<CellRef> {
        self.pursuers[id].goal
    }

    /// Where the crowd stood mob `id` when the tick's pack was gathered, if its heading found a narrow cell within
    /// its kind's `squeeze_cells` this tick: it was bound for the passage.
    #[cfg(test)]
    pub(crate) fn bound_from(&self, id: usize) -> Option<MorkPosition> {
        (self.pursuers[id].bound_at == Some(self.now)).then(|| self.crowd.place(id))
    }

    /// Where the crowd stood mob `id` when its push was read, if `separated` left that push out this tick: kept
    /// until the next tick's gathering.
    #[cfg(test)]
    pub(crate) fn spared_from(&self, id: usize) -> Option<MorkPosition> {
        (self.pursuers[id].spared_at == Some(self.now)).then(|| self.crowd.place(id))
    }

    /// The cell the field mob `id` follows leads to.
    #[cfg(test)]
    pub(crate) fn route_goal_of(&self, id: usize) -> Option<CellRef> {
        let pursuer = self.pursuers[id];
        let slot = pursuer.route.filter(|_| pursuer.active)?;
        self.pools[usize::from(pursuer.class)].slots[usize::from(slot)].field.goal()
    }

    /// The cost, in the field mob `id` follows, from the cell standing at `position` stands in: `UNREACHED` where
    /// the field cannot reach it. `None` where the mob follows no field or its lookup finds no cell there.
    #[cfg(test)]
    pub(crate) fn cost_at<W: Held>(&self, id: usize, position: &MorkPosition, world: &W) -> Option<u32> {
        let pursuer = self.pursuers[id];
        let pool = &self.pools[usize::from(pursuer.class)];
        let field = &pool.slots[usize::from(pursuer.route.filter(|_| pursuer.active)?)].field;
        let Stands::In(at) = stands(&pool.graphs, field.area()?, position, world) else { return None };
        Some(field.cost(at.chunk, at.column, at.level))
    }

    /// Builds, unbudgeted and outside the tick, every column of every held place of the box a build of a field for
    /// the place `goal` of a mob of `kind` covers: a superset of what that build can ask for. In how many places it
    /// built any.
    #[cfg(test)]
    pub(crate) fn warm_box<W: Held>(&mut self, world: &W, kind: u8, goal: &MorkPosition) -> usize {
        let class = self.class_of_kind[usize::from(kind)].expect("a navigating kind");
        let pool = &mut self.pools[usize::from(class)];
        let goal = goal_cell(pool.graphs.class(), goal, world).expect("the goal is a cell");
        let mut built = 0;
        for (place, chunk) in pool.held_box(&goal, world).collect::<Vec<_>>() {
            built += usize::from(build_place(&mut pool.graphs, place, chunk, world));
        }
        built
    }

    /// Builds, unbudgeted and outside the tick, the ground that a field for the place `goal` of a mob of `kind`,
    /// searched over its whole box, asks for: the field itself is dropped.
    #[cfg(test)]
    pub(crate) fn warm_field<W: Held>(&mut self, world: &W, kind: u8, goal: &MorkPosition) {
        let class = self.class_of_kind[usize::from(kind)].expect("a navigating kind");
        let pool = &mut self.pools[usize::from(class)];
        assert!(pool.run.is_none(), "no build is in hand");
        let goal = goal_cell(pool.graphs.class(), goal, world).expect("the goal is a cell");
        pool.build.start(pool.box_around(&goal), goal).expect("a box centred on the goal holds it");
        let done = pool.build.advance(&mut pool.graphs, world, world, &mut u32::MAX.clone());
        assert_eq!(done, Progress::Done, "an unbudgeted search finishes");
        pool.build.cancel();
    }

    /// Builds, unbudgeted, what the lookup of one who stands at `position` in the box of mob `id`'s route asks for.
    #[cfg(test)]
    pub(crate) fn answer_for<W: Held>(&mut self, id: usize, position: &MorkPosition, world: &W) {
        let pursuer = self.pursuers[id];
        let pool = &mut self.pools[usize::from(pursuer.class)];
        let area = pool.slots[usize::from(pursuer.route.expect("a route"))].field.area().expect("a field");
        build_asked(&mut pool.graphs, area, position, world, &mut u32::MAX.clone());
    }

    /// The chunks of the box a field for the place `goal` of a mob of `kind` covers that are held and have a
    /// column that is not built.
    #[cfg(test)]
    pub(crate) fn unbuilt_in_box<W: Held>(&self, world: &W, kind: u8, goal: &MorkPosition) -> Vec<ChunkPos> {
        let pool = &self.pools[usize::from(self.class_of_kind[usize::from(kind)].expect("a navigating kind"))];
        let goal = goal_cell(pool.graphs.class(), goal, world).expect("the goal is a cell");
        pool.held_box(&goal, world)
            .filter(|&(place, chunk)| !(0..COLUMNS).all(|column| pool.graphs.ready(place, chunk, column)))
            .map(|(_, chunk)| chunk)
            .collect()
    }

    /// What `new` made, slab by slab: every field of the tables is named, so that a new one cannot go uncounted.
    #[cfg(test)]
    pub(crate) fn allocated_bytes(&self) -> usize {
        let Self {
            pools,
            class_of_kind: _,
            work_per_tick: _,
            pursuers,
            crowd: _,
            spacing: _,
            mirror,
            found,
            found_len: _,
            now: _,
            stats: _,
        } = self;
        let of_pool = |pool: &Pool| {
            let Pool { graphs, slots, build, run: _, wanted, wanted_len: _, field_box: _, farthest: _, debt: _ } = pool;
            graphs.allocated_bytes()
                + slots.iter().map(|slot| slot.field.allocated_bytes()).sum::<usize>()
                + size_of_val(&**slots)
                + build.allocated_bytes()
                + size_of_val(&**wanted)
        };
        size_of_val(&**pools)
            + pools.iter().map(of_pool).sum::<usize>()
            + size_of_val(&**pursuers)
            + size_of_val(&**found)
            + Crowd::bytes(pursuers.len())
            + size_of_val(&**mirror)
    }

    /// Whether the build in hand, as it was last started, has found mob `id`.
    #[cfg(test)]
    pub(crate) fn found(&self, id: usize) -> bool {
        self.pursuers[id].cohort == Cohort::Found
    }

    /// The units the looks of class `class` have yet to be paid.
    #[cfg(test)]
    pub(crate) fn debt(&self, class: usize) -> u32 {
        self.pools[class].debt
    }

    /// The goal of the build of class `class` and the key it has come to.
    #[cfg(test)]
    pub(crate) fn build_of(&self, class: usize) -> Option<(CellRef, u32)> {
        let pool = &self.pools[class];
        pool.run.map(|run| (run.goal, pool.build.now()))
    }

    /// The key at which the build of the field mob `id` follows stopped, where it did.
    #[cfg(test)]
    pub(crate) fn stopped_at(&self, id: usize) -> Option<u32> {
        let pursuer = self.pursuers[id];
        self.pools[usize::from(pursuer.class)].slots[usize::from(pursuer.route?)].field.stopped_at()
    }

    /// Sets the budget of a tick, so that a build of a small world takes as long as a test needs.
    #[cfg(test)]
    pub(crate) fn set_budget(&mut self, work: u32) {
        self.work_per_tick = work;
    }

    /// Whether the build of class `class`, as it was last started, has read a column that holds any of the voxels
    /// from `low` to `high`.
    #[cfg(test)]
    pub(crate) fn has_read(&self, class: usize, low: [i32; 3], high: [i32; 3]) -> bool {
        let pool = &self.pools[class];
        pool.run.is_some() && pool.build.has_read(low, high)
    }

    /// Whether the field mob `id` follows is, cost for cost, the field a search of the ground as it is now makes, drawn
    /// and stopped as its build was, over graphs built aside.
    #[cfg(test)]
    pub(crate) fn field_is_of<W: Held>(&self, id: usize, world: &W) -> bool {
        let pursuer = self.pursuers[id];
        let pool = &self.pools[usize::from(pursuer.class)];
        let field = &pool.slots[usize::from(pursuer.route.expect("a route"))].field;
        let mut graphs = GraphPool::new(*pool.graphs.class(), world.places());
        field.rebuilt(&mut graphs, world, world).is_some_and(|fresh| fresh.costs() == field.costs())
    }

    /// The goal of the build the first class has in hand.
    #[cfg(test)]
    pub(crate) fn building(&self) -> Option<CellRef> {
        self.pools[0].run.map(|run| run.goal)
    }

    /// Whether the build the first class has in hand is done, and placed on its next tick.
    #[cfg(test)]
    pub(crate) fn finished(&self) -> bool {
        self.pools[0].run.is_some_and(|run| run.done)
    }

    /// The ticks mob `id` has had no route to its goal.
    #[cfg(test)]
    pub(crate) fn waited(&self, id: usize) -> u32 {
        self.pursuers[id].waited
    }

    /// What the lookup of one who stands at `position` in the box of mob `id`'s route answers.
    #[cfg(test)]
    pub(crate) fn looked<W: Held>(&self, id: usize, position: &MorkPosition, world: &W) -> Looked {
        let pursuer = self.pursuers[id];
        let pool = &self.pools[usize::from(pursuer.class)];
        let slot = &pool.slots[usize::from(pursuer.route.expect("a route"))];
        match stands(&pool.graphs, slot.field.area().expect("a field"), position, world) {
            Stands::In(at) => {
                let rest = pool.graphs.column(at.place, at.column)[at.level].rest;
                let column = u8::try_from(at.column).expect("a column of 256");
                Looked::Cell(CellRef { chunk: at.chunk, column, rest })
            }
            Stands::Unbuilt { chunk, .. } => Looked::NotBuilt(chunk),
            Stands::Nowhere => Looked::Nowhere,
        }
    }

    /// Builds on `column` of `chunk`, a held one, for class `class` while `budget` lasts, as a field that asked for
    /// it would; whether it is built.
    #[cfg(test)]
    pub(crate) fn build_column<W: Held>(
        &mut self,
        world: &W,
        class: usize,
        chunk: ChunkPos,
        column: usize,
        budget: &mut u32,
    ) -> bool {
        let place = world.slot(chunk).expect("a held chunk");
        self.pools[class].graphs.ensure(place, chunk, column, world, budget)
    }

    /// Builds the graph of every held place, as other fields might.
    #[cfg(test)]
    pub(crate) fn build_every_graph<W: Held>(&mut self, world: &W) {
        for pool in &mut self.pools {
            for place in 0..world.places() {
                if let Some(chunk) = world.chunk_at(place) {
                    build_place(&mut pool.graphs, place, chunk, world);
                }
            }
        }
    }

    /// The body of class `class`.
    #[cfg(test)]
    pub(crate) fn body(&self, class: usize) -> &BodyClass {
        self.pools[class].graphs.class()
    }

    /// Whether no graph is of a chunk its place no longer holds: the property a place's reuse must keep.
    #[cfg(test)]
    pub(crate) fn graphs_agree_with<W: Held>(&self, world: &W) -> bool {
        self.pools.iter().all(|pool| {
            (0..world.places())
                .all(|place| pool.graphs.chunk(place).is_none_or(|chunk| world.chunk_at(place) == Some(chunk)))
        })
    }

    /// How many graphs the pools hold, of any columns.
    #[cfg(test)]
    pub(crate) fn graphs_held<W: Held>(&self, world: &W) -> usize {
        self.pools
            .iter()
            .map(|pool| (0..world.places()).filter(|&place| pool.graphs.chunk(place).is_some()).count())
            .sum()
    }

    /// Brings each mob's record to what it wants now: the goal cell of its remembered place, looked up again
    /// where the place or the world has changed. A mob that wants nothing keeps no route.
    fn refresh<W: Held>(&mut self, world: &W, wants: &impl Fn(usize) -> Option<Want>) {
        // Every change of ground this tick is seen by now, so what is found from here on holds for all of them.
        self.found_len = 0;
        for (id, pursuer) in self.pursuers.iter_mut().enumerate() {
            let Some((want, class)) =
                wants(id).and_then(|want| Some((want, self.class_of_kind[usize::from(want.kind)]?)))
            else {
                *pursuer = IDLE;
                continue;
            };
            // A mob that turns to another target starts over: the route and cohort it had were for the first's.
            // How long it has had no route it keeps, unless it leaves a build by it.
            let turned = !pursuer.active || pursuer.class != class || pursuer.target != want.target;
            let had_a_turn = turned && pursuer.in_cohort();
            if turned {
                *pursuer = Pursuer { active: true, class, target: want.target, waited: pursuer.waited, ..IDLE };
            }
            pursuer.at = want.at;
            if pursuer.current && pursuer.place == want.place {
                continue;
            }
            let found =
                self.found[..self.found_len].iter().find(|found| found.class == class && found.place == want.place);
            pursuer.goal = if let Some(found) = found {
                found.goal
            } else {
                self.stats.goal_lookups += 1;
                let goal = goal_cell(self.pools[usize::from(class)].graphs.class(), &want.place, world);
                self.found[self.found_len] = Found { class, place: want.place, goal };
                self.found_len += 1;
                goal
            };
            pursuer.place = want.place;
            pursuer.current = true;
            // A turn left is spent: or a pack that turns between two prey on every tick would take each build and
            // leave it, and nobody would ever be built for.
            let run = self.pools[usize::from(class)].run;
            if had_a_turn && run.is_none_or(|run| Some(run.goal) != pursuer.goal) {
                pursuer.waited = 0;
            }
        }
    }

    /// Where mob `id`, at `position`, goes next by its route: the anchor of the cell its field's costs fall
    /// to, along an edge the graph has now.
    ///
    /// A mob of `kind` that goes on by its route, and that is within its kind's `squeeze_cells` of a passage one
    /// lane wide, is stamped bound for the passage this tick (`separated` reads it).
    pub(crate) fn heading<W: Held>(&mut self, id: usize, kind: u8, position: &MorkPosition, world: &W) -> Heading {
        self.stats.headings_asked += 1;
        let heading = self.read_heading(id, kind, position, world);
        if heading == Heading::Lost {
            self.stats.pursuits_without_route += 1;
        }
        #[cfg(test)]
        {
            let pursuer = &mut self.pursuers[id];
            pursuer.asked_at = self.now;
            if heading != Heading::Lost {
                pursuer.headed_at = self.now;
            }
        }
        heading
    }

    /// Whether mob `id` asked for a heading this tick, and whether it was given one (`Arrived` is one).
    #[cfg(test)]
    pub(crate) fn headed(&self, id: usize) -> (bool, bool) {
        let pursuer = &self.pursuers[id];
        (pursuer.asked_at == self.now, pursuer.headed_at == self.now)
    }

    fn read_heading<W: Held>(&mut self, id: usize, kind: u8, position: &MorkPosition, world: &W) -> Heading {
        let pursuer = self.pursuers[id];
        if !pursuer.active {
            return Heading::Lost;
        }
        let squeeze = self.spacing[usize::from(kind)].filter(|spacing| spacing.weight() > 0.0);
        let pool = &mut self.pools[usize::from(pursuer.class)];
        // A member of the cohort goes by the build where its cell is settled, which is final until a restart.
        if pursuer.in_cohort() && pool.run.is_some_and(|run| !run.dirty) {
            match stands(&pool.graphs, pool.build.area(), position, world) {
                Stands::In(from) if pool.build.cost(from.chunk, from.column, from.level) != UNREACHED => {
                    let down = down(&pool.graphs, &pool.build, world, from, squeeze);
                    return self.take(id, Ask::Build, &down);
                }
                Stands::Unbuilt { .. } if pursuer.route.is_none() => self.pursuers[id].asks = Some(Ask::Build),
                _ => {}
            }
        }
        let Some(number) = pursuer.route else { return Heading::Lost };
        let slot = &mut pool.slots[usize::from(number)];
        let area = slot.field.area().expect("a followed slot holds a field");
        let from = match stands(&pool.graphs, area, position, world) {
            Stands::In(from) => from,
            Stands::Unbuilt { .. } => {
                self.pursuers[id].asks = Some(Ask::Slot(number));
                return Heading::Lost;
            }
            Stands::Nowhere => return Heading::Lost,
        };
        if slot.field.cost(from.chunk, from.column, from.level) == UNREACHED {
            // Only a field of its own goal is built for it again.
            if slot.field.stopped() && slot.field.goal() == pursuer.goal {
                slot.missed_since.get_or_insert(self.now);
                self.stats.followers_missed += 1;
            }
            return Heading::Lost;
        }
        let down = down(&pool.graphs, &slot.field, world, from, squeeze);
        self.take(id, Ask::Slot(number), &down)
    }

    /// Takes what a descent says for mob `id`, read in the box `read` names.
    fn take(&mut self, id: usize, read: Ask, down: &Down) -> Heading {
        let pursuer = &mut self.pursuers[id];
        if down.gone {
            pursuer.asks = Some(read);
            if down.heading == Heading::Lost {
                self.stats.pursuits_off_graph += 1;
            }
        }
        if down.bound {
            pursuer.bound_at = Some(self.now);
        }
        down.heading
    }
}

/// What a descent from a follower's cell says: the heading, whether an edge led to ground not built, and whether a
/// passage one lane wide is within its squeeze.
struct Down {
    heading: Heading,
    gone: bool,
    bound: bool,
}

/// The heading `costs` give from `from`, a cell they reach.
fn down<W: Held>(graphs: &GraphPool, costs: &impl Costs, world: &W, from: Standing, squeeze: Option<Spacing>) -> Down {
    let mut down = Down { heading: Heading::Arrived, gone: false, bound: false };
    if costs.cost(from.chunk, from.column, from.level) == 0 {
        return down;
    }
    let descent = descend(graphs, costs, world, from);
    down.gone = descent.gone;
    let Some(step) = descent.step else {
        down.heading = Heading::Lost;
        return down;
    };
    down.bound = squeeze.is_some_and(|spacing| narrow_within(graphs, costs, world, from, spacing.squeeze_cells()));
    down.heading = Heading::Toward(standing_at(graphs.class(), step.at.chunk, step.at.column, step.rest));
    down
}

/// `Stands`, by the cell.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Looked {
    Cell(CellRef),
    NotBuilt(ChunkPos),
    Nowhere,
}

/// What a follower's lookup answers.
enum Stands {
    In(Standing),
    /// A held column that is not built comes first, so there is no answer until it is.
    Unbuilt {
        place: usize,
        chunk: ChunkPos,
        column: usize,
    },
    /// The box holds no cell for it.
    Nowhere,
}

/// The cell `position` stands in, as `find_cell` finds it among the graphs of the places of `area`. It reads no
/// place outside the box, and takes no answer past a column that is not built: what other fields have built
/// changes nothing.
fn stands<W: Held>(graphs: &GraphPool, area: FieldBox, position: &MorkPosition, world: &W) -> Stands {
    stands_noting(graphs, area, position, world, |_, _| {})
}

/// `stands`, telling `read` of each column of the box the answer rests on: those whose cells it looks at, and those
/// of chunks not held that it passes over.
fn stands_noting<W: Held>(
    graphs: &GraphPool,
    area: FieldBox,
    position: &MorkPosition,
    world: &W,
    mut read: impl FnMut(ChunkPos, usize),
) -> Stands {
    let mut unbuilt = None;
    let found = find_cell(graphs.class(), position, |chunk, column| {
        if unbuilt.is_some() {
            return None;
        }
        area.index(chunk)?;
        let Some(place) = world.slot(chunk) else {
            read(chunk, column);
            return None;
        };
        if !graphs.ready(place, chunk, column) {
            unbuilt = Some(Stands::Unbuilt { place, chunk, column });
            return None;
        }
        read(chunk, column);
        Some(rests_of(graphs.column(place, column)))
    });
    if let Some(unbuilt) = unbuilt {
        return unbuilt;
    }
    let Some((chunk, column, rest)) = found else { return Stands::Nowhere };
    let place = world.slot(chunk).expect("a cell found in a held place");
    let level = graphs.level_of(place, column, rest).expect("a rest its column was read to have");
    Stands::In(Standing { chunk, place, column, level })
}

/// Builds, on the budget, what the lookup of one who stands at `position` in `area` needs and finds not built: the
/// columns it comes to, and then those the edges of its cell lead to.
fn build_asked<W: Held>(graphs: &mut GraphPool, area: FieldBox, position: &MorkPosition, world: &W, budget: &mut u32) {
    loop {
        match stands(graphs, area, position, world) {
            Stands::Unbuilt { place, chunk, column } => {
                if !graphs.ensure(place, chunk, column, world, budget) {
                    return;
                }
            }
            Stands::In(from) => {
                for direction in 0..DIRECTIONS.len() {
                    if let Some((chunk, column, _)) = target(graphs, from, direction)
                        && area.index(chunk).is_some()
                        && let Some(place) = world.slot(chunk)
                        && !graphs.ensure(place, chunk, column, world, budget)
                    {
                        return;
                    }
                }
                return;
            }
            Stands::Nowhere => return,
        }
    }
}

/// The voxels, from the lowest to the highest, of the columns a change of the voxels from `low` to `high` can
/// change a cell or an edge of `class` in: across, those whose box reads one of them, and in height from the
/// layers whose cells the box's clearance and lift read it from, to the layers of the cells whose edges' drops end
/// on it as their support. A source of a maximum drop rests `drop_layers() + 1` over the landing's support, so an
/// edit of that support is read from there, in the chunk layer over its own.
pub(crate) fn reach_of(class: &BodyClass, low: [i32; 3], high: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    let [before, after] = class.columns_reading();
    let (below, above) = (class.tall() + class.step_layers() + 1, class.drop_layers() + 2);
    ([low[0] - before, low[1] - below, low[2] - before], [high[0] + after, high[1] + above, high[2] + after])
}

fn chunk_of(voxel: [i32; 3]) -> ChunkPos {
    ChunkPos::new(voxel[0] >> 4, voxel[1] >> 4, voxel[2] >> 4)
}

/// The places an edit of `voxel` can change a cell of `class` in, from the lowest to the highest.
#[cfg(test)]
pub(crate) fn edit_region(class: &BodyClass, voxel: [i32; 3]) -> (ChunkPos, ChunkPos) {
    let (low, high) = reach_of(class, voxel, voxel);
    (chunk_of(low), chunk_of(high))
}

/// Builds every column of `chunk`, held in `place`, unbudgeted; whether any was not built.
#[cfg(test)]
fn build_place<W: Held>(graphs: &mut GraphPool, place: usize, chunk: ChunkPos, world: &W) -> bool {
    let mut any = false;
    for column in 0..COLUMNS {
        if !graphs.ready(place, chunk, column) {
            assert!(graphs.ensure(place, chunk, column, world, &mut u32::MAX.clone()), "an unbudgeted build finishes");
            any = true;
        }
    }
    any
}

/// The chunks a lookup of `place` reads cells of (`find_cell`): those of the columns nearest it, in its own layer
/// of chunks and the one below.
fn goal_chunks(class: &BodyClass, place: &MorkPosition) -> (ChunkPos, ChunkPos) {
    let (columns, count) = columns_near(class, place);
    let y = place.voxel()[1] >> 4;
    let of = |axis: usize| columns[..count].iter().map(move |column| column[axis] >> 4);
    let low = |axis| of(axis).min().expect("a column");
    let high = |axis| of(axis).max().expect("a column");
    (ChunkPos::new(low(0), y - 1, low(1)), ChunkPos::new(high(0), y, high(1)))
}

/// Marks the goals of `class`'s pursuers as to be looked up again where the places from `low` to `high`, in which
/// something changed, meet the chunks the answer can come from.
fn forget_goals(pursuers: &mut [Pursuer], number: usize, class: &BodyClass, low: ChunkPos, high: ChunkPos) {
    for pursuer in pursuers.iter_mut().filter(|pursuer| pursuer.current && usize::from(pursuer.class) == number) {
        let (from, to) = goal_chunks(class, &pursuer.place);
        let meets = |low: i32, high: i32, from: i32, to: i32| low <= to && from <= high;
        if meets(low.x, high.x, from.x, to.x)
            && meets(low.y, high.y, from.y, to.y)
            && meets(low.z, high.z, from.z, to.z)
        {
            pursuer.current = false;
        }
    }
}

/// A goal no cell is, to fill the wanted table before it is used.
const NO_GOAL: CellRef = CellRef { chunk: ChunkPos::new(0, 0, 0), column: 0, rest: 0 };

/// The rests of a column's cells, lowest first, and how many.
type Rests = ([u8; MOST_LEVELS], usize);

fn rests_of(cells: &[Cell]) -> Rests {
    let mut rests = [0; MOST_LEVELS];
    for (rest, cell) in rests.iter_mut().zip(cells) {
        *rest = cell.rest;
    }
    (rests, cells.len().min(MOST_LEVELS))
}

/// The cell a body whose feet are at `position` stands in, as its chunk, column and rest, given the rests of the
/// cells of a column of a chunk (`None` where the chunk is not held). The columns whose anchors are nearest are
/// tried first (a corner lattice's four corners, which one of has a cell at any place the box stands); a cell
/// resting at the layer of its feet is the one, else the highest below it in its place, else in the place under.
fn find_cell(
    class: &BodyClass,
    position: &MorkPosition,
    mut rests: impl FnMut(ChunkPos, usize) -> Option<Rests>,
) -> Option<(ChunkPos, usize, u8)> {
    let (columns, count) = columns_near(class, position);
    let feet = position.voxel()[1];
    let (chunk_y, layer) = (feet >> 4, u8::try_from(feet & 15).expect("a layer"));
    let mut look = |at: [i32; 2], chunk_y: i32, wanted: &dyn Fn(u8) -> bool, highest: bool| {
        let chunk = ChunkPos::new(at[0] >> 4, chunk_y, at[1] >> 4);
        let column = usize::try_from((at[1] & 15) * EDGE_I + (at[0] & 15)).expect("a column");
        let (found, many) = rests(chunk, column)?;
        let mut fits = found[..many].iter().copied().filter(|&rest| wanted(rest));
        let rest = if highest { fits.next_back() } else { fits.next() }?;
        Some((chunk, column, rest))
    };
    let exact = |rest: u8| rest == layer;
    let below = |rest: u8| rest <= layer;
    let any = |_: u8| true;
    columns[..count]
        .iter()
        .find_map(|&at| look(at, chunk_y, &exact, false))
        .or_else(|| columns[..count].iter().find_map(|&at| look(at, chunk_y, &below, true)))
        .or_else(|| columns[..count].iter().find_map(|&at| look(at, chunk_y - 1, &any, true)))
}

/// The cell the place `place` is above: the one its feet stand in, as `find_cell` finds it among the cells as
/// the graph would make them. `None` where no place that holds one is held, or none has a cell, which a place
/// where no box stands has none of.
fn goal_cell<W: Held>(class: &BodyClass, place: &MorkPosition, world: &W) -> Option<CellRef> {
    let mut found = [Cell::default(); MOST_LEVELS];
    let levels = class.levels();
    find_cell(class, place, |chunk, column| {
        world.slot(chunk)?;
        let count = column_cells(class, chunk, column, world, &mut found[..levels]);
        Some(rests_of(&found[..count]))
    })
    .map(|(chunk, column, rest)| CellRef { chunk, column: u8::try_from(column).expect("a column of 256"), rest })
}

/// What orders goals that were wanted at the same tick: by the cell's place, column and rest.
fn key(goal: &CellRef) -> (i32, i32, i32, u8, u8) {
    (goal.chunk.x, goal.chunk.y, goal.chunk.z, goal.column, goal.rest)
}

impl Pool {
    /// The box of places a build for `goal` covers: centred on the goal's chunk.
    fn box_around(&self, goal: &CellRef) -> FieldBox {
        let extent = self.field_box;
        let origin =
            ChunkPos::new(goal.chunk.x - extent[0] / 2, goal.chunk.y - extent[1] / 2, goal.chunk.z - extent[2] / 2);
        FieldBox { origin, extent }
    }

    /// The held places of the box a build for `goal` covers, with their chunks.
    #[cfg(test)]
    fn held_box<'a, W: Held>(&self, goal: &CellRef, world: &'a W) -> impl Iterator<Item = (usize, ChunkPos)> + 'a {
        let area = self.box_around(goal);
        (0..area.places().expect("a box"))
            .map(move |index| area.chunk_at(index))
            .filter_map(move |chunk| world.slot(chunk).map(|place| (place, chunk)))
    }

    /// Something changed the columns of the voxels from `low` to `high`: those held are stale, the fields covering
    /// their places are dirty, and a build that has read any of them starts again.
    fn invalidate<W: Held>(&mut self, world: &W, low: [i32; 3], high: [i32; 3], tick: u64) {
        let (from, to) = (chunk_of(low), chunk_of(high));
        for x in from.x..=to.x {
            for y in from.y..=to.y {
                for z in from.z..=to.z {
                    let chunk = ChunkPos::new(x, y, z);
                    if let Some(place) = world.slot(chunk) {
                        self.graphs.mark_stale(place, chunk, [low[0], low[2]], [high[0], high[2]]);
                    }
                }
            }
        }
        for slot in &mut self.slots {
            if slot.field.area().is_some_and(|area| area.meets(from, to)) {
                slot.dirty_since.get_or_insert(tick);
            }
        }
        if let Some(run) = self.run.as_mut()
            && self.build.has_read(low, high)
        {
            run.dirty = true;
        }
    }

    /// Notes that `goal` is still wanted, if the table has it.
    fn keep_wanted(&mut self, goal: CellRef) -> bool {
        let entry = self.wanted[..self.wanted_len].iter_mut().find(|entry| entry.goal == goal);
        entry.map(|entry| entry.live = true).is_some()
    }

    /// Drops the goals nothing wanted this tick, the rest keeping their order and the tick they were first wanted.
    fn compact_wanted(&mut self) {
        let mut kept = 0;
        for at in 0..self.wanted_len {
            if self.wanted[at].live {
                self.wanted[kept] = self.wanted[at];
                kept += 1;
            }
        }
        self.wanted_len = kept;
    }

    /// Records that `goal` is wanted from `tick`. Every goal in the table is one some pursuer wants, so the table
    /// of an entry for each actor holds them all: a full table is a broken invariant.
    fn insert_wanted(&mut self, goal: CellRef, tick: u64) {
        assert!(self.wanted_len < self.wanted.len(), "the table of wanted goals holds a goal for each actor");
        self.wanted[self.wanted_len] = Wanted { goal, since: tick, live: true };
        self.wanted_len += 1;
    }
}

/// One class's part of the tick, in the order the module's description gives.
fn step_class<W: Held>(
    pool: &mut Pool,
    pursuers: &mut [Pursuer],
    class: u8,
    world: &W,
    tick: u64,
    budget: &mut u32,
    stats: &mut NavStats,
) {
    // A goal that has a field gets it before the unfollowed fields are let go: a pursuer that turns to another target
    // is reset, its route too, and a field whose last follower turns away as another turns to it would be cleared and
    // built again.
    follow_goals(pool, pursuers, class, tick, stats);
    release_unfollowed(pool, pursuers, class, stats);
    // What its looks have cost over a budget, the class pays before its own work and on its own turn: paid ahead of
    // every class's turn, one class's debt would take the turn of another that goes first.
    let paid = pool.debt.min(*budget);
    (pool.debt, *budget) = (pool.debt - paid, *budget - paid);
    // A build the world changed under starts again, so that it never reads a place that has gone.
    if let Some(run) = pool.run.as_mut()
        && run.dirty
    {
        (run.dirty, run.done) = (false, false);
        let (area, goal) = (pool.build.area(), run.goal);
        search(pool, pursuers, class, area, goal);
        stats.builds_restarted += 1;
    }
    answer_asks(pool, pursuers, class, world, budget);
    place_build(pool, pursuers, class, tick, stats);
    resolve(pool, pursuers, class, tick, stats);
    // Only now does each pursuer have what the tick gives it: counted sooner, one that turns between goals with
    // fields would never be seen served.
    count_waits(pool, pursuers, class);
    drop_abandoned(pool, pursuers, class, stats);
    advance_build(pool, pursuers, class, world, tick, budget, stats);
}

/// Starts, or starts again, the search of the build in hand for `goal` over `area`, drawn to where its cohort stand
/// now, with none of them found.
fn search(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, area: FieldBox, goal: CellRef) {
    pool.build.start(area, goal).expect("the goal is in the area");
    let stood = pursuers.iter().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort()).map(|pursuer| {
        let [x, _, z] = pursuer.at.voxel();
        [x, z]
    });
    pool.build.draw(Near::of(area, stood));
    pool.farthest = None;
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort()) {
        pursuer.cohort = Cohort::Sought;
    }
}

/// One look of the build in hand for those of its cohort it has not found, where they stand on this tick; whether the
/// build ends here, or `None` while it waits for ground one of them stands on, which is built on the budget before the
/// search goes on. A unit is paid for each looked for, what passes the budget by the ticks after.
fn look<W: Held>(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, world: &W, budget: &mut u32) -> Option<bool> {
    let goal = pool.run.expect("a look is a build's").goal;
    let area = pool.build.area();
    let (mut units, mut missing, mut unanswered) = (0u32, false, false);
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.cohort == Cohort::Sought) {
        units += 1;
        let stood = loop {
            let build = &mut pool.build;
            let read = |chunk, column| build.note_read(chunk, column);
            match stands_noting(&pool.graphs, area, &pursuer.at, world, read) {
                Stands::Unbuilt { place, chunk, column } if pool.graphs.ensure(place, chunk, column, world, budget) => {
                }
                stood => break stood,
            }
        };
        match stood {
            Stands::In(at) => match pool.build.settled(at.chunk, at.column, at.level) {
                Some((_, key)) => {
                    pursuer.cohort = Cohort::Found;
                    pool.farthest = pool.farthest.max(Some(key));
                }
                None => missing = true,
            },
            Stands::Unbuilt { .. } => unanswered = true,
            // No cell and no column left to build: it holds nothing up.
            Stands::Nowhere => {}
        }
    }
    let paid = units.min(*budget);
    *budget -= paid;
    pool.debt += units - paid;
    if unanswered {
        return None;
    }
    let walk = u32::from(pool.graphs.class().costs.walk);
    let past = pool.build.now() >= pool.farthest.unwrap_or_else(|| pool.build.goal_key()) + STEPS_PAST * walk;
    let waited_for_another = || {
        pursuers.iter().any(|pursuer| {
            ours(pursuer, class)
                && !pursuer.in_cohort()
                && pursuer.route.is_none()
                && pursuer.goal.is_some_and(|other| other != goal)
        })
    };
    Some(past && (!missing || (pool.farthest.is_some() && waited_for_another())))
}

/// Asks of the budget what this tick's headings came to and found not built, before any search goes on.
fn answer_asks<W: Held>(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, world: &W, budget: &mut u32) {
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        let area = match pursuer.asks.take() {
            Some(Ask::Slot(slot)) => pool.slots[usize::from(slot)].field.area(),
            Some(Ask::Build) => pool.run.map(|_| pool.build.area()),
            None => None,
        };
        let Some(area) = area else { continue };
        build_asked(&mut pool.graphs, area, &pursuer.at, world, budget);
    }
}

/// Counts the ticks each pursuer with a goal has had no route to it.
fn count_waits(pool: &Pool, pursuers: &mut [Pursuer], class: u8) {
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        let Some(goal) = pursuer.goal else { continue };
        let served = pursuer.route.is_some_and(|slot| pool.slots[usize::from(slot)].field.goal() == Some(goal));
        pursuer.waited = if served { 0 } else { pursuer.waited.saturating_add(1) };
    }
}

/// Drops a build that every pursuer of its cohort has left: it would be a field for nobody.
fn drop_abandoned(pool: &mut Pool, pursuers: &[Pursuer], class: u8, stats: &mut NavStats) {
    if pool.run.is_some() && !pursuers.iter().any(|pursuer| ours(pursuer, class) && pursuer.in_cohort()) {
        pool.build.cancel();
        pool.run = None;
        stats.builds_discarded += 1;
    }
}

fn ours(pursuer: &Pursuer, class: u8) -> bool {
    pursuer.active && pursuer.class == class
}

/// Counts each slot's followers, and empties the slots that have none.
fn release_unfollowed(pool: &mut Pool, pursuers: &[Pursuer], class: u8, stats: &mut NavStats) {
    for slot in &mut *pool.slots {
        slot.followers = 0;
    }
    for pursuer in pursuers.iter().filter(|pursuer| ours(pursuer, class)) {
        if let Some(route) = pursuer.route {
            pool.slots[usize::from(route)].followers += 1;
        }
    }
    for slot in &mut *pool.slots {
        if slot.followers == 0 && slot.field.goal().is_some() {
            slot.field.clear();
            (slot.dirty_since, slot.missed_since) = (None, None);
            stats.slots_released += 1;
        }
    }
}

/// Takes a finished build into a slot, by the four rules, and gives its cohort the route.
fn place_build(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    let Some(run) = pool.run.filter(|run| run.done) else { return };
    // Who is still in the cohort, and who follows which field, by the goals of this tick: a follower who has left
    // for a field counts toward its slot, and a field for nobody takes none.
    follow_goals(pool, pursuers, class, tick, stats);
    let cohort = pursuers.iter().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort()).count();
    let same = pool.slots.iter().position(|slot| slot.field.goal() == Some(run.goal));
    if cohort == 0 {
        pool.build.cancel();
        pool.run = None;
        stats.builds_discarded += 1;
        return;
    }
    let outside = |slot: usize| {
        pursuers
            .iter()
            .filter(|pursuer| ours(pursuer, class) && !pursuer.in_cohort() && pursuer.route == Some(slot_number(slot)))
            .count()
    };
    let slots = pool.slots.len();
    let target = same
        .or_else(|| pool.slots.iter().position(|slot| slot.field.goal().is_none()))
        .or_else(|| (0..slots).find(|&slot| outside(slot) == 0))
        .unwrap_or_else(|| (0..slots).min_by_key(|&slot| (outside(slot), slot)).expect("a class has a slot"));
    let target_number = slot_number(target);
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        if pursuer.route == Some(target_number) && !pursuer.in_cohort() && same != Some(target) {
            pursuer.route = None;
            stats.routes_released_by_saturation += 1;
        }
    }
    let slot = &mut pool.slots[target];
    stats.builds_stopped += u64::from(pool.build.stopped());
    pool.build.finish_into(&mut slot.field);
    (slot.dirty_since, slot.missed_since) = (None, None);
    stats.builds_completed += 1;
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort()) {
        // Also where the slot keeps its number: the field it holds is another goal's now.
        // One whose goal is another by now, and who is given a route to an older place, has waited since the
        // build began: the tick's count adds this tick, and one served by it starts again from nothing. A rebuild of
        // the route it had gives it nothing, and its wait goes on.
        if same != Some(target) || pursuer.route != Some(target_number) {
            let since_start = u32::try_from(tick.saturating_sub(run.started + 1)).unwrap_or(u32::MAX);
            pursuer.waited = pursuer.waited.min(since_start);
        }
        pursuer.set_cohort(false);
        pursuer.route = Some(target_number);
        pursuer.route_since = tick;
        stats.routes_adopted += 1;
    }
    pool.run = None;
    // Those adopted may have been the last to follow another field, which goes with what was marked on it.
    release_unfollowed(pool, pursuers, class, stats);
}

fn slot_number(slot: usize) -> u8 {
    u8::try_from(slot).expect("sizing holds a class's slots to a byte")
}

/// Gives each pursuer whose goal has a complete slot the route to it, and says who is in the cohort of the build in
/// progress by the goals of now.
fn follow_goals(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        let Some(goal) = pursuer.goal else {
            // Whoever leaves a build for no goal has had its turn.
            if pursuer.in_cohort() {
                pursuer.waited = 0;
            }
            pursuer.route = None;
            pursuer.set_cohort(false);
            continue;
        };
        if let Some(slot) = pool.slots.iter().position(|slot| slot.field.goal() == Some(goal)) {
            let slot = slot_number(slot);
            if pursuer.route != Some(slot) {
                pursuer.route = Some(slot);
                pursuer.route_since = tick;
                stats.routes_shared += 1;
            }
            // The slot a build is replacing keeps the followers the build is for.
            pursuer.set_cohort(pool.run.is_some_and(|run| run.goal == goal));
        } else if pool.run.is_some_and(|run| run.goal == goal) {
            pursuer.set_cohort(true);
        }
    }
}

/// Gives each pursuer what its goal asks for: a complete slot, else a place in the build's cohort, else a
/// place in the table of wanted goals.
fn resolve(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    follow_goals(pool, pursuers, class, tick, stats);
    for entry in &mut pool.wanted[..pool.wanted_len] {
        entry.live = false;
    }
    for goal in pursuers.iter().filter(|pursuer| ours(pursuer, class)).filter_map(|pursuer| pursuer.goal) {
        // A goal that has a field or is being built is in no table.
        pool.keep_wanted(goal);
    }
    // The goals nobody wants leave the table before this tick's new ones come in, so that the table is never
    // asked for more than the goals pursuers want now, and the goals that stay keep their place in the order.
    pool.compact_wanted();
    for pursuer in pursuers.iter().filter(|pursuer| ours(pursuer, class)) {
        let Some(goal) = pursuer.goal else { continue };
        let built = pool.slots.iter().any(|slot| slot.field.goal() == Some(goal));
        if !built && !pool.run.is_some_and(|run| run.goal == goal) && !pool.keep_wanted(goal) {
            pool.insert_wanted(goal, tick);
        }
    }
}

/// Starts the next build when none is running, and spends what budget there is on the one that is.
fn advance_build<W: Held>(
    pool: &mut Pool,
    pursuers: &mut [Pursuer],
    class: u8,
    world: &W,
    tick: u64,
    budget: &mut u32,
    stats: &mut NavStats,
) {
    if pool.run.is_none() {
        start_build(pool, pursuers, class, tick, stats);
    }
    let Some(run) = pool.run.filter(|run| !run.done) else { return };
    let progress = loop {
        match pool.build.advance(&mut pool.graphs, world, world, budget) {
            Progress::Look => match look(pool, pursuers, class, world, budget) {
                Some(stop) => pool.build.looked(stop),
                None => return,
            },
            progress => break progress,
        }
    };
    match progress {
        Progress::Done => pool.run = Some(Run { done: true, ..run }),
        Progress::NoGoal => {
            let goal = run.goal;
            pool.build.cancel();
            pool.run = None;
            stats.builds_without_goal += 1;
            // The build's cohort ends with it, whatever goals its members have now: none takes a field of another's.
            for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
                pursuer.set_cohort(false);
                if pursuer.goal == Some(goal) {
                    pursuer.goal = None;
                    // No longer what a lookup finds: it is asked again.
                    pursuer.current = false;
                }
            }
            for (number, slot) in pool.slots.iter_mut().enumerate().filter(|(_, slot)| slot.field.goal() == Some(goal))
            {
                slot.field.clear();
                (slot.dirty_since, slot.missed_since) = (None, None);
                let number = slot_number(number);
                for pursuer in
                    pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.route == Some(number))
                {
                    pursuer.route = None;
                }
            }
        }
        Progress::Pending | Progress::Look | Progress::Idle => {}
    }
}

/// Starts the next build. Of the wanted goals it takes the one whose pursuers have together waited longest for a
/// route to it, ties to the one wanted first. A dirty slot is wanted for as long as someone follows it, whatever
/// goals its followers have now, and its cohort is those followers; it waits while any pursuer has no route at all,
/// and then goes before the wanted goal if it went dirty no later than that goal was first wanted. A marked slot is
/// one dirty from its mark.
fn start_build(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    let followed =
        |slot: usize| pursuers.iter().any(|pursuer| ours(pursuer, class) && pursuer.route == Some(slot_number(slot)));
    let dirty = pool
        .slots
        .iter()
        .enumerate()
        .filter(|&(slot, held)| held.field.goal().is_some() && followed(slot))
        .filter_map(|(slot, held)| {
            held.dirty_since.into_iter().chain(held.missed_since).min().map(|since| (since, slot))
        })
        .min();
    let summed = |goal: CellRef| {
        let of_goal = pursuers.iter().filter(|pursuer| ours(pursuer, class) && pursuer.goal == Some(goal));
        of_goal.map(|pursuer| u64::from(pursuer.waited)).sum::<u64>()
    };
    let wanted = pool.wanted[..pool.wanted_len]
        .iter()
        .enumerate()
        .min_by_key(|(_, entry)| (Reverse(summed(entry.goal)), entry.since, key(&entry.goal)))
        .map(|(at, entry)| (at, *entry));
    let routeless =
        pursuers.iter().any(|pursuer| ours(pursuer, class) && pursuer.goal.is_some() && pursuer.route.is_none());
    let (goal, replaced) = match (dirty, wanted) {
        (Some((since, slot)), wanted) if wanted.is_none_or(|(_, entry)| !routeless && since <= entry.since) => {
            (pool.slots[slot].field.goal().expect("a dirty slot holds a field"), Some(slot_number(slot)))
        }
        (_, Some((at, entry))) => {
            pool.wanted.copy_within(at + 1..pool.wanted_len, at);
            pool.wanted_len -= 1;
            (entry.goal, None)
        }
        (_, None) => return,
    };
    // The cohort: those who want the goal, and the followers of the slot the build replaces.
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        pursuer.set_cohort(pursuer.goal == Some(goal) || (replaced.is_some() && pursuer.route == replaced));
    }
    search(pool, pursuers, class, pool.box_around(&goal), goal);
    pool.run = Some(Run { goal, started: tick, done: false, dirty: false });
    stats.builds_started += 1;
}

const _: () = assert!(COLUMNS <= 256, "a column fits a byte");
