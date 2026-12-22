//! Who follows which flow field: the policy that turns pursuers' remembered places into routes (DESIGN.md, Flow
//! fields per remembered place), over 1a's graphs and builds.
//!
//! A pursuer's goal is the cell its remembered place falls in. Each body class keeps a bounded pool of field
//! slots, each a complete field for one goal, and builds one field at a time into a slab of its own, so a
//! complete field stays in use until its replacement is finished. A pursuer asks for its goal in a fixed order: a
//! complete slot with that goal, then the build in progress (joining its cohort, which adopts the field when it
//! is complete), then the table of wanted goals, which the next build is taken from. A finished build is placed
//! by four rules, in order: a slot already holding the goal, a free slot, a slot whose followers are all in the
//! cohort, else the slot with the fewest followers outside it, which lose their route (counted) and steer until
//! they are given another.
//!
//! Every change under a field marks it dirty (a dirty slot is rebuilt, and followed in the meantime) and every
//! change under a build restarts it, for an edit by its footprint across corners and layers, for a place given
//! to another chunk by both chunks and their neighbours. The tick works in a fixed order, by index and id, from
//! a work budget the content sets, and allocates nothing (D-PSG42SGCEEZ762OS, D-276Z5EFVMZJ73CIW).

use crate::actors::ActorHandle;
use mork_core::actors::position::MorkPosition;
use mork_core::content::{HuntTable, MORK_MAX_ACTOR_KINDS, MorkHabitusTable, ServerConfig};
use mork_core::movement::{MoveInput, Solids};
use mork_core::world::ChunkPos;

use super::class::{BodyClass, BodyClasses, EdgeCosts};
use super::descent::{Standing, descend, narrow_within};
use super::field::{CellRef, Field, FieldBox, FieldBuild, Progress, UNREACHED};
use super::graph::{Cell, GraphPool, Places, SlotState, column_cells, columns_near, standing_at};
use super::separation::{Crowd, Spacing, moved};
use super::sizing::{NavLimits, NavSizing, SizingError};
use super::{COLUMNS, EDGE_I};
use crate::stats::NavStats;

/// What routing asks of residency beyond `Places`: how many places it holds, and which chunk each holds.
pub(crate) trait Held: Places + Solids {
    fn places(&self) -> usize;
    fn chunk_at(&self, place: usize) -> Option<ChunkPos>;
}

/// The most cells a column holds, for the stack buffer a goal's lookup finds them in.
const MOST_LEVELS: usize = 8;

/// A mob that wants a route: its kind, the actor it hunts, and the place it remembers it at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Want {
    pub(crate) kind: u8,
    /// The hunted actor, by its generational handle: a mob that turns to another has no use for the route it had.
    pub(crate) target: ActorHandle,
    pub(crate) place: MorkPosition,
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
    /// There is no route to follow, or the way it names is not there: it steers straight, and the case is counted.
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
    followers: u32,
}

/// The build in progress, or finished and not yet placed.
#[derive(Clone, Copy)]
struct Run {
    goal: CellRef,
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
    /// In the cohort of the build in progress: it takes the field when it is placed, as a route to go by until
    /// the goal it has now is built for.
    in_cohort: bool,
    /// The tick its heading found a narrow cell within its kind's `squeeze_cells`: it is bound for a passage one
    /// lane wide on that tick (a tick it read no heading is not).
    bound_at: Option<u64>,
    /// The tick `separated` last left its push out because it was bound, the pack pushing it.
    spared_at: Option<u64>,
    /// What the hunts' floor reads, which the server keeps nothing of: the ticks its heading was asked and gave a
    /// way, and the tick and slot of the last field placed with it as a follower.
    #[cfg(test)]
    asked_at: u64,
    #[cfg(test)]
    headed_at: u64,
    #[cfg(test)]
    placed: Option<(u64, u8)>,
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
    in_cohort: false,
    bound_at: None,
    spared_at: None,
    #[cfg(test)]
    asked_at: 0,
    #[cfg(test)]
    headed_at: 0,
    #[cfg(test)]
    placed: None,
};

/// A field as it was placed, read against where its followers stood then.
#[cfg(test)]
pub(crate) struct Placed {
    /// A follower has a cell in the field's box that the field gives no way from.
    pub(crate) out_of_reach: bool,
    /// The farthest follower's cost over the field's largest, where a follower has a cost and the field more than
    /// its goal.
    pub(crate) farthest_over_largest: Option<f64>,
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
                        .map(|_| Slot { field: Field::new(&body, box_places), dirty_since: None, followers: 0 })
                        .collect(),
                    build: FieldBuild::new(&body, box_places),
                    run: None,
                    wanted: vec![Wanted { goal: NO_GOAL, since: 0, live: false }; actors].into_boxed_slice(),
                    wanted_len: 0,
                    field_box: limits.field_box,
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

    /// The rest of the tick: class by class from a place that turns each tick, rebuilds the graphs under the
    /// changes, places what builds have finished, gives each pursuer the route its goal asks for, and spends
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
    /// own graph, those of the chunks around either chunk (their edges and cells reach into it), and the fields
    /// that cover them.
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
                let low = ChunkPos::new(chunk.x - 1, chunk.y - 1, chunk.z - 1);
                let high = ChunkPos::new(chunk.x + 1, chunk.y + 1, chunk.z + 1);
                for (class, pool) in self.pools.iter_mut().enumerate() {
                    pool.invalidate(world, low, high, self.now);
                    forget_goals(&mut self.pursuers, class, pool.graphs.class(), low, high);
                }
            }
        }
    }

    /// Notes that the voxel at `voxel` was edited: the graphs of the places that read it are rebuilt, the fields
    /// that cover them are dirty, and the goals found in them are looked up again. Each class reaches as far as its
    /// box does, around corners and over and under layers.
    pub(crate) fn edited<W: Held>(&mut self, world: &W, voxel: [i32; 3]) {
        for (class, pool) in self.pools.iter_mut().enumerate() {
            let (low, high) = edit_region(pool.graphs.class(), voxel);
            pool.invalidate(world, low, high, self.now);
            forget_goals(&mut self.pursuers, class, pool.graphs.class(), low, high);
        }
    }

    /// The cell a fresh lookup finds for the place `place` of a mob of `kind`.
    #[cfg(test)]
    pub(crate) fn fresh_goal<W: Held>(&self, world: &W, kind: u8, place: &MorkPosition) -> Option<CellRef> {
        let class = self.class_of_kind[usize::from(kind)].expect("a navigating kind");
        goal_cell(self.pools[usize::from(class)].graphs.class(), place, world)
    }

    /// The cells of the graph of class `class` in `column` of `chunk`, if it is built.
    #[cfg(test)]
    pub(crate) fn cells_of<W: Held>(
        &self,
        world: &W,
        class: usize,
        chunk: ChunkPos,
        column: usize,
    ) -> Option<Vec<Cell>> {
        let graphs = &self.pools[class].graphs;
        let place = world.slot(chunk).filter(|&place| graphs.is_built(place, chunk))?;
        Some(graphs.column(place, column).to_vec())
    }

    /// What mob `id` holds of a route, where it pursues.
    pub(crate) fn pursuit(&self, id: usize) -> Option<Pursuing> {
        let pursuer = self.pursuers[id];
        pursuer.active.then(|| Pursuing { route_since: pursuer.route.map(|_| pursuer.route_since) })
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
    /// the field cannot reach it. `None` where the mob follows no field or no built graph has a cell there.
    #[cfg(test)]
    pub(crate) fn cost_at<W: Held>(&self, id: usize, position: &MorkPosition, world: &W) -> Option<u32> {
        let pursuer = self.pursuers[id];
        let pool = &self.pools[usize::from(pursuer.class)];
        let field = &pool.slots[usize::from(pursuer.route.filter(|_| pursuer.active)?)].field;
        let at = standing_cell(pool, position, world)?;
        Some(field.cost(at.chunk, at.column, at.level))
    }

    /// Builds, unbudgeted and outside the tick, the graph of every held place of the box a build of a field for
    /// the place `goal` of a mob of `kind` covers: a superset of what that build can ask for. How many it built.
    #[cfg(test)]
    pub(crate) fn warm_box<W: Held>(&mut self, world: &W, kind: u8, goal: &MorkPosition) -> usize {
        let class = self.class_of_kind[usize::from(kind)].expect("a navigating kind");
        let pool = &mut self.pools[usize::from(class)];
        let goal = goal_cell(pool.graphs.class(), goal, world).expect("the goal is a cell");
        let mut built = 0;
        for (place, chunk) in pool.held_box(&goal, world).collect::<Vec<_>>() {
            if pool.graphs.is_built(place, chunk) {
                continue;
            }
            pool.graphs.assign(place, chunk);
            let mut budget = u32::MAX;
            assert_eq!(pool.graphs.step(place, world, &mut budget), SlotState::Built, "an unbudgeted build finishes");
            built += 1;
        }
        built
    }

    /// The chunks of the box a field for the place `goal` of a mob of `kind` covers that are held and have no
    /// built graph.
    #[cfg(test)]
    pub(crate) fn unbuilt_in_box<W: Held>(&self, world: &W, kind: u8, goal: &MorkPosition) -> Vec<ChunkPos> {
        let pool = &self.pools[usize::from(self.class_of_kind[usize::from(kind)].expect("a navigating kind"))];
        let goal = goal_cell(pool.graphs.class(), goal, world).expect("the goal is a cell");
        pool.held_box(&goal, world)
            .filter(|&(place, chunk)| !pool.graphs.is_built(place, chunk))
            .map(|(_, chunk)| chunk)
            .collect()
    }

    /// The body of class `class`.
    #[cfg(test)]
    pub(crate) fn body(&self, class: usize) -> &BodyClass {
        self.pools[class].graphs.class()
    }

    /// Whether no graph reads a chunk its place no longer holds: the property a place's reuse must keep.
    #[cfg(test)]
    pub(crate) fn graphs_agree_with<W: Held>(&self, world: &W) -> bool {
        self.pools.iter().all(|pool| {
            (0..world.places()).all(|place| {
                pool.graphs.state(place) == SlotState::Empty || pool.graphs.chunk(place) == world.chunk_at(place)
            })
        })
    }

    /// How many graphs the pools hold, built or building.
    #[cfg(test)]
    pub(crate) fn graphs_held<W: Held>(&self, world: &W) -> usize {
        self.pools
            .iter()
            .map(|pool| (0..world.places()).filter(|&place| pool.graphs.state(place) != SlotState::Empty).count())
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
            if !pursuer.active || pursuer.class != class || pursuer.target != want.target {
                *pursuer = Pursuer { active: true, class, target: want.target, ..IDLE };
            }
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

    /// The fields placed this tick, by their followers as placed, each standing where `stood` says it did when
    /// routing ran. A follower's cell is the one a lookup of its place finds in the blocks, within the box, so that
    /// one on ground the build never reached counts as out of reach.
    #[cfg(test)]
    pub(crate) fn placed_fields<W: Held>(&self, world: &W, stood: impl Fn(usize) -> MorkPosition) -> Vec<Placed> {
        let mut placed = Vec::new();
        for (class, pool) in self.pools.iter().enumerate() {
            for (number, slot) in pool.slots.iter().enumerate() {
                let here = Some((self.now, slot_number(number)));
                let mut followers = self
                    .pursuers
                    .iter()
                    .enumerate()
                    .filter(|(_, pursuer)| usize::from(pursuer.class) == class && pursuer.placed == here)
                    .peekable();
                if followers.peek().is_none() {
                    continue;
                }
                let field = &slot.field;
                let area = field.area().expect("a placed field has its box");
                let mut found = [Cell::default(); MOST_LEVELS];
                let (mut out_of_reach, mut farthest) = (false, None);
                for (id, _) in followers {
                    let body = pool.graphs.class();
                    let cell = find_cell(body, &stood(id), |chunk, column| {
                        area.index(chunk)?;
                        world.slot(chunk)?;
                        let count = column_cells(body, chunk, column, world, &mut found[..body.levels()]);
                        Some(rests_of(&found[..count]))
                    });
                    let Some((chunk, column, rest)) = cell else { continue };
                    let cost = world
                        .slot(chunk)
                        .filter(|&place| pool.graphs.is_built(place, chunk))
                        .and_then(|place| pool.graphs.level_of(place, column, rest))
                        .map_or(UNREACHED, |level| field.cost(chunk, column, level));
                    if cost == UNREACHED {
                        out_of_reach = true;
                    } else {
                        farthest = farthest.max(Some(cost));
                    }
                }
                let largest = field.costs().iter().copied().filter(|&cost| cost != UNREACHED).max().unwrap_or(0);
                let farthest_over_largest =
                    farthest.filter(|_| largest > 0).map(|cost| f64::from(cost) / f64::from(largest));
                placed.push(Placed { out_of_reach, farthest_over_largest });
            }
        }
        placed
    }

    fn read_heading<W: Held>(&mut self, id: usize, kind: u8, position: &MorkPosition, world: &W) -> Heading {
        let pursuer = self.pursuers[id];
        let Some(slot) = pursuer.route.filter(|_| pursuer.active) else { return Heading::Lost };
        let pool = &self.pools[usize::from(pursuer.class)];
        let field = &pool.slots[usize::from(slot)].field;
        let Some(from) = standing_cell(pool, position, world) else { return Heading::Lost };
        let here = field.cost(from.chunk, from.column, from.level);
        if here == UNREACHED {
            return Heading::Lost;
        }
        if here == 0 {
            return Heading::Arrived;
        }
        let descent = descend(&pool.graphs, field, world, from);
        let Some(step) = descent.step else {
            if descent.gone {
                self.stats.pursuits_off_graph += 1;
            }
            return Heading::Lost;
        };
        let squeeze = self.spacing[usize::from(kind)].filter(|spacing| spacing.weight() > 0.0);
        if squeeze.is_some_and(|spacing| narrow_within(&pool.graphs, field, world, from, spacing.squeeze_cells())) {
            self.pursuers[id].bound_at = Some(self.now);
        }
        Heading::Toward(standing_at(pool.graphs.class(), step.at.chunk, step.at.column, step.rest))
    }
}

/// The cell `position` stands in, among the built graphs'.
fn standing_cell<W: Held>(pool: &Pool, position: &MorkPosition, world: &W) -> Option<Standing> {
    let own = find_cell(pool.graphs.class(), position, |chunk, column| {
        let place = world.slot(chunk).filter(|&place| pool.graphs.is_built(place, chunk))?;
        Some(rests_of(pool.graphs.column(place, column)))
    });
    let (chunk, column, rest) = own?;
    let place = world.slot(chunk).expect("a cell found in a held place");
    let level = pool.graphs.level_of(place, column, rest)?;
    Some(Standing { chunk, place, column, level })
}

/// The places an edit of `voxel` can change a cell of `class` in, from the lowest to the highest: as far across
/// as the body reaches round a corner, and in height from the layers whose cells the box's clearance and lift read
/// it from, to the layers of the cells whose edges' drops end on it as their support. A source of a maximum drop
/// rests `drop_layers() + 1` over the landing's support, so an edit of that support is read from there, in the chunk
/// layer over its own.
pub(crate) fn edit_region(class: &BodyClass, voxel: [i32; 3]) -> (ChunkPos, ChunkPos) {
    let across = class.reach_columns() + 1;
    let (below, above) = (class.tall() + class.step_layers() + 1, class.drop_layers() + 2);
    let chunk_of = |voxel: [i32; 3]| ChunkPos::new(voxel[0] >> 4, voxel[1] >> 4, voxel[2] >> 4);
    (
        chunk_of([voxel[0] - across, voxel[1] - below, voxel[2] - across]),
        chunk_of([voxel[0] + across, voxel[1] + above, voxel[2] + across]),
    )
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

    /// Whether any complete field, or the build, covers a place in the box from `low` to `high`.
    fn covers(&self, low: ChunkPos, high: ChunkPos) -> bool {
        self.slots.iter().any(|slot| slot.field.area().is_some_and(|area| area.meets(low, high)))
            || self.run.is_some_and(|_| self.build.area().meets(low, high))
    }

    /// Something changed in the places from `low` to `high`: the graphs there are rebuilt where a field covers
    /// them and dropped where none does, the fields covering them are dirty, and a build over them starts again.
    fn invalidate<W: Held>(&mut self, world: &W, low: ChunkPos, high: ChunkPos, tick: u64) {
        let needed = self.covers(low, high);
        for x in low.x..=high.x {
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    let chunk = ChunkPos::new(x, y, z);
                    let Some(place) = world.slot(chunk) else { continue };
                    if self.graphs.state(place) == SlotState::Empty || self.graphs.chunk(place) != Some(chunk) {
                        continue;
                    }
                    if needed {
                        self.graphs.assign(place, chunk);
                    } else {
                        self.graphs.release(place);
                    }
                }
            }
        }
        for slot in &mut self.slots {
            if slot.field.area().is_some_and(|area| area.meets(low, high)) {
                slot.dirty_since.get_or_insert(tick);
            }
        }
        if let Some(run) = self.run.as_mut()
            && self.build.area().meets(low, high)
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
    // A build the world changed under starts again, so that it never reads a place that has gone.
    if let Some(run) = pool.run.as_mut()
        && run.dirty
    {
        run.dirty = false;
        run.done = false;
        pool.build.start(pool.build.area(), run.goal).expect("the goal was in the area it started with");
        stats.builds_restarted += 1;
    }
    release_unfollowed(pool, pursuers, class, stats);
    rebuild_graphs(pool, world, budget, stats);
    place_build(pool, pursuers, class, tick, stats);
    resolve(pool, pursuers, class, tick, stats);
    advance_build(pool, pursuers, class, world, budget, stats);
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
            slot.dirty_since = None;
            stats.slots_released += 1;
        }
    }
}

/// Builds the graphs an edit or an arrival made stale, before any field build takes the budget.
fn rebuild_graphs<W: Held>(pool: &mut Pool, world: &W, budget: &mut u32, stats: &mut NavStats) {
    for place in 0..world.places() {
        if *budget == 0 {
            break;
        }
        if pool.graphs.state(place) == SlotState::Building && pool.graphs.step(place, world, budget) == SlotState::Built
        {
            stats.graphs_rebuilt += 1;
        }
    }
}

/// Takes a finished build into a slot, by the four rules, and gives its cohort the route.
fn place_build(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    let Some(run) = pool.run.filter(|run| run.done) else { return };
    let cohort = pursuers.iter().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort).count();
    let same = pool.slots.iter().position(|slot| slot.field.goal() == Some(run.goal));
    if same.is_none() && cohort == 0 {
        pool.build.cancel();
        pool.run = None;
        stats.builds_discarded += 1;
        return;
    }
    let outside = |slot: usize| {
        pursuers
            .iter()
            .filter(|pursuer| ours(pursuer, class) && !pursuer.in_cohort && pursuer.route == Some(slot_number(slot)))
            .count()
    };
    let slots = pool.slots.len();
    let target = same
        .or_else(|| pool.slots.iter().position(|slot| slot.field.goal().is_none()))
        .or_else(|| (0..slots).find(|&slot| outside(slot) == 0))
        .unwrap_or_else(|| (0..slots).min_by_key(|&slot| (outside(slot), slot)).expect("a class has a slot"));
    let target_number = slot_number(target);
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        if pursuer.route == Some(target_number) && !pursuer.in_cohort && same != Some(target) {
            pursuer.route = None;
            stats.routes_released_by_saturation += 1;
        }
    }
    let slot = &mut pool.slots[target];
    pool.build.finish_into(&mut slot.field);
    slot.dirty_since = None;
    stats.builds_completed += 1;
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.in_cohort) {
        // Also where the slot keeps its number: the field it holds is another goal's now.
        pursuer.in_cohort = false;
        pursuer.route = Some(target_number);
        pursuer.route_since = tick;
        stats.routes_adopted += 1;
    }
    #[cfg(test)]
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.route == Some(target_number)) {
        pursuer.placed = Some((tick, target_number));
    }
    pool.run = None;
}

fn slot_number(slot: usize) -> u8 {
    u8::try_from(slot).expect("sizing holds a class's slots to a byte")
}

/// Gives each pursuer what its goal asks for: a complete slot, else a place in the build's cohort, else a
/// place in the table of wanted goals.
fn resolve(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, tick: u64, stats: &mut NavStats) {
    for entry in &mut pool.wanted[..pool.wanted_len] {
        entry.live = false;
    }
    for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
        let Some(goal) = pursuer.goal else {
            pursuer.route = None;
            pursuer.in_cohort = false;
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
            pursuer.in_cohort = pool.run.is_some_and(|run| run.goal == goal);
        } else if pool.run.is_some_and(|run| run.goal == goal) {
            pursuer.in_cohort = true;
        } else {
            pool.keep_wanted(goal);
        }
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
    budget: &mut u32,
    stats: &mut NavStats,
) {
    if pool.run.is_none() {
        start_build(pool, pursuers, class, stats);
    }
    let Some(run) = pool.run.as_mut().filter(|run| !run.done) else { return };
    match pool.build.advance(&mut pool.graphs, world, world, budget) {
        Progress::Done => run.done = true,
        Progress::NoGoal => {
            let goal = run.goal;
            pool.build.cancel();
            pool.run = None;
            stats.builds_without_goal += 1;
            // The build's cohort ends with it, whatever goals its members have now: none takes a field of another's.
            for pursuer in pursuers.iter_mut().filter(|pursuer| ours(pursuer, class)) {
                pursuer.in_cohort = false;
                if pursuer.goal == Some(goal) {
                    pursuer.goal = None;
                    // No longer what a lookup finds: it is asked again.
                    pursuer.current = false;
                }
            }
            for (number, slot) in pool.slots.iter_mut().enumerate().filter(|(_, slot)| slot.field.goal() == Some(goal))
            {
                slot.field.clear();
                slot.dirty_since = None;
                let number = slot_number(number);
                for pursuer in
                    pursuers.iter_mut().filter(|pursuer| ours(pursuer, class) && pursuer.route == Some(number))
                {
                    pursuer.route = None;
                }
            }
        }
        Progress::Pending | Progress::Idle => {}
    }
}

/// Starts the build that was wanted first: the dirty slot's goal, or the wanted table's, the dirty slot on a tie.
/// A dirty slot is wanted from the tick it went dirty for as long as someone follows it, whatever goals its
/// followers have now: its cohort is those followers.
fn start_build(pool: &mut Pool, pursuers: &mut [Pursuer], class: u8, stats: &mut NavStats) {
    let followed =
        |slot: usize| pursuers.iter().any(|pursuer| ours(pursuer, class) && pursuer.route == Some(slot_number(slot)));
    let dirty = pool
        .slots
        .iter()
        .enumerate()
        .filter(|&(slot, held)| held.field.goal().is_some() && followed(slot))
        .filter_map(|(slot, held)| held.dirty_since.map(|since| (since, slot)))
        .min();
    let wanted = pool.wanted[..pool.wanted_len]
        .iter()
        .enumerate()
        .min_by_key(|(_, entry)| (entry.since, key(&entry.goal)))
        .map(|(at, entry)| (at, *entry));
    let (goal, replaced) = match (dirty, wanted) {
        (Some((since, slot)), wanted) if wanted.is_none_or(|(_, entry)| since <= entry.since) => {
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
        pursuer.in_cohort = pursuer.goal == Some(goal) || (replaced.is_some() && pursuer.route == replaced);
    }
    pool.build.start(pool.box_around(&goal), goal).expect("a box centred on the goal holds it");
    pool.run = Some(Run { goal, done: false, dirty: false });
    stats.builds_started += 1;
}

const _: () = assert!(COLUMNS <= 256, "a column fits a byte");
