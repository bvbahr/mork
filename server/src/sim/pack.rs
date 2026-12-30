//! The pack (slice/flow, step 4b): eight navigators go round the wall course of `sim::pursuit` to one player, each
//! arriving within the course's bound, and keep from standing on one another by soft separation (call 9) everywhere
//! but at the door, where spacing gives way (DESIGN.md, Squeeze at a narrow passage).
//!
//! The course is `sim::pursuit`'s wall across a chunk boundary, with its two-voxel doorway (`GAP`, the one of
//! `a_navigator_goes_through_a_doorway_two_voxels_wide...`), at its quick budget, which isolates the routing from
//! the first route's latency (`sim::doorway` stages that). The pack starts as a cluster of two rows of four, the
//! content's minimum apart, eight voxels west of the wall and aside from the player's line, out of the door zone,
//! each remembering the player eight voxels east of it: the doorway is off the line, so the pack must go to it.
//! Two controls of the same pack show what the push does: a kind that is not pushed stays as close as it began,
//! and a steerer stalls at the wall.
//!
//! The bound is the courses' (PLAN.md, Courses): 1.5 × L / `walk_speed` + 2 s from the start tick. L is the
//! shortest walkable route from the cluster's middle to within reach of the player, by hand and from the body and
//! the walls alone, never from navigation: a body of radius r passes a doorway only with its centre r from each
//! jamb, so through a doorway of two voxels (one metre) and a radius of 0.35 m only on a lane of centres 0.3 m
//! wide. The route is the taut string round the corners of the lower jamb's wall grown by r: from the cluster's
//! middle to the lane's lower edge at the wall's west face less r, along that edge to the wall's east face plus r,
//! and on to the player's place, less the reach it stops at (`route_m`).
//!
//! The door zone is a box fixed in metres from the walls before the run (`Zone`), never read from navigation. Over
//! the window from the start tick to the last arrival, for each pair, over the ticks both pursue and neither stands
//! in the zone (end-of-tick places), the two centres are nearer than the content's minimum on at most a tenth of
//! them; so they are over the ticks after both have left the zone beyond the wall; and every pair is counted on
//! at least ten ticks before either first enters it. Spacing gives way only at the door: each tick, a member whose
//! push was left out was pushed from a place in the zone (the place the crowd read it at, as the tick's mobs began
//! to step), and so was every member bound for the passage; the members that gave way sum to the counter's rise.
//!
//! The straight pack finds no routes: two ranks of four abreast, the content's minimum
//! apart, go at a player on the line of the door's lane, so that the outer ones have to slide along the wall into
//! it. It is held to the same spacing and door checks (the owner's tenth, `MOST_CLOSE`), and each of it arrives within
//! the seconds the owner gave a pack at a door (`MOST_SECONDS_AT_A_DOOR`), from each of our starting places across the
//! lane (`SHIFTS_M`). One hunter
//! alone is held to the course's bound, its L the straight line from the pack's middle to the player, less the
//! reach. The same pack goes at an unbroken wall, where every push stays. Hunters that slide along a wall to a player
//! who stands by it past its door are not turned back to the door, in a pack or alone. A pair or one alone beside a
//! door goes through it to a player who stands beyond the wall and aside, and none turns back from the door. Hunters
//! held by a wall that step to one door from opposite sides, each after a player beyond the other, pass one another
//! within the owner's seconds (`MOST_SECONDS_AT_A_DOOR`) and leave none in the lane (two walking straight in on the
//! door's line do not pass).
//!
//! The crowd (`crowd`) is what a pack of eight cannot show, since each of eight reads all the others: thirty-two
//! straight hunters round one standing player in the open, held to the pack's share (`MOST_CLOSE`) for every pair and
//! then to come to rest so that none of them is seen to walk on the spot; and the same thirty-two round a player who
//! walks a five-metre leg to and fro by their inputs, held to the owner's walking share (`MOST_CLOSE_WALKING`).
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::content::{HearingContent, KindContent};
use mork_core::movement::{FULL_INPUT, duration_ticks};
use mork_core::world::block::AIR;
use mork_core::world::coords::VOXEL_METRES;

use crate::block::{test_block as block, test_shared};
use crate::mobs::Sample;
use crate::spacing::DoorStep;
use crate::stats::MobState;

use super::hearing::drive;
use super::plants_tests::new_ground_shared;
use super::pursuit::{NAVIGATOR, QUICK, STEERER, boundary_offset, face, remember_at, standing_voxel, wall_with_a_gap};
use super::tests::*;
use super::*;

/// The walker that finds no routes and is kept apart from its pack.
const SPACED_STEERER: &str = "mork.test:spaced_steerer";

/// The control: the navigator with no push.
const UNSEPARATED: &str = "mork.test:unseparated_navigator";
const PACK: usize = 8;
/// The cluster's columns, its rows' places south of the player's line (aside from the door, so that no member starts
/// in the zone and each walks at least 1.75 m across before it can enter it), and its pitch, the content's minimum.
const COLUMNS: usize = 4;
const ROWS_M: [f32; 2] = [-2.0, -1.5];
/// The wall's gap, in voxels of z, and how far, in voxels, either side of the wall the cluster and the player
/// stand: as far as the arena's floor reaches from a wall on the chunk boundary nearest its centre. The gap is
/// the two-voxel doorway of `sim::pursuit`, off the line from the cluster to the player.
const GAP: std::ops::RangeInclusive<i32> = 4..=5;
const WEST_VOXELS: i32 = 8;
const EAST_VOXELS: i32 = 8;
/// The straight pack's rear rank stands this far west of the wall: far enough for `LEAST_APPROACH`.
const STRAIGHT_WEST_VOXELS: i32 = 10;
/// The owner's number for the last of a straight pack through a door on its way, in seconds from setting off.
const MOST_SECONDS_AT_A_DOOR: u64 = 8;
/// Seven starting places across the door's line, in metres: our sweep across the lane, including the shifts where an
/// unpushed lane left pairs close.
const SHIFTS_M: [f32; 7] = [-0.4, -0.32, -0.2, -0.18, 0.0, 0.2, 0.4];
/// The owner's bound on the share of a pair's ticks it may be nearer than the minimum for a standing crowd or a pack.
const MOST_CLOSE: f32 = 0.10;
/// The owner's bound on the share of a pair's ticks it may be nearer than the minimum for a horde on the move, stated
/// apart from `MOST_CLOSE`.
const MOST_CLOSE_WALKING: f32 = 0.25;
/// The fewest ticks a pair is counted on before either member first enters the door zone: a metre's walk.
const LEAST_APPROACH: u32 = 10;
/// The squeeze's reach per axis at the sweep's widest `squeeze_cells`, 3: (3 + 1) × 0.5 m. The zone is this far
/// before the wall and from the lane's line, and holds the queue the bounded attempt saw (STATE.md, Evidence).
const ZONE_REACH_M: f32 = 2.0;
/// The ticks a course runs at most: well past its bound.
const LIMIT_TICKS: u64 = 400;

fn voxels(count: i32) -> f32 {
    f32::from(i16::try_from(count).expect("a few voxels"))
}

fn ticks_f(ticks: u32) -> f32 {
    f32::from(u16::try_from(ticks).expect("a few ticks"))
}

/// The door zone: a box of centres, in metres east and south of the wall's east column's middle, fixed from the
/// walls: from `ZONE_REACH_M` before the wall's west face to one voxel past its east face, and within
/// `ZONE_REACH_M` of the lane's line, the gap's middle.
#[derive(Clone, Copy, Debug)]
struct Zone {
    east: [f32; 2],
    south: [f32; 2],
}

impl Zone {
    fn of(gap: &std::ops::RangeInclusive<i32>) -> Self {
        // The wall's columns are one before the east column and it: the west face is a voxel and a half before the
        // east column's middle, the east face half a voxel past it.
        let (west_face, east_face) = (-1.5 * VOXEL_METRES, 0.5 * VOXEL_METRES);
        let lane = f32::midpoint(voxels(*gap.start()), voxels(*gap.end())) * VOXEL_METRES;
        Self {
            east: [west_face - ZONE_REACH_M, east_face + VOXEL_METRES],
            south: [lane - ZONE_REACH_M, lane + ZONE_REACH_M],
        }
    }

    fn holds(&self, [east, south]: [f32; 2]) -> bool {
        (self.east[0]..=self.east[1]).contains(&east) && (self.south[0]..=self.south[1]).contains(&south)
    }

    /// Whether `east` is past the zone's far edge: out of it for good.
    fn past(&self, [east, _]: [f32; 2]) -> bool {
        east > self.east[1]
    }
}

/// Where `here` is, in metres east and south of the wall's east column's middle.
fn relative(here: &MorkPosition, wall: &MorkPosition) -> [f32; 2] {
    let [east, _, south] = wall.to(here);
    [east, south]
}

/// For each pair, the ticks it was counted over, and those of them nearer than the minimum.
#[derive(Debug, PartialEq)]
struct Pairs<const N: usize = PACK> {
    counted: [[u32; N]; N],
    close: [[u32; N]; N],
}

impl<const N: usize> Default for Pairs<N> {
    fn default() -> Self {
        Self { counted: [[0; N]; N], close: [[0; N]; N] }
    }
}

impl<const N: usize> Pairs<N> {
    fn count(&mut self, [a, b]: [usize; 2], close: bool) {
        self.counted[a][b] += 1;
        self.close[a][b] += u32::from(close);
    }

    fn share(&self, [a, b]: [usize; 2]) -> f32 {
        ticks_f(self.close[a][b]) / ticks_f(self.counted[a][b].max(1))
    }

    /// Every pair of the pack, the lower member first.
    fn pairs() -> impl Iterator<Item = [usize; 2]> {
        (0..N).flat_map(|a| (a + 1..N).map(move |b| [a, b]))
    }

    /// The largest share of a pair's counted ticks spent nearer than the minimum, and the pair.
    fn worst(&self) -> (f32, [usize; 2]) {
        Self::pairs().fold((0.0, [0, 0]), |worst, pair| {
            let share = self.share(pair);
            if share > worst.0 { (share, pair) } else { worst }
        })
    }

    /// The fewest ticks any pair was counted over.
    fn fewest(&self) -> u32 {
        Self::pairs().map(|[a, b]| self.counted[a][b]).min().unwrap_or(0)
    }
}

/// What a course came to.
#[derive(Debug, Default, PartialEq)]
struct Outcome {
    /// The tick each member first came within reach of the player, counted from the start tick.
    arrived: [Option<u64>; PACK],
    /// The ticks of the window, from the start to the last arrival (or the course's end).
    window: u64,
    /// The pairs over the ticks both pursue and neither is in the door zone (asserted); over those that both
    /// pursue and not both are in it (what `adopt-strict` would count, printed); before either first enters it;
    /// and after both have left it beyond the wall.
    counted: Pairs,
    strict: Pairs,
    approach: Pairs,
    spread: Pairs,
    /// Pair-ticks both pursued, and those of them the zone exempted from the asserted count.
    pursued: u32,
    exempted: u32,
    /// Member-ticks a push was left out, the ones of them pushed from outside the zone, member-ticks bound for the
    /// passage from outside it, and ticks the members that gave way did not sum to the counter's rise.
    gave_way: u32,
    gave_way_outside: Vec<(u64, usize)>,
    bound_outside: Vec<(u64, usize)>,
    unreconciled: Vec<u64>,
    /// The most candidates read in one tick, and the bound on them, pursuers × the content's candidates.
    most_reads: u64,
    reads_bound: u64,
    /// The tick bound of arrival, from the hand-measured route.
    bound: f32,
    /// The course's ticks a second.
    tick_hz: u32,
}

impl Outcome {
    /// Notes the tick's give-ways and bound members and where from, as the crowd read them as the mobs began to
    /// step; returns how many gave way.
    fn observe_door(
        &mut self,
        arena: &Arena,
        mobs: &[ActorHandle],
        (zone, wall): (&Zone, &MorkPosition),
        tick: u64,
    ) -> u32 {
        let mut gave_way = 0;
        for (member, &mob) in mobs.iter().enumerate() {
            if let Some(from) = spared_from(arena, mob) {
                gave_way += 1;
                if !zone.holds(relative(&from, wall)) {
                    self.gave_way_outside.push((tick, member));
                }
            }
            if let Some(from) = bound_from(arena, mob)
                && !zone.holds(relative(&from, wall))
            {
                self.bound_outside.push((tick, member));
            }
        }
        self.gave_way += gave_way;
        gave_way
    }
}

/// Where the crowd stood `mob` when its push was read, if that push was left out this tick.
fn spared_from(arena: &Arena, mob: ActorHandle) -> Option<MorkPosition> {
    let spacing = arena.sim.spacing.as_ref().expect("spacing");
    spacing.spared(mob.id).then(|| spacing.place(usize::from(mob.id)))
}

/// Where the crowd stood `mob` when the tick's pack was gathered, if its heading found it bound for a passage one
/// lane wide this tick.
fn bound_from(arena: &Arena, mob: ActorHandle) -> Option<MorkPosition> {
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    let spacing = arena.sim.spacing.as_ref().expect("spacing");
    routes.bound(usize::from(mob.id)).then(|| spacing.place(usize::from(mob.id)))
}

fn distance(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [dx, dy, dz] = from.to(to);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// L of the module's docs, in metres: the shortest walkable route from `from` (metres east and south of the
/// arena's centre) to `goal`, less the `reach` it stops at, round the lower jamb's corners grown by `radius`.
fn route_m(from: [f32; 2], goal: [f32; 2], at: i32, radius: f32, reach: f32) -> f32 {
    // The wall's columns are `at - 1` and `at`, a voxel's middle its number: its faces are half a voxel beyond.
    let (west_face, east_face) = ((voxels(at) - 1.5) * VOXEL_METRES, (voxels(at) + 0.5) * VOXEL_METRES);
    // The gap's first voxel, its low face half a voxel before its number, is the lower jamb.
    let lane_edge = (voxels(*GAP.start()) - 0.5) * VOXEL_METRES + radius;
    let (enter, leave) = ([west_face - radius, lane_edge], [east_face + radius, lane_edge]);
    let between = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    between(from, enter) + between(enter, leave) + between(leave, goal) - reach
}

/// Where a course's pack goes, about the wall.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Off to a door aside from the player's line, which only a route finds.
    Round,
    /// Straight through a door on its way: the pack's middle and the place it remembers are on the lane's line.
    Through,
    /// Straight at a wall with no door.
    Against,
}

impl Way {
    fn gap(self) -> std::ops::RangeInclusive<i32> {
        match self {
            Self::Round | Self::Through => GAP,
            // Empty: no voxel is left out.
            Self::Against => std::ops::RangeInclusive::new(1, 0),
        }
    }

    fn zone(self) -> Zone {
        match self {
            Self::Round | Self::Through => Zone::of(&GAP),
            Self::Against => Zone { east: [f32::INFINITY; 2], south: [0.0; 2] },
        }
    }

    /// Metres south of the arena's centre of the place the pack remembers.
    fn goal_south_m(self) -> f32 {
        match self {
            Self::Round => 0.0,
            Self::Through | Self::Against => lane_m(&GAP),
        }
    }

    /// Where member `n` starts, in metres east and south of the arena's centre, `pitch` from its neighbours.
    fn start(self, n: usize, at: i32, pitch: f32) -> [f32; 2] {
        let steps = |count: usize| f32::from(u8::try_from(count).expect("a few")) * pitch;
        match self {
            Self::Round => [voxels(at - WEST_VOXELS) * VOXEL_METRES + steps(n % COLUMNS), ROWS_M[n / COLUMNS]],
            // Two ranks of four abreast, as `demo-pack` has them, so that the outer members' own lines miss the lane
            // and they must slide into it.
            Self::Through | Self::Against => [
                voxels(at - STRAIGHT_WEST_VOXELS) * VOXEL_METRES + steps(n / COLUMNS),
                self.goal_south_m() + steps(n % COLUMNS) - steps(COLUMNS - 1) / 2.0,
            ],
        }
    }
}

/// The middle of the lane through `gap`, in metres south of the arena's centre.
fn lane_m(gap: &std::ops::RangeInclusive<i32>) -> f32 {
    f32::midpoint(voxels(*gap.start()), voxels(*gap.end())) * VOXEL_METRES
}

fn course(kind: &'static str, way: Way) -> Outcome {
    course_of(kind, way, PACK, 0.0)
}

/// The wall of a course that goes `way`, at the voxel column returned, and the player east of it.
fn course_ground(kind: &'static str, way: Way) -> (Arena, i32, ActorHandle) {
    let mut arena = Arena::open_with(|options| {
        options.content.world.nav_work_per_tick = Some(QUICK);
        if way != Way::Round {
            customize_kinds(
                options,
                [(kind, |kind: &mut KindContent| {
                    // Longer than the course, as the base set's zombie has it.
                    kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
                })],
            );
        }
    });
    let at = boundary_offset(&arena);
    let player = arena.add_player(0, voxels(at + EAST_VOXELS) * VOXEL_METRES, way.goal_south_m());
    arena.settle();
    wall_with_a_gap(&mut arena, at, way.gap());
    (arena, at, player)
}

/// The course with the pack's first `members` alone, held to the whole pack's bound, the pack starting `shift_m`
/// south of its place.
fn course_of(kind: &'static str, way: Way, members: usize, shift_m: f32) -> Outcome {
    course_recorded(kind, way, members, shift_m, (LIMIT_TICKS, 0), |_, _, _, _| {})
}

/// Runs `course_of` for at most `max_ticks` (continuing `tail_ticks` after all members arrive) while invoking
/// `on_tick` after each stepped tick.
fn course_recorded(
    kind: &'static str,
    way: Way,
    members: usize,
    shift_m: f32,
    (max_ticks, tail_ticks): (u64, u64),
    mut on_tick: impl FnMut(&mut Arena, i32, &[ActorHandle], u64),
) -> Outcome {
    let (mut arena, at, player) = course_ground(kind, way);
    // The separation the pack's kind asks of it is the navigator's, whatever kind is run: the steerer has none.
    let navigator = test_shared().actors().kind_number(NAVIGATOR).expect("the navigator kind");
    let spacing = arena.shared.options.hunt_table.spacing(navigator).expect("a spaced navigator");
    let pitch = spacing.separation_m;
    let origins: Vec<[f32; 2]> = (0..PACK)
        .map(|n| {
            let [east, south] = way.start(n, at, pitch);
            [east, south + shift_m]
        })
        .collect();
    let mobs: Vec<ActorHandle> = origins[..members].iter().map(|&[x, z]| arena.add_mob(kind, x, z)).collect();
    let goal = [voxels(at + EAST_VOXELS) * VOXEL_METRES, way.goal_south_m()];
    let place = standing_voxel(&arena, [at + EAST_VOXELS, 1, 0]).moved([0.0, 0.0, goal[1]]).expect("in world");
    for &mob in &mobs {
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let count = f32::from(u8::try_from(PACK).expect("a few"));
    let middle = [0, 1].map(|axis| origins.iter().map(|origin| origin[axis]).sum::<f32>() / count);
    let route = match way {
        Way::Round => route_m(middle, goal, at, habitus.radius, habitus.reach),
        Way::Through | Way::Against => (goal[0] - middle[0]).hypot(goal[1] - middle[1]) - habitus.reach,
    };
    let tick_hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let bound = 1.5 * route / habitus.walk_speed * tick_hz + 2.0 * tick_hz;
    let (wall, zone) = (standing_voxel(&arena, [at, 1, 0]), way.zone());
    let mut outcome = Outcome {
        reads_bound: PACK as u64 * u64::from(spacing.separation_candidates),
        bound,
        tick_hz: arena.shared.options.content.tick_hz,
        ..Outcome::default()
    };
    let (mut entered, mut left) = ([false; PACK], [false; PACK]);
    let mut stats = arena.stats().spacing;
    let mut tail = None::<u64>;
    for tick in 1..=max_ticks {
        arena.step_tick();
        on_tick(&mut arena, at, &mobs, tick);
        let now = arena.stats().spacing;
        outcome.most_reads = outcome.most_reads.max(now.candidates - stats.candidates);
        // What the tick's give-ways and bound pursuers were, from the places the crowd read them at as the mobs
        // began to step.
        let gave_way = outcome.observe_door(&arena, &mobs, (&zone, &wall), tick);
        if now.spared - stats.spared != u64::from(gave_way) {
            outcome.unreconciled.push(tick);
        }
        stats = now;
        // Spacing, by the places the tick ended at.
        let places: Vec<_> = mobs.iter().map(|&mob| arena.sim.actors.get(mob).expect("mob").state.position).collect();
        let pursuing: Vec<_> =
            mobs.iter().map(|&mob| arena.sim.mobs.get(mob).expect("mob").target().is_some()).collect();
        let at_the_door: Vec<_> = places.iter().map(|here| zone.holds(relative(here, &wall))).collect();
        for (member, here) in places.iter().enumerate() {
            left[member] |= zone.past(relative(here, &wall));
        }
        for (a, here) in places.iter().enumerate() {
            if outcome.arrived[a].is_none() && distance(here, &place) <= habitus.reach {
                outcome.arrived[a] = Some(tick);
            }
            for b in a + 1..members {
                if !(pursuing[a] && pursuing[b]) {
                    continue;
                }
                let close = distance(here, &places[b]) < spacing.separation_m;
                outcome.pursued += 1;
                if !(at_the_door[a] && at_the_door[b]) {
                    outcome.strict.count([a, b], close);
                }
                if at_the_door[a] || at_the_door[b] {
                    outcome.exempted += 1;
                    continue;
                }
                outcome.counted.count([a, b], close);
                if !entered[a] && !entered[b] {
                    outcome.approach.count([a, b], close);
                }
                if left[a] && left[b] {
                    outcome.spread.count([a, b], close);
                }
            }
        }
        for (member, door) in at_the_door.iter().enumerate() {
            entered[member] |= door;
        }
        outcome.window = tick;
        if outcome.arrived[..members].iter().all(Option::is_some)
            && (tail_ticks == 0 || tick >= *tail.get_or_insert(tick + tail_ticks))
        {
            break;
        }
    }
    outcome
}

/// Whether the zone exempted `outcome`'s pair-ticks: their share of the ticks both pursued.
fn exempted_share(outcome: &Outcome) -> f32 {
    f32::from(u16::try_from(outcome.exempted).expect("a few"))
        / f32::from(u16::try_from(outcome.pursued.max(1)).expect("a few"))
}

#[test]
fn a_pack_of_eight_goes_round_a_wall_to_one_player_each_within_the_bound_and_spaces_itself_but_at_the_door() {
    let pack = course(NAVIGATOR, Way::Round);
    let ((share, pair), (spread, spread_pair), (strict, strict_pair)) =
        (pack.counted.worst(), pack.spread.worst(), pack.strict.worst());
    println!(
        "pack: arrived {:?}, window {} ticks, bound {:.1}; worst pair {pair:?} nearer than the minimum on {share:.3} \
         of its counted ticks (at most {MOST_CLOSE}); after the door worst pair {spread_pair:?} on {spread:.3} of at \
         least {} ticks; the strict rule's worst pair {strict_pair:?} on {strict:.3}; the zone exempted {:.3} of the \
         pair-ticks; ticks before the zone, per pair {:?}; give-ways {}; most reads in a tick {} (at most {})",
        pack.arrived,
        pack.window,
        pack.bound,
        pack.spread.fewest(),
        exempted_share(&pack),
        pack.approach.counted,
        pack.gave_way,
        pack.most_reads,
        pack.reads_bound
    );
    for (member, arrived) in pack.arrived.iter().enumerate() {
        let arrived = arrived.unwrap_or_else(|| panic!("member {member} arrives within {LIMIT_TICKS} ticks"));
        let ticks = f32::from(u16::try_from(arrived).expect("a few ticks"));
        assert!(ticks <= pack.bound, "member {member} arrived at tick {arrived}, bound {:.0}", pack.bound);
    }
    assert!(share <= MOST_CLOSE, "the pair {pair:?} was nearer than the minimum on {share:.3} of its counted ticks");
    assert!(
        pack.approach.fewest() >= LEAST_APPROACH,
        "a pair was counted on {} ticks before the zone",
        pack.approach.fewest()
    );
    assert!(pack.spread.fewest() > 0, "every pair left the zone before the window ended");
    assert!(
        spread <= MOST_CLOSE,
        "the pair {spread_pair:?} was nearer than the minimum on {spread:.3} of its ticks after the door"
    );
    assert!(pack.gave_way_outside.is_empty(), "pushes dropped outside the zone: {:?}", pack.gave_way_outside);
    assert!(pack.bound_outside.is_empty(), "members bound for the passage outside the zone: {:?}", pack.bound_outside);
    assert!(pack.unreconciled.is_empty(), "ticks the give-ways did not match the counter: {:?}", pack.unreconciled);
    assert!(pack.gave_way > 0, "the squeeze ran: some member gave way");
    assert!(pack.most_reads <= pack.reads_bound, "{} reads in a tick, bound {}", pack.most_reads, pack.reads_bound);
    assert_eq!(course(NAVIGATOR, Way::Round), pack, "the same ticks and shares on a second run");
}

#[test]
fn a_navigator_is_bound_for_the_doorway_on_the_ticks_it_is_within_its_cells_of_it_and_no_others() {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    let at = boundary_offset(&arena);
    let player = arena.add_player(0, voxels(at + EAST_VOXELS) * VOXEL_METRES, 0.0);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    let mob = arena.add_mob(NAVIGATOR, voxels(at - WEST_VOXELS) * VOXEL_METRES, 0.0);
    remember_at(&mut arena, mob, player, [at + EAST_VOXELS, 1, 0]);
    let wall = standing_voxel(&arena, [at, 1, 0]);
    let navigator = test_shared().actors().kind_number(NAVIGATOR).expect("the navigator kind");
    let squeeze = arena.shared.options.hunt_table.navigation(navigator).expect("a navigator").squeeze_cells;
    // The narrow cells stand on the wall's two columns and the one past them, a voxel apart: a pursuer is bound
    // within (squeeze_cells + 1) voxels, as many half metres, of the first and last of them along an axis.
    let reach_m = (f32::from(squeeze) + 1.0) * VOXEL_METRES;
    let (first, last) = (-1.5 * VOXEL_METRES, 0.5 * VOXEL_METRES);
    let mut bound = 0;
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        let east = relative(&here, &wall)[0];
        let stamped = bound_from(&arena, mob).is_some();
        if stamped {
            bound += 1;
            assert!(
                (first - reach_m..=last + reach_m).contains(&east),
                "bound at tick {tick}, {east} m east of the wall's middle"
            );
        }
        if distance(&here, &standing_voxel(&arena, [at + EAST_VOXELS, 1, 0])) < 0.5 {
            break;
        }
    }
    assert!(bound > 0, "the navigator was bound for the doorway on some tick");
}

#[test]
fn a_pair_flush_to_the_wall_gives_way_where_it_is_bound_and_pushed_and_the_counter_agrees() {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    let at = boundary_offset(&arena);
    let player = arena.add_player(0, voxels(at + EAST_VOXELS) * VOXEL_METRES, 0.0);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    // Two members straddling the doorway's lane (its middle is 2.25 m south), a metre before the wall's west face.
    let x = voxels(at) * VOXEL_METRES - 1.75;
    let pair: Vec<_> = [2.1, 2.4].map(|z| arena.add_mob(NAVIGATOR, x, z)).into();
    for &mob in &pair {
        remember_at(&mut arena, mob, player, [at + EAST_VOXELS, 1, 0]);
    }
    let (wall, zone) = (standing_voxel(&arena, [at, 1, 0]), Zone::of(&GAP));
    let mut spared_ticks = 0;
    let (mut spared_total, mut reads) = (0, 0);
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        let now = arena.stats().spacing;
        let gave_way: Vec<_> = pair.iter().filter_map(|&mob| spared_from(&arena, mob)).collect();
        assert_eq!(now.spared - spared_total, gave_way.len() as u64, "the counter's rise at tick {tick}");
        for place in &gave_way {
            assert!(zone.holds(relative(place, &wall)), "gave way at tick {tick} from outside the zone");
        }
        spared_ticks += u32::from(!gave_way.is_empty());
        assert!(now.candidates - reads <= 2 * 24, "reads stay at most pursuers x candidates");
        (spared_total, reads) = (now.spared, now.candidates);
        if pair.iter().all(|&mob| arena.sim.mobs.get(mob).expect("mob").target().is_none()) {
            break;
        }
    }
    assert!(spared_ticks > 0, "the pair gave way on some tick");
}

#[test]
fn a_pack_whose_kind_is_not_pushed_is_nearer_than_the_minimum_where_the_zone_does_not_exempt_it_and_reads_nobody() {
    let pack = course(UNSEPARATED, Way::Round);
    let (share, pair) = pack.counted.worst();
    println!(
        "unseparated pack: arrived {:?}; worst pair {pair:?} nearer than the minimum on {share:.3} of its counted ticks",
        pack.arrived
    );
    assert!(
        share > MOST_CLOSE,
        "the control's worst pair is nearer than the minimum on only {share:.3} of its counted ticks"
    );
    assert_eq!(pack.most_reads, 0, "and the control reads nobody");
}

#[test]
fn a_pack_of_steerers_stalls_at_the_wall() {
    let pack = course(STEERER, Way::Round);
    assert_eq!(pack.arrived, [None; PACK], "no steerer of the pack gets round the wall");
}

#[test]
fn an_outer_member_of_the_straight_pack_alone_slides_into_the_door_and_arrives_within_the_bound() {
    let alone = course_of(SPACED_STEERER, Way::Through, 1, 0.0);
    println!("straight hunter alone: arrived {:?}, bound {:.1}", alone.arrived[0], alone.bound);
    let arrived = alone.arrived[0].expect("it arrives");
    let ticks = f32::from(u16::try_from(arrived).expect("a few ticks"));
    assert!(ticks <= alone.bound, "arrived at tick {arrived}, bound {:.0}", alone.bound);
}

#[test]
fn a_straight_pack_of_eight_passes_a_door_on_its_way_within_the_owners_seconds_keeping_apart_outside_it() {
    let packs = SHIFTS_M.map(|shift_m| (shift_m, course_of(SPACED_STEERER, Way::Through, PACK, shift_m)));
    for (shift_m, pack) in &packs {
        println!("straight pack {shift_m} m across: arrived {:?}, {} ticks a second", pack.arrived, pack.tick_hz);
    }
    for (shift_m, pack) in &packs {
        let most = MOST_SECONDS_AT_A_DOOR * u64::from(pack.tick_hz);
        let ((share, pair), (spread, spread_pair)) = (pack.counted.worst(), pack.spread.worst());
        for (member, arrived) in pack.arrived.iter().enumerate() {
            assert!(
                arrived.is_some_and(|tick| tick <= most),
                "{shift_m} m across: member {member} arrived at tick {arrived:?}, at most {most}"
            );
        }
        assert!(share <= MOST_CLOSE, "{shift_m} m across: the pair {pair:?} was close on {share:.3} of its ticks");
        assert!(pack.approach.fewest() >= LEAST_APPROACH, "{shift_m} m across: a pair counted on too few ticks");
        assert!(pack.spread.fewest() > 0, "{shift_m} m across: every pair left the zone before the window ended");
        assert!(spread <= MOST_CLOSE, "{shift_m} m across: the pair {spread_pair:?} close on {spread:.3} after it");
        assert!(pack.gave_way > 0, "{shift_m} m across: some member gave way");
        assert!(pack.gave_way_outside.is_empty(), "{shift_m} m across: dropped outside: {:?}", pack.gave_way_outside);
        assert!(pack.unreconciled.is_empty(), "{shift_m} m across: unreconciled ticks {:?}", pack.unreconciled);
        assert!(pack.most_reads <= pack.reads_bound, "{shift_m} m across: {} reads in a tick", pack.most_reads);
    }
}

#[test]
fn a_pack_along_a_wall_to_a_player_past_its_door_is_not_turned_back_to_the_door() {
    let mut arena = Arena::open_with(|options| {
        options.content.world.nav_work_per_tick = Some(QUICK);
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let at = boundary_offset(&arena);
    let west_face = (voxels(at) - 1.5) * VOXEL_METRES;
    // South of the door's far edge, and nearer the wall than a hunter's middle can be, so that the wish of one that
    // slides along the wall leans into it.
    let door_end = (voxels(*GAP.end()) + 0.5) * VOXEL_METRES;
    let player = arena.add_player(0, west_face - 0.31, door_end + 2.5);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    let place = arena.sim.actors.get(player).expect("the player").state.position;
    let mobs: Vec<ActorHandle> =
        [0.0, 0.5, 1.0, 1.5].map(|north| arena.add_mob(SPACED_STEERER, west_face - 0.6, 1.5 - north)).into();
    for &mob in &mobs {
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    }
    let wall = standing_voxel(&arena, [at, 1, 0]);
    let mut spared_past = 0;
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        for (member, &mob) in mobs.iter().enumerate() {
            let state = arena.sim.actors.get(mob).expect("mob").state;
            if relative(&state.position, &wall)[1] > door_end && spared_from(&arena, mob).is_some() {
                spared_past += 1;
                // Below nothing by more than what rounding leaves of a velocity brought to rest.
                assert!(
                    state.velocity[2] >= -1e-3,
                    "member {member} turns back to the door at tick {tick}: {} m/s south",
                    state.velocity[2]
                );
            }
        }
    }
    assert!(spared_past > 0, "some member past the door was at it and pushed");
}

#[test]
fn a_pack_beside_a_door_goes_through_it_to_a_player_who_stands_beyond_the_wall_aside() {
    // The door down the axis from the pack and the player up it, and both the other way round.
    for side in [1.0_f32, -1.0] {
        let mut arena = Arena::open_with(|options| {
            options.content.world.nav_work_per_tick = Some(QUICK);
            customize_kinds(
                options,
                [(SPACED_STEERER, |kind: &mut KindContent| {
                    kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
                })],
            );
        });
        let at = boundary_offset(&arena);
        let (west_face, east_face) = ((voxels(at) - 1.5) * VOXEL_METRES, (voxels(at) + 0.5) * VOXEL_METRES);
        let mirrored = |south: f32| lane_m(&GAP) + side * (south - lane_m(&GAP));
        // About 45 degrees off the wall as seen from beside the door, on the side away from it.
        let player = arena.add_player(0, east_face + 1.5, mirrored(-1.5));
        arena.settle();
        wall_with_a_gap(&mut arena, at, GAP);
        let place = arena.sim.actors.get(player).expect("the player").state.position;
        // A pair within each other's push at the wall, so that the pack case beside a door runs under a push.
        let mobs: Vec<ActorHandle> =
            [1.4, 2.05].map(|south| arena.add_mob(SPACED_STEERER, west_face - 0.7, mirrored(south))).into();
        for &mob in &mobs {
            arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
                Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        }
        let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
        let radius = arena.shared.options.habitus_table.of(kind_number).expect("habitus").radius;
        // How far a middle is, along the wall, from where the body fits the door.
        let half = f32::midpoint(voxels(*GAP.end()) - voxels(*GAP.start()), 1.0) * VOXEL_METRES - radius;
        let short = |south: f32| ((south - lane_m(&GAP)).abs() - half).max(0.0);
        let wall = standing_voxel(&arena, [at, 1, 0]);
        let (mut nearest, mut through) = ([None::<f32>; 2], [false; 2]);
        for tick in 1..=LIMIT_TICKS {
            arena.step_tick();
            for (member, &mob) in mobs.iter().enumerate() {
                let here = arena.sim.actors.get(mob).expect("mob").state.position;
                let [east, south] = relative(&here, &wall);
                through[member] |= east > east_face - voxels(at) * VOXEL_METRES + radius;
                if through[member] || spared_from(&arena, mob).is_none() && nearest[member].is_none() {
                    continue;
                }
                let off = short(south);
                if let Some(least) = nearest[member] {
                    // The slack is what a hunter still travels as it turns about.
                    assert!(
                        off <= least + 0.1,
                        "side {side}: member {member} turns away from the door at tick {tick}, {off} m off it after {least}"
                    );
                }
                nearest[member] = Some(nearest[member].map_or(off, |least| least.min(off)));
            }
        }
        assert_eq!(through, [true; 2], "side {side}: every one gets through");
    }
}

#[test]
fn a_lone_hunter_beside_a_door_goes_through_it_to_a_player_who_stands_beyond_the_wall_aside() {
    let (mut arena, at, player) = course_ground(SPACED_STEERER, Way::Through);
    let wall = standing_voxel(&arena, [at, 1, 0]);
    let (west_face, east_face) = ((voxels(at) - 1.5) * VOXEL_METRES, (voxels(at) + 0.5) * VOXEL_METRES);
    let lane = lane_m(&GAP);
    let half_gap = f32::midpoint(voxels(*GAP.end()) - voxels(*GAP.start()), 1.0) * VOXEL_METRES;
    let kind_number = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let tick_hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let start_x = west_face - habitus.radius - 0.001;
    let player_x = voxels(at + EAST_VOXELS) * VOXEL_METRES;
    let east_past = 0.5 * VOXEL_METRES + habitus.radius;
    let between = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);

    // Both sides of the door, starting against the wall within reach of it, with the player beyond the wall and up to
    // 1 m off the door's line (all outside the 0.15 m clearance lane, so walking straight stops at the wall).
    for side in [-1.0_f32, 1.0] {
        for (start_aside, player_aside) in [(1.0_f32, 0.3_f32), (1.0, 0.6), (0.8, 1.0), (1.3, 1.0)] {
            let (start_z, player_z) = (lane + side * start_aside, lane + side * player_aside);
            arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(player_x, player_z);
            let place = arena.sim.actors.get(player).expect("player").state.position;
            let mob = arena.add_mob(SPACED_STEERER, start_x, start_z);
            arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
                Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
            let lane_edge = lane + side * (half_gap - habitus.radius);
            let (enter, leave) = ([west_face - habitus.radius, lane_edge], [east_face + habitus.radius, lane_edge]);
            let route =
                (between([start_x, start_z], enter) + between(enter, leave) + between(leave, [player_x, player_z])
                    - habitus.reach)
                    .max(0.0);
            let bound = 1.5 * route / habitus.walk_speed * tick_hz + 2.0 * tick_hz;
            let spared_before = arena.stats().spacing.spared;
            let (mut through, mut arrived) = (None, None);
            let (mut previous_south, mut direction, mut reversals) = (start_z, None::<bool>, 0_u32);
            let mut last = [0.0; 2];
            for tick in 1..=LIMIT_TICKS {
                arena.step_tick();
                assert_eq!(
                    arena.stats().spacing.spared,
                    spared_before,
                    "side {side:+.0}, start {start_aside}, player {player_aside}: unpushed hunter counted as spared at tick {tick}"
                );
                let here = arena.sim.actors.get(mob).expect("mob").state.position;
                let [east, south] = relative(&here, &wall);
                last = [east, south];
                let past_door = east > east_past;
                if through.is_some() {
                    assert!(
                        past_door,
                        "side {side:+.0}, start {start_aside}, player {player_aside}: went back into the door at tick {tick} (east {east:.3}, south {south:.3})"
                    );
                } else if past_door {
                    through = Some(tick);
                } else {
                    let step_along = south - previous_south;
                    if step_along.abs() > 1e-4 {
                        let now = step_along > 0.0;
                        if direction.is_some_and(|was| was != now) {
                            reversals += 1;
                        }
                        direction = Some(now);
                    }
                }
                previous_south = south;
                if arrived.is_none() && distance(&here, &place) <= habitus.reach {
                    arrived = Some(tick);
                }
                if arrived.is_some_and(|at_tick| tick >= at_tick + 10) {
                    break;
                }
            }
            arena.sim.despawn_mob(mob).expect("despawn lone mob");
            println!(
                "lone beside door (side {side:+.0}, start {start_aside}, player {player_aside}): through {through:?}, \
                 arrived {arrived:?}, bound {bound:.1}, reversals {reversals}, end [{:.2}, {:.2}]",
                last[0], last[1]
            );
            let through = through.unwrap_or_else(|| {
                panic!(
                    "side {side:+.0}, start {start_aside}, player {player_aside}: stayed on near side after \
                     {LIMIT_TICKS} ticks (end [{:.2}, {:.2}], bound {bound:.1})",
                    last[0], last[1]
                )
            });
            let arrived = arrived.unwrap_or_else(|| {
                panic!(
                    "side {side:+.0}, start {start_aside}, player {player_aside}: never arrived after {LIMIT_TICKS} \
                     ticks (through {through}, bound {bound:.1})"
                )
            });
            assert!(
                f32::from(u16::try_from(through).expect("a few ticks")) <= bound,
                "side {side:+.0}, start {start_aside}, player {player_aside}: through at tick {through}, bound {bound:.1}"
            );
            assert!(
                f32::from(u16::try_from(arrived).expect("a few ticks")) <= bound,
                "side {side:+.0}, start {start_aside}, player {player_aside}: arrived at tick {arrived}, bound {bound:.1}"
            );
            assert!(
                reversals <= 1,
                "side {side:+.0}, start {start_aside}, player {player_aside}: reversed direction {reversals} times on its way to the door"
            );
        }
    }
}

#[test]
fn a_lone_hunter_along_a_wall_to_a_player_past_its_door_is_not_turned_back_to_the_door() {
    let (mut arena, at, player) = course_ground(SPACED_STEERER, Way::Through);
    let wall = standing_voxel(&arena, [at, 1, 0]);
    let west_face = (voxels(at) - 1.5) * VOXEL_METRES;
    let lane = lane_m(&GAP);
    let half_gap = f32::midpoint(voxels(*GAP.end()) - voxels(*GAP.start()), 1.0) * VOXEL_METRES;
    let kind_number = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let tick_hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let start_x = west_face - habitus.radius - 0.001;

    // Both sides of the door: the player stands on the hunter's own side of the wall, past the door and nearer the
    // wall than the hunter's middle can be, so that the hunter's wish leans into the wall while within reach of the
    // door.
    for side in [1.0_f32, -1.0] {
        let door_far = lane + side * half_gap;
        let (start_z, player_z) = (door_far + side * 0.1, door_far + side * 2.5);
        arena.sim.actors.get_mut(player).expect("player").state = arena.standing_at(west_face - 0.31, player_z);
        let place = arena.sim.actors.get(player).expect("player").state.position;
        let mob = arena.add_mob(SPACED_STEERER, start_x, start_z);
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
        let route = ((player_z - start_z).hypot((west_face - 0.31) - start_x) - habitus.reach).max(0.0);
        let bound = 1.5 * route / habitus.walk_speed * tick_hz + 2.0 * tick_hz;
        let spared_before = arena.stats().spacing.spared;
        let mut arrived = None;
        for tick in 1..=LIMIT_TICKS {
            arena.step_tick();
            assert_eq!(arena.stats().spacing.spared, spared_before, "side {side:+.0}: unpushed hunter counted spared");
            let state = arena.sim.actors.get(mob).expect("mob").state;
            let [east, _] = relative(&state.position, &wall);
            assert!(
                state.velocity[2] * side >= -1e-3,
                "side {side:+.0}: lone hunter turns back to the door at tick {tick}: {} m/s",
                state.velocity[2]
            );
            assert!(
                east < -1.5 * VOXEL_METRES,
                "side {side:+.0}: lone hunter entered the wall/door at tick {tick}: east {east:.3}"
            );
            if distance(&state.position, &place) <= habitus.reach {
                arrived = Some(tick);
                break;
            }
        }
        arena.sim.despawn_mob(mob).expect("despawn lone mob");
        println!("lone past door (side {side:+.0}): arrived {arrived:?}, bound {bound:.1}");
        let arrived = arrived.unwrap_or_else(|| panic!("side {side:+.0}: never arrived past the door"));
        assert!(
            f32::from(u16::try_from(arrived).expect("a few ticks")) <= bound,
            "side {side:+.0}: arrived at tick {arrived}, bound {bound:.1}"
        );
    }
}

#[test]
fn a_straight_pack_at_an_unbroken_wall_keeps_apart_and_no_push_is_dropped() {
    let pack = course(SPACED_STEERER, Way::Against);
    let (share, pair) = pack.counted.worst();
    println!("straight pack at a wall: worst pair {pair:?} close on {share:.3} of {} ticks", pack.window);
    assert_eq!(pack.arrived, [None; PACK], "the wall stops every one");
    assert_eq!(pack.window, LIMIT_TICKS);
    assert!(share <= MOST_CLOSE, "the pair {pair:?} was nearer than the minimum on {share:.3} of its counted ticks");
    assert_eq!(pack.gave_way, 0, "the push always stays");
    assert!(pack.most_reads > 0, "the pack was pushed");
}

/// The crowd: hunters evenly on a ring round one player, on the open floor, as many as the pursuit of 256 sends at
/// a player, tested at five rotations of the ring.
const CROWD: usize = 32;
const CROWD_TURNS: [f32; 5] = [0.0, 0.15, 0.3, 0.5, 0.825];
const RING_M: f32 = 6.0;
/// The leg the walking player goes to and fro along, about where the ring was drawn: the pursuit's players'.
const LEG_M: f32 = 5.0;
/// The facings along the leg, in the steps of a `MoveInput`'s yaw.
const EAST: u16 = 1 << 14;
const WEST: u16 = 3 << 14;
/// How long a crowd that has arrived is graded.
const GRADED_S: u64 = 10;
/// What two of a pile stand within.
const PILE_M: f32 = 0.25;
/// How long after its arrival deadline a crowd has to come to rest, and how long it is watched from then.
const SETTLE_S: u64 = 5;
const WATCHED_S: u64 = 10;
/// The ticks about a tick that a member's place is held against: half a second.
const ABOUT_TICKS: usize = 15;

/// The zombie of the game, which walks straight.
fn games_zombie() -> &'static KindContent {
    &new_ground_shared().0.actors().kinds["mork.bestiary:zombie_1"]
}

/// Gives a crowd's kind the body and the spacing of the game's zombie, for how a crowd comes to rest turns on both: one
/// that follows routes rests at 1.55 m of height and not at 1.48 m.
fn as_the_games_zombie(kind: &mut KindContent) {
    let zombie = games_zombie();
    kind.habitus = zombie.habitus;
    kind.spacing = zombie.spacing;
}

/// Where a member stood, across, from where the player does, and how fast it went, at the end of a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Told {
    at: [f32; 2],
    velocity: [f32; 2],
}

impl Told {
    fn speed(&self) -> f32 {
        self.velocity[0].hypot(self.velocity[1])
    }
}

/// What the members were told over the ticks a crowd is watched at rest.
#[derive(Debug, PartialEq)]
struct Watched<const N: usize = CROWD>(Vec<[Told; N]>);

impl<const N: usize> Watched<N> {
    /// The largest share of its ticks any member went faster than `most_mps`, and the member.
    fn most_restless(&self, most_mps: f32) -> (f32, usize) {
        (0..N)
            .map(|member| (self.share(self.0.iter().filter(|tick| tick[member].speed() > most_mps).count()), member))
            .fold((0.0, 0), |most, one| if one.0 > most.0 { one } else { most })
    }

    fn share(&self, ticks: usize) -> f32 {
        f32::from(u16::try_from(ticks).expect("a few ticks")) / f32::from(u16::try_from(self.0.len()).expect("a few"))
    }

    /// The mean member's speed; the mean and the worst member's share of ticks it turned back on itself, going faster
    /// than a walk that shows both before and after; and the mean distance of a member from the mean of its own places
    /// over `ABOUT_TICKS`, in metres.
    fn motion(&self, shows_mps: f32) -> (f32, f32, f32, f32) {
        let members = f32::from(u8::try_from(N).expect("a few"));
        let speed = self.0.iter().flatten().map(Told::speed).sum::<f32>()
            / members
            / f32::from(u16::try_from(self.0.len()).expect("a few"));
        let back: [f32; N] = std::array::from_fn(|member| {
            let turned = |pair: &&[[Told; N]]| {
                let (was, is) = (pair[0][member], pair[1][member]);
                was.speed() > shows_mps
                    && is.speed() > shows_mps
                    && was.velocity[0] * is.velocity[0] + was.velocity[1] * is.velocity[1] < 0.0
            };
            self.share(self.0.windows(2).filter(turned).count())
        });
        let off: f32 = self
            .0
            .windows(ABOUT_TICKS)
            .map(|about| {
                (0..N)
                    .map(|member| {
                        let count = f32::from(u8::try_from(ABOUT_TICKS).expect("a few"));
                        let mean =
                            [0, 1].map(|axis| about.iter().map(|tick| tick[member].at[axis]).sum::<f32>() / count);
                        let here = about[ABOUT_TICKS / 2][member].at;
                        (here[0] - mean[0]).hypot(here[1] - mean[1])
                    })
                    .sum::<f32>()
                    / members
            })
            .sum();
        let off = off / f32::from(u16::try_from(self.0.len() + 1 - ABOUT_TICKS).expect("a few"));
        (speed, back.iter().sum::<f32>() / members, back.iter().copied().fold(0.0, f32::max), off)
    }
}

/// The speed from which a zombie's walk shows fully: the `idleBlendSpeed` of its walk clip, in the pinned
/// skelly-assets.
fn idle_blend_speed() -> f32 {
    let clips = mork_test_support::assets::unpacked(STAMP_FILE).join("skelly.bestiary/actors/shambler.clips.json");
    let clips: serde_json::Value =
        serde_json::from_slice(&std::fs::read(clips).expect("the zombie's clips")).expect("they are JSON");
    #[allow(clippy::cast_possible_truncation)] // a walking speed
    let speed = clips["standing"]["walk"]["idleBlendSpeed"].as_f64().expect("its walk has an idle blend speed") as f32;
    speed
}

/// What a crowd came to, over its graded ticks.
#[derive(Debug, PartialEq)]
struct Crowding {
    pairs: Pairs<CROWD>,
    /// The most hunters within `PILE_M` of one of them, that one among them.
    pile: usize,
    /// The most candidates read in one tick.
    most_reads: u64,
    /// The members that had not come to the player by the deadline.
    late: Vec<usize>,
    /// The ticks from `SETTLE_S` after the deadline, for `WATCHED_S`.
    watched: Watched,
}

/// `CROWD` straight hunters with the body of the game's zombie round one player who stands, or walks to and fro along a
/// `LEG_M` leg by their inputs and turns back at each end, starting rotated by `turn` of a member's step round the
/// ring. Each is to arrive by the tick a pack's course would bound one of them to: 1.5 × L / `walk_speed` + 2 s, L the
/// ring's radius less the reach. To arrive is to have been within `near_m` (`reach + crowd_disc`) of the middle of the
/// leg — a place the player's walk does not move, so a hunter stalled outside the crowd cannot count as arrived when
/// the player walks up to it. That radius is a chosen tolerance, not a geometric proof of how near the last hunter can
/// stand. All of it is fixed by where they start: both courses grade pairwise spacing from `deadline` for `GRADED_S`,
/// and the standing course then watches the crowd at rest for `WATCHED_S` from `SETTLE_S` after `deadline`.
fn crowd(turn: f32, walking: bool) -> Crowding {
    crowd_recorded(turn, walking, |_, _, _, _| {})
}

fn crowd_recorded(
    turn: f32,
    walking: bool,
    mut on_tick: impl FnMut(&mut Arena, ActorHandle, &[ActorHandle], u64),
) -> Crowding {
    let mut arena = Arena::open_with(|options| {
        // The set's players and the crowd.
        options.content.capacity.actors = options.content.capacity.players + u32::try_from(CROWD).expect("a few");
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                as_the_games_zombie(kind);
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let mobs: Vec<ActorHandle> = (0..u8::try_from(CROWD).expect("a few"))
        .map(|n| {
            let angle = std::f32::consts::TAU * (f32::from(n) + turn) / f32::from(u8::try_from(CROWD).expect("a few"));
            arena.add_mob(SPACED_STEERER, RING_M * angle.cos(), RING_M * angle.sin())
        })
        .collect();
    for &mob in &mobs {
        remember_at(&mut arena, mob, player, [0, 1, 0]);
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let minimum_m = games_zombie().spacing.expect("spaced").separation_m;
    let tick_hz = arena.shared.options.content.tick_hz;
    let deadline = crowd_deadline(RING_M, &habitus, tick_hz);
    let near_m = habitus.reach + crowd_disc(CROWD, minimum_m);
    let mut arrived = [false; CROWD];
    let mut outcome =
        Crowding { pairs: Pairs::default(), pile: 0, most_reads: 0, late: Vec::new(), watched: Watched(Vec::new()) };
    let mut reads = arena.stats().spacing.candidates;
    let graded = deadline..=deadline + GRADED_S * u64::from(tick_hz);
    let settled = deadline + SETTLE_S * u64::from(tick_hz);
    let last_tick = if walking { *graded.end() } else { settled + WATCHED_S * u64::from(tick_hz) };
    let middle = arena.standing_at(0.0, 0.0).position;
    let (mut yaw, mut ends) = (EAST, [f32::INFINITY, f32::NEG_INFINITY]);
    for tick in 1..=last_tick {
        if walking {
            let x = middle.to(&arena.sim.actors.get(player).expect("the player").state.position)[0];
            if x.abs() >= LEG_M / 2.0 {
                yaw = if x > 0.0 { WEST } else { EAST };
            }
            drive(&arena, 0, yaw, FULL_INPUT, None);
        }
        arena.step_tick();
        on_tick(&mut arena, player, &mobs, tick);
        let now = arena.stats().spacing.candidates;
        if tick <= deadline {
            record_arrivals(&arena, &mobs, &middle, near_m, &mut arrived);
        }
        if !walking && tick > settled {
            outcome.watched.0.push(snapshot_told(&arena, &mobs, &middle));
        }
        if graded.contains(&tick) {
            if walking {
                let x = middle.to(&arena.sim.actors.get(player).expect("the player").state.position)[0];
                ends = [ends[0].min(x), ends[1].max(x)];
            }
            outcome.most_reads = outcome.most_reads.max(now - reads);
            let places = count_crowd_pairs(&arena, &mobs, minimum_m, &mut outcome.pairs);
            for here in &places {
                let near = places.iter().filter(|there| distance(here, there) <= PILE_M).count();
                outcome.pile = outcome.pile.max(near);
            }
            assert!(mobs.iter().all(|&mob| arena.sim.mobs.get(mob).expect("mob").target().is_some()), "all pursue");
        }
        reads = now;
    }
    outcome.late = (0..CROWD).filter(|&member| !arrived[member]).collect();
    assert!(
        !walking || ends[0] <= -LEG_M / 2.0 && ends[1] >= LEG_M / 2.0,
        "the player walked the whole leg while graded: {ends:?}"
    );
    outcome
}

#[test]
fn a_crowd_of_thirty_two_round_a_standing_player_keeps_the_packs_spacing_and_comes_to_rest() {
    let outcomes = CROWD_TURNS.map(|turn| (turn, crowd(turn, false)));
    // A walk a tenth as fast as the one that shows fully shows by a tenth.
    let shows_mps = idle_blend_speed();
    for (turn, outcome) in &outcomes {
        let (share, pair) = outcome.pairs.worst();
        let over = Pairs::<CROWD>::pairs().filter(|&pair| outcome.pairs.share(pair) > MOST_CLOSE).count();
        println!(
            "crowd round a standing player (turn {turn}): worst pair {pair:?} nearer than the minimum on {share:.3} \
             of {} ticks (at most {MOST_CLOSE}), {over} pairs over it; largest pile {}; most reads in a tick {}",
            outcome.pairs.fewest(),
            outcome.pile,
            outcome.most_reads
        );
        let (restless, member) = outcome.watched.most_restless(shows_mps / 10.0);
        let (speed, back, worst_back, off) = outcome.watched.motion(shows_mps);
        println!(
            "crowd at rest (turn {turn}): member {member} told over {:.3} m/s on {restless:.3} of its ticks (at most \
             {MOST_CLOSE}); mean speed {speed:.3} m/s; turning back on {back:.3} of ticks, the worst member \
             {worst_back:.3}; {:.2} cm from its own mean place over {ABOUT_TICKS} ticks",
            shows_mps / 10.0,
            off * 100.0
        );
    }
    for (turn, outcome) in &outcomes {
        let (share, pair) = outcome.pairs.worst();
        let (restless, member) = outcome.watched.most_restless(shows_mps / 10.0);
        assert!(outcome.late.is_empty(), "turn {turn}: the members {:?} had not arrived", outcome.late);
        assert!(
            share <= MOST_CLOSE,
            "turn {turn}: the pair {pair:?} was nearer than the minimum on {share:.3} of its ticks"
        );
        assert!(
            restless <= MOST_CLOSE,
            "turn {turn}: member {member} went faster than a tenth of its walk's blend speed on {restless:.3} of its ticks"
        );
    }
    assert_eq!(crowd(CROWD_TURNS[0], false), outcomes[0].1, "the same ticks and places on a second run");
}

#[test]
fn a_crowd_of_thirty_two_round_a_walking_player_keeps_the_packs_spacing() {
    let outcomes = CROWD_TURNS.map(|turn| (turn, crowd(turn, true)));
    for (turn, outcome) in &outcomes {
        let (share, pair) = outcome.pairs.worst();
        let over = Pairs::<CROWD>::pairs().filter(|&pair| outcome.pairs.share(pair) > MOST_CLOSE_WALKING).count();
        println!(
            "crowd round a walking player (turn {turn}): worst pair {pair:?} nearer than the minimum on {share:.3} \
             of {} ticks (at most {MOST_CLOSE_WALKING}), {over} pairs over it; largest pile {}; most reads in a tick {}",
            outcome.pairs.fewest(),
            outcome.pile,
            outcome.most_reads
        );
    }
    for (turn, outcome) in &outcomes {
        let (share, pair) = outcome.pairs.worst();
        assert!(outcome.late.is_empty(), "turn {turn}: the members {:?} had not arrived", outcome.late);
        assert!(
            share <= MOST_CLOSE_WALKING,
            "turn {turn}: the pair {pair:?} was nearer than the minimum on {share:.3} of its ticks"
        );
    }
    assert_eq!(crowd(CROWD_TURNS[0], true), outcomes[0].1, "the same ticks and places on a second run");
}

/// How many ticks a crowd starting `from_m` away has to reach `habitus.reach`: 1.5 × (from - reach) / `walk_speed` +
/// 2 s.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few seconds of ticks
fn crowd_deadline(from_m: f32, habitus: &MorkHabitus, tick_hz: u32) -> u64 {
    let hz = f32::from(u16::try_from(tick_hz).expect("a rate"));
    (1.5 * (from_m - habitus.reach) / habitus.walk_speed * hz + 2.0 * hz).ceil() as u64
}

/// Radius of a disc with the area `count` hunters take at `minimum_m` in the closest packing (each a hexagon of
/// √3/2 × `minimum_m`²).
fn crowd_disc(count: usize, minimum_m: f32) -> f32 {
    let count = f32::from(u8::try_from(count).expect("a few"));
    (count * 3.0_f32.sqrt() / 2.0 * minimum_m * minimum_m / std::f32::consts::PI).sqrt()
}

/// Marks each member that stands within `near_m` of `prey` on this tick.
fn record_arrivals(arena: &Arena, mobs: &[ActorHandle], prey: &MorkPosition, near_m: f32, arrived: &mut [bool]) {
    for (member, &mob) in mobs.iter().enumerate() {
        let here = arena.sim.actors.get(mob).expect("mob").state.position;
        arrived[member] |= distance(&here, prey) <= near_m;
    }
}

/// Counts one tick of pairwise distances below `minimum_m` across `mobs` and returns their places.
fn count_crowd_pairs<const N: usize>(
    arena: &Arena,
    mobs: &[ActorHandle],
    minimum_m: f32,
    pairs: &mut Pairs<N>,
) -> Vec<MorkPosition> {
    let places: Vec<_> = mobs.iter().map(|&mob| arena.sim.actors.get(mob).expect("mob").state.position).collect();
    for [a, b] in Pairs::<N>::pairs() {
        pairs.count([a, b], distance(&places[a], &places[b]) < minimum_m);
    }
    places
}

/// Snapshots each member's horizontal offset from `middle` and horizontal velocity for the rest watch.
fn snapshot_told<const N: usize>(arena: &Arena, mobs: &[ActorHandle], middle: &MorkPosition) -> [Told; N] {
    std::array::from_fn(|member| {
        let state = arena.sim.actors.get(mobs[member]).expect("mob").state;
        let [east, _, south] = middle.to(&state.position);
        Told { at: [east, south], velocity: [state.velocity[0], state.velocity[2]] }
    })
}

#[test]
fn a_crowd_whose_player_walks_off_follows_keeps_its_spacing_and_comes_to_rest_again() {
    const START_RING_M: f32 = 4.5;
    let shows_mps = idle_blend_speed();
    let mut arena = Arena::open_with(|options| {
        options.content.capacity.actors = options.content.capacity.players + u32::try_from(CROWD).expect("a few");
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                as_the_games_zombie(kind);
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
                // Match the shipped zombie's hearing so a hunter the player walks past hears and turns to follow.
                kind.hearing = Some(HearingContent { range_scale: 1.0 });
            })],
        );
    });
    let player = arena.add_player(0, -2.5, 0.0);
    arena.settle();
    let mobs: Vec<ActorHandle> = (0..u8::try_from(CROWD).expect("a few"))
        .map(|n| {
            let angle = std::f32::consts::TAU * f32::from(n) / f32::from(u8::try_from(CROWD).expect("a few"));
            arena.add_mob(SPACED_STEERER, -2.5 + START_RING_M * angle.cos(), START_RING_M * angle.sin())
        })
        .collect();
    for &mob in &mobs {
        remember_at(&mut arena, mob, player, [-5, 1, 0]);
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let minimum_m = games_zombie().spacing.expect("spaced").separation_m;
    let tick_hz = arena.shared.options.content.tick_hz;
    let near_m = habitus.reach + crowd_disc(CROWD, minimum_m);
    let middle = arena.standing_at(0.0, 0.0).position;

    // First settle round the standing player at x = -2.5 m and confirm the crowd is at rest before they walk off.
    let initial_settle = crowd_deadline(START_RING_M, &habitus, tick_hz) + SETTLE_S * u64::from(tick_hz);
    let mut initial_watch = Watched::<CROWD>(Vec::new());
    for tick in 1..=initial_settle + 2 * u64::from(tick_hz) {
        arena.step_tick();
        if tick > initial_settle {
            initial_watch.0.push(snapshot_told(&arena, &mobs, &middle));
        }
    }
    let (pre_restless, pre_member) = initial_watch.most_restless(shows_mps / 10.0);
    assert!(pre_restless <= MOST_CLOSE, "crowd settled first: member {pre_member} restless {pre_restless:.3}");

    // Player walks 5 m east to x = +2.5 m, then stops.
    let mut chase_pairs = Pairs::<CROWD>::default();
    let mut walk_ticks = 0u64;
    while middle.to(&arena.sim.actors.get(player).expect("player").state.position)[0] < 2.5 {
        drive(&arena, 0, EAST, FULL_INPUT, None);
        arena.step_tick();
        walk_ticks += 1;
        assert!(walk_ticks < 90, "the player finishes the 5 m walk");
        count_crowd_pairs(&arena, &mobs, minimum_m, &mut chase_pairs);
    }
    drive(&arena, 0, EAST, 0, None);

    // Every member follows to the player's new place within the course's bound, keeps spacing, and comes to rest again.
    let prey = arena.sim.actors.get(player).expect("player").state.position;
    let farthest = mobs
        .iter()
        .map(|&mob| distance(&arena.sim.actors.get(mob).expect("mob").state.position, &prey))
        .fold(0.0_f32, f32::max);
    let follow_deadline = crowd_deadline(farthest, &habitus, tick_hz);
    let settled = follow_deadline + SETTLE_S * u64::from(tick_hz);
    let mut arrived = [false; CROWD];
    let mut rest_pairs = Pairs::<CROWD>::default();
    let mut watched = Watched::<CROWD>(Vec::new());
    for tick in 1..=settled + WATCHED_S * u64::from(tick_hz) {
        arena.step_tick();
        if tick <= follow_deadline {
            record_arrivals(&arena, &mobs, &prey, near_m, &mut arrived);
            count_crowd_pairs(&arena, &mobs, minimum_m, &mut chase_pairs);
        } else {
            count_crowd_pairs(&arena, &mobs, minimum_m, &mut rest_pairs);
        }
        if tick > settled {
            watched.0.push(snapshot_told(&arena, &mobs, &middle));
        }
    }
    let late: Vec<_> = (0..CROWD).filter(|&member| !arrived[member]).collect();
    let (chase_share, chase_pair) = chase_pairs.worst();
    let (rest_share, rest_pair) = rest_pairs.worst();
    let (restless, member) = watched.most_restless(shows_mps / 10.0);
    println!(
        "crowd after walk-off: walk {walk_ticks} ticks, follow deadline {follow_deadline}; chase worst pair \
         {chase_pair:?} close on {chase_share:.3}, rest worst pair {rest_pair:?} on {rest_share:.3} (at most \
         {MOST_CLOSE}); rest member {member} over {:.3} m/s on {restless:.3}",
        shows_mps / 10.0
    );
    assert!(late.is_empty(), "the members {late:?} did not follow to the player's new place");
    assert!(
        chase_share <= MOST_CLOSE,
        "chase pair {chase_pair:?} was nearer than the minimum on {chase_share:.3} of its ticks"
    );
    assert!(
        rest_share <= MOST_CLOSE,
        "rest pair {rest_pair:?} was nearer than the minimum on {rest_share:.3} of its ticks"
    );
    assert!(restless <= MOST_CLOSE, "member {member} stayed restless on {restless:.3} of its ticks after following");
}

#[test]
fn a_crowd_that_follows_routes_comes_to_rest() {
    // Just enough routed hunters on a ring to hold the ring across reach, where an uncapped route would jump back
    // to full speed.
    const ROUTED: usize = 26;
    const ROUTED_RING_M: f32 = 3.5;
    let shows_mps = idle_blend_speed();
    let mut arena = Arena::open_with(|options| {
        options.content.world.nav_work_per_tick = Some(QUICK);
        options.content.capacity.actors = options.content.capacity.players + u32::try_from(ROUTED).expect("a few");
        customize_kinds(
            options,
            [(NAVIGATOR, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let player = arena.add_player(0, 0.0, 0.0);
    arena.settle();
    let mobs: Vec<ActorHandle> = (0..u8::try_from(ROUTED).expect("a few"))
        .map(|n| {
            let angle = std::f32::consts::TAU * f32::from(n) / f32::from(u8::try_from(ROUTED).expect("a few"));
            arena.add_mob(NAVIGATOR, ROUTED_RING_M * angle.cos(), ROUTED_RING_M * angle.sin())
        })
        .collect();
    for &mob in &mobs {
        remember_at(&mut arena, mob, player, [0, 1, 0]);
    }
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let minimum_m = test_shared().actors().kinds[NAVIGATOR].spacing.expect("spaced").separation_m;
    let tick_hz = arena.shared.options.content.tick_hz;
    let deadline = crowd_deadline(ROUTED_RING_M, &habitus, tick_hz);
    let near_m = habitus.reach + crowd_disc(ROUTED, minimum_m);
    let settled = deadline + SETTLE_S * u64::from(tick_hz);
    let middle = arena.standing_at(0.0, 0.0).position;
    let mut arrived = [false; ROUTED];
    let mut pairs = Pairs::<ROUTED>::default();
    let mut watched = Watched::<ROUTED>(Vec::new());
    for tick in 1..=settled + WATCHED_S * u64::from(tick_hz) {
        arena.step_tick();
        if tick <= deadline {
            let prey = arena.sim.actors.get(player).expect("the player").state.position;
            record_arrivals(&arena, &mobs, &prey, near_m, &mut arrived);
        }
        if tick > settled {
            count_crowd_pairs(&arena, &mobs, minimum_m, &mut pairs);
            watched.0.push(snapshot_told(&arena, &mobs, &middle));
        }
    }
    let late: Vec<_> = (0..ROUTED).filter(|&member| !arrived[member]).collect();
    assert!(arena.stats().nav.routes_adopted > 0, "the navigators adopted routes");
    assert!(late.is_empty(), "routed members {late:?} had not arrived by tick {deadline}");
    let (share, pair) = pairs.worst();
    let (restless, member) = watched.most_restless(shows_mps / 10.0);
    println!(
        "routed crowd ({ROUTED}): routes adopted {}; worst pair {pair:?} close on {share:.3}; rest member {member} \
         over {:.3} m/s on {restless:.3}",
        arena.stats().nav.routes_adopted,
        shows_mps / 10.0
    );
    assert!(share <= MOST_CLOSE, "the pair {pair:?} was nearer than the minimum on {share:.3} of its ticks");
    assert!(restless <= MOST_CLOSE, "routed member {member} stayed restless on {restless:.3} of its ticks");
}

/// A two-voxel dead-end pocket open to the north, with a continuous west wall and a player beyond the walls to the
/// south-west. Over `RUN_S` seconds, returns `(longest_spell_ticks, stuck_pair_seconds, spared)` for pairs staying
/// within `PILE_M`, counting spells of at least `STUCK_S` seconds.
fn pocket_course(player_offset: [f32; 2], starts: &[[f32; 2]]) -> (u32, f32, u64) {
    const RUN_S: u64 = 6;
    const STUCK_S: u32 = 3;
    let mut arena = Arena::open_with(|options| {
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let player = arena.add_player(0, player_offset[0], player_offset[1]);
    arena.settle();
    let (cx, cz) = arena.centre;
    let mut wall = |dx: i32, dz: i32| {
        for dy in 1..=4 {
            let _ = arena.sim.edit(VoxelPos::new(cx + dx, arena.floor_y + dy, cz + dz), block("stone"), &arena.shared);
        }
    };
    // West wall runs north past the pocket so hunters cannot walk round it; south wall seals the back; east wall
    // closes a one-voxel-deep, two-voxel-wide pocket open to the north-east (one voxel deep is no door).
    for dz in -8..=3 {
        wall(-1, dz);
    }
    for dx in -1..=4 {
        wall(dx, 2);
        wall(dx, 3);
    }
    for dz in 1..=3 {
        wall(2, dz);
        wall(3, dz);
    }
    let place = arena.sim.actors.get(player).expect("the player").state.position;
    let mobs: Vec<ActorHandle> = starts.iter().map(|&[x, z]| arena.add_mob(SPACED_STEERER, x, z)).collect();
    for &mob in &mobs {
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
            Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    }
    let tick_hz = arena.shared.options.content.tick_hz;
    let stuck_ticks = STUCK_S * tick_hz;
    let mut open = vec![0_u32; mobs.len() * (mobs.len() - 1) / 2];
    let (mut longest, mut stuck_pair_ticks) = (0_u32, 0_u32);
    for _ in 0..RUN_S * u64::from(tick_hz) {
        arena.step_tick();
        let places: Vec<_> = mobs.iter().map(|&mob| arena.sim.actors.get(mob).expect("mob").state.position).collect();
        let mut pair = 0;
        for a in 0..places.len() {
            for b in a + 1..places.len() {
                if distance(&places[a], &places[b]) <= PILE_M {
                    open[pair] += 1;
                    longest = longest.max(open[pair]);
                    if open[pair] == stuck_ticks {
                        stuck_pair_ticks += stuck_ticks;
                    } else if open[pair] > stuck_ticks {
                        stuck_pair_ticks += 1;
                    }
                } else {
                    open[pair] = 0;
                }
                pair += 1;
            }
        }
    }
    let hz = f32::from(u16::try_from(tick_hz).expect("a rate"));
    let stuck_s = f32::from(u16::try_from(stuck_pair_ticks).expect("a few ticks")) / hz;
    (longest, stuck_s, arena.stats().spacing.spared)
}

#[test]
fn hunters_in_a_wall_pocket_do_not_stay_inside_one_another() {
    // Four hunters at a SW angle into the pocket, and three at a flatter WSW angle. Neither may spend a spell of
    // three seconds or more within PILE_M of a fellow, and a dead-end pocket never triggers the door bypass.
    let cases = [
        ("pocket1-4-sw", [-2.4, 2.25], [[0.11, 0.39], [0.37, 0.39], [0.38, 0.39], [0.39, 0.39]].as_slice()),
        ("pocket2-3-wsw", [-4.0, 1.2], [[0.11, 0.39], [0.25, 0.39], [0.39, 0.39]].as_slice()),
    ];
    let results = cases.map(|(name, player_offset, starts)| (name, pocket_course(player_offset, starts)));
    for (name, (longest, stuck_s, spared)) in &results {
        println!("{name}: longest spell {longest} ticks, stuck pair-seconds (>=3s) {stuck_s:.2}, spared {spared}");
    }
    for (name, (longest, stuck_s, spared)) in results {
        assert_eq!(spared, 0, "{name}: a dead-end pocket is no door");
        assert!(
            stuck_s <= 0.0,
            "{name}: {stuck_s:.2} stuck pair-seconds (longest spell {longest} ticks within {PILE_M} m)"
        );
    }
}

/// An arena for door-memory courses, with `SPACED_STEERER` given a long `give_up_s` and a stone layout placed over
/// `-12..=12` in x and z, four voxels high.
fn door_arena(player_xy: [f32; 2], solid: impl Fn(i32, i32) -> bool) -> (Arena, MorkPosition, ActorHandle) {
    let mut arena = Arena::open_with(|options| {
        customize_kinds(
            options,
            [(SPACED_STEERER, |kind: &mut KindContent| {
                kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
            })],
        );
    });
    let half = VOXEL_METRES / 2.0;
    let player = arena.add_player(0, player_xy[0] - half, player_xy[1] - half);
    arena.settle();
    let (cx, cz) = arena.centre;
    for vx in -12..=12 {
        for vz in -12..=12 {
            if solid(vx, vz) {
                for dy in 1..=4 {
                    let _ = arena.sim.edit(
                        VoxelPos::new(cx + vx, arena.floor_y + dy, cz + vz),
                        block("stone"),
                        &arena.shared,
                    );
                }
            }
        }
    }
    let origin = MorkPosition::of_voxel_centre([cx, arena.floor_y + 1, cz]);
    (arena, origin, player)
}

fn spawn_pursuer(arena: &mut Arena, player: ActorHandle, [x, z]: [f32; 2]) -> ActorHandle {
    let half = VOXEL_METRES / 2.0;
    let place = arena.sim.actors.get(player).expect("player").state.position;
    let mob = arena.add_mob(SPACED_STEERER, x - half, z - half);
    face(arena, mob, &place);
    arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("it hunts").target =
        Some(Target { handle: player, last_seen: place, ticks_unseen: 0 });
    mob
}

fn pack_grid(count: usize) -> &'static [[f32; 2]] {
    match count {
        1 => &[[0.0, 0.0]],
        2 => &[[-0.25, 0.0], [0.25, 0.0]],
        4 => &[[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]],
        8 => &[
            [-0.75, -0.25],
            [-0.25, -0.25],
            [0.25, -0.25],
            [0.75, -0.25],
            [-0.75, 0.25],
            [-0.25, 0.25],
            [0.25, 0.25],
            [0.75, 0.25],
        ],
        _ => unreachable!(),
    }
}

fn crossing_walls(min_extent: i32) -> impl Fn(i32, i32) -> bool {
    move |ix, iz| {
        let wall_x = iz == 0 && (min_extent..=8).contains(&ix) && !(-2..=-1).contains(&ix);
        let wall_z = ix == 0 && (min_extent..=8).contains(&iz) && !(-2..=-1).contains(&iz);
        wall_x || wall_z
    }
}

#[test]
fn a_pack_at_crossing_walls_or_an_outer_corner_stands_and_never_goes_round() {
    const RUN_TICKS: u64 = 450;
    const WATCH_FROM: u64 = 301;
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let hunt = test_shared().actors().hunt_table().of(kind_num).expect("hunt");

    // Crossing walls (course B) for packs of 1, 2 and 8; outer corner (course C) for a pack of 2.
    for (label, min_extent, pack) in
        [("crossing B", -8, 1), ("crossing B", -8, 2), ("crossing B", -8, 8), ("outer corner C", -3, 2)]
    {
        let (mut arena, _, player) = door_arena([3.0, 3.0], crossing_walls(min_extent));
        let stuck_ticks = duration_ticks(hunt.stuck_s, arena.shared.options.content.tick_hz);
        let place = arena.sim.actors.get(player).expect("player").state.position;
        let mobs: Vec<ActorHandle> =
            pack_grid(pack).iter().map(|&[ox, oz]| spawn_pursuer(&mut arena, player, [-1.6 + ox, -1.6 + oz])).collect();
        let mut arrived = vec![false; pack];
        let mut samples = vec![Sample::NONE; pack];
        let mut stood = vec![false; pack];
        for tick in 1..=RUN_TICKS {
            arena.step_tick();
            for (m, &mob) in mobs.iter().enumerate() {
                let pos = arena.sim.actors.get(mob).expect("mob").state.position;
                let s = samples[m].stood_for(&pos, tick, hunt.stuck_m);
                if distance(&pos, &place) <= habitus.reach {
                    arrived[m] = true;
                }
                if tick >= WATCH_FROM {
                    stood[m] |= s >= stuck_ticks;
                    // The pack may shove one that stands, but every door it could step to is behind it by now.
                    assert!(!arena.sim.mobs.door_mut(mob).is_holding(), "{label} N={pack} member {m}: steps on {tick}");
                }
            }
        }
        for m in 0..pack {
            assert!(arrived[m] || stood[m], "{label} N={pack} member {m}: neither arrived nor stood for stuck_s");
        }
    }
}

#[test]
fn a_pack_of_one_or_four_passes_a_door_with_a_post_opposite() {
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let post_opposite =
        |ix, iz| (iz == 0 && (-12..=12).contains(&ix) && !(-2..=-1).contains(&ix)) || (ix, iz) == (-1, -3);

    for pack in [1_usize, 4] {
        let (mut arena, _, player) = door_arena([0.7, 4.0], post_opposite);
        let place = arena.sim.actors.get(player).expect("player").state.position;
        let mobs: Vec<ActorHandle> =
            pack_grid(pack).iter().map(|&[ox, oz]| spawn_pursuer(&mut arena, player, [0.7 + ox, -2.5 + oz])).collect();
        let mut arrived = vec![false; pack];
        for _ in 1..=300 {
            arena.step_tick();
            for (m, &mob) in mobs.iter().enumerate() {
                let pos = arena.sim.actors.get(mob).expect("mob").state.position;
                if distance(&pos, &place) <= habitus.reach {
                    arrived[m] = true;
                }
            }
            if arrived.iter().all(|&done| done) {
                break;
            }
        }
        assert!(arrived.iter().all(|&done| done), "post opposite door N={pack}: arrived={arrived:?}");
    }
}

#[test]
fn a_hunter_stands_through_a_short_shuffle_behind_crossing_walls_and_follows_a_longer_move() {
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let hunt = test_shared().actors().hunt_table().of(kind_num).expect("hunt");
    let (mut arena, origin, player) = door_arena([0.98, 1.54], crossing_walls(-8));
    let tick_hz = arena.shared.options.content.tick_hz;
    let stuck_ticks = duration_ticks(hunt.stuck_s, tick_hz);
    let mob = spawn_pursuer(&mut arena, player, [0.55, -0.351]);
    let half = VOXEL_METRES / 2.0;

    let set_goal = |arena: &mut Arena, [gx, gz]: [f32; 2]| {
        let pos = origin.moved([gx - half, 0.0, gz - half]).expect("in world");
        arena.sim.actors.get_mut(player).expect("player").state.position = pos;
        let t = arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("h").target.as_mut().expect("target");
        t.last_seen = pos;
        t.ticks_unseen = 0;
    };

    // Shuffle by 1 m (0.86..1.86 along z) behind crossing walls: hunter takes each door once, then stands within
    // 5 s and stays without stepping again while the goal keeps shuffling by 1 m.
    let settle_by = 5 * u64::from(tick_hz);
    let mut sample = Sample::NONE;
    let mut settled_pos = None;
    let mut was_holding = false;
    let mut steps_before_settle = 0_u32;
    for tick in 1..=2 * settle_by {
        #[allow(clippy::cast_precision_loss)]
        let phase = ((tick + 28) % 180) as f32 / 180.0;
        let tri = if phase < 0.5 { 1.0 - phase * 2.0 } else { phase * 2.0 - 1.0 };
        set_goal(&mut arena, [0.98, 0.86 + tri]);
        arena.step_tick();
        let holding = arena.sim.mobs.door_mut(mob).is_holding();
        if !was_holding && holding {
            steps_before_settle += 1;
        }
        was_holding = holding;
        let pos = arena.sim.actors.get(mob).expect("mob").state.position;
        let stood = sample.stood_for(&pos, tick, hunt.stuck_m);
        if tick == settle_by {
            assert!(steps_before_settle >= 2, "expected both crossing doors to be tried ({steps_before_settle})");
            assert!(stood >= stuck_ticks, "not standing by 5 s during 1 m shuffle (stood={stood} < {stuck_ticks})");
            assert!(!holding, "still stepping at 5 s during 1 m shuffle");
            settled_pos = Some(pos);
        } else if let Some(at) = settled_pos {
            assert!(!holding, "started a new step at tick {tick} during 1 m shuffle");
            assert!(
                distance(&pos, &at) <= hunt.stuck_m,
                "moved off its standing spot at tick {tick} during 1 m shuffle"
            );
        }
    }
    assert!(
        sample.stood_for(&arena.sim.actors.get(mob).expect("mob").state.position, 2 * settle_by, hunt.stuck_m)
            >= 4 * stuck_ticks,
        "did not stay standing through the rest of the 1 m shuffle"
    );

    // Moving the goal 3 m forgets the remembered walls and draws a new door step.
    set_goal(&mut arena, [0.98, 4.54]);
    let mut stepped = false;
    for _ in 1..=60 {
        arena.step_tick();
        if arena.sim.mobs.door_mut(mob).is_holding() {
            stepped = true;
            break;
        }
    }
    assert!(stepped, "hunter did not begin a new door step after goal moved 3 m");
}

#[test]
fn closing_an_opening_ends_a_step_and_cross_pushes_act_only_in_the_lane() {
    use mork_core::movement::SKIN;

    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let wall_with_door = |ix, iz| ix == 0 && (-10..=10).contains(&iz) && !(-1..=0).contains(&iz);

    // 1. Opening closed mid-step: lets go on the very next tick and stands on the near side.
    {
        let (mut arena, _, player) = door_arena([3.25, 0.25], wall_with_door);
        let mob = spawn_pursuer(&mut arena, player, [-0.351, -0.85]);
        for _ in 1..=5 {
            arena.step_tick();
        }
        assert!(arena.sim.mobs.door_mut(mob).is_holding(), "should be holding on to the opening mid-step");
        let (cx, cz) = arena.centre;
        for vz in -1..=0 {
            for dy in 1..=4 {
                let _ = arena.sim.edit(VoxelPos::new(cx, arena.floor_y + dy, cz + vz), block("stone"), &arena.shared);
            }
        }
        arena.step_tick();
        assert!(!arena.sim.mobs.door_mut(mob).is_holding(), "must let go the tick its opening closes");
        let mut blocked = false;
        for _ in 1..=60 {
            let before = arena.stats().mob_states.of(MobState::Blocked);
            arena.step_tick();
            blocked |= arena.stats().mob_states.of(MobState::Blocked) > before;
        }
        assert!(blocked, "hunter did not stand after its opening closed");
    }

    // 2. Until the hunter's leading edge is in the wall, cross-pushes are spared and nothing moves it away from its
    // opening; once in the lane it may be pushed across, its body stays between the jambs, and it arrives.
    {
        let (mut arena, origin, player) = door_arena([3.25, 0.0], wall_with_door);
        let place = arena.sim.actors.get(player).expect("player").state.position;
        // Relative to `origin` (voxel centre of [cx, floor_y + 1, cz]): the wall (ix == 0) spans x in [-0.25, 0.25]
        // and the door (iz in -1..=0) spans z in [-0.75, 0.25]. Hunter A steps +z from -0.95 (voxel-corner coords);
        // hunter B stands in +z at -0.45 so its separation push points strictly -z against A's step.
        let near_face = -VOXEL_METRES / 2.0;
        let far_face = VOXEL_METRES / 2.0;
        let inside_threshold = near_face + 2.0 * SKIN;
        let (jamb_low, jamb_high) = (-1.5 * VOXEL_METRES, 0.5 * VOXEL_METRES);

        let a = spawn_pursuer(&mut arena, player, [-0.351, -0.95]);
        let _b = spawn_pursuer(&mut arena, player, [-0.351, -0.45]);
        let mut spared_ticks = 0_u32;
        let mut in_lane_ticks = 0_u32;
        let mut pushed_across_in_lane = false;
        let [mut prev_x, _, mut prev_z] = origin.to(&arena.sim.actors.get(a).expect("a").state.position);
        let mut entered_step = false;
        let mut arrived = false;
        for tick in 1..=180 {
            let was_holding = arena.sim.mobs.door_mut(a).is_holding();
            arena.step_tick();
            let holding = arena.sim.mobs.door_mut(a).is_holding();
            let pos = arena.sim.actors.get(a).expect("a").state.position;
            let [x, _, z] = origin.to(&pos);
            if was_holding {
                let in_lane = prev_x + habitus.radius > inside_threshold;
                if in_lane {
                    in_lane_ticks += 1;
                    assert!(spared_from(&arena, a).is_none(), "tick {tick}: push must not be spared in the lane");
                    pushed_across_in_lane |= z < prev_z - 1e-4;
                    if x - habitus.radius < far_face {
                        assert!(
                            z - habitus.radius >= jamb_low - SKIN - 1e-4
                                && z + habitus.radius <= jamb_high + SKIN + 1e-4,
                            "tick {tick}: body left the jambs in the lane (z={z}, radius={})",
                            habitus.radius
                        );
                    }
                } else {
                    if spared_from(&arena, a).is_some() {
                        spared_ticks += 1;
                    }
                    assert!(
                        z >= prev_z - 1e-4,
                        "tick {tick}: cross-push moved A away from opening before the lane ({z} < {prev_z})"
                    );
                }
            }
            entered_step |= holding;
            (prev_x, prev_z) = (x, z);
            if distance(&pos, &place) <= habitus.reach {
                arrived = true;
                break;
            }
        }
        assert!(entered_step && spared_ticks > 0, "expected held step with cross-push spared (spared={spared_ticks})");
        assert!(
            in_lane_ticks > 0 && pushed_across_in_lane,
            "expected cross-push in the lane (in_lane_ticks={in_lane_ticks}, pushed_across={pushed_across_in_lane})"
        );
        assert!(arrived, "hunter A did not get through its opening under cross-pushes");
    }
}

#[test]
fn a_hunter_that_stood_at_an_unbroken_wall_is_not_stuck_when_a_door_opens_beside_it() {
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let hunt = test_shared().actors().hunt_table().of(kind_num).expect("hunt");
    let (mut arena, _, player) = door_arena([3.25, 0.25], |ix, iz| ix == 0 && (-10..=10).contains(&iz));
    let tick_hz = arena.shared.options.content.tick_hz;
    let place = arena.sim.actors.get(player).expect("player").state.position;
    let mob = spawn_pursuer(&mut arena, player, [-0.351, 0.25]);
    let stand_ticks = duration_ticks(1.0 + hunt.stuck_s, tick_hz) + 5;
    let mut blocked_ticks = 0_u32;
    for _ in 1..=stand_ticks {
        let before = arena.stats().mob_states.of(MobState::Blocked);
        arena.step_tick();
        if arena.stats().mob_states.of(MobState::Blocked) > before {
            blocked_ticks += 1;
        }
    }
    assert!(blocked_ticks >= tick_hz, "stood Blocked for only {blocked_ticks} ticks (< 1 s)");

    // Open a 2-voxel door 0.75 m beside the standing hunter.
    let (cx, cz) = arena.centre;
    for vz in 2..=3 {
        for dy in 1..=4 {
            let _ = arena.sim.edit(VoxelPos::new(cx, arena.floor_y + dy, cz + vz), AIR, &arena.shared);
        }
    }
    let mut step_ticks = 0_u32;
    let mut arrived = false;
    for tick in 1..=180 {
        let was_holding = arena.sim.mobs.door_mut(mob).is_holding();
        let blocked_before = arena.stats().mob_states.of(MobState::Blocked);
        let stuck_before = arena.stats().mob_states.of(MobState::StuckUnobstructed);
        arena.step_tick();
        let holding = arena.sim.mobs.door_mut(mob).is_holding();
        if was_holding || holding {
            step_ticks += 1;
            assert_eq!(
                arena.stats().mob_states.of(MobState::Blocked),
                blocked_before,
                "blocked on tick {tick} of its step"
            );
            assert_eq!(
                arena.stats().mob_states.of(MobState::StuckUnobstructed),
                stuck_before,
                "stuck unobstructed on tick {tick} of its step"
            );
        }
        let pos = arena.sim.actors.get(mob).expect("mob").state.position;
        if distance(&pos, &place) <= habitus.reach {
            arrived = true;
            break;
        }
    }
    assert!(step_ticks > 0, "hunter never stepped to the newly opened door");
    assert!(arrived, "hunter did not arrive through the newly opened door");
}

#[test]
fn door_memory_is_cleared_on_new_target_no_target_tier_change_and_slot_reuse() {
    let wall_with_door = |ix, iz| ix == 0 && (-10..=10).contains(&iz) && !(-1..=0).contains(&iz);
    let start_stepping = || {
        let (mut arena, _, player) = door_arena([3.25, 0.25], wall_with_door);
        let mob = spawn_pursuer(&mut arena, player, [-0.351, -0.85]);
        arena.step_tick();
        assert_ne!(*arena.sim.mobs.door_mut(mob), DoorStep::NONE, "hunter should remember its step");
        (arena, player, mob)
    };

    // 1. New target: switching target in sight clears memory immediately.
    {
        let (mut arena, player, mob) = start_stepping();
        let place = arena.sim.actors.get(player).expect("player").state.position;
        let other = arena.add_player(1, -10.0, -10.0);
        arena.settle();
        // Hold `other` as the remembered target while facing `player` with the wall cleared, so `mob` sees `player`
        // straight ahead on the next look and switches to it (`new_target`).
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("h").target =
            Some(Target { handle: other, last_seen: place, ticks_unseen: 0 });
        let (cx, cz) = arena.centre;
        for vz in -10..=10 {
            for dy in 1..=4 {
                let _ = arena.sim.edit(VoxelPos::new(cx, arena.floor_y + dy, cz + vz), AIR, &arena.shared);
            }
        }
        let look_every = arena.shared.options.content.world.look_every_ticks.max(1);
        for _ in 0..=look_every {
            arena.step_tick();
            if arena.sim.mobs.get(mob).expect("mob").target().is_some_and(|t| t.handle == player) {
                break;
            }
        }
        assert_eq!(arena.sim.mobs.get(mob).expect("mob").target().map(|t| t.handle), Some(player));
        assert_eq!(*arena.sim.mobs.door_mut(mob), DoorStep::NONE, "new target must clear door memory");
    }

    // 2. No target: once the hunt gives up its target, memory is cleared.
    {
        let (mut arena, _, mob) = start_stepping();
        let give_up = duration_ticks(60.0, arena.shared.options.content.tick_hz);
        arena.sim.mobs.get_mut(mob).expect("mob").hunt.as_mut().expect("h").target.as_mut().expect("t").ticks_unseen =
            give_up;
        arena.step_tick();
        assert!(arena.sim.mobs.get(mob).expect("mob").target().is_none(), "hunt should have given up");
        assert_eq!(*arena.sim.mobs.door_mut(mob), DoorStep::NONE, "no target must clear door memory");
    }

    // 3. Change of tier: moving to the reduced/standing tier clears memory.
    {
        let (mut arena, _, mob) = start_stepping();
        arena.sim.mobs.get_mut(mob).expect("mob").tier =
            Tier::Standing { ask_at: u64::MAX, allowance: Allowance::Turn };
        arena.step_tick();
        assert_eq!(*arena.sim.mobs.door_mut(mob), DoorStep::NONE, "change of tier must clear door memory");
    }

    // 4. Slot reuse: despawning a mob and spawning another into the same slot starts with clean memory.
    {
        let (mut arena, _, mob) = start_stepping();
        arena.sim.despawn_mob(mob).expect("despawn");
        arena.sim.actors.begin_tick(u64::MAX / 2);
        let reused = arena.add_mob(SPACED_STEERER, -2.0, -2.0);
        assert_eq!(reused.id, mob.id, "expected the freed slot to be reused");
        assert_eq!(*arena.sim.mobs.door_mut(reused), DoorStep::NONE, "reused slot must start with DoorStep::NONE");
    }
}

#[test]
fn hunters_stepping_to_one_door_from_opposite_sides_pass_one_another_within_the_owners_seconds() {
    let kind_num = test_shared().actors().kind_number(SPACED_STEERER).expect("spaced steerer");
    let habitus = *test_shared().actors().habitus_table().of(kind_num).expect("habitus");
    let half = VOXEL_METRES / 2.0;

    for (wall_label, thick_vox, west_face, east_face) in [("1-vox", 1_i32, 0.0_f32, 0.5_f32), ("2-vox", 2, -0.5, 0.5)] {
        for per_side in [1_usize, 4] {
            let mut arena = Arena::open_with(|options| {
                customize_kinds(
                    options,
                    [(SPACED_STEERER, |kind: &mut KindContent| {
                        kind.hunt.as_mut().expect("it hunts").give_up_s = 60.0;
                    })],
                );
            });
            let west_player = arena.add_player(0, west_face - 4.0 - half, -half);
            let east_player = arena.add_player(1, east_face + 4.0 - half, -half);
            arena.settle();
            let (cx, cz) = arena.centre;
            let wall_xs = if thick_vox == 1 { 0..=0 } else { -1..=0 };
            for vx in wall_xs {
                for vz in (-12..=12).filter(|vz| !(-1..=0).contains(vz)) {
                    for dy in 1..=4 {
                        let _ = arena.sim.edit(
                            VoxelPos::new(cx + vx, arena.floor_y + dy, cz + vz),
                            block("stone"),
                            &arena.shared,
                        );
                    }
                }
            }
            let origin = MorkPosition::of_voxel_centre([cx, arena.floor_y + 1, cz]);
            let most = MOST_SECONDS_AT_A_DOOR * u64::from(arena.shared.options.content.tick_hz);
            // Placed a little aside of the door (opening z in [-0.5, 0.5]) so every hunter hits the wall and is held.
            let offsets: &[[f32; 2]] = match per_side {
                1 => &[[0.50, 0.60]],
                4 => &[[0.50, 0.60], [0.50, 1.10], [1.00, 0.60], [1.00, 1.10]],
                _ => unreachable!(),
            };
            let west_mobs: Vec<_> = offsets
                .iter()
                .map(|&[dx, z]| spawn_pursuer(&mut arena, east_player, [west_face - habitus.radius - dx, z]))
                .collect();
            let east_mobs: Vec<_> = offsets
                .iter()
                .map(|&[dx, z]| spawn_pursuer(&mut arena, west_player, [east_face + habitus.radius + dx, z]))
                .collect();
            let mob_x =
                |arena: &Arena, mob| origin.to(&arena.sim.actors.get(mob).expect("mob").state.position)[0] + half;

            let (mut west_held, mut east_held) = (vec![false; per_side], vec![false; per_side]);
            let (mut west_beyond, mut east_beyond) = (vec![None::<u64>; per_side], vec![None::<u64>; per_side]);
            for tick in 1..=most {
                arena.step_tick();
                for (i, &mob) in west_mobs.iter().enumerate() {
                    west_held[i] |= arena.sim.mobs.door_mut(mob).is_holding();
                    if west_beyond[i].is_none() && mob_x(&arena, mob) - habitus.radius >= east_face {
                        west_beyond[i] = Some(tick);
                    }
                }
                for (i, &mob) in east_mobs.iter().enumerate() {
                    east_held[i] |= arena.sim.mobs.door_mut(mob).is_holding();
                    if east_beyond[i].is_none() && mob_x(&arena, mob) + habitus.radius <= west_face {
                        east_beyond[i] = Some(tick);
                    }
                }
            }
            for (side, mobs, held, beyond, cleared) in [
                ("west", &west_mobs, &west_held, &west_beyond, true),
                ("east", &east_mobs, &east_held, &east_beyond, false),
            ] {
                for (i, &mob) in mobs.iter().enumerate() {
                    let (x, holding) = (mob_x(&arena, mob), arena.sim.mobs.door_mut(mob).is_holding());
                    let past = if cleared { x - habitus.radius >= east_face } else { x + habitus.radius <= west_face };
                    assert!(
                        held[i],
                        "{wall_label} {per_side}v{per_side}: {side} hunter {i} was never held at the door"
                    );
                    assert!(
                        beyond[i].is_some(),
                        "{wall_label} {per_side}v{per_side}: {side} hunter {i} did not clear the wall within \
                         {MOST_SECONDS_AT_A_DOOR}s (end x={x:.3}, holding={holding})"
                    );
                    assert!(
                        past && !holding,
                        "{wall_label} {per_side}v{per_side}: {side} hunter {i} still in or before the lane at end \
                         (x={x:.3}, holding={holding})"
                    );
                }
            }
        }
    }
}

mod feet_traces;
