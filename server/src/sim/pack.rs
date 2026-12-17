//! The pack (slice/flow, step 4b): eight navigators go round the wall course of `sim::pursuit` to one player, each
//! arriving within the course's bound, and keep from standing on one another by soft separation (call 9).
//!
//! The course is `sim::pursuit`'s wall across a chunk boundary, with a gap four voxels wide, at its quick budget,
//! which isolates the routing from the first route's latency (`sim::doorway` stages that). The pack starts as a
//! cluster of two rows of four, 0.4 m apart, nearer than the 0.5 m the content keeps, eight voxels west of the wall,
//! each remembering the player eight voxels east of it. A control of the same pack whose kind is not pushed shows
//! what the push does: it stays as close as it began.
//!
//! The bound is the courses' (PLAN.md, Courses): 1.5 × L / `walk_speed` + 2 s from the start tick, L the route from
//! the cluster's middle to within reach of the player, measured by hand as the polyline through the middle of the
//! gap (a walk cuts its corners, so it is shorter).
//!
//! Separation is judged over the window from the start tick to the last arrival, for each pair, over the ticks
//! both pursue: the two centres nearer than the content's minimum on at most a tenth of them.
use mork_core::world::coords::VOXEL_METRES;

use super::pursuit::{NAVIGATOR, QUICK, boundary_offset, remember_at, wall_with_a_gap};
use super::tests::*;
use super::*;

/// The control: the navigator with no push.
const UNSEPARATED: &str = "mork.test:unseparated_navigator";
const PACK: usize = 8;
/// The cluster's columns, and the metres between its columns and rows.
const COLUMNS: usize = 4;
const SPACING_M: f32 = 0.4;
/// The wall's gap, in voxels of z, and how far, in voxels, either side of the wall the cluster and the player
/// stand: as far as the arena's floor reaches from a wall on the chunk boundary nearest its centre.
const GAP: std::ops::RangeInclusive<i32> = 3..=6;
const WEST_VOXELS: i32 = 8;
const EAST_VOXELS: i32 = 8;
/// The share of a pair's ticks of pursuit it may be nearer than the minimum.
const MOST_CLOSE: f32 = 0.10;
/// The ticks a course runs at most: well past its bound.
const LIMIT_TICKS: u64 = 400;

fn voxels(count: i32) -> f32 {
    f32::from(i16::try_from(count).expect("a few voxels"))
}

fn ticks_f(ticks: u32) -> f32 {
    f32::from(u16::try_from(ticks).expect("a few ticks"))
}

/// What a course came to.
#[derive(Debug)]
struct Outcome {
    /// The tick each member first came within reach of the player, counted from the start tick.
    arrived: [Option<u64>; PACK],
    /// The ticks of the window, from the start to the last arrival (or the course's end).
    window: u64,
    /// For each pair, the ticks of the window both pursued, and those of them nearer than the minimum.
    pursued: [[u32; PACK]; PACK],
    close: [[u32; PACK]; PACK],
    /// The most candidates read in one tick, and the bound on them, pursuers × the content's candidates.
    most_reads: u64,
    reads_bound: u64,
    /// The tick bound of arrival, from the hand-measured route.
    bound: f32,
}

impl Outcome {
    /// The largest share of a pair's pursued ticks spent nearer than the minimum, and the pair.
    fn worst_pair(&self) -> (f32, [usize; 2]) {
        let mut worst = (0.0, [0, 0]);
        for a in 0..PACK {
            for b in a + 1..PACK {
                let share = ticks_f(self.close[a][b]) / ticks_f(self.pursued[a][b].max(1));
                if share > worst.0 {
                    worst = (share, [a, b]);
                }
            }
        }
        worst
    }
}

fn distance(from: &MorkPosition, to: &MorkPosition) -> f32 {
    let [dx, dy, dz] = from.to(to);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn course(kind: &str) -> Outcome {
    let mut arena = Arena::open_with(|options| options.content.world.nav_work_per_tick = Some(QUICK));
    let at = boundary_offset(&arena);
    let player = arena.add_player(0, voxels(at + EAST_VOXELS) * VOXEL_METRES, 0.0);
    arena.settle();
    wall_with_a_gap(&mut arena, at, GAP);
    let west = voxels(at - WEST_VOXELS) * VOXEL_METRES;
    let mobs: Vec<ActorHandle> = (0..PACK)
        .map(|n| {
            let (column, row) = (n % COLUMNS, n / COLUMNS);
            let at = |step: usize| f32::from(u8::try_from(step).expect("a few steps")) * SPACING_M;
            arena.add_mob(kind, west + at(column), at(row))
        })
        .collect();
    let mut place = None;
    for &mob in &mobs {
        place = Some(remember_at(&mut arena, mob, player, [at + EAST_VOXELS, 1, 0]));
    }
    let place = place.expect("a pack");
    let kind_number = arena.sim.actors.get(mobs[0]).expect("mob").kind;
    let habitus = *arena.shared.options.habitus_table.of(kind_number).expect("habitus");
    let navigation = arena.shared.options.hunt_table.navigation(kind_number).expect("a navigator");
    // The hand-measured route: from the cluster's middle to the middle of the wall's gap (the wall's two columns
    // are `at - 1` and `at`, its middle half a voxel before `at`; the gap's middle is half way between its first
    // and last voxel) and on to the player, less the reach it stops at.
    let (columns, rows) = (COLUMNS, PACK / COLUMNS);
    let middle_x = west + SPACING_M * f32::from(u8::try_from(columns - 1).expect("columns")) / 2.0;
    let middle_z = SPACING_M * f32::from(u8::try_from(rows - 1).expect("rows")) / 2.0;
    let gap_z = f32::midpoint(voxels(*GAP.start()), voxels(*GAP.end())) * VOXEL_METRES;
    let wall_x = (voxels(at) - 0.5) * VOXEL_METRES;
    let goal_x = voxels(at + EAST_VOXELS) * VOXEL_METRES;
    let route = (wall_x - middle_x).hypot(gap_z - middle_z) + (goal_x - wall_x).hypot(gap_z) - habitus.reach;
    let tick_hz = f32::from(u16::try_from(arena.shared.options.content.tick_hz).expect("a rate"));
    let bound = 1.5 * route / habitus.walk_speed * tick_hz + 2.0 * tick_hz;
    let mut outcome = Outcome {
        arrived: [None; PACK],
        window: 0,
        pursued: [[0; PACK]; PACK],
        close: [[0; PACK]; PACK],
        most_reads: 0,
        reads_bound: PACK as u64 * u64::from(navigation.separation_candidates),
        bound,
    };
    let mut reads = arena.stats().nav.separation_candidates;
    for tick in 1..=LIMIT_TICKS {
        arena.step_tick();
        let read = arena.stats().nav.separation_candidates;
        outcome.most_reads = outcome.most_reads.max(read - reads);
        reads = read;
        let places: Vec<_> = mobs.iter().map(|&mob| arena.sim.actors.get(mob).expect("mob").state.position).collect();
        let pursuing: Vec<_> = mobs.iter().map(|&mob| arena.sim.mobs.get(mob).expect("mob").target.is_some()).collect();
        for (a, here) in places.iter().enumerate() {
            if outcome.arrived[a].is_none() && distance(here, &place) <= habitus.reach {
                outcome.arrived[a] = Some(tick);
            }
            for b in a + 1..PACK {
                if pursuing[a] && pursuing[b] {
                    outcome.pursued[a][b] += 1;
                    outcome.close[a][b] += u32::from(distance(here, &places[b]) < navigation.separation_m);
                }
            }
        }
        outcome.window = tick;
        if outcome.arrived.iter().all(Option::is_some) {
            break;
        }
    }
    outcome
}

#[test]
fn a_pack_of_eight_goes_round_a_wall_to_one_player_each_within_the_bound_and_keeps_from_standing_on_itself() {
    let pack = course(NAVIGATOR);
    let (share, pair) = pack.worst_pair();
    println!(
        "pack: arrived {:?}, window {} ticks, bound {:.0}; worst pair {pair:?} nearer than the minimum on {share:.3} \
         of its pursued ticks (at most {MOST_CLOSE}); most reads in a tick {} (at most {})",
        pack.arrived, pack.window, pack.bound, pack.most_reads, pack.reads_bound
    );
    for (member, arrived) in pack.arrived.iter().enumerate() {
        let arrived = arrived.unwrap_or_else(|| panic!("member {member} arrives within {LIMIT_TICKS} ticks"));
        let ticks = f32::from(u16::try_from(arrived).expect("a few ticks"));
        assert!(ticks <= pack.bound, "member {member} arrived at tick {arrived}, bound {:.0}", pack.bound);
    }
    assert!(share <= MOST_CLOSE, "the pair {pair:?} was nearer than the minimum on {share:.3} of its pursued ticks");
    assert!(pack.most_reads <= pack.reads_bound, "{} reads in a tick, bound {}", pack.most_reads, pack.reads_bound);
}

#[test]
fn a_pack_whose_kind_is_not_pushed_stays_as_close_as_it_began() {
    let pack = course(UNSEPARATED);
    let (share, pair) = pack.worst_pair();
    println!("unseparated pack: arrived {:?}; worst pair {pair:?} nearer than the minimum on {share:.3}", pack.arrived);
    assert!(share > MOST_CLOSE, "the control's worst pair is nearer than the minimum on only {share:.3} of its ticks");
    assert_eq!(pack.most_reads, 0, "and the control reads nobody");
}
