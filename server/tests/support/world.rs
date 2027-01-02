//! The world, set up once (D-XZPKTZAKR3B25SHE): a server and its players, behind `world::crowd` and
//! `world::viewer` in the suite and `scenario::world` on the reference machine. It has two roles, as
//! eight clients meshing the full view in one process would measure the clients starving the server
//! (L-2F3F3OPZ7SQ2PKS6): the crowd, players at a short view distance, and the viewer, one client at
//! the full one. The roof's worlds (world.rs's `roof`), which need a server of their own, are
//! phases in the same shape, which the measured scenario runs after the shared world's.
//!
//! A phase says its checks rather than asserting them, so that a test names every check that failed,
//! by phase, at its end; a wait that hangs still ends the test there, naming what it waited for. Each
//! phase reports its seconds (`phase`), so that one that grows shows by name at every merge.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use super::Server;
use super::ground::Ground;
use mork_capi::state::{MorkConnState, MorkPlayer};
use mork_capi::walking::MorkPrediction;
use mork_core::actors::position::MorkPosition;
use mork_core::build::{Build, Denied, plan_faceted, stands_in, stands_in_faceted, stands_within};
use mork_core::content::{ExtentContent, MorkHabitus, ServerContent, ViewDistanceContent};
use mork_core::movement::{ActorState, MorkMovementMode, MoveInput};
use mork_core::net::server::Traffic;
use mork_core::net::trust::Fingerprint;
use mork_core::protocol::BUILD_OUTCOME_REPEATS;
use mork_core::replica::{MorkViewDistance, MorkWorldStats, Tables};
use mork_core::session::MorkSessionSpec;
use mork_core::world::block::{AIR, MorkBlockId};
use mork_core::world::coords::{EDGE, MAX_Y, VOXEL_METRES};
use mork_core::world::slope::reach::StepBox;
use mork_core::world::{ChunkPos, VoxelPos};
use mork_server::stages::{Stage, StageLog, TickStages};
use mork_server::stats::{Carried, EditCause, HuntWord, MobState, ServerStats};
use mork_server::{ActorHandle, SpawnMobError, SpawnedMob};
use mork_test_support::wall::{HangGuard, Kbit, Laps, Spread, Stopwatch, Wall, report};

pub mod besieged;
pub mod hordes;
pub mod pursuit;

pub use mork_test_support::account::{Kind, phase};

use super::{
    FloorWindows, PeakRate, ScriptedClient, StagedOverrides, busiest, report_uplink, start_server_staged_custom,
    wait_for,
};

pub const TICK_HZ: u32 = 30;
/// The players a server is sized for (D-CBCY4M2MH23FPM7A).
pub const CROWD: usize = 8;
/// The crowd's view distance, in metres across and up: short enough for eight clients in one
/// process, and still several times the answers each may have in flight.
const CROWD_VIEW_M: (u32, u32) = (40, 24);
/// Two metres apart, so that the players build in one another's reach and see one another.
pub const SPAWN_SPACING_VOXELS: i32 = 4;
/// Where the players look from their eyes as they build: down at the ground around them.
const AIMS: [[f32; 3]; 4] = [[0.7, -1.0, 0.0], [0.0, -1.0, 0.7], [-0.7, -1.0, 0.2], [0.3, -1.0, -0.7]];
/// Why a build among others may change nothing: another player changed the voxel first, or moved
/// since it was aimed. The rest say the build or the server is wrong; how many fall to each allowed
/// reason follows the clients' timing (L-IR7E26O44WORR6HL), so none is counted.
const DENIED_AMONG_OTHERS: [Denied; 6] =
    [Denied::OutOfReach, Denied::Empty, Denied::Taken, Denied::Occupied, Denied::Floating, Denied::Unseen];
/// How far the walkers go on average into ground no one held, over the suite's span or a longer one.
/// A wall of the terrain stops a walker for good, so the distance grows far less than the ticks
/// walked: over the measured run's 1000 ticks they went 25.8 to 26.6 m, against 23.3 m over the
/// suite's 300. A floor of the span walked, not a speed of an input.
const LEAST_MEAN_WALKED_M: f32 = 12.0;
/// Rounds of 2 ms the crowd's burst is read over: 20 ms at the least.
const PEAK_ROUNDS: u32 = 10;
/// How high over its column's top an edit burst lays and lifts its voxel: over the players' heads
/// and out of their builds' reach, so that every one of those edits moves a top.
const BURST_OVER_TOP_VOXELS: i32 = 12;
/// How near the gathered crowd's midpoint a chunk column lies for a player's build to change it,
/// horizontally: a build's voxel, in the builder's plot (`plots`), lies within this.
const BUILD_REACH_VOXELS: i32 = 8;
/// The most voxels a builder of an edit burst has in its plot, and the fewest it needs: a voxel comes round after the
/// others, which takes longer than a client takes to hear what a build did.
const PLOT_VOXELS: usize = 12;
const PLOT_FEWEST_VOXELS: usize = 5;
/// How far a plot reaches from its builder's feet, across the ground and down.
const PLOT_OUT_VOXELS: i32 = 7;
const PLOT_OUT_M: f32 = 3.5;
const PLOT_DEEP_VOXELS: i32 = 4;
/// How far past a builder's reach the model of a burst on natural ground holds chunks: what a plan reads about the voxel
/// it writes, with room.
const NATURAL_MODEL_VOXELS: i32 = 4;
/// How high over its voxel's middle a builder looks: near the top, which a look from a long way off still enters.
const PLOT_AIM_UP_M: f32 = 0.2;
/// The layers of rock of a floor laid for builders (`Crowd::lay_floors`): a builder sinks as it digs, and its reach
/// ends that much deeper than one on the floor.
const FLOOR_DEEP_VOXELS: i32 = 2 * BUILD_REACH_VOXELS;
/// The layers cleared over such a floor.
const FLOOR_HEADROOM_VOXELS: i32 = 24;
/// The layers over a floor that a builder places in, which relaying it clears: a ray goes down from the eyes.
const FLOOR_RELAID_AIR_VOXELS: i32 = 4;
/// Distance within which a player counts as gathered at the crowd's midpoint.
pub const GATHER_RADIUS_M: f32 = 0.5;
/// The ring a scattered crowd stands on: its neighbours are then farther apart than a chunk is wide.
const SCATTERED_RING_M: f32 = 12.0;
/// How far above the crowd a player flies to its place on the ring: over the hills about the spawn.
const SCATTER_OVER_M: f32 = 24.0;
/// How near its target a flier slows from its cruise.
const FLY_SLOW_WITHIN_M: f32 = 8.0;
/// Voxels south of the gathered crowd where the hunter spawns, facing north (`180°`), so every
/// player stays inside a directional field of view (such as `zombie_1`'s 120°) even after the
/// hunter closes to its reach.
const HUNTER_OFFSET_Z_VOXELS: i32 = 8;
/// Heading in degrees facing `-Z` (north), toward the crowd from `centre_z + HUNTER_OFFSET_Z_VOXELS`.
const HUNTER_HEADING_DEG: f32 = 180.0;
/// L512's four sites, 200 m apart on each axis of a square about where the crowd joins, in metres from it.
pub const SITE_CENTRES: [[f32; 2]; 4] = [[-100.0, -100.0], [100.0, -100.0], [-100.0, 100.0], [100.0, 100.0]];
/// How far above where they join the players fly to their sites, over the ground between.
const SITE_RISE_M: f32 = 60.0;
/// The hunters of an L512 site, and the grid they start at the centres of, over the square of this side.
pub const SITE_HUNTERS: usize = SITE_COLUMNS * SITE_ROWS;
pub const SITE_COLUMNS: usize = 14;
pub const SITE_ROWS: usize = 9;
pub const SITE_SIDE_M: f32 = 96.0;
/// Horizontal offsets tried along a cell when a site's grid column has no place for a hunter.
pub const SITE_PLACE_OFFSETS: [f32; 5] = [0.0, 1.0, -1.0, 2.0, -2.0];
/// Concentrated R256 reach bound from player A (the horde milestone's PLAN, Workloads).
const CONCENTRATED_REACH_M: f32 = 16.0;
/// How many close-group hunters `raise_sites_close` checks together for `REACH_TICKS` and `mob_idle`, and how many
/// unfit hunters `raise_horde` lets stand before it sends them away: under `HORDE_HEADROOM`, so that the unfit stay
/// inside the headroom slots.
const CLOSE_BATCH: usize = HORDE_HEADROOM / 2;
/// How far from each L512 site's centre (on each horizontal axis) `l512.close` may search for level ground:
/// sites stand 200 m apart, so centres stay >= 152 m apart and their `HORDE_FAR_M` rings >= 130 m apart,
/// well past the 96 m horizontal interest bound.
pub const CLOSE_SEARCH_M: f32 = 24.0;
/// Coarse grid spacing for the close-ground search: half a chunk (`EDGE / 2` = 8 voxels = 4 m).
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // EDGE = 16
pub const CLOSE_SEARCH_STEP_VOXELS: i32 = EDGE as i32 / 2;

/// The nearest and the farthest a horde's hunters stand from the crowd, in metres: within the sim's
/// 16 m reach, which holds the ground they stand on, with the paced crowd's few metres to spare.
const HORDE_NEAR_M: f32 = 3.0;
pub const HORDE_FAR_M: f32 = 11.0;

/// How far a hunter strolls from where it was spawned, at most: the radius of its wander.
fn wander_radius_m() -> f32 {
    super::shared().actors().wander_table().of(super::straight_kind()).map_or(0.0, |wander| wander.radius_m)
}

/// How far above or below the crowd every client's interest still reaches, in metres, less `margin`. A spread horde's
/// hunter is spawned within it by its whole margin: the ground about the crowd is steep, and a hunter on a ledge or
/// in a pit past a client's interest is no part of the horde it is told.
#[allow(clippy::cast_precision_loss)] // metres of a content value
fn spread_vertical_m(margin: f32) -> f32 {
    super::server_content().world.interest.vertical_m as f32 - margin
}
/// The places a horde of `count` is picked from, a multiple of `count`, walked in strides of
/// `HORDE_STRIDE` places so that the ones tried first are spread over the ground.
const HORDE_PLACES_PER_HUNTER: usize = 16;
const HORDE_STRIDE: usize = 7;
/// A spread horde stands over the square the server's interest holds horizontally (`Interest::rank`
/// tests each axis apart), less on every side and vertically a margin: how far the farthest gathered
/// player stands from the midpoint the horde is placed about, on any axis, `SPREAD_SLACK_M` more, and
/// the radius of a hunter's wander, which it strolls within. A fall goes farther than that margin, so a
/// place is turned down where the ground within the wander's radius lies below the clients' vertical
/// interest (`ground_stays_within`). The square is cut into as many equal cells as the horde has hunters
/// (the cells nearest the crowd left empty when there are more); each cell is tried for a hunter,
/// a hunter turned down or sent away (over a drop, too high or low, or stood outside its cell) is
/// replaced by another candidate of its own cell, at most `SPREAD_CANDIDATES` of them, and a cell that takes none leaves its
/// hunter to the other cells, so the spread is only approximately even.
pub const SPREAD_SLACK_M: f32 = 1.0;
pub const SPREAD_CANDIDATES: usize = 24;
/// Ticks a concentrated hunter is stepped for at least before it counts as placed on ground the sim holds:
/// the desk's spawn and the mob's first step.
const REACH_TICKS: u64 = 2;
/// The hunters the horde phases raise, in order: the hunt of thirty-two, then of a horde.
pub const HORDES: [usize; 2] = [32, 128];
/// The mobs of the replication workload R128 (the milestone's PLAN, Workloads): with the eight
/// players, 128 actors in every client's interest.
pub const R128_MOBS: usize = 120;
/// The most actors an interest is to hold in R128 and L512, the client's own among them.
const INTEREST_ACTORS: usize = R128_MOBS + CROWD;

/// Where a horde stands about the crowd.
#[derive(Clone, Copy)]
pub enum Layout {
    /// Within the sim's reach of the crowd, each hunter placed where the sim steps it; the hunters
    /// range as they hunt, so one that waits later is reported, not judged.
    Concentrated,
    /// As `Concentrated`, and no mob may wait or go unwanted in the hold: R128's workload, in which
    /// every mob is stepped.
    Reached,
    /// As `Concentrated`, with the players standing where they gathered and every hunter placed within
    /// `CONCENTRATED_REACH_M` (16 m) of player A: the data limit's workload (`r256`), judged by what a client is
    /// told, where a mob that has ranged past the sim's reach is told as any other.
    Stood,
    /// As `Stood`, with the players standing apart on a ring rather than gathered about player A (`r256.apart`).
    StoodApart,
    /// Through the crowd's interest cell by cell, mostly past the sim's reach, where a mob is reduced and strolls
    /// about the place it was spawned at: the told wire's load at that spread. Its cells end its wander's radius
    /// short of the interest's edges, so that no stroll takes it out of what its clients are told.
    Spread,
    /// As `Spread`, with one hunter placed in every cell of `spread_cells` and no cell's hunter given to
    /// another: R256's spread workload, whose evenness is judged once raised.
    SpreadEven,
}

impl Layout {
    /// Whether the players stand still among the horde: those among a spread one stand where they
    /// gathered, which is what its ring is measured from, while a concentrated one is hunting them.
    fn stands_still(self) -> bool {
        matches!(self, Self::Stood | Self::StoodApart | Self::Spread | Self::SpreadEven)
    }

    fn is_spread(self) -> bool {
        matches!(self, Self::Spread | Self::SpreadEven)
    }
}

/// The actor slots beyond a horde's and the players' that the world's table holds, for the slots
/// freed hunters leave held back for the told wire's expiry horizon (D-PLHL4VJV6T22U665): the unfit
/// hunters a raise sends away at once, and the tail of the horde before it. A raise that finds only
/// held slots waits for one, which the phase reports.
pub const HORDE_HEADROOM: usize = 16;

/// A frame of the client at 60 Hz: one pump each.
const FRAME: Duration = Duration::from_micros(16_667);
/// Frames the viewer's burst is read over: 20 ms at the least.
const PEAK_FRAMES: u32 = 2;
/// How far the viewer walks, in chunks, and the frames each chunk of the way takes: a chunk in half
/// a second is some three times as fast as a player walks, so play asks less of the stream and the
/// workers than this does.
const WALKED_CHUNKS: i32 = 6;
const FRAMES_PER_CHUNK: u32 = 30;
/// Frames before the meshes are counted as stuck.
const SETTLE_FRAMES: u32 = 600;

/// How long the phases that count ticks run: the suite's, and the measured run's, long enough for a
/// tick p99 (DESIGN, measure mode).
#[derive(Clone, Copy)]
pub struct Spans {
    pub walk: u64,
    pub build: u64,
    pub hunt: u64,
}

pub const SUITE: Spans = Spans { walk: 300, build: 240, hunt: 60 };
pub const MEASURED: Spans = Spans { walk: 1000, build: 1000, hunt: 1000 };

/// Ticks in each bookend floor window of `Crowd::walk`: long enough to catch a quiet between-tick
/// trough past single-tick datagram spikes, short enough to reflect the walk's start and end
/// rather than averaging over its middle.
pub const WALK_FLOOR_TICKS: u64 = TICK_HZ as u64;
/// Ticks skipped at the start of `Crowd::walk` so the preceding `Crowd::build`'s outcome repeats
/// drain before the opening floor is sampled.
pub const WALK_FLOOR_DRAIN_TICKS: u64 = BUILD_OUTCOME_REPEATS as u64;

const _: () = assert!(
    WALK_FLOOR_DRAIN_TICKS + 2 * WALK_FLOOR_TICKS <= SUITE.walk && SUITE.walk <= MEASURED.walk,
    "walk's opening and closing floor windows must not overlap over SUITE.walk or MEASURED.walk",
);

/// Accumulates the minimum network live-bytes floor over `Crowd::walk`'s opening and closing
/// windows so transient datagram spikes do not skew the delta while growth across the walk still
/// shows in full (D-NQZOY45L24TQMRQ7).
pub struct WalkFloor {
    opening_start: u64,
    opening_end: u64,
    closing_start: u64,
    closing_end: u64,
    opening: Option<i64>,
    closing: Option<i64>,
}

impl WalkFloor {
    pub fn new(start_tick: u64, ticks: u64) -> Self {
        assert!(
            ticks >= WALK_FLOOR_DRAIN_TICKS + 2 * WALK_FLOOR_TICKS,
            "walk span ({ticks}) is too short for non-overlapping bookend floor windows"
        );
        let opening_start = start_tick + WALK_FLOOR_DRAIN_TICKS;
        let opening_end = opening_start + WALK_FLOOR_TICKS;
        let closing_end = start_tick + ticks;
        let closing_start = closing_end - WALK_FLOOR_TICKS;
        Self { opening_start, opening_end, closing_start, closing_end, opening: None, closing: None }
    }

    pub fn sample(&mut self, tick: u64, live_bytes: i64) {
        if (self.opening_start..self.opening_end).contains(&tick) {
            self.opening = Some(self.opening.map_or(live_bytes, |floor| floor.min(live_bytes)));
        } else if (self.closing_start..self.closing_end).contains(&tick) {
            self.closing = Some(self.closing.map_or(live_bytes, |floor| floor.min(live_bytes)));
        }
    }

    pub fn growth(&self) -> Option<i64> {
        Some(self.closing? - self.opening?)
    }
}

/// The checks of a run, each named by its phase; the test asserts them once, at its end.
#[derive(Default)]
pub struct Checks {
    failed: Vec<String>,
    measured: bool,
}

impl Checks {
    /// A measured run's checks, which hold what a suite's run, on a host of any speed, only reports
    /// (`check_measured`; D-XZPKTZAKR3B25SHE).
    pub fn of_measured_run() -> Self {
        Self { measured: true, ..Self::default() }
    }

    /// `check`, in a measured run alone.
    pub fn check_measured(&mut self, phase: &str, holds: bool, what: impl FnOnce() -> String) {
        if self.measured {
            self.check(phase, holds, what);
        }
    }

    /// The checks that failed so far.
    pub fn failed(&self) -> &[String] {
        &self.failed
    }

    /// Notes that `holds` failed in `phase`, as `what` says.
    pub fn check(&mut self, phase: &str, holds: bool, what: impl FnOnce() -> String) {
        if !holds {
            self.failed.push(format!("{phase}: {}", what()));
        }
    }

    /// Notes every part of the tick budget the server's ticks broke (`support::tick_budget_broken`).
    pub fn tick_budget(&mut self, stats: &ServerStats) {
        let broken = super::tick_budget_broken(stats, TICK_HZ);
        self.failed.extend(broken.into_iter().map(|broken| format!("ticks: {broken}")));
    }

    /// Panics naming every check that failed.
    pub fn assert_all(self) {
        assert!(self.failed.is_empty(), "checks failed:\n  {}", self.failed.join("\n  "));
    }

    /// Prints every check that failed, for a measured run, which asserts nothing it measures.
    pub fn print(self) {
        for failed in self.failed {
            println!("check failed: {failed}");
        }
    }
}

/// A server for the world: its players spawn close together.
pub fn start_world_server() -> Server {
    start_world_server_for(0, 0)
}

/// `start_world_server`, with room for `mobs` mobs beside the players, and `HORDE_HEADROOM` slots
/// held for the freed ones, when content has less; and with room for the stages of `stage_ticks` ticks.
pub fn start_world_server_for(mobs: usize, stage_ticks: u32) -> Server {
    start_world_server_over(mobs, stage_ticks, |content| content)
}

/// `start_world_server_for`, with the content changed by `change` besides.
pub fn start_world_server_over(
    mobs: usize,
    stage_ticks: u32,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    start_world_server_custom(mobs, stage_ticks, StagedOverrides::default(), change)
}

/// `start_world_server_over`, with custom server overrides (link, data directory, herd table).
pub(crate) fn start_world_server_custom(
    mobs: usize,
    stage_ticks: u32,
    overrides: StagedOverrides,
    change: impl FnOnce(ServerContent) -> ServerContent,
) -> Server {
    start_server_staged_custom(TICK_HZ, stage_ticks, overrides, |mut content| {
        content.players.spawn_spacing_voxels = SPAWN_SPACING_VOXELS;
        let headroom = if mobs == 0 { 0 } else { HORDE_HEADROOM };
        let room = content.capacity.players + u32::try_from(mobs + headroom).expect("a few mobs");
        content.capacity.actors = content.capacity.actors.max(room);
        change(content)
    })
}

/// A view a client opens: its session's spec, where it looks from first, and how far.
pub type View = (MorkSessionSpec, ChunkPos, MorkViewDistance);

pub(crate) fn crowd_view() -> View {
    super::client_view_distance_with(|client| {
        // Coarse where the client's own view is, in metres.
        let coarse_beyond = client.world.view_distance.default_view().coarse_beyond;
        let (horizontal_m, vertical_m) = CROWD_VIEW_M;
        let crowd = ExtentContent { horizontal_m, vertical_m };
        client.world.view_distance =
            ViewDistanceContent::held(crowd, coarse_beyond, client.world.view_distance.default_fog_start);
    })
}

/// Whether the client has a mesh, as it holds it, of every chunk within its view distance.
pub fn is_drawn(world: &MorkWorldStats) -> bool {
    world.view_distance_meshed == world.view_distance_chunks
}

/// How far the view distance is drawn: its chunks meshed of all of them.
pub fn drawn(world: &MorkWorldStats) -> (u64, u64) {
    (world.view_distance_meshed.into(), world.view_distance_chunks.into())
}

/// Pumps the players until every one's view distance is drawn: how long that took.
fn all_drawn(players: &mut [ScriptedClient], what: &str) -> Wall {
    let mut guard = HangGuard::start();
    let mut opened = vec![false; players.len()];
    loop {
        for (player, opened) in players.iter_mut().zip(&mut opened) {
            player.stand_if_placed();
            let world = player.view().world;
            *opened |= world.view_distance_chunks > 0 && is_drawn(&world);
        }
        let count = opened.iter().filter(|&&opened| opened).count();
        if count == players.len() {
            return guard.wall();
        }
        guard.saw((count as u64, players.len() as u64));
        guard.check(what);
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

/// Opens the players' view distances at once, each from `start`, and pumps them all until every one
/// is drawn: how long that took.
pub fn open_together(players: &mut [ScriptedClient], start: ChunkPos, view_distance: MorkViewDistance) -> Wall {
    for player in &mut *players {
        player.look_from(start, view_distance);
    }
    all_drawn(players, "the view distances to open")
}

/// A view distance opening, read pump by pump from the client's world: the join's steps, ending at
/// the first pump that sees every chunk held, and the meshing tail from that same instant until every
/// chunk is meshed (D-CBCY4M2MH23FPM7A; owner, 2026-12-12; `client/src/visit.c#listen_step`).
///
/// The steps are independent milestones, none gating another: `held` ends the join whether or not
/// the near part is meshed. `near_meshed` is a step of the join if a pump saw it by the time it
/// saw `held`, and of the tail if it came after.
pub struct Opening {
    first_held: bool,
    near_meshed: bool,
    tail: Option<Laps>,
}

impl Opening {
    pub fn new() -> Self {
        Self { first_held: false, near_meshed: false, tail: None }
    }

    /// Notes what `world` shows, lapping the join's steps onto `join` until it ends and the tail's
    /// onto the tail; returns the tail once every chunk is meshed.
    pub fn step(&mut self, world: &MorkWorldStats, join: &mut Laps) -> Option<Laps> {
        let near_meshed = world.near_chunks > 0 && world.near_meshed >= world.near_chunks;
        let held = world.view_distance_chunks > 0 && world.view_distance_resident >= world.view_distance_chunks;
        if self.tail.is_none() {
            if !self.first_held && world.view_distance_resident > 0 {
                join.lap("first_held");
                self.first_held = true;
            }
            if !self.near_meshed && near_meshed {
                join.lap("near_meshed");
                self.near_meshed = true;
            }
            if held {
                self.tail = Some(join.lap_and_continue("held"));
            }
        }
        let tail = self.tail.as_mut()?;
        if !self.near_meshed && near_meshed {
            tail.lap("near_meshed");
            self.near_meshed = true;
        }
        if world.view_distance_chunks > 0 && is_drawn(world) {
            tail.lap("meshed");
            return self.tail.take();
        }
        None
    }
}

/// What opening a view distance timed: the join, ending once every chunk of the view is held
/// (D-CBCY4M2MH23FPM7A; owner, 2026-12-12), in its steps; and the meshing tail after it, starting
/// at the same instant, until every chunk is meshed, with `near_meshed` among its steps if the near
/// part was meshed after the join ended.
pub struct Opened {
    pub join: Laps,
    pub meshing_tail: Laps,
}

impl Opened {
    /// Prints the join (`viewer.join_to_playable`) and its steps, and the meshing tail beside it
    /// (`viewer.join.meshing_tail`, with `near_meshed` if that fell after `held`), which no budget
    /// holds.
    pub fn report_viewer(&self) {
        self.join.report("viewer.join_to_playable");
        self.meshing_tail.report("viewer.join.meshing_tail");
    }
}

/// Begins `joining`'s session for `view` and opens it, doing `each` with the client before every
/// pump until the view distance is drawn, and laps onto `laps`, which timed the join before it,
/// `session` beginning the session and then each join step of `Opening` (ending at every chunk
/// held). Returns the meshing tail after `held`, until every chunk is meshed.
pub fn open(
    joining: &mut ScriptedClient,
    laps: &mut Laps,
    view: View,
    mut each: impl FnMut(&mut ScriptedClient),
) -> Laps {
    let (spec, start, view_distance) = view;
    joining.begin_world(&spec);
    joining.look_from(start, view_distance);
    laps.lap("session");
    let (mut guard, mut opening) = (HangGuard::start(), Opening::new());
    loop {
        each(joining);
        joining.stand_if_placed();
        let view = joining.view();
        assert!(view.state != MorkConnState::Failed, "the session failed ({:?}) while opening", view.failure);
        let world = view.world;
        if let Some(tail) = opening.step(&world, laps) {
            return tail;
        }
        guard.saw(drawn(&world));
        guard.check("the view distance to open");
        std::thread::sleep(Duration::from_millis(1)); // wall: pace
    }
}

/// Enters the server at `address` as `joining` and opens `view`, pumping `idle` as it waits, until
/// the view distance is drawn: the join's steps up to every chunk held (`ScriptedClient::join` and
/// `Opening`), and the meshing tail after it (`open`).
pub fn join_and_open(
    address: SocketAddr,
    joining: &mut ScriptedClient,
    idle: &mut [ScriptedClient],
    view: View,
) -> Opened {
    let mut join = joining.enter(address);
    let meshing_tail = open(joining, &mut join, view, |_| {
        for player in &mut *idle {
            player.view();
        }
    });
    Opened { join, meshing_tail }
}

/// How long the players took from asking to join until the last of them was welcomed by the server,
/// and until the last was stepping, which waits for the ground around it to be held.
pub(crate) struct Joined {
    pub(crate) welcomed: Wall,
    pub(crate) stepping: Wall,
}

/// The players join at once, and trust a server new to them as soon as they are asked.
pub(crate) fn join_together(server: &Server, players: &mut [ScriptedClient]) -> Joined {
    let started = Stopwatch::start();
    for player in players.iter_mut() {
        player.connect(server.local_addr());
    }
    let mut welcomed = vec![false; players.len()];
    let mut all_welcomed = None;
    // The input each stands still by, sent once it is told of its player: applied, it has stepped.
    let mut still = vec![None; players.len()];
    let mut stepping = vec![false; players.len()];
    let mut guard = HangGuard::start();
    loop {
        guard.saw((stepping.iter().filter(|&&stepped| stepped).count() as u64, players.len() as u64));
        guard.check("the players to step");
        for (n, player) in players.iter_mut().enumerate() {
            let view = player.view();
            let (state, told, applied) = (view.state, view.player.tick > 0, view.player.applied_seq);
            match state {
                MorkConnState::Trusting => player.trust(true),
                MorkConnState::AwaitingContent => assert!(player.answer_content_stage().is_none(), "the content loads"),
                MorkConnState::Connected => {
                    welcomed[n] = true;
                    match still[n] {
                        None if told => still[n] = player.stand_numbered(),
                        Some(seq) => {
                            stepping[n] |= applied >= seq;
                            player.stand();
                        }
                        None => {}
                    }
                }
                MorkConnState::Connecting => {}
                other => {
                    panic!("player {n} did not join: {other:?} ({:?}: {})", view.decline, view.decline_detail.text())
                }
            }
        }
        if all_welcomed.is_none() && !welcomed.contains(&false) {
            all_welcomed = Some(started.wall());
        }
        if !stepping.contains(&false) {
            let stepping = started.wall();
            return Joined { welcomed: all_welcomed.unwrap_or(stepping), stepping };
        }
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// What a player builds on the `turn`th turn: it breaks what it looks at, then places against what it
/// looks at, by turns, looking a different way each time.
pub fn build_of(client: &mut ScriptedClient, turn: usize, placed: MorkBlockId) -> Option<Build> {
    let aim = client.aim(AIMS[(turn / 2) % AIMS.len()])?;
    if turn.is_multiple_of(2) { Some(aim.breaking()) } else { aim.placing(placed) }
}

/// `Crowd::ground_top` with the crowd's `floors`, on the default content seed (used by callers without a server).
fn ground_top(floors: &HashMap<(i32, i32), i32>, x: i32, z: i32) -> i32 {
    ground_top_with(floors, super::server_content().world.terrain_seed, x, z)
}

/// `Crowd::ground_top` with the crowd's `floors` and its server's `seed`.
fn ground_top_with(floors: &HashMap<(i32, i32), i32>, seed: u64, x: i32, z: i32) -> i32 {
    floors.get(&(x, z)).copied().unwrap_or_else(|| super::ground::here(seed).top(x, z))
}

/// `level_deep` or `level_dug`.
type LayFloor = fn(&Server, &[(i32, i32)], i32, i32, i32);

/// Whether an actor of `habitus` at `feet` stands in the voxel `at`, by the test the server judges a build with on
/// the ground there is.
fn occupies(habitus: &MorkHabitus, feet: &MorkPosition, at: VoxelPos) -> bool {
    // Asked once: the worldgen is resolved anew at each call for it.
    static FACETED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FACETED.get_or_init(|| super::shared().worldgen().is_faceted()) {
        // The server's test costs some hundred times the whole blocks' one, which over every actor told and every
        // build is a tick the client is late by. A box a centimetre wider by the latter holds the former's.
        stands_within(habitus, feet, at, 0.01) && stands_in_faceted(habitus, feet, at)
    } else {
        stands_in(habitus, feet, at)
    }
}

/// The ground one player of an edit burst builds on: voxels of the surface about its feet, each with the look from
/// its eyes that meets it through its top, none under a player and none another's.
struct Plot {
    targets: Vec<(VoxelPos, [f32; 3])>,
    next: usize,
}

impl Plot {
    /// The build the player makes now, on the next of its voxels that can take one: it breaks the block its client
    /// sees there, or fills the hole it sees. A voxel comes round after the others, by when the client has heard what
    /// the last build there did. A player aims from what it has heard, so one that places where it broke a tick
    /// before aims at the block no longer there, which the server denies as unseen. A voxel an actor it is told of
    /// stands in is passed over.
    fn build(&mut self, client: &mut ScriptedClient, placed: MorkBlockId) -> Option<Build> {
        let kinds = super::shared().actors().habitus_table();
        let (_, told) = client.told_actors();
        // Each by its own kind's box, as the server asks: a hunter is wider than a player.
        let box_of = |kind| kinds.of(kind).expect("a kind of the content");
        for _ in 0..self.targets.len() {
            let (at, look) = self.targets[self.next];
            self.next = (self.next + 1) % self.targets.len();
            if told.iter().any(|(_, actor)| occupies(box_of(actor.kind), &actor.state.position, at)) {
                continue;
            }
            let Some(aim) = client.aim(look) else { continue };
            if aim.hit == at {
                return Some(aim.breaking());
            }
            if aim.before == Some(at) {
                return aim.placing(placed);
            }
        }
        None
    }
}

/// A plot for each of `players`, `PLOT_VOXELS` at most, dealt a voxel a round from the nearest out: its own of the
/// voxels about them, none of them one of the desk's (`desk`): a builder changes the voxels of its plot and no other,
/// so no build can undo a desk edit before the desk asks for its next, which would then change nothing.
fn plots(players: &mut [ScriptedClient], desk: &[VoxelPos]) -> Vec<Plot> {
    let habitus = super::player_habitus();
    let feet: Vec<MorkPosition> = players.iter_mut().map(|player| player.player().position).collect();
    let mut near: Vec<VecDeque<(VoxelPos, [f32; 3])>> = Vec::new();
    for (player, from) in players.iter_mut().zip(&feet) {
        let [x, y, z] = from.voxel();
        let mut columns: Vec<(f32, i32, i32)> = (-PLOT_OUT_VOXELS..=PLOT_OUT_VOXELS)
            .flat_map(|dx| (-PLOT_OUT_VOXELS..=PLOT_OUT_VOXELS).map(move |dz| (x + dx, z + dz)))
            .map(|(x, z)| {
                let [across, _, along] = from.to(&MorkPosition::of_voxel_centre([x, y, z]));
                (across.hypot(along), x, z)
            })
            // Every other column, so that a hole has ground on its four sides, which a look into it ends on and no
            // actor is wide enough to drop past.
            .filter(|&(out, x, z)| out <= PLOT_OUT_M && (x + z).rem_euclid(2) == 0)
            .collect();
        columns.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        // The surface of a column is the voxel a look at its middle enters from above and ends on.
        let surface = columns.into_iter().filter_map(|(_, x, z)| {
            (y - PLOT_DEEP_VOXELS..=y + 1).rev().find_map(|y| {
                let [dx, dy, dz] = from.to(&MorkPosition::of_voxel_centre([x, y, z]));
                let look = [dx, dy + PLOT_AIM_UP_M - habitus.eye_height, dz];
                let (at, above) = (VoxelPos::new(x, y, z), VoxelPos::new(x, y + 1, z));
                let aim = player.aim(look)?;
                (aim.hit == at && aim.before == Some(above)).then_some((at, look, above))
            })
        });
        near.push(
            surface
                .filter(|&(.., above)| !feet.iter().any(|feet| occupies(&habitus, feet, above)))
                .map(|(at, look, _)| (at, look))
                .collect(),
        );
    }
    let mut claimed = HashSet::new();
    let mut plots: Vec<Plot> = players.iter().map(|_| Plot { targets: Vec::new(), next: 0 }).collect();
    for _ in 0..PLOT_VOXELS {
        for (plot, near) in plots.iter_mut().zip(&mut near) {
            while let Some((at, look)) = near.pop_front() {
                if !desk.contains(&at) && claimed.insert((at.x, at.z)) {
                    plot.targets.push((at, look));
                    break;
                }
            }
        }
    }
    plots
}

/// The players building on ground nobody has laid or dug: each takes the columns in its reach one after another, from
/// the farthest in and round again, breaking a voxel and placing on one in turn, and none it has changed before. A second build on a
/// voxel made whole changes one voxel, and the burst would measure a laid floor again.
struct Natural {
    model: super::ground::Model,
    columns: Vec<VecDeque<[i32; 2]>>,
    breaking: Vec<bool>,
    written: HashSet<VoxelPos>,
    tally: Tally,
}

/// What the builds on natural ground changed, on the model.
#[derive(Default)]
struct Tally {
    /// What each build aimed at: a voxel it breaks, or places against.
    targets: Vec<VoxelPos>,
    voxels: u64,
    /// Builds that changed more than one voxel: of the breaks, and of the placings.
    several: [u64; 2],
    made: [u64; 2],
}

impl Natural {
    fn new(players: &mut [ScriptedClient], seed: u64) -> Self {
        let habitus = super::player_habitus();
        let ground = super::ground::here(seed);
        let feet: Vec<MorkPosition> = players.iter_mut().map(|player| player.player().position).collect();
        let mut model = super::ground::Model::default();
        let columns = feet
            .iter()
            .map(|from| {
                let [x, y, z] = from.voxel();
                let around = PLOT_OUT_VOXELS + NATURAL_MODEL_VOXELS;
                model.hold(
                    &ground,
                    VoxelPos::new(x - around, y - PLOT_DEEP_VOXELS - NATURAL_MODEL_VOXELS, z - around),
                    VoxelPos::new(x + around, y + NATURAL_MODEL_VOXELS, z + around),
                );
                let mut columns: Vec<(f32, i32, i32)> = (-PLOT_OUT_VOXELS..=PLOT_OUT_VOXELS)
                    .flat_map(|dx| (-PLOT_OUT_VOXELS..=PLOT_OUT_VOXELS).map(move |dz| (x + dx, z + dz)))
                    .map(|(x, z)| {
                        let [across, _, along] = from.to(&MorkPosition::of_voxel_centre([x, y, z]));
                        (across.hypot(along), x, z)
                    })
                    .filter(|&(out, x, z)| {
                        let underfoot = |feet| occupies(&habitus, feet, VoxelPos::new(x, y, z));
                        out <= PLOT_OUT_M && !feet.iter().any(underfoot)
                    })
                    .collect();
                // The farthest first, so that nothing placed stands between a builder and a column still to come.
                columns.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
                columns.into_iter().map(|(_, x, z)| [x, z]).collect()
            })
            .collect();
        let breaking = vec![true; players.len()];
        Self { model, columns, breaking, written: HashSet::new(), tally: Tally::default() }
    }

    fn fewest_columns(&self) -> usize {
        self.columns.iter().map(VecDeque::len).min().unwrap_or(0)
    }

    /// The build player `n` makes now: a break or a placing, whichever is its turn, on the next of its columns that
    /// takes one, and the other where none does, as where hunters stand about every column it could place in.
    fn build(&mut self, n: usize, client: &mut ScriptedClient, placed: MorkBlockId) -> Option<Build> {
        let turn = self.breaking[n];
        self.build_as(n, client, turn, placed).or_else(|| self.build_as(n, client, !turn, placed))
    }

    fn build_as(
        &mut self,
        n: usize,
        client: &mut ScriptedClient,
        breaking: bool,
        placed: MorkBlockId,
    ) -> Option<Build> {
        let habitus = super::player_habitus();
        let table = super::shared().table();
        let kinds = super::shared().actors().habitus_table();
        let player = client.player();
        let from = player.position;
        let actor = ActorState {
            changing: 0,
            position: from,
            velocity: [0.0; 3],
            grounded: true,
            yaw: 0,
            pitch: 0,
            mode: MorkMovementMode::Walk,
            grab_pending: false,
            ladder: None,
        };
        let (_, told) = client.told_actors();
        let [_, y, _] = from.voxel();
        // A column comes round again once it has given a voxel: what a break left open below is another one. One whose
        // top the eyes do not reach is given up: a look for each, every tick, costs more than the tick.
        for _ in 0..self.columns[n].len() {
            let [x, z] = self.columns[n].pop_front().expect("no more than the looks so far");
            // One look a column, at what the model has on top of it: looking down a column voxel by voxel costs more
            // than a tick over all of them, and a client that is late sends no build for the ticks it lost.
            let filled = |y| self.model.voxel(VoxelPos::new(x, y, z)).is_some_and(|voxel| table.solid(voxel.block()));
            let Some(top) = (y - PLOT_DEEP_VOXELS..=y + 1).rev().find(|&y| filled(y)) else {
                self.columns[n].push_back([x, z]);
                continue;
            };
            // Both tell without the look what the judging would, and a look down a column is what costs here.
            let above = VoxelPos::new(x, top + 1, z);
            let others = told.iter().map(|(_, other)| (kinds.of(other.kind).expect("a kind"), &other.state));
            let mut actors = std::iter::once((&habitus, &actor)).chain(others);
            if self.written.contains(&VoxelPos::new(x, top, z))
                || (!breaking && actors.any(|(kind, other)| occupies(kind, &other.position, above)))
            {
                self.columns[n].push_back([x, z]);
                continue;
            }
            let [dx, dy, dz] = from.to(&MorkPosition::of_voxel_centre([x, top, z]));
            let aim = client.aim([dx, dy + PLOT_AIM_UP_M - habitus.eye_height, dz]);
            let aim = aim.filter(|aim| aim.hit.x == x && aim.hit.z == z);
            let Some(aim) = aim else { continue };
            self.columns[n].push_back([x, z]);
            if self.written.contains(&aim.hit) || aim.before.is_some_and(|at| self.written.contains(&at)) {
                continue;
            }
            let build = if breaking { Some(aim.breaking()) } else { aim.placing(placed) };
            let Some(build) = build else { continue };
            // Each by its own kind's box, as the server asks.
            let others = told.iter().map(|(_, other)| (kinds.of(other.kind).expect("a kind"), &other.state));
            let actors = std::iter::once((&habitus, &actor)).chain(others);
            let voxel = |at| self.model.voxel(at);
            let Ok(plan) = plan_faceted(&habitus, &table, build, &actor, &self.model, voxel, actors) else { continue };
            let changed = self.model.apply(&table, &plan);
            self.written.extend(plan.iter().map(|edit| edit.at));
            let way = usize::from(!breaking);
            self.tally.targets.push(aim.hit);
            self.tally.voxels += changed;
            self.tally.made[way] += 1;
            self.tally.several[way] += u64::from(changed > 1);
            self.breaking[n] = !breaking;
            return Some(build);
        }
        None
    }

    /// Reports what the builds changed, and holds the burst to being one on natural ground: at least half of them
    /// change more than one voxel, no voxel is aimed at twice, and the server changed about as many voxels as the
    /// model says, `builds` and `voxels` being what it counted.
    fn check(&self, name: &str, (builds, voxels): (u64, u64), checks: &mut Checks) {
        let Tally { targets, voxels: modelled, several, made } = &self.tally;
        let (several_all, made_all) = (several.iter().sum::<u64>(), made.iter().sum::<u64>());
        let twice = targets.len() - targets.iter().collect::<HashSet<_>>().len();
        #[allow(clippy::cast_precision_loss)] // a few hundred
        let over_builds = voxels as f64 / builds.max(1) as f64;
        report(&format!("{name}.voxels_per_build"), over_builds, "voxels");
        report(&format!("{name}.changed_voxels"), voxels, "voxels");
        report(&format!("{name}.modelled_voxels"), *modelled, "voxels");
        for (way, i) in [("breaks", 0), ("placings", 1)] {
            report(&format!("{name}.{way}"), made[i], "builds");
            report(&format!("{name}.{way}_changing_several"), several[i], "builds");
        }
        report(&format!("{name}.targets_twice"), u64::try_from(twice).expect("a count"), "targets");
        checks.check(name, several_all * 2 >= made_all, || {
            format!("{several_all} of {made_all} builds changed more than one voxel, under half")
        });
        checks.check(name, twice == 0, || format!("{twice} voxels were aimed at twice"));
        checks.check(name, voxels.abs_diff(*modelled) * 20 <= voxels, || {
            format!("the server changed {voxels} voxels and the model of its builds {modelled}: they do not agree")
        });
    }
}

/// How an edit burst's players choose what they build.
enum Builders {
    Plots(Vec<Plot>),
    Natural(Box<Natural>),
}

/// The ticks natural ground's builders build before its burst's window.
const NATURAL_WARM_TICKS: u64 = 10;

/// Reports what the players' views of the world counted over a burst since `before`, and returns the fewest changes
/// of a column's height one of them applied.
fn report_world_since(name: &str, players: &mut [ScriptedClient], before: &[MorkWorldStats]) -> u64 {
    let (mut told, mut refetched, mut chunks_refetched, mut pool_full) = (u64::MAX, 0, 0, 0);
    for (player, before) in players.iter_mut().zip(before) {
        let world = player.view().world;
        told = told.min(world.column_edits_applied - before.column_edits_applied);
        refetched += world.column_refetches - before.column_refetches;
        chunks_refetched += world.refetches - before.refetches;
        pool_full += world.edit_pool_full - before.edit_pool_full;
    }
    report(&format!("{name}.column_edits.applied.fewest"), told, "edits");
    report(&format!("{name}.column_refetches"), refetched, "columns");
    report(&format!("{name}.chunk_refetches"), chunks_refetched, "chunks");
    report(&format!("{name}.edit_pool_full"), pool_full, "edits");
    told
}

impl Builders {
    fn new(
        edits: &EditBurst<'_>,
        players: &mut [ScriptedClient],
        desk: &[VoxelPos],
        (seed, ticks): (u64, u64),
        checks: &mut Checks,
    ) -> Self {
        let name = edits.name;
        if edits.natural {
            let natural = Natural::new(players, seed);
            let (fewest, due) = (natural.fewest_columns(), usize::try_from(ticks).expect("a short burst"));
            checks.check(name, fewest * 2 >= due, || format!("a builder has {fewest} columns for {due} builds"));
            return Self::Natural(Box::new(natural));
        }
        let plots = plots(players, desk);
        let fewest = plots.iter().map(|plot| plot.targets.len()).min().unwrap_or(0);
        checks.check(name, fewest >= PLOT_FEWEST_VOXELS, || format!("a builder has {fewest} voxels to build on"));
        Self::Plots(plots)
    }

    fn build(&mut self, n: usize, client: &mut ScriptedClient, placed: MorkBlockId) -> Option<Build> {
        match self {
            Self::Plots(plots) => plots[n].build(client, placed),
            Self::Natural(natural) => natural.build(n, client, placed),
        }
    }

    /// Has natural ground's builders building before its burst's window opens. The window is short, and the builds
    /// sent last in it are answered after it: so as many of those sent before it are answered in it.
    fn warm(&mut self, server: &Server, players: &mut [ScriptedClient], placed: MorkBlockId) {
        if matches!(self, Self::Natural(_)) {
            for_ticks(server, NATURAL_WARM_TICKS, players, |n, player| {
                player.build_once_a_tick(|player, _| self.build(n, player, placed));
            });
        }
    }

    /// What is left to refill: none of natural ground, whose builds are held to their model from `whole`, before the
    /// first of them, to the last one's application.
    fn holes(
        self,
        name: &str,
        (server, players): (&Server, &mut [ScriptedClient]),
        whole: &ServerStats,
        checks: &mut Checks,
    ) -> Holes {
        match self {
            Self::Plots(plots) => Holes(plots),
            Self::Natural(natural) => {
                for_ticks(server, NATURAL_WARM_TICKS, players, |_, _| ());
                natural.check(name, builds_between(whole, &server.stats()), checks);
                Holes(Vec::new())
            }
        }
    }
}

/// The voxels an edit burst's builders broke and placed on, for `Crowd::refill` once the burst's figures are taken.
#[must_use = "the next burst finds too few voxels in a ground left dug"]
pub struct Holes(Vec<Plot>);

/// Pumps every player until each has heard the server's last tick (`ServerStats::last_tick`), or the
/// next if that was a period skipped, which no client hears. A player that waited unpumped stamps its
/// inputs late and aims from a world that has moved on, which is the test's staleness, not the
/// server's (L-IR7E26O44WORR6HL). The tick is the server's, read after the wait: a client's ring of
/// events that filled while it waited holds the ticks of when it filled.
pub fn pump_current(server: &Server, players: &mut [ScriptedClient]) {
    let last = server.stats().last_tick();
    for player in players {
        player.pump_until("the player to hear the server's tick", |view| view.last_server_tick >= last);
    }
}

/// Pumps the players, each doing `each` once a round of 2 ms, until the server has ticked `ticks`
/// more times: a span of the sim's time, which a slow host stretches and does not shorten. The peak
/// rate any one connection was sent at over the span.
pub(crate) fn for_ticks(
    server: &Server,
    ticks: u64,
    players: &mut [ScriptedClient],
    mut each: impl FnMut(usize, &mut ScriptedClient),
) -> Kbit {
    let until = server.stats().ticks + ticks;
    let (mut guard, mut peak) = (HangGuard::start(), PeakRate::start(server, PEAK_ROUNDS));
    loop {
        let now = server.stats().ticks;
        if now >= until {
            return peak.peak();
        }
        guard.saw((now, until));
        guard.check(format_args!("{ticks} ticks to go by"));
        for (n, player) in players.iter_mut().enumerate() {
            each(n, player);
        }
        peak.frame(server);
        std::thread::sleep(Duration::from_millis(2)); // wall: pace
    }
}

/// How many builds the player has been answered for, whatever the answer, and how many of them landed.
fn outcomes(player: &mut ScriptedClient) -> (u64, u64) {
    let builds = player.view().prediction.builds;
    let other = builds.outcomes_unstored + builds.outcomes_dropped + builds.outcomes_refused;
    (builds.outcomes_landed + builds.outcomes_denied.iter().sum::<u64>() + other, builds.outcomes_landed)
}

/// `outcomes` of each of `players` less those `before`: the answered, and the landed.
fn outcomes_since(players: &mut [ScriptedClient], before: &[(u64, u64)]) -> (Vec<u64>, Vec<u64>) {
    let since = players.iter_mut().zip(before).map(|(player, &(answered, landed))| {
        let (now_answered, now_landed) = outcomes(player);
        (now_answered - answered, now_landed - landed)
    });
    since.unzip()
}

/// The players a gather still waits on and what each waits on, for its give-up to say.
#[derive(Default)]
struct Missing(Vec<(usize, f32, MorkPlayer, MorkWorldStats, MorkPrediction)>);

impl Missing {
    fn note(&mut self, n: usize, dist: f32, player: &mut ScriptedClient) {
        let view = player.view();
        self.0.push((n, dist, view.player, view.world, view.prediction));
    }
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (n, dist, player, world, prediction) in &self.0 {
            write!(
                f,
                "; player {n}: {dist:.2} m away, shown at {:?}, told at {:?}, grounded {}, applied input {}, \
                 {} of {} wanted chunks held, {} refetches, {} digests differing, {} inputs pending, \
                 {} prediction stalls",
                player.position,
                player.told_position,
                player.grounded,
                player.applied_seq,
                world.chunks_resident,
                world.chunks_wanted,
                world.refetches,
                world.digests_differing,
                prediction.pending,
                prediction.counts.stalls,
            )?;
        }
        Ok(())
    }
}

/// Reports the rates the `joiners` have carried since their handshakes, which for connections that
/// have only joined and opened their views are their joins': the highest to one as `<name>.down` and
/// from one as `<name>.up`, apart from the steady figures and held to no budget.
pub fn report_join_rates(name: &str, joiners: &[Traffic]) {
    // wall: measure
    let down = joiners.iter().map(Traffic::sent_kbit_per_s).max().expect("a joiner");
    let up = joiners
        .iter()
        .map(|joiner| {
            // Bits per millisecond are kilobits per second.
            // wall: measure
            let millis = u64::try_from(joiner.age.as_millis()).unwrap_or(u64::MAX);
            (joiner.received_bytes * 8).checked_div(millis).unwrap_or(0)
        })
        .max()
        .expect("a joiner");
    // wall: measure
    report(&format!("{name}.down"), down, "kbit/s");
    // wall: measure
    report(&format!("{name}.up"), up, "kbit/s");
}

/// Raises its flag as it is dropped.
pub struct StopOnDrop<'a>(pub &'a AtomicBool);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// One edit burst (`Crowd::edit_burst`).
pub struct EditBurst<'a> {
    /// What its figures and checks are reported under.
    pub name: &'a str,
    pub burst: Burst,
    /// Whether the desk edits at its cap beside the players' builds.
    pub desk: bool,
    /// The horde standing about the players in the burst.
    pub horde: Option<&'a Horde>,
    /// Whether the players build at a floor laid for them, where every build changes one voxel.
    pub laid: bool,
    /// Whether they build on the ground as generated instead, each voxel once (`Natural`).
    pub natural: bool,
}

/// What the players heard of the `hunters` beside them over a burst, and what the sender left out of told sets.
fn report_far_actors(
    name: &str,
    hearing: &[Hearing],
    hunters: usize,
    (before, after): (&ServerStats, &ServerStats),
    checks: &mut Checks,
) {
    let lost: u64 = hearing.iter().map(|hearing| hearing.lost).sum();
    let lacking: u64 = hearing.iter().map(|hearing| hearing.lacking).sum();
    let missing: usize =
        hearing.iter().map(|hearing| hunters - hearing.held.iter().filter(|held| **held).count()).sum();
    let oldest = hearing.iter().map(|hearing| hearing.oldest).max().unwrap_or(0);
    report(&format!("{name}.actors_lost"), lost, "actors");
    report(&format!("{name}.samples_lacking"), lacking, "samples");
    report(&format!("{name}.actors_missing_at_end"), missing, "actors");
    report(&format!("{name}.oldest_word"), oldest, "ticks");
    let (shed, untold) = (after.actors_shed - before.actors_shed, after.actors_untold - before.actors_untold);
    report(&format!("{name}.actors_shed"), shed, "actors");
    let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
    report(&format!("{name}.untold"), per(untold, client_ticks), "actors");
    report(&format!("{name}.repeated"), per(after.actors_repeated - before.actors_repeated, client_ticks), "words");
    // The downlink is judged as that of a crowd told of its horde as often as without edits: a hunter a client
    // never held or loses, or one the sender leaves out, makes it cheaper than that.
    checks.check(name, (lost, lacking, missing, shed, untold) == (0, 0, 0, 0, 0), || {
        format!(
            "the clients lacked a hunter in {lacking} samples, lost hunters {lost} times and ended {missing} short of \
             them; the sender shed {shed} actors and left {untold} untold"
        )
    });
}

/// The builds of an edit burst over `ticked` ticks: `applied` in all, and by player those `sent`, those `answered`,
/// landed or not, and those `landed`. A player is due a build a tick. A downlink carries the outcomes of its own
/// player's builds and every player's edits, so both are bounded (`check_share`).
fn check_builds(
    name: &str,
    (sent, answered, landed): (&[u64], &[u64], &[u64]),
    applied: u64,
    ticked: u64,
    checks: &mut Checks,
) {
    println!("  {name} by player: sent {sent:?} answered {answered:?} landed {landed:?}");
    for (figure, by_player) in [("sent", sent), ("answered", answered), ("landed", landed)] {
        let fewest = by_player.iter().min().copied().unwrap_or(0);
        report(&format!("{name}.builds_{figure}.fewest"), fewest, "builds");
    }
    check_share(name, answered, applied, ticked, checks);
}

/// Refuses a burst over `ticked` ticks that left out more than one build in 60: of those each player is due an
/// answer to (`answered`, by player), or of those the players are due between them to change the world (`applied`).
///
/// A run that passes reads its busiest player's downlink too low by no more than this. Over 300 ticks, 10 s, it may
/// leave 5 builds a player unanswered and 40 of the crowd's unlanded, and that player is then not sent, at most:
///
/// - 5 outcomes of its own of 36 B: 9 B of one that names no other chunk (`MIN_BUILD_OUTCOME_BYTES`), as a build of
///   one chunk's, which the edits below are reckoned as too, 4 ticks running (`BUILD_OUTCOME_REPEATS`);
/// - 40 landed builds' edits of 30 B: a chunk section of 12 B with an entry of 4, a column section of 11 B with an
///   entry of 3;
/// - 5 `Edits` whole: the 40 gone from the same 5 ticks, and no desk edit in them, leave those nothing to say, and
///   each takes 15 B of header and 50 of envelope (`DATAGRAM_ENVELOPE_BYTES`) with it;
/// - 5 `Builds` whole, at the window's start, where no outcome of an earlier tick is still told: each takes 2 B of
///   header and 50 of envelope.
///
/// 180 + 1200 + 325 + 260 = 1965 B, under 1.6 kbit/s. A burst with the desk may also leave out a fiftieth of the
/// desk's 22 edits a tick (`edit_burst`), 132 of 30 B: 3960 B more, under 4.8 kbit/s in all. The measuring host makes
/// 299 or 300 of a player's 300. The build host at a load of 40 has made 284 of 301, which this refuses.
pub fn check_share(name: &str, answered: &[u64], applied: u64, ticked: u64, checks: &mut Checks) {
    let short_of = |due: u64| due - due / 60;
    checks.check(name, answered.iter().all(|&answered| answered >= short_of(ticked)), || {
        format!("builds answered by player {answered:?}: one under 59 in 60 of the {ticked} each was due")
    });
    let due = answered.len() as u64 * ticked;
    checks.check(name, applied >= short_of(due), || {
        format!("{applied} builds changed the world, under 59 in 60 of the {due} the players were due")
    });
}

/// Where an edit burst's desk edits stand.
#[derive(Clone, Copy)]
pub enum Burst {
    /// In a block about the crowd's midpoint, in a few chunks.
    Gathered,
    /// Each in a chunk column of its own, none of which the players' builds change.
    Spread,
}

impl Burst {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gathered => "edits.burst",
            Self::Spread => "edits.spread",
        }
    }
}

/// The bytes sent to every connection between two reads of the server's stats.
fn bytes_sent(before: &ServerStats, after: &ServerStats) -> u64 {
    let sent = |stats: &ServerStats| stats.connections.iter().map(|connection| connection.sent_bytes).sum::<u64>();
    sent(after).saturating_sub(sent(before))
}

/// The crowd: players at the short view distance, on the world's server.
pub struct Crowd<'a> {
    server: &'a Server,
    connection_places: usize,
    view: View,
    pub players: Vec<ScriptedClient>,
    /// The layer of the top of each column a floor was laid on (`lay_floors`); the others are as generated.
    floors: HashMap<(i32, i32), i32>,
    /// The tick from which the slots `disperse_horde` last freed may be given to other actors.
    slots_held_until: u64,
}

/// The ticks a freed actor's slot is held back before another actor may have it (the told wire's hold,
/// D-PLHL4VJV6T22U665).
fn hold_ticks() -> u64 {
    let told = super::server_content().world.told;
    u64::from(told.expiry_ticks(TICK_HZ).expect("the content's trace holds at the world's tick rate"))
}

impl<'a> Crowd<'a> {
    pub fn start(server: &'a Server, players: usize) -> Self {
        Self::start_at(server, players, crowd_view())
    }

    /// A crowd at the client's own view distance, as the viewer is: what the server sends the
    /// players it is sized for, none of them at the crowd's reduced view.
    pub fn start_full_view(server: &'a Server, players: usize) -> Self {
        Self::start_at(server, players, super::client_view_distance())
    }

    fn start_at(server: &'a Server, players: usize, view: View) -> Self {
        Self {
            server,
            connection_places: server.free_connection_places(),
            view,
            players: (0..players).map(|_| ScriptedClient::start(None)).collect(),
            floors: HashMap::new(),
            slots_held_until: 0,
        }
    }

    /// The players join at once as strangers, who are asked about the server's key, all leave, and
    /// join again as players the server knows, who come back to their characters. A stranger's
    /// question costs the server no session.
    pub fn join(&mut self, checks: &mut Checks) {
        let sessions = self.server.stats().sessions_started;
        let strangers = join_together(self.server, &mut self.players);
        self.leave();
        let known = join_together(self.server, &mut self.players);
        for (who, joined) in [("strangers", strangers), ("known", known)] {
            joined.welcomed.report(&format!("join.{who}.welcomed.slowest"));
            joined.stepping.report(&format!("join.{who}.stepping.slowest"));
        }
        let (started, players) = (self.server.stats().sessions_started - sessions, self.players.len() as u64);
        checks.check("join", started == 2 * players, || {
            format!("{started} sessions started for {players} players joining twice")
        });
    }

    /// Every player opens the crowd's view at once, each asking for more chunks and columns than the
    /// answers it may have in flight.
    pub fn open(&mut self) {
        self.open_unreported().report("open.drawn");
    }

    /// The players join at once as players the server has not met, and open the crowd's view: a
    /// crowd to stand and hunt with, whose joins and opening are no measurement. `group` names the
    /// phases of the join, with the session's beginning, and of the opening.
    pub fn seat(&mut self, group: &str) {
        phase(&format!("{group}.join"), Kind::SetUp, || {
            join_together(self.server, &mut self.players);
            self.begin_worlds();
        });
        phase(&format!("{group}.open"), Kind::SetUp, || self.open_begun());
    }

    fn open_unreported(&mut self) -> Wall {
        self.begin_worlds();
        self.open_begun()
    }

    fn begin_worlds(&mut self) {
        let (spec, ..) = self.view;
        for player in &mut self.players {
            player.begin_world(&spec);
        }
    }

    fn open_begun(&mut self) -> Wall {
        let (_, start, view_distance) = self.view;
        open_together(&mut self.players, start, view_distance)
    }

    /// `joining` joins among the players, who stand idle with their views drawn, and opens `view`:
    /// its join up to every chunk held and its meshing tail (`join_and_open`). The answers a tick
    /// may start are shared among the clients that want them, not among those that have a seat
    /// (D-GMUQHCL2EVCVVUDV), so it opens as a lone client would.
    pub fn join_among(&mut self, joining: &mut ScriptedClient, view: View) -> Opened {
        join_and_open(self.server.local_addr(), joining, &mut self.players, view)
    }

    /// The last player leaves, and a new one joins among the others and opens the crowd's view.
    pub fn join_last_among_the_others(&mut self) {
        self.remove_last_player();
        let mut joining = ScriptedClient::start(None);
        let opened = self.join_among(&mut joining, self.view);
        opened.join.wall().report("join_among.held");
        opened.meshing_tail.report("join_among.meshing_tail");
        self.players.push(joining);
    }

    /// Pumps every player once, each standing still: a frame of an idle crowd.
    pub fn frame(&mut self) {
        for player in &mut self.players {
            player.walk_once_a_tick(MoveInput::default());
            player.view();
        }
    }

    // Once a departing client reaches `Closed` its connection permit is already returned; wait for
    // the sim to finish releasing its seat too (and confirm both counts match).
    fn wait_for_departures(&self, remaining: usize) {
        let expected = (remaining as u64, self.connection_places - remaining);
        wait_for(
            "departing players' seats and connection places to be free",
            || (self.server.stats().seats_taken, self.server.free_connection_places()),
            |&counts| counts == expected,
        );
    }

    /// Removes the last player from the crowd and waits until another can join.
    pub fn remove_last_player(&mut self) {
        let mut last = self.players.pop().expect("a crowd");
        last.disconnect();
        last.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
        drop(last);
        self.wait_for_departures(self.players.len());
    }

    /// Empties every player's hand (slot `kit_slots - 1`, the test kit's empty slot) and waits for
    /// the server to apply each change.
    pub fn empty_hands(&mut self) {
        let empty = super::shared().items().kit_slots - 1;
        assert_eq!(super::shared().items().spawn_kit().items()[usize::from(empty)], 0, "last kit slot is empty");
        self.choose_hands(empty);
    }

    /// Restores every player's spawn-kit first hand (slot 0) and waits for the server to apply it.
    pub fn restore_hands(&mut self) {
        self.choose_hands(0);
    }

    fn choose_hands(&mut self, slot: u8) {
        let seqs: Vec<u32> = self.players.iter_mut().map(|player| player.choose_hand(slot)).collect();
        for (player, seq) in self.players.iter_mut().zip(seqs) {
            player.pump_until("the hand to be applied", |view| view.player.applied_seq >= seq);
        }
    }

    /// Waits for the server to hold the ground around every player, and for every player to hear
    /// the server's last tick: a window opened now starts with the crowd settled.
    pub fn settle(&mut self) {
        wait_for("the ground around every player to be held", || self.server.stats().residency_settled, |&held| held);
        pump_current(self.server, &mut self.players);
    }

    /// Who each player is and how many inputs it has sent.
    fn inputs_sent(&self) -> Vec<(Fingerprint, u64)> {
        self.players.iter().map(|player| (player.identity(), player.inputs_sent())).collect()
    }

    /// Reports `<name>.up` over the window between the two readings of the server's `stats`, `sent`
    /// being each player's inputs as the first was taken, and the second taken just before this.
    fn report_uplink_since(
        &self,
        name: &str,
        stats: (&ServerStats, &ServerStats),
        sent: &[(Fingerprint, u64)],
        checks: &mut Checks,
    ) {
        let (before, after) = stats;
        let sent: Vec<(Fingerprint, u64)> =
            self.inputs_sent().iter().zip(sent).map(|(&(of, now), &(_, then))| (of, now - then)).collect();
        report_uplink(name, before, after, &sent, checks);
    }

    /// The players stand where they are for `ticks`, gathered in one another's view: what a player is
    /// sent while the others stand, beside what it is sent while they build.
    pub fn stand(&mut self, ticks: u64, checks: &mut Checks) {
        self.stand_named(ticks, "stand", checks);
    }

    /// Like `stand`, reporting its busiest-connection rates under `<name>.busiest` and `<name>.up`.
    pub fn stand_named(&mut self, ticks: u64, name: &str, checks: &mut Checks) {
        let (before, took, sent) = (self.server.stats(), Stopwatch::start(), self.inputs_sent());
        for_ticks(self.server, ticks, &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::default());
        });
        let (after, over) = (self.server.stats(), took.wall());
        busiest(&before.connections, &after.connections, over).report(&format!("{name}.busiest"));
        self.report_uplink_since(name, (&before, &after), &sent, checks);
    }

    /// Walks every player to within `GATHER_RADIUS_M` of the crowd's `midpoint` and waits for
    /// residency to settle with everyone standing still, so that a mob with a sight range shorter
    /// than the crowd's spread has all of them in view. It is for a crowd near its spawn, on ground
    /// held: a crowd that has walked far (`walk`) may be stopped by terrain on the way back.
    pub fn gather(&mut self) {
        let centre = &self.midpoint();
        wait_for("the ground around every player to be held", || self.server.stats().residency_settled, |&held| held);
        pump_current(self.server, &mut self.players);
        let mut guard = HangGuard::start();
        let mut missing = Missing::default();
        loop {
            let mut arrived = 0_usize;
            missing.0.clear();
            for (n, player) in self.players.iter_mut().enumerate() {
                let [dx, _, dz] = player.player().position.to(centre);
                let dist = dx.hypot(dz);
                if dist > GATHER_RADIUS_M {
                    missing.note(n, dist, player);
                }
                if dist <= GATHER_RADIUS_M {
                    arrived += 1;
                    player.walk_once_a_tick(MoveInput::default());
                } else {
                    let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let yaw = (heading / std::f32::consts::TAU * 65536.0) as u32 as u16;
                    #[allow(clippy::cast_possible_truncation)]
                    let forward = (dist * 64.0).min(127.0) as i8;
                    player.walk_once_a_tick(MoveInput {
                        forward,
                        strafe: 0,
                        yaw,
                        pitch: 0,
                        jump: true,
                        descend: false,
                        ..MoveInput::neutral()
                    });
                }
            }
            if arrived == self.players.len() {
                wait_for(
                    "the ground around every player to be held",
                    || self.server.stats().residency_settled,
                    |&held| held,
                );
                for_ticks(self.server, 3, &mut self.players, |_, player| {
                    player.walk_once_a_tick(MoveInput::default());
                });
                pump_current(self.server, &mut self.players);
                // The neutral ticks let the crowd come to rest: it counts only as gathered if it did so
                // within the radius and standing, else it walks on.
                arrived = 0;
                for (n, player) in self.players.iter_mut().enumerate() {
                    let at = player.player();
                    let [dx, _, dz] = at.position.to(centre);
                    let dist = dx.hypot(dz);
                    if dist <= GATHER_RADIUS_M && at.grounded == 1 {
                        arrived += 1;
                    } else {
                        missing.note(n, dist, player);
                    }
                }
                if arrived == self.players.len() {
                    break;
                }
            }
            guard.saw((arrived as u64, self.players.len() as u64));
            guard.check(format_args!("the crowd to gather within reach of its midpoint, standing{missing}"));
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// Lays one level floor under the gathered crowd, a layer under its lowest player, out past a build's reach: the
    /// players stand, and dig, on ground that is the same for each of them.
    pub fn level_gathered(&mut self) {
        let [x, _, z] = self.midpoint().voxel();
        let feet = self.players.iter_mut().map(|player| player.player().position.voxel()[1]).min().expect("players");
        self.lay_floors(&[[x, feet - 1, z]], super::level_deep);
    }

    /// `level_gathered` where earlier phases have dug and built about the crowd.
    pub fn level_gathered_dug(&mut self) {
        let [x, _, z] = self.midpoint().voxel();
        let feet = self.players.iter_mut().map(|player| player.player().position.voxel()[1]).min().expect("players");
        self.lay_floors(&[[x, feet - 1, z]], super::level_dug);
    }

    /// Lays each player, standing apart from the others, a level floor of its own under where it stands.
    pub fn level_apart(&mut self) {
        let under: Vec<[i32; 3]> = self
            .players
            .iter_mut()
            .map(|player| {
                let [x, y, z] = player.player().position.voxel();
                [x, y - 1, z]
            })
            .collect();
        self.lay_floors(&under, super::level_deep);
    }

    /// Lays a floor of rock about each of `centres`, its top at the centre's layer, out to a build's reach and
    /// cleared above, each column that two floors would take going to the nearer centre, and leaves the players
    /// standing on it.
    fn lay_floors(&mut self, centres: &[[i32; 3]], lay: LayFloor) {
        let reach = BUILD_REACH_VOXELS;
        let mut nearest: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
        for &[x, floor, z] in centres {
            for (dx, dz) in (-reach..=reach).flat_map(|dx| (-reach..=reach).map(move |dz| (dx, dz))) {
                let taken = nearest.entry((x + dx, z + dz)).or_insert((i32::MAX, floor));
                if dx * dx + dz * dz < taken.0 {
                    *taken = (dx * dx + dz * dz, floor);
                }
            }
        }
        self.floors.extend(nearest.into_iter().map(|(column, (_, floor))| (column, floor)));
        for (floor, columns) in self.floor_layers() {
            lay(self.server, &columns, floor, FLOOR_DEEP_VOXELS, FLOOR_HEADROOM_VOXELS);
        }
        // Long enough for a player whose ground was cleared to have left the layer it stood on.
        for_ticks(self.server, u64::from(TICK_HZ), &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::default());
        });
        self.stand_down();
        self.settle();
    }

    /// The columns of each layer a floor was laid at, lowest first.
    fn floor_layers(&self) -> BTreeMap<i32, Vec<(i32, i32)>> {
        let mut layers: BTreeMap<i32, Vec<(i32, i32)>> = BTreeMap::new();
        for (&column, &floor) in &self.floors {
            layers.entry(floor).or_default().push(column);
        }
        for columns in layers.values_mut() {
            columns.sort_unstable();
        }
        layers
    }

    /// Makes the floors of `lay_floors` whole again: players who build for a burst dig out what one spot has in
    /// reach, and the next burst's would meet nothing.
    pub fn relay_floors(&mut self) {
        // Up out of what they dug first, or the rock would close about them.
        self.lift_over_floors();
        for (floor, columns) in self.floor_layers() {
            super::relevel(self.server, &columns, floor, FLOOR_DEEP_VOXELS, FLOOR_RELAID_AIR_VOXELS);
        }
        self.stand_down();
        self.settle();
    }

    /// Flies every player straight up until its feet are over its floor, and leaves it hovering there.
    fn lift_over_floors(&mut self) {
        let floors = &self.floors;
        let seed = self.server.terrain_seed();
        for player in &mut self.players {
            player.choose_mode(MorkMovementMode::Fly);
        }
        let mut guard = HangGuard::start();
        loop {
            let mut under = 0_usize;
            for player in &mut self.players {
                let [x, y, z] = player.player().position.voxel();
                let low = y <= ground_top_with(floors, seed, x, z) + 1;
                under += usize::from(low);
                player.walk_once_a_tick(MoveInput { jump: low, ..MoveInput::neutral() });
            }
            if under == 0 {
                break;
            }
            guard.saw((under as u64, self.players.len() as u64));
            guard.check("the players to rise over their floors");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        // The server has each one's last input as neutral before the floor is laid under it.
        for_ticks(self.server, 3, &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::neutral());
        });
    }

    /// Lets every player down to stand, and waits until all do.
    fn stand_down(&mut self) {
        for player in &mut self.players {
            player.choose_mode(MorkMovementMode::Walk);
        }
        let mut guard = HangGuard::start();
        loop {
            let mut standing = 0_usize;
            for player in &mut self.players {
                standing += usize::from(player.player().grounded != 0);
                player.walk_once_a_tick(MoveInput::default());
            }
            if standing == self.players.len() {
                break;
            }
            guard.saw((standing as u64, self.players.len() as u64));
            guard.check("the players to come to rest on their floors");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// The layer of the top of column (`x`, `z`), before anything digs it: a floor's where one was laid, and the
    /// generated world's elsewhere.
    fn ground_top(&self, x: i32, z: i32) -> i32 {
        ground_top_with(&self.floors, self.server.terrain_seed(), x, z)
    }

    /// Flies the players to a ring `SCATTERED_RING_M` about the crowd's midpoint, evenly round it, so that each
    /// stands farther from the next than a chunk is wide and builds in a chunk of its own, and lets them down to
    /// stand there. They fly because the terrain stops a walker on the way.
    pub fn scatter(&mut self) {
        let centre = self.midpoint();
        #[allow(clippy::cast_precision_loss)] // a few players
        let of = self.players.len() as f32;
        #[allow(clippy::cast_precision_loss)] // a few players
        let targets: Vec<MorkPosition> = (0..self.players.len())
            .map(|n| {
                let (sin, cos) = (std::f32::consts::TAU * n as f32 / of).sin_cos();
                centre.moved([sin * SCATTERED_RING_M, SCATTER_OVER_M, cos * SCATTERED_RING_M]).expect("in the world")
            })
            .collect();
        self.fly_to(&targets, 32, false);
    }

    /// Flies each player to over its target and lets it down to stand there, the ground about them all held. It
    /// flies forward at `cruise`, slowing over the last metres; with `follow`, its client looks from where it is as
    /// it goes, as a flight past what it holds needs.
    fn fly_to(&mut self, targets: &[MorkPosition], cruise: i8, follow: bool) {
        let (_, _, view_distance) = self.view;
        for player in &mut self.players {
            player.choose_mode(MorkMovementMode::Fly);
        }
        let mut looked: Vec<[i32; 3]> = vec![[i32::MAX; 3]; self.players.len()];
        let guard = HangGuard::start();
        loop {
            let mut away = 0_usize;
            for ((player, target), looked) in self.players.iter_mut().zip(targets).zip(&mut looked) {
                let chunk = player.player().position.chunk;
                if follow && chunk != *looked {
                    *looked = chunk;
                    player.look_from(ChunkPos::new(chunk[0], chunk[1], chunk[2]), view_distance);
                }
                let [dx, dy, dz] = player.player().position.to(target);
                let level = dx.hypot(dz);
                let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let yaw = (heading / std::f32::consts::TAU * 65536.0) as u32 as u16;
                // Up before across, so that no hill is in the way.
                let pace = if level > FLY_SLOW_WITHIN_M { cruise } else { cruise.min(32) };
                let forward = if dy <= GATHER_RADIUS_M && level > GATHER_RADIUS_M { pace } else { 0 };
                away += usize::from(level > GATHER_RADIUS_M);
                player.walk_once_a_tick(MoveInput { forward, yaw, jump: dy > GATHER_RADIUS_M, ..MoveInput::neutral() });
            }
            if away == 0 {
                break;
            }
            guard.check(format_args!("the crowd to fly to its ring: {away} of its players are away from it"));
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        for player in &mut self.players {
            player.choose_mode(MorkMovementMode::Walk);
        }
        let guard = HangGuard::start();
        loop {
            let mut falling = 0_usize;
            for player in &mut self.players {
                falling += usize::from(player.player().grounded == 0);
                player.walk_once_a_tick(MoveInput::default());
            }
            let settled = self.server.stats().residency_settled;
            if falling == 0 && settled {
                break;
            }
            guard.check(format_args!("the crowd to stand on its ring: {falling} falling, settled: {settled}"));
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// The midpoint of the extent the players stand over, at the first player's height: where the
    /// crowd stands as a whole, to gather at later (`gather`) or to place a mob by.
    pub fn midpoint(&mut self) -> MorkPosition {
        let voxels: Vec<[i32; 3]> = self.players.iter_mut().map(|p| p.player().position.voxel()).collect();
        let middle = |axis: usize| {
            i32::midpoint(
                voxels.iter().map(|v| v[axis]).min().expect("players"),
                voxels.iter().map(|v| v[axis]).max().expect("players"),
            )
        };
        MorkPosition::of_voxel_centre([middle(0), voxels[0][1], middle(2)])
    }

    /// Each seated player's `(id, incarnation)` as the server tells it.
    fn player_identities(&mut self) -> [(u16, u8); CROWD] {
        assert_eq!(self.players.len(), CROWD, "sites expect a full crowd of {CROWD} players");
        std::array::from_fn(|n| {
            let player = &mut self.players[n];
            let id = u16::try_from(player.view().player_actor).expect("player actor id fits u16");
            let incarnation = wait_for("the player to hear its own actor", || player.told_actor(id), Option::is_some)
                .expect("own actor")
                .1
                .incarnation;
            (id, incarnation)
        })
    }

    /// L512's layout (`SITE_CENTRES`): the players fly out to their sites, two to each, and at each site
    /// `SITE_HUNTERS` hunters are spawned through the desk at the centres of a `SITE_COLUMNS` by `SITE_ROWS` grid
    /// over the `SITE_SIDE_M` metres square about its centre, each facing the centre. A hunter the desk finds no
    /// place for is tried a metre further along its cell. The players pace about their sites from then on.
    pub fn raise_sites(&mut self) -> Sites {
        let midpoint = self.midpoint();
        let centres = SITE_CENTRES.map(|[x, z]| midpoint.moved([x, 0.0, z]).expect("in the world"));
        let places: Vec<MorkPosition> = (0..self.players.len()).map(|n| centres[n / 2 % centres.len()]).collect();
        self.fly_to_sites("l512.fly", &places);
        let players = self.player_identities();
        let count = SITE_CENTRES.len() * SITE_HUNTERS;
        let mut horde = Horde {
            hunters: Vec::with_capacity(count),
            placed: Vec::with_capacity(count),
            margin: 0.0,
            layout: Layout::Stood,
            centre: midpoint,
            pace: Pace::new(self.players.len(), false),
            held_retries: 0,
        };
        // Keeps where the server placed each hunter, which the placement's check reads.
        phase("l512.spawn", Kind::Measuring, || self.spawn_sites(&mut horde, centres));
        Sites { horde, centres, players }
    }

    /// The players flown to their sites' `places` and settled there, as the leaf `name`.
    fn fly_to_sites(&mut self, name: &str, places: &[MorkPosition]) {
        phase(name, Kind::SetUp, || {
            self.fly_through_to(places);
            self.settle();
        });
    }

    /// `raise_sites`' grid of hunters about each of `centres`.
    #[allow(clippy::cast_precision_loss)] // a few cells and sites
    fn spawn_sites(&mut self, horde: &mut Horde, centres: [MorkPosition; 4]) {
        let cell = [SITE_SIDE_M / SITE_COLUMNS as f32, SITE_SIDE_M / SITE_ROWS as f32];
        for centre in centres {
            for n in 0..SITE_HUNTERS {
                let at = |share: usize, side: f32| (share as f32 + 0.5) * side - SITE_SIDE_M / 2.0;
                let [dx, dz] = [at(n % SITE_COLUMNS, cell[0]), at(n / SITE_COLUMNS, cell[1])];
                let fits = SITE_PLACE_OFFSETS.iter().any(|&off| self.place_at(horde, &centre, [dx + off, dz]));
                assert!(fits, "no place for a hunter {dx} m and {dz} m from a site's centre");
            }
        }
    }

    /// Checks L512's placement once raised, before warm-up: the server has room for exactly 528 actors
    /// (`4 * SITE_HUNTERS + CROWD + HORDE_HEADROOM`), and every site's 126 hunters (at the positions the server
    /// placed them at) and two players stand within `SITE_SIDE_M / 2` (48 m) of its centre on each horizontal axis.
    pub fn check_sites_placement(&mut self, sites: &Sites, name: &str, checks: &mut Checks) {
        let expected_hunters = SITE_CENTRES.len() * SITE_HUNTERS;
        let expected_room = u32::try_from(expected_hunters + CROWD + HORDE_HEADROOM).expect("a few actors");
        let room = self.players[0].view().announcement.actors;
        report(&format!("{name}.actors.room"), room, "actors");
        checks.check(name, room == expected_room, || {
            format!("server has room for {room} actors, expected {expected_room}")
        });
        checks.check(
            name,
            self.players.len() == CROWD
                && sites.horde.hunters.len() == expected_hunters
                && sites.horde.placed.len() == expected_hunters,
            || {
                format!(
                    "expected {CROWD} players and {expected_hunters} hunters, got {} players and {} hunters ({} placed)",
                    self.players.len(),
                    sites.horde.hunters.len(),
                    sites.horde.placed.len(),
                )
            },
        );
        let bound = SITE_SIDE_M / 2.0;
        let (mut farthest_player, mut players_out, mut worst_player) = (0.0_f32, 0_usize, (0, 0, 0.0, 0.0));
        let (mut farthest_hunter, mut hunters_out, mut worst_hunter) = (0.0_f32, 0_usize, (0, 0, 0.0, 0.0));
        for (site, centre) in sites.centres.iter().enumerate() {
            for offset in 0..2 {
                let n = site * 2 + offset;
                let [dx, _, dz] = centre.to(&self.players[n].player().position);
                let far = dx.abs().max(dz.abs());
                if far > farthest_player {
                    farthest_player = far;
                    worst_player = (site, n, dx, dz);
                }
                if far > bound {
                    players_out += 1;
                }
            }
            let start = site * SITE_HUNTERS;
            for (idx, pos) in sites.horde.placed[start..start + SITE_HUNTERS].iter().enumerate() {
                let [dx, _, dz] = centre.to(pos);
                let far = dx.abs().max(dz.abs());
                if far > farthest_hunter {
                    farthest_hunter = far;
                    worst_hunter = (site, idx, dx, dz);
                }
                if far > bound {
                    hunters_out += 1;
                }
            }
        }
        report(&format!("{name}.placed.farthest_player"), f64::from(farthest_player), "m");
        report(&format!("{name}.placed.farthest_hunter"), f64::from(farthest_hunter), "m");
        checks.check(name, players_out == 0, || {
            let (site, n, dx, dz) = worst_player;
            format!(
                "{players_out} players placed past {bound:.1} m of their site's centre (farthest: player {n} at site \
                 {site}, dx={dx:+.2} m, dz={dz:+.2} m)"
            )
        });
        checks.check(name, hunters_out == 0, || {
            let (site, idx, dx, dz) = worst_hunter;
            format!(
                "{hunters_out} hunters placed past {bound:.1} m of their site's centre (farthest: hunter {idx} at site \
                 {site}, dx={dx:+.2} m, dz={dz:+.2} m)"
            )
        });
    }

    /// Despawns all hunters of `sites` in batches through the desk and waits past the told wire's expiry horizon
    /// so every freed slot is free again before another phase raises hunters on the same server.
    pub fn disperse_sites(&mut self, mut sites: Sites) {
        let server = self.server;
        let per_tick = super::desk_requests_per_tick().max(1) as usize;
        let hunters: Vec<ActorHandle> = std::mem::take(&mut sites.horde.hunters);
        for batch in hunters.chunks(per_tick) {
            for player in &mut self.players {
                player.walk_once_a_tick(MoveInput::default());
            }
            for outcome in super::read_together(batch, |&handle| server.despawn_mob(handle)) {
                outcome.expect("site hunter despawns");
            }
        }
        for_ticks(server, hold_ticks() + 2, &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::default());
        });
        pump_current(server, &mut self.players);
    }

    /// L512's close-groups stress (`l512.close`): flies the players back to `centres` and spawns `SITE_HUNTERS`
    /// hunters about each site's two players within the sim's reach (3 to 11 m, stepped for `REACH_TICKS` with no
    /// unwanted or waited ticks), in batches of `CLOSE_BATCH` so raising 504 close hunters takes ~20 s rather than
    /// over a minute.
    ///
    /// The players stand still (`MoveInput::default()`) for the whole raise because a jumping pace drifts downhill
    /// (see `Pace`) and raising four sites in turn is long. `horde.pace` stays moving (`still = false`) so
    /// `wanted_from_players_pace` still checks the pacing legs and `hold_sites` paces all eight players through
    /// warm-up and the measured phase.
    pub fn raise_sites_close(&mut self, centres: [MorkPosition; 4]) -> Sites {
        let places: Vec<MorkPosition> = (0..self.players.len()).map(|n| centres[n / 2 % centres.len()]).collect();
        self.fly_to_sites("l512.close.fly", &places);
        let players = self.player_identities();
        let count = SITE_CENTRES.len() * SITE_HUNTERS;
        let mut horde = Horde {
            hunters: Vec::with_capacity(count),
            placed: Vec::with_capacity(count),
            margin: 0.0,
            layout: Layout::Concentrated,
            centre: centres[0],
            pace: Pace::new(self.players.len(), false),
            held_retries: 0,
        };
        phase("l512.close.spawn", Kind::Measuring, || self.spawn_close_groups(&mut horde, centres));
        Sites { horde, centres, players }
    }

    /// `raise_sites_close`'s hunters within the sim's reach of each site's two players.
    #[allow(clippy::cast_possible_truncation)] // metres to voxels
    fn spawn_close_groups(&mut self, horde: &mut Horde, centres: [MorkPosition; 4]) {
        let held_ticks = hold_ticks();
        let voxel = |metres: f32| (metres / VOXEL_METRES).round() as i32;
        let total_places = SITE_HUNTERS * HORDE_PLACES_PER_HUNTER;
        let server = self.server;
        for (site, centre) in centres.iter().enumerate() {
            let [cx, _, cz] = centre.voxel();
            let mut site_kept = 0_usize;
            let mut place_idx = 0_usize;
            let site_players = site * 2..site * 2 + 2;
            while site_kept < SITE_HUNTERS {
                let want = (SITE_HUNTERS - site_kept).min(CLOSE_BATCH);
                let mut trial: Vec<(ActorHandle, MorkPosition)> = Vec::with_capacity(want);
                while trial.len() < want && place_idx < total_places {
                    let place = place_idx * HORDE_STRIDE % total_places;
                    place_idx += 1;
                    let [dx, dz] = horde_place(place, total_places);
                    let heading = (-dx).atan2(-dz).to_degrees().rem_euclid(360.0);
                    let spawned = spawn_through_the_hold(
                        held_ticks,
                        &mut horde.held_retries,
                        || server.spawn_mob(super::straight_kind(), cx + voxel(dx), cz + voxel(dz), heading),
                        || {
                            for player in &mut self.players {
                                player.walk_once_a_tick(MoveInput::default());
                            }
                        },
                    );
                    let spawned = match spawned {
                        Ok(spawned) => spawned,
                        Err(SpawnMobError::NoPlace(_)) => continue,
                        Err(refused) => panic!("a close-group hunter was refused: {refused:?}"),
                    };
                    if self.beside_players(site_players.clone(), &spawned.position)
                        && self.wanted_from_players_pace(site_players.clone(), &horde.pace, &spawned.position)
                    {
                        trial.push((spawned.handle, spawned.position));
                    } else {
                        // Despawn immediately so unfit candidates enter the expiry hold (`Held`) rather than
                        // accumulating live slots into `NoRoom`.
                        server.despawn_mob(spawned.handle).expect("an unfit close-group hunter despawns");
                    }
                }
                let mut unfit: Vec<ActorHandle> = Vec::new();
                if !trial.is_empty() {
                    let until = server.stats().ticks + REACH_TICKS;
                    while server.stats().ticks < until {
                        for player in &mut self.players {
                            player.walk_once_a_tick(MoveInput::default());
                        }
                        std::thread::sleep(Duration::from_millis(1)); // wall: pace
                    }
                    let idles: Vec<_> = super::read_together(&trial, |&(handle, _)| server.mob_idle(handle))
                        .into_iter()
                        .map(|idle| idle.expect("the close-group hunter just spawned"))
                        .collect();
                    for ((handle, pos), idle) in trial.into_iter().zip(idles) {
                        if (idle.unwanted_ticks, idle.waited_ticks) == (0, 0) {
                            horde.hunters.push(handle);
                            horde.placed.push(pos);
                            site_kept += 1;
                        } else {
                            unfit.push(handle);
                        }
                    }
                }
                if !unfit.is_empty() {
                    for outcome in super::read_together(&unfit, |&handle| server.despawn_mob(handle)) {
                        outcome.expect("an unfit close-group hunter despawns");
                    }
                }
                assert!(
                    site_kept == SITE_HUNTERS || place_idx < total_places,
                    "site {site} placed only {site_kept} of {SITE_HUNTERS} close hunters within the sim's reach"
                );
            }
            println!("l512.close.raise: site {site} placed {site_kept} of {SITE_HUNTERS} in {place_idx} places");
        }
    }

    /// Takes each player to its own of `places`, horizontally, over whatever ground lies between: up through
    /// the world in fly-through, across to the place, and down onto its ground as a walker.
    fn fly_through_to(&mut self, places: &[MorkPosition]) {
        let tops: Vec<f32> = self
            .players
            .iter_mut()
            .zip(places)
            .map(|(player, place)| {
                player.choose_mode(MorkMovementMode::FlyThrough);
                place.to(&player.player().position)[1] + SITE_RISE_M
            })
            .collect();
        let mut guard = HangGuard::start();
        loop {
            let (mut there, mut left) = (0_usize, 0.0_f32);
            for ((player, place), top) in self.players.iter_mut().zip(places).zip(&tops) {
                let at = player.player();
                let [dx, _, dz] = at.position.to(place);
                let dist = dx.hypot(dz);
                let climb = top - place.to(&at.position)[1];
                left += dist + climb.max(0.0);
                there += usize::from(dist <= GATHER_RADIUS_M && climb <= 0.0);
                let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let yaw = (heading / std::f32::consts::TAU * 65536.0) as u32 as u16;
                #[allow(clippy::cast_possible_truncation)]
                let forward = if dist <= GATHER_RADIUS_M { 0 } else { (dist * 16.0).min(127.0) as i8 };
                let input = MoveInput { forward, yaw, jump: climb > 0.0, ..MoveInput::neutral() };
                player.walk_once_a_tick(input);
            }
            if there == self.players.len() {
                break;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            guard.saw((there as u64, left as u64));
            guard.check("the players to fly to their sites");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
        for player in &mut self.players {
            player.choose_mode(MorkMovementMode::Walk);
        }
        let mut guard = HangGuard::start();
        loop {
            let mut landed = 0_usize;
            for player in &mut self.players {
                player.walk_once_a_tick(MoveInput::default());
                landed += usize::from(player.player().grounded == 1);
            }
            if landed == self.players.len() {
                break;
            }
            guard.saw((landed as u64, self.players.len() as u64));
            guard.check("the players to land at their sites");
            std::thread::sleep(Duration::from_millis(2)); // wall: pace
        }
    }

    /// Spawns one hunter of `horde` `[dx, dz]` metres from `centre`, facing it; whether the desk found it a place.
    #[allow(clippy::cast_possible_truncation)] // metres to voxels
    fn place_at(&mut self, horde: &mut Horde, centre: &MorkPosition, [dx, dz]: [f32; 2]) -> bool {
        let [x, _, z] = centre.voxel();
        let heading = (-dx).atan2(-dz).to_degrees().rem_euclid(360.0);
        let voxel = |metres: f32| (metres / VOXEL_METRES).round() as i32;
        let held_ticks = hold_ticks();
        let (server, players, pace) = (self.server, &mut self.players, &mut horde.pace);
        let spawned = spawn_through_the_hold(
            held_ticks,
            &mut horde.held_retries,
            || server.spawn_mob(super::straight_kind(), x + voxel(dx), z + voxel(dz), heading),
            || pace.frame(players),
        );
        match spawned {
            Ok(spawned) => {
                horde.hunters.push(spawned.handle);
                horde.placed.push(spawned.position);
                true
            }
            Err(SpawnMobError::NoPlace(_)) => false,
            Err(refused) => panic!("a hunter was refused: {refused:?}"),
        }
    }

    /// The players pace at their sites for `ticks`, and the reduced tier's and the interest's figures over them are
    /// reported under `name`, with what each player is told at the end and how far from its site, on the farther
    /// horizontal axis, the farthest of those stands.
    ///
    /// The 48 m horizontal bound is on placement (`check_sites_placement`), not on the hold: the mobs hunt and stroll
    /// as they will (`spread-start`), and one started at 44.6 m strolls 6 m past it. What the bound is for — that each
    /// site is whole in its players' interest and out of every other's — is what this hold checks: on the client side,
    /// exact actor `(id, incarnation)` equality on every newer actors tick heard and longest silence within
    /// `world.told.expiry_ticks`; on the server side, exact `INTEREST_ACTORS` in interest for every client tick
    /// counted (catching absences shorter than the expiry horizon). Also held to: reduced mobs took turns and walked, and
    /// a measured run stepped `SITES_SHARE_LEAST` of the mob-ticks in full; promotions made and held back are reported.
    pub fn hold_sites(&mut self, sites: &mut Sites, ticks: u64, name: &str, checks: &mut Checks) {
        let server = self.server;
        let expected: [Vec<(u16, u8)>; 4] = std::array::from_fn(|site| {
            let mut actors: Vec<(u16, u8)> = sites.horde.hunters[site * SITE_HUNTERS..(site + 1) * SITE_HUNTERS]
                .iter()
                .map(|hunter| (hunter.id, hunter.incarnation()))
                .chain(sites.players[site * 2..site * 2 + 2].iter().copied())
                .collect();
            actors.sort_unstable();
            actors.dedup();
            assert_eq!(actors.len(), INTEREST_ACTORS, "site {site} has {INTEREST_ACTORS} distinct actors");
            actors
        });
        let expiry_ticks = u64::from(
            super::server_content()
                .world
                .told
                .expiry_ticks(TICK_HZ)
                .expect("the content's trace holds at the world's tick rate"),
        );
        let before = server.stats();
        let mut hearing: Vec<SiteHearing> = self
            .players
            .iter_mut()
            .map(|player| SiteHearing::new(player.told_actors().0.max(before.last_tick())))
            .collect();
        for_ticks(server, ticks, &mut self.players, |n, player| {
            sites.horde.pace.step(n, player);
            hearing[n].sample(player, &expected[n / 2 % expected.len()]);
        });
        let after = server.stats();
        let counted = after.ticks - before.ticks;
        let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
        let in_interest = after.actors_in_interest - before.actors_in_interest;
        let turns = after.reduced_turns - before.reduced_turns;
        let walked_m = (after.reduced_walked_mm - before.reduced_walked_mm) / 1000;
        report(&format!("{name}.hunters.active"), per(after.mobs_hunting - before.mobs_hunting, counted), "hunters");
        report(&format!("{name}.mobs.waiting"), after.mobs_waiting - before.mobs_waiting, "mob-ticks");
        report(&format!("{name}.mobs.unwanted"), after.mobs_unwanted - before.mobs_unwanted, "mob-ticks");
        report(&format!("{name}.mobs.promoted"), after.mob_promotions - before.mob_promotions, "mobs");
        let held_back = after.mob_promotions_held_back - before.mob_promotions_held_back;
        report(&format!("{name}.mobs.held_back"), held_back, "checks");
        report(&format!("{name}.mobs.falls"), after.mob_falls - before.mob_falls, "mob-ticks");
        report_work(name, &before, &after);
        let longest_wait = after.mob_check_waits.since(&before.mob_check_waits).max().as_micros();
        report(&format!("{name}.reduced.longest_wait"), longest_wait, "ticks");
        report(&format!("{name}.interest.within"), per(in_interest, client_ticks), "actors");
        checks.check(name, turns > 0 && walked_m > 0, || format!("{turns} turns and {walked_m} m of reduced mobs"));
        check_full_share(name, full_share(&before, &after), SITES_SHARE_LEAST, checks);
        let expected_interest = client_ticks * INTEREST_ACTORS as u64;
        checks.check(name, client_ticks > 0, || "no client was told of any actors".to_owned());
        checks.check(name, in_interest == expected_interest, || {
            format!(
                "server counted {in_interest} actors in interest over {client_ticks} client ticks, expected \
                 {expected_interest} ({INTEREST_ACTORS} each)"
            )
        });
        for (n, (player, hearing)) in self.players.iter_mut().zip(&mut hearing).enumerate() {
            let site = n / 2 % SITE_CENTRES.len();
            hearing.sample(player, &expected[site]);
            hearing.finish(after.last_tick());
            let centre = &sites.centres[site];
            let off = |position: &MorkPosition| {
                let [dx, _, dz] = centre.to(position);
                dx.abs().max(dz.abs())
            };
            let own = off(&player.player().position);
            let (_, told) = player.told_actors();
            let farthest = told.iter().map(|(_, actor)| off(&actor.state.position)).fold(own, f32::max);
            report(&format!("{name}.player{n}.interest.told"), told.len() as u64, "actors");
            report(&format!("{name}.player{n}.interest.samples"), hearing.samples, "samples");
            report(&format!("{name}.player{n}.interest.longest_silence"), hearing.longest_silence, "ticks");
            report(&format!("{name}.player{n}.interest.lacking"), hearing.lacking, "samples");
            report(&format!("{name}.player{n}.interest.foreign"), hearing.foreign, "samples");
            report(&format!("{name}.player{n}.farthest"), f64::from(farthest), "m");
            checks.check(name, hearing.samples > 0, || format!("player {n} (site {site}) heard no newer actors tick"));
            checks.check(name, hearing.longest_silence <= expiry_ticks, || {
                format!(
                    "player {n} (site {site}) went {} ticks without hearing a newer actors tick, past the \
                     {expiry_ticks}-tick expiry horizon",
                    hearing.longest_silence
                )
            });
            checks.check(name, hearing.lacking == 0 && hearing.foreign == 0, || {
                format!(
                    "player {n} (site {site}) lacked an expected actor in {} of {} samples (first {:?}) and held a \
                     foreign actor in {} samples (first {:?}); told count {}..={}",
                    hearing.lacking,
                    hearing.samples,
                    hearing.first_lacking,
                    hearing.foreign,
                    hearing.first_foreign,
                    hearing.fewest,
                    hearing.most,
                )
            });
        }
    }

    /// One hunter of `kind`, spawned from the loaded content within sight of the empty-handed crowd and removed
    /// after `ticks` ticks and one more: the figures of its window, and its distance to the nearest player at its
    /// start and its end.
    fn hunt_window(&mut self, kind: u8, ticks: u64) -> HuntWindow {
        let need_hands = self.players.iter_mut().any(|p| p.player().wielded != 0);
        if need_hands {
            self.empty_hands();
        }
        self.settle();

        let positions: Vec<_> = self.players.iter_mut().map(|p| p.player().position).collect();
        let [centre_x, _, centre_z] = self.midpoint().voxel();

        let unavail_before = self.server.stats().perception_unavailable;
        let hunter = self
            .server
            .spawn_mob(kind, centre_x, centre_z + HUNTER_OFFSET_Z_VOXELS, HUNTER_HEADING_DEG)
            .expect("hunter spawns")
            .handle;

        let nearest_dist = |from: &mork_core::actors::position::MorkPosition| {
            positions
                .iter()
                .map(|p| {
                    let [dx, dy, dz] = from.to(p);
                    (dx * dx + dy * dy + dz * dz).sqrt()
                })
                .fold(f32::INFINITY, f32::min)
        };
        let initial_pos = wait_for("hunter in actors frame", || self.players[0].told_actor(hunter.id), Option::is_some)
            .expect("hunter")
            .1
            .state
            .position;
        let dist_before = nearest_dist(&initial_pos);

        // One tick more than the minimum: the sim publishes a tick's hunt count before it counts the
        // tick, so a window of `ticks` ticks may hold `ticks - 1` of the hunt's.
        let before = self.server.stats();
        let server = self.server;
        let every = super::server_content().world.look_every_ticks;
        let mut turns = None;
        for_ticks(server, ticks + 1, &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::default());
            let since = server.stats().hunt.since(before.hunt);
            if since.hunt_ticks > 0 && since.hunt_ticks.is_multiple_of(every) {
                turns = Some(since);
            }
        });
        let after = self.server.stats();
        let final_pos = self.players[0].told_actor(hunter.id).expect("hunter still in frame").1.state.position;
        let dist_after = nearest_dist(&final_pos);

        self.server.despawn_mob(hunter).expect("hunter despawns");
        let unavail_after = self.server.stats().perception_unavailable;
        if need_hands {
            self.restore_hands();
        }

        HuntWindow { before, after, turns, unavail_before, unavail_after, dist_before, dist_after }
    }

    /// The daylight hunt phase (PLAN 1.7): eight empty-handed players stand within sight of a
    /// hunting mob spawned from the loaded content. Verifies eight seated players at start and end,
    /// `hunt_ticks >= ticks`, `perception_lights` from a look in every `world.look_every_ticks` of them (a hunter that
    /// sees ahead only lights those it faces, at least its target) to 8 such looks, no `perception_unavailable` growth,
    /// and that the hunter closed on the nearest player. The exact proof that every player is lit is the all-round
    /// control's (`hunt_all_round`).
    pub fn hunt(&mut self, ticks: u64, checks: &mut Checks) {
        let seated_start = self.server.stats().seats_taken;
        checks.check("hunt", self.players.len() == CROWD && seated_start == CROWD as u64, || {
            format!("expected {CROWD} seated players at start, got {} ({seated_start} seats)", self.players.len())
        });
        let window = self.hunt_window(super::straight_kind(), ticks);
        let (before, after) = (&window.before, &window.after);
        report_pursuit("hunt", before, after, after.ticks - before.ticks);
        check_full_share("hunt", full_share(before, after), FULL_SHARE_LEAST, checks);
        let hunt = after.hunt.since(before.hunt);
        let every = super::server_content().world.look_every_ticks;
        let fewest_lights = hunt.hunt_ticks / every;
        let most_lights = u32::try_from(CROWD).expect("small") * hunt.hunt_ticks.div_ceil(every);
        let seated_end = self.server.stats().seats_taken;
        checks.check("hunt", self.players.len() == CROWD && seated_end == CROWD as u64, || {
            format!("expected {CROWD} seated players at end, got {} ({seated_end} seats)", self.players.len())
        });
        checks.check("hunt", u64::from(hunt.hunt_ticks) >= ticks, || {
            format!("hunt_ticks {} below minimum {ticks}", hunt.hunt_ticks)
        });
        // A player is lit at their look, one tick of every `every`, if a hunter's sight takes them in then (range and
        // field of view, before any light is looked up): at most all, at least its target, where the hunter sees ahead
        // only and stands among them, its back to some. That bounds the work and proves no more than it says.
        checks.check("hunt", (fewest_lights..=most_lights).contains(&hunt.perception_lights), || {
            format!(
                "perception_lights {} outside {fewest_lights} to {most_lights} over hunt_ticks ({})",
                hunt.perception_lights, hunt.hunt_ticks
            )
        });
        checks.check("hunt", window.unavail_after == window.unavail_before, || {
            format!("perception_unavailable grew ({} -> {})", window.unavail_before, window.unavail_after)
        });
        checks.check("hunt", window.dist_after < window.dist_before - 0.5, || {
            format!(
                "hunter did not close on nearest player ({:.2} m -> {:.2} m)",
                window.dist_before, window.dist_after
            )
        });
    }

    /// The hunt's control (D-3YO6ARPK7A6DEFIM): the same crowd under a hunter that sees all round, so that each
    /// player is lit at each of their looks in its window, which no hunter that sees ahead only proves. Verifies
    /// `hunt_ticks >= ticks`, `perception_lights == 8 * hunt_ticks / world.look_every_ticks` over a multiple of that
    /// many of them, and no `perception_unavailable` growth over the whole window. A content without one such kind has
    /// no control, and this does nothing.
    pub fn hunt_all_round(&mut self, ticks: u64, checks: &mut Checks) {
        let Ok(control) = super::shared().actors().all_round_hunting_kind() else {
            return;
        };
        let window = self.hunt_window(control, ticks);
        let hunt = window.after.hunt.since(window.before.hunt);
        checks.check("hunt.control", u64::from(hunt.hunt_ticks) >= ticks, || {
            format!("hunt_ticks {} below minimum {ticks}", hunt.hunt_ticks)
        });
        let players = u32::try_from(CROWD).expect("small");
        let every = super::server_content().world.look_every_ticks;
        let exact = |since: HuntWord| since.perception_lights == players * since.hunt_ticks / every;
        checks.check("hunt.control", window.turns.is_some_and(exact), || {
            format!("perception_lights is not {CROWD} * hunt_ticks / {every}: {:?}", window.turns)
        });
        checks.check("hunt.control", window.unavail_after == window.unavail_before, || {
            format!("perception_unavailable grew ({} -> {})", window.unavail_before, window.unavail_after)
        });
    }

    /// Spawns `count` hunters through the desk around the crowd: a horde for `hold_horde`, and
    /// `disperse_horde` to end it. The players pace (`Pace`) all the while, except among a spread
    /// horde, where they stand. The desk takes one spawn a tick, so the hunters arrive over some
    /// `count` ticks, which no phase measures. A hunter not fit is sent away again, and another
    /// place tried: of the spiral within the sim's reach for a concentrated horde, whose hunter must
    /// stand beside a player (`beside_a_player`), be wanted from where the players are estimated to
    /// pace and be stepped all the while the others are spawned (`raise_reached`); of its own cell for
    /// a spread one (`spread_cells`), within the layout's vertical reach.
    /// A spawn that finds only held slots (the told wire's hold on a slot just freed) is asked again
    /// a tick later, for at most the hold's ticks and one more, which are counted in the horde
    /// (`Horde::held_retries`).
    pub fn raise_horde(&mut self, count: usize, layout: Layout) -> Horde {
        let held = self.slots_held_until.saturating_sub(self.server.stats().ticks);
        for_ticks(self.server, held, &mut self.players, |_, player| {
            player.walk_once_a_tick(MoveInput::default());
        });
        self.settle();
        let centre = self.midpoint();
        let stand = self
            .players
            .iter_mut()
            .flat_map(|player| centre.to(&player.player().position))
            .fold(0.0_f32, |far, offset| far.max(offset.abs()));
        let mut horde = Horde {
            hunters: Vec::with_capacity(count),
            placed: Vec::with_capacity(count),
            margin: stand + SPREAD_SLACK_M + if layout.is_spread() { wander_radius_m() } else { 0.0 },
            layout,
            centre,
            pace: Pace::new(self.players.len(), layout.stands_still()),
            held_retries: 0,
        };
        let server = self.server;
        let mut unfit = Vec::new();
        match layout {
            Layout::Concentrated | Layout::Reached | Layout::Stood | Layout::StoodApart => {
                self.raise_reached(&mut horde, count);
                return horde;
            }
            Layout::Spread => {
                // How evenly the hunters spread is not judged: a cell that takes none of its candidates
                // is left empty, and its hunter stands in another cell, which takes one more in turn.
                let mut cells = Vec::new();
                for cell in spread_cells(count, horde.margin) {
                    let placed = (0..SPREAD_CANDIDATES).any(|candidate| {
                        let target = SpreadTarget::Loose(cell);
                        self.place_spread(&mut horde, cell.candidate(candidate), target, &mut unfit)
                    });
                    if placed {
                        cells.push(cell);
                    }
                }
                assert!(
                    !cells.is_empty(),
                    "no cell of the interest holds ground within {} m of the crowd",
                    spread_vertical_m(horde.margin)
                );
                for turn in 0..cells.len() * SPREAD_CANDIDATES {
                    if horde.hunters.len() == count {
                        break;
                    }
                    let (cell, round) = (cells[turn % cells.len()], turn / cells.len());
                    let candidate = cell.candidate(SPREAD_CANDIDATES + round);
                    self.place_spread(&mut horde, candidate, SpreadTarget::Loose(cell), &mut unfit);
                }
                assert!(
                    horde.hunters.len() == count,
                    "only {} of {count} hunters found ground in the {} cells of the interest that have it",
                    horde.hunters.len(),
                    cells.len()
                );
            }
            Layout::SpreadEven => {
                // Every cell of `spread_cells` must hold a hunter of its own, with no fallback to another cell.
                // Try each cell's centre (`candidate(0)`) first, then retry any cells that needed an off-centre
                // candidate last, so every cell succeeds on its own ground.
                let cells = spread_cells(count, horde.margin);
                let mut retry = Vec::new();
                for (index, &cell) in cells.iter().enumerate() {
                    let target = SpreadTarget::Exact { cells: &cells, index };
                    if !self.place_spread(&mut horde, cell.candidate(0), target, &mut unfit) {
                        retry.push((index, cell));
                    }
                }
                for (index, cell) in retry {
                    let target = SpreadTarget::Exact { cells: &cells, index };
                    let placed = (1..SPREAD_CANDIDATES)
                        .any(|candidate| self.place_spread(&mut horde, cell.candidate(candidate), target, &mut unfit));
                    assert!(
                        placed,
                        "spread cell {index} at {:?} (side {:.2} m) has no ground within {} m of the crowd",
                        cell.min,
                        cell.side,
                        spread_vertical_m(horde.margin)
                    );
                }
                assert_eq!(horde.hunters.len(), count, "every spread cell holds a hunter");
            }
        }
        self.send_away(&mut horde.pace, &mut unfit);
        // A spread raise hears nothing while the desk spawns, for hundreds of ticks of strolling hunters: the
        // clients are brought up to date here, so that no hold samples what they were told during it.
        pump_current(server, &mut self.players);
        horde
    }

    /// `raise_horde`'s hunters within the sim's reach. As many as are missing are spawned from the next places of the
    /// spiral, and `REACH_TICKS` after the last of them all are asked at once whether they ever waited or went
    /// unwanted (`mob_idle`): a hunter is so asked about `REACH_TICKS` of its ticks at least and about every tick the
    /// rest of its batch took to arrive. Those that did are sent away and the next places fill up for them. The
    /// players pace all the while, a frame to each spawn.
    ///
    /// When the last has arrived the first is some `count` ticks old, over eight seconds in a horde of 256, and the last
    /// only about `REACH_TICKS`. So a late hunter may still be on its way when `hold_horde` starts to count,
    /// which gives all of them one more second before its clock starts.
    fn raise_reached(&mut self, horde: &mut Horde, count: usize) {
        let places = count * HORDE_PLACES_PER_HUNTER;
        let mut next = (0..places).map(|n| n * HORDE_STRIDE % places);
        let mut unfit = Vec::new();
        while horde.hunters.len() < count {
            let missing = count - horde.hunters.len();
            let mut tried = Vec::with_capacity(missing);
            while tried.len() < missing {
                let Some(place) = next.next() else { break };
                let spawned = self.spawn_hunter(horde, horde_place(place, places));
                horde.pace.frame(&mut self.players);
                let Some(spawned) = spawned else { continue };
                let within_a = !matches!(horde.layout, Layout::Stood) || {
                    let [dx, dy, dz] = self.players[0].player().position.to(&spawned.position);
                    (dx * dx + dy * dy + dz * dz).sqrt() <= CONCENTRATED_REACH_M
                };
                if within_a
                    && self.beside_a_player(&spawned.position)
                    && self.wanted_from_the_pace(&horde.pace, &spawned.position)
                {
                    tried.push(spawned);
                } else {
                    unfit.push(spawned.handle);
                    if unfit.len() == CLOSE_BATCH {
                        self.send_away(&mut horde.pace, &mut unfit);
                    }
                }
            }
            assert!(
                !tried.is_empty(),
                "only {} of {count} hunters found a place the sim steps them at",
                horde.hunters.len()
            );
            for_ticks(self.server, REACH_TICKS, &mut self.players, |n, player| horde.pace.step(n, player));
            let idles = self.ask_paced(&mut horde.pace, &tried, |server, mob| server.mob_idle(mob.handle));
            for (mob, idle) in tried.into_iter().zip(idles) {
                let idle = idle.expect("the hunter just spawned");
                if (idle.unwanted_ticks, idle.waited_ticks) == (0, 0) {
                    horde.hunters.push(mob.handle);
                    horde.placed.push(mob.position);
                } else {
                    unfit.push(mob.handle);
                }
            }
            self.send_away(&mut horde.pace, &mut unfit);
        }
    }

    /// Checks a concentrated R256 horde's placement: every hunter (at the position the server placed it at,
    /// `horde.placed`) stands within `CONCENTRATED_REACH_M` (16 m) of player A (`self.players[0]`), and all seven
    /// other players are within player A's interest and told to player A by identity. Because early hunters begin
    /// hunting while later ones are still being spawned, where the hunters stand once raising finishes is reported
    /// beside this unjudged (`*_after_raise`) from what player A is told.
    pub fn check_concentrated_placement(&mut self, horde: &Horde, name: &str, checks: &mut Checks) {
        pump_current(self.server, &mut self.players);
        let a_pos = self.players[0].player().position;
        let (_, a_told) = self.players[0].told_actors();
        let (mut farthest, mut outside) = (0.0_f32, 0_usize);
        for pos in &horde.placed {
            let [dx, dy, dz] = a_pos.to(pos);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            farthest = farthest.max(dist);
            if dist > CONCENTRATED_REACH_M {
                outside += 1;
            }
        }
        report(&format!("{name}.hunters.farthest_from_a_placed"), f64::from(farthest), "m");
        checks.check(name, horde.placed.len() == horde.hunters.len() && outside == 0, || {
            format!(
                "{outside} of {} hunters placed beyond {CONCENTRATED_REACH_M:.1} m of player A (farthest {farthest:.2} m)",
                horde.placed.len()
            )
        });
        let interest = super::server_content().world.interest;
        #[allow(clippy::cast_precision_loss)] // metres of a content value
        let (horiz_m, vert_m) = (interest.horizontal_m as f32, interest.vertical_m as f32);
        let (mut outside_interest, mut untold) = (0_usize, 0_usize);
        for n in 1..self.players.len() {
            let other_pos = self.players[n].player().position;
            let [dx, dy, dz] = a_pos.to(&other_pos);
            if dx.abs() > horiz_m || dz.abs() > horiz_m || dy.abs() > vert_m {
                outside_interest += 1;
            }
            let id = u16::try_from(self.players[n].view().player_actor).expect("player actor id fits u16");
            let inc = wait_for("other player own actor", || self.players[n].told_actor(id), Option::is_some)
                .expect("own actor")
                .1
                .incarnation;
            if !a_told.iter().any(|(_, wire)| (wire.id, wire.incarnation) == (id, inc)) {
                untold += 1;
            }
        }
        checks.check(name, outside_interest == 0 && untold == 0, || {
            format!(
                "of {} other players, {outside_interest} stood outside player A's interest and {untold} were not told \
                 to player A",
                self.players.len().saturating_sub(1)
            )
        });
        self.report_horde_told(horde, &horde.expected(), name, "after_raise");
    }

    /// Checks a spread horde's placement evenness (`Layout::SpreadEven`): bins the server-placed positions of the
    /// hunters (`horde.placed`, returned by `server.spawn_mob`, not the cell each was tried for) into
    /// `spread_cells(count, horde.margin)` and requires every one of the cells to hold exactly one hunter.
    ///
    /// Placed positions are judged because raising 248 hunters at one spawn a tick takes over 8 s, past
    /// `wander.pause_min_s` (2.5 s), so early hunters stroll before the last is placed; where the hunters stand when
    /// raising finishes is reported beside this unjudged (`*_after_raise`) from what player A is told.
    pub fn check_spread_evenness(&mut self, horde: &Horde, name: &str, checks: &mut Checks) {
        let cells = spread_cells(horde.hunters.len(), horde.margin);
        let offsets: Vec<[f32; 3]> = horde.placed.iter().map(|pos| horde.centre.to(pos)).collect();
        let counts = count_spread_cells(&cells, &offsets);
        let holding_one = counts.holding_one();
        report(&format!("{name}.cells.holding_one_placed"), holding_one as u64, "cells");
        checks.check(name, offsets.len() == cells.len() && counts.outside == 0 && holding_one == cells.len(), || {
            format!(
                "spread placement evenness broken: {holding_one} of {} cells had one hunter placed ({} empty, {} with \
                 more than one, {} outside every cell)",
                cells.len(),
                counts.empty(),
                counts.overfull(),
                counts.outside,
            )
        });
        pump_current(self.server, &mut self.players);
        self.report_horde_told(horde, &horde.expected(), name, "after_raise");
    }

    /// Whether `position` is at most one chunk above, below or beside some player's own. The hunt's figures
    /// compare only between hordes of one workload, and theirs was recorded with every hunter's whole ring
    /// held, which in effect put it no farther out than that. Hunters far up stand past their sight of
    /// the players and hold no target.
    fn beside_a_player(&mut self, position: &MorkPosition) -> bool {
        self.beside_players(0..self.players.len(), position)
    }

    fn beside_players(&mut self, players: std::ops::Range<usize>, position: &MorkPosition) -> bool {
        self.players[players].iter_mut().any(|player| {
            let own = player.player().position.chunk;
            (0..3).all(|axis| (position.chunk[axis] - own[axis]).abs() <= 1)
        })
    }

    /// Whether a hunter at `position` should be wanted from every place the players pace to: every chunk
    /// its step reads is within the sim's reach of both ends of some player's leg, and so of the
    /// whole leg. The legs are an estimate, worked out from the inputs sent and not from where the server
    /// has the players, so the hold still counts each hunter's waits.
    fn wanted_from_the_pace(&mut self, pace: &Pace, position: &MorkPosition) -> bool {
        self.wanted_from_players_pace(0..self.players.len(), pace, position)
    }

    fn wanted_from_players_pace(
        &mut self,
        players: std::ops::Range<usize>,
        pace: &Pace,
        position: &MorkPosition,
    ) -> bool {
        let table = super::shared().actors().habitus_table();
        let habitus = table.of(super::straight_kind()).expect("the hunting kind's habitus");
        let longest_run = super::shared().table().blocks.iter().map(|block| block.ramp_length).max().unwrap_or(0);
        let (low, high) = StepBox::of(habitus, TICK_HZ, longest_run).chunks(position);
        let (across, up) = super::server_content().world.sim_reach_chunks();
        let reach = [across, up, across];
        let legs: Vec<[MorkPosition; 2]> = players.map(|n| pace.ends(n, &self.players[n].player().position)).collect();
        let taken_in = |chunk: [i32; 3]| {
            let near = |end: &MorkPosition| (0..3).all(|axis| (chunk[axis] - end.chunk[axis]).abs() <= reach[axis]);
            legs.iter().any(|leg| leg.iter().all(near))
        };
        (low.x..=high.x).all(|x| (low.y..=high.y).all(|y| (low.z..=high.z).all(|z| taken_in([x, y, z]))))
    }

    /// Spawns one hunter of `horde` `[dx, dz]` metres from the crowd's midpoint, facing it; none where the desk finds
    /// no place for it.
    #[allow(clippy::cast_possible_truncation)] // metres to voxels
    fn spawn_hunter(&mut self, horde: &mut Horde, [dx, dz]: [f32; 2]) -> Option<SpawnedMob> {
        let [centre_x, _, centre_z] = horde.centre.voxel();
        let heading = (-dx).atan2(-dz).to_degrees().rem_euclid(360.0);
        let voxel = |metres: f32| (metres / VOXEL_METRES).round() as i32;
        let column = [centre_x + voxel(dx), centre_z + voxel(dz)];
        let (server, players, pace) = (self.server, &mut self.players, &mut horde.pace);
        let spawned = spawn_through_the_hold(
            hold_ticks(),
            &mut horde.held_retries,
            || server.spawn_mob(super::straight_kind(), column[0], column[1], heading),
            || pace.frame(players),
        );
        match spawned {
            Ok(spawned) => Some(spawned),
            Err(SpawnMobError::NoPlace(_)) => None,
            Err(refused) => panic!("a hunter was refused: {refused:?}"),
        }
    }

    /// Spawns one hunter of a spread horde (`spawn_hunter`) and keeps it in the horde if it is fit: inside `target`
    /// and at a fit height; else adds it to `unfit`, which is sent away `CLOSE_BATCH` at a time. Whether it was kept.
    fn place_spread(
        &mut self,
        horde: &mut Horde,
        place: [f32; 2],
        target: SpreadTarget<'_>,
        unfit: &mut Vec<ActorHandle>,
    ) -> bool {
        let Some(spawned) = self.spawn_hunter(horde, place) else { return false };
        let offset = horde.centre.to(&spawned.position);
        let [hx, _, hz] = spawned.position.voxel();
        let fit = offset[1].abs() <= spread_vertical_m(horde.margin)
            && target.holds(offset)
            && ground_stays_within(horde, self.server.terrain_seed(), [hx, hz]);
        if fit {
            horde.hunters.push(spawned.handle);
            horde.placed.push(spawned.position);
        } else {
            unfit.push(spawned.handle);
            if unfit.len() == CLOSE_BATCH {
                self.send_away(&mut horde.pace, unfit);
            }
        }
        fit
    }

    /// The players pace among the horde (or stand among a spread one) for `ticks`, and the figures of the hunt over them are
    /// reported under `name`: the hunters holding a target, the mobs that waited for their ground
    /// and those not wanted, the promotions made and held back, how many lights of targets were flooded and how many reused the world
    /// light they had, and what a client's tick of actors was made of, the actors within its
    /// interest, those it was told and the parts it took.
    pub fn hold_horde(&mut self, horde: &mut Horde, ticks: u64, name: &str, checks: &mut Checks) {
        let before = self.server.stats();
        let server = self.server;
        let expected = horde.expected();
        let mut hearing: Vec<Hearing> = self.players.iter().map(|_| Hearing::new(u64::from(TICK_HZ / 2))).collect();
        // A second in, the horde is settled: every client is told of each hunter, every word within the floor interval.
        let settle = u64::from(TICK_HZ);
        checks.check(name, ticks > settle, || "the horde never settled".to_owned());
        for_ticks(server, settle, &mut self.players, |n, player| horde.pace.step(n, player));
        // The window's start: the counters, the clock and every player's inputs, before any player steps again.
        let (since, took, sent) = (server.stats(), Stopwatch::start(), self.inputs_sent());
        for_ticks(server, ticks.saturating_sub(settle), &mut self.players, |n, player| {
            horde.pace.step(n, player);
            hearing[n].sample(player, &expected, server);
        });
        // The window's end: the counters and the clock, read together.
        let (after, over) = (server.stats(), took.wall());
        // The steady downlink is the busiest connection's once the horde is settled, not while it
        // arrives.
        busiest(&since.connections, &after.connections, over).report(&format!("{name}.busiest"));
        self.report_uplink_since(name, (&since, &after), &sent, checks);
        let counted = after.ticks - before.ticks;
        let hunting = after.mobs_hunting - before.mobs_hunting;
        let (waiting, unwanted) =
            (after.mobs_waiting - before.mobs_waiting, after.mobs_unwanted - before.mobs_unwanted);
        let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
        let in_interest = after.actors_in_interest - before.actors_in_interest;
        let told = after.actors_told - before.actors_told;
        report(&format!("{name}.hunters.active"), per(hunting, counted), "hunters");
        report(&format!("{name}.mobs.waiting"), waiting, "mob-ticks");
        report(&format!("{name}.mobs.unwanted"), unwanted, "mob-ticks");
        report(&format!("{name}.mobs.promoted"), after.mob_promotions - before.mob_promotions, "mobs");
        let held_back = after.mob_promotions_held_back - before.mob_promotions_held_back;
        report(&format!("{name}.mobs.held_back"), held_back, "checks");
        let longest_wait = after.mob_check_waits.since(&before.mob_check_waits).max().as_micros();
        report(&format!("{name}.reduced.longest_wait"), longest_wait, "ticks");
        report(&format!("{name}.spawns.held_retries"), horde.held_retries, "ticks");
        report(&format!("{name}.light.floods"), after.world_light_floods - before.world_light_floods, "lights");
        report(&format!("{name}.light.reuses"), after.world_light_reuses - before.world_light_reuses, "lights");
        report(&format!("{name}.interest.within"), per(in_interest, client_ticks), "actors");
        report(&format!("{name}.interest.told"), per(told, client_ticks), "actors");
        let untold = after.actors_untold - before.actors_untold;
        report(&format!("{name}.interest.untold"), per(untold, client_ticks), "actors");
        let parts = after.actors_parts - before.actors_parts;
        report(&format!("{name}.interest.parts"), per(parts, client_ticks), "datagrams");
        let repeated = after.actors_repeated - before.actors_repeated;
        report(&format!("{name}.interest.repeated"), per(repeated, client_ticks), "words");
        report_pursuit(name, &before, &after, counted);
        let (hunters, players) = (horde.hunters.len() as u64, self.players.len() as u64);
        horde.check_layout(name, (hunting, waiting, unwanted, counted), checks);
        if matches!(horde.layout, Layout::Concentrated | Layout::Reached | Layout::Stood) {
            check_full_share(name, full_share(&before, &after), FULL_SHARE_LEAST, checks);
        }
        checks.check(name, client_ticks > 0, || "no client was told of any actors".to_owned());
        checks.check(name, in_interest >= client_ticks * (hunters + players), || {
            format!("{in_interest} actors within {client_ticks} client ticks' interest, fewer than {hunters} hunters and {players} players each")
        });
        // The told wire: the content's budget holds this horde, so overload left nobody out and shed nobody, and a
        // client heard each told actor within the floor interval, those past the every-tick ones in their class's turn.
        // What is checked is the told set's identities and ages as a client holds it: which part of a tick carried a
        // word, and that part 0 holds the every-tick set, is the sender module tests' (`server/src/told.rs`).
        let (shed, untold) = (after.actors_shed - before.actors_shed, after.actors_untold - before.actors_untold);
        checks.check(name, (shed, untold) == (0, 0), || format!("overload left out {untold} and shed {shed} actors"));
        let others_every_tick = super::server_content().world.told.others_every_tick as usize;
        let others = expected.len() + self.players.len() - 1;
        for (n, hearing) in hearing.iter().enumerate() {
            let Hearing { samples, oldest, lacking, fewest, most, ref windows, .. } = *hearing;
            checks.check(name, samples > 0, || format!("client {n} was never sampled"));
            // The floor holds in whole windows only (`FloorWindows`); the rest are reported, and a run with none is no run.
            windows.report(&format!("{name}.floor.{n}"));
            println!("{name}.floor.{n}: {}", windows.counts());
            checks.check(name, windows.qualifying > 0, || {
                format!("client {n} had no whole window to hold to the floor interval: {}", windows.counts())
            });
            checks.check(name, lacking == 0, || {
                let [x, y, z] = horde.centre.to(&self.players[n].player().position);
                format!(
                    "client {n} was missing a hunter or held it as another incarnation in {lacking} of {samples} samples, \
                     and ended {x:.1}, {y:.1}, {z:.1} m from the horde's centre"
                )
            });
            checks.check(name, windows.oldest <= u64::from(TICK_HZ / 2), || {
                format!(
                    "client {n} holds an actor unheard for {} ticks in a whole window, past the floor interval",
                    windows.oldest
                )
            });
            checks.check(name, fewest >= others, || {
                format!("client {n} was told of {fewest} actors in a sample, short of the {others} others")
            });
            // Past the every-tick ones, the others wait their class's turn: some word is older than the newest tick.
            checks.check(name, most <= 1 + others_every_tick || oldest > 0, || {
                format!("client {n} was told {most} actors and none waited for its class's turn")
            });
        }
        self.report_horde_told(horde, &expected, name, "at_end");
    }

    /// Reports where a horde's hunters stand as player A is told of them at moment `when` (`after_raise` or `at_end`),
    /// unjudged: how many of `expected` player A held (`found_{when}`), the farthest of those from player A, and for
    /// `Layout::SpreadEven`, how many spread cells hold exactly one of them.
    fn report_horde_told(&mut self, horde: &Horde, expected: &[(u16, u8)], name: &str, when: &str) {
        let a_pos = self.players[0].player().position;
        let (_, a_told) = self.players[0].told_actors();
        let hunter_positions: Vec<MorkPosition> = expected
            .iter()
            .filter_map(|&(id, inc)| {
                a_told.iter().find(|(_, wire)| (wire.id, wire.incarnation) == (id, inc)).map(|(_, w)| w.state.position)
            })
            .collect();
        report(&format!("{name}.hunters.found_{when}"), hunter_positions.len() as u64, "hunters");
        let farthest_from_a = hunter_positions
            .iter()
            .map(|pos| {
                let [dx, dy, dz] = a_pos.to(pos);
                (dx * dx + dy * dy + dz * dz).sqrt()
            })
            .fold(0.0_f32, f32::max);
        report(&format!("{name}.hunters.farthest_from_a_{when}"), f64::from(farthest_from_a), "m");
        if matches!(horde.layout, Layout::SpreadEven) {
            let cells = spread_cells(horde.hunters.len(), horde.margin);
            let offsets: Vec<[f32; 3]> = hunter_positions.iter().map(|pos| horde.centre.to(pos)).collect();
            let counts = count_spread_cells(&cells, &offsets);
            report(&format!("{name}.cells.holding_one_{when}"), counts.holding_one() as u64, "cells");
        }
    }

    /// Despawns the horde's hunters through the desk, the players pacing (or standing) till the last is gone,
    /// and reports under `name` the longest any of them ever waited for its ground. That is asked of all
    /// of them first, and then all go, as many a tick as the desk takes (`ask_paced`). Their slots stay held
    /// back for a while, which the next `raise_horde` waits out.
    pub fn disperse_horde(&mut self, mut horde: Horde, name: &str) {
        let mut hunters = std::mem::take(&mut horde.hunters);
        let idles = self.ask_paced(&mut horde.pace, &hunters, |server, &hunter| server.mob_idle(hunter));
        let longest = idles.into_iter().map(|idle| idle.expect("a hunter of the horde").longest_wait_ticks).max();
        self.send_away(&mut horde.pace, &mut hunters);
        horde.pace.frame(&mut self.players);
        self.slots_held_until = self.server.stats().ticks + hold_ticks() + 2;
        report(&format!("{name}.mobs.wait.longest"), longest.unwrap_or(0), "ticks");
    }

    /// What `ask` answers for each of `items`, in their order, asked of the desk as many at once as it takes in a
    /// tick (`read_together`), with a frame of the players before each such batch.
    fn ask_paced<T: Sync, R: Send>(
        &mut self,
        pace: &mut Pace,
        items: &[T],
        ask: impl Fn(&Server, &T) -> R + Sync,
    ) -> Vec<R> {
        let server = self.server;
        let mut answers = Vec::with_capacity(items.len());
        for batch in items.chunks(super::desk_requests_per_tick().max(1) as usize) {
            pace.frame(&mut self.players);
            answers.extend(super::read_together(batch, |item| ask(server, item)));
        }
        answers
    }

    /// Despawns `hunters` through the desk (`ask_paced`) and empties the list.
    fn send_away(&mut self, pace: &mut Pace, hunters: &mut Vec<ActorHandle>) {
        for outcome in self.ask_paced(pace, hunters, |server, &hunter| server.despawn_mob(hunter)) {
            outcome.expect("a hunter despawns");
        }
        hunters.clear();
    }

    /// The players, standing where they spawned (so before `gather`), each following the chunks around itself, break and
    /// place at the ground about them at every tick for `ticks`. Every build the server took is
    /// accounted for, applied or ignored, and a build is denied only as builds among others are.
    pub fn build(&mut self, ticks: u64, checks: &mut Checks) {
        let (_, _, view_distance) = self.view;
        for player in &mut self.players {
            let [x, y, z] = player.player().position.chunk;
            player.look_from(ChunkPos::new(x, y, z), view_distance);
        }
        all_drawn(&mut self.players, "the chunks around each player");
        self.settle();

        let placed = super::placed_block();
        let (before, took, mut sent) = (self.server.stats(), Stopwatch::start(), 0_u64);
        let inputs = self.inputs_sent();
        let peak = for_ticks(self.server, ticks, &mut self.players, |_, player| {
            let built = player.build_once_a_tick(|player, tick| {
                build_of(player, usize::try_from(tick).expect("a short run"), placed)
            });
            sent += u64::from(built);
        });
        let (after, over) = (self.server.stats(), took.wall());
        self.report_uplink_since("build", (&before, &after), &inputs, checks);
        // Builds against builds: a build on natural ground may change more voxels than one.
        let taken = |stats: &ServerStats| stats.breaks_applied + stats.placings_applied + stats.builds_ignored();
        let done = wait_for(
            "the server to take every build",
            || self.server.stats(),
            |stats| taken(stats) - taken(&before) == sent,
        );
        let (applied, voxels) = builds_between(&before, &done);
        report("build.sent", sent, "builds");
        report("build.applied", applied, "builds");
        report("build.player_voxels", voxels, "voxels");
        busiest(&before.connections, &after.connections, over).report("build.busiest");
        Kbit::of(bytes_sent(&before, &after), over).report("build.all_players");
        peak.report("build.peak");
        let shown = self.players.iter_mut().map(ScriptedClient::edit_timing).max_by_key(|shown| shown.p99_high_us);
        if let Some(shown) = shown {
            report("build.edit_shown.p99_high.slowest", shown.p99_high_us, "us");
            println!("build: the edits shown by the slowest player {shown}");
        }
        checks.check("build", applied > 0, || format!("none of {sent} builds changed the world"));
        for (reason, denied) in done.denials() {
            let denied = denied - before.denied_for(reason);
            checks.check("build", denied == 0 || DENIED_AMONG_OTHERS.contains(&reason), || {
                format!("{denied} builds denied as {reason:?}, which a build among others never is")
            });
        }
    }

    /// The densest edits the rules let the crowd be told of at once, for `ticks`: each tick the
    /// desk's cap of edits (D-6SOY4R5SXJMLFWWL), each in a column of its own that the crowd follows
    /// and each raising or lowering that column's top, so that every one is told as an edit and as
    /// a change of height, and every player's build, one an input and one input a tick, each on its
    /// own voxels (`plots`) so that the builds change the world too. `burst`
    /// says where the desk's columns stand. A chunk told of more edits than its client can hold is
    /// fetched again whole, which the chunks served show. Reports, under `Burst::name`, what the
    /// busiest player was sent and sent over the span and what repairs carried.
    ///
    /// Without `desk` the players' builds are the only edits, and `burst` says nothing but the name the phase
    /// reports under. Beside a `horde`, what each client holds of its hunters is followed: none leaves the server
    /// in the span, so one a client loses was expired or shed.
    pub fn edit_burst(&mut self, edits: &EditBurst<'_>, ticks: u64, checks: &mut Checks) -> Holes {
        let &EditBurst { name, burst, desk, horde, .. } = edits;
        let expected = horde.map_or_else(Vec::new, Horde::expected);
        let mut hearing: Vec<Hearing> = self.players.iter().map(|_| Hearing::new(u64::from(TICK_HZ / 2))).collect();
        self.restore_hands();
        all_drawn(&mut self.players, "the chunks before an edit burst");
        self.settle();
        let voxels = if desk { self.burst_voxels(burst) } else { Vec::new() };
        let (server, placed, rock) = (self.server, super::placed_block(), super::rock());
        let worlds_before: Vec<MorkWorldStats> = self.players.iter_mut().map(|player| player.view().world).collect();
        let mut builders = Builders::new(edits, &mut self.players, &voxels, (server.terrain_seed(), ticks), checks);
        let whole = server.stats();
        let (stop, mut sent) = (AtomicBool::new(false), vec![0_u64; self.players.len()]);
        let (asked, unasked) = (AtomicU64::new(0), server.stats());
        let (before, after, over, peak, inputs, outcomes_before) = std::thread::scope(|scope| {
            // Stops the desk however this ends, a failed spawn among them, or the scope would wait
            // for it for ever.
            let _stop = StopOnDrop(&stop);
            // A caller to each voxel, standing for the whole span: a request is answered at a tick,
            // and each has its next in before the one after, however busy the host is with the rest.
            let applied = server.stats().edits_applied;
            for &at in &voxels {
                let (stop, asked) = (&stop, &asked);
                scope.spawn(move || {
                    // Laid and lifted in turn, so that the world is left as it was.
                    while !stop.load(Ordering::Relaxed) {
                        server.edit(at, rock).expect("the edit is allowed");
                        server.edit(at, AIR).expect("the edit is allowed");
                        asked.fetch_add(2, Ordering::Relaxed);
                    }
                });
            }
            // The window opens on a desk at work, not on its callers starting.
            let at_work = applied + voxels.len() as u64;
            if desk {
                wait_for("the desk to edit", || server.stats().edits_applied, |&now| now >= at_work);
            }
            builders.warm(server, &mut self.players, placed);
            let outcomes_before: Vec<(u64, u64)> = self.players.iter_mut().map(outcomes).collect();
            let (before, took, inputs) = (server.stats(), Stopwatch::start(), self.inputs_sent());
            let peak = for_ticks(server, ticks, &mut self.players, |n, player| {
                let built = player.build_once_a_tick(|player, _| builders.build(n, player, placed));
                sent[n] += u64::from(built);
                if !expected.is_empty() {
                    hearing[n].sample(player, &expected, server);
                }
            });
            let (after, over) = (server.stats(), took.wall());
            (before, after, over, peak, inputs, outcomes_before)
        });
        self.report_uplink_since(name, (&before, &after), &inputs, checks);
        busiest(&before.connections, &after.connections, over).report(&format!("{name}.busiest"));
        peak.report(&format!("{name}.peak"));
        let ticked = after.ticks - before.ticks;
        // Every caller has its replies, so what the desk asked for is all counted.
        let desk_asked = (asked.into_inner(), edits_between(&unasked, &server.stats(), EditCause::Desk));
        let (applied, by_desk) = check_burst_work(edits, (&before, &after), desk_asked, checks);
        let cap = u64::from(super::desk_requests_per_tick());
        #[allow(clippy::cast_precision_loss)] // a few thousand
        let per_tick = |count: u64| count as f64 / ticked.max(1) as f64;
        report(&format!("{name}.desk_edits_per_tick"), per_tick(by_desk), "edits");
        report(&format!("{name}.builds_per_tick"), per_tick(applied), "builds");
        report(&format!("{name}.builds_sent"), sent.iter().sum::<u64>(), "builds");
        // What each kind of datagram took of a player's link, on average over the players and the span, each
        // datagram with the envelope a budget charges it; the chunks sent again are `chunk_bytes_served`.
        for (carried, (now, then)) in Carried::ALL.iter().zip(after.datagram_bytes.iter().zip(before.datagram_bytes)) {
            let each = (now - then) / self.players.len() as u64;
            Kbit::of(each, over).report(&format!("{name}.bytes.{}", carried.name()));
        }
        // The span is shorter than a phase's p99 takes (`ticks` in world.rs), and the burst is
        // short by its nature: the p99 is printed beside the phase's p95. A horde past what the tick's budget is
        // set for gives no tick figure to judge.
        if horde.is_none() {
            let p99 = after.busy_cpu.since(&before.busy_cpu).percentile(0.99).as_micros();
            report(&format!("{name}.tick.cpu.p99"), p99, "us");
        }
        // wall: measure
        report(&format!("{name}.datagrams_dropped"), after.datagrams_dropped - before.datagrams_dropped, "datagrams");
        pump_current(server, &mut self.players);
        if horde.is_some() {
            // Skipped periods stretch the span the downlink is taken over, which a slow run would pass by.
            // wall: measure
            report(&format!("{name}.missed_ticks"), after.missed_ticks - before.missed_ticks, "ticks");
            // The span ends before the players hear its last tick: a hunter lost in it shows only now. The
            // server announces a tick before it sends the tick's actors, so those are waited for by themselves.
            let last = server.stats().last_tick();
            for (player, hearing) in self.players.iter_mut().zip(&mut hearing) {
                player.pump_until_actors_of(last);
                hearing.sample(player, &expected, server);
            }
            report_far_actors(name, &hearing, expected.len(), (&before, &after), checks);
        }
        let told = report_world_since(name, &mut self.players, &worlds_before);
        // The chunks sent over the span, which in a crowd that stands are those fetched again.
        report(&format!("{name}.chunks_served"), after.chunks_served - before.chunks_served, "chunks");
        report(&format!("{name}.chunk_bytes_served"), after.chunk_bytes_served - before.chunk_bytes_served, "bytes");
        // The desk is given its cap a tick. A tick is missed where a caller's next request arrives
        // late, and the window's two ends each read the ticks and the edits an instant apart: a
        // fiftieth is allowed.
        checks.check(name, !desk || by_desk * 50 >= cap * ticked * 49, || {
            format!("the desk changed {by_desk} voxels over {ticked} ticks, short of its {cap} a tick")
        });
        let (answered, landed) = outcomes_since(&mut self.players, &outcomes_before);
        check_builds(name, (&sent, &answered, &landed), applied, ticked, checks);
        // Every player follows every column the desk edits, so one told of few changes of height was
        // not sent what the burst is read for. A change lost on the way is repaired by fetching the column.
        checks.check(name, !desk || told >= cap * ticked / 2, || {
            format!("a player applied {told} changes of height over {ticked} ticks of {cap} edits")
        });
        builders.holes(name, (server, &mut self.players), &whole, checks)
    }

    /// Has the desk fill every hole, so that the next burst finds ground as whole as the last one did: a look into a
    /// hole may end on its side, and a builder then finds too few voxels about one dug. It is not judged, and goes
    /// past the phase the burst's figures are taken over.
    pub fn refill(&mut self, Holes(plots): Holes) {
        let placed = super::placed_block();
        for &(at, _) in plots.iter().flat_map(|plot| &plot.targets) {
            self.server.edit(at, placed).expect("the edit is allowed");
        }
        pump_current(self.server, &mut self.players);
    }

    /// A voxel over each of as many columns as the desk takes edits in a tick, about the crowd's
    /// midpoint and arranged as `burst` says.
    fn burst_voxels(&mut self, burst: Burst) -> Vec<VoxelPos> {
        const ROW: i32 = 6;
        const APART: i32 = 2;
        let [x, _, z] = self.midpoint().voxel();
        let builders: Vec<(i32, i32)> = self
            .players
            .iter_mut()
            .map(|player| {
                let [x, _, z] = player.player().position.voxel();
                (x, z)
            })
            .collect();
        let count = i32::try_from(super::desk_requests_per_tick()).expect("a small cap");
        let columns: Vec<(i32, i32)> = match burst {
            Burst::Gathered => {
                (0..count).map(|n| (x + (n % ROW - ROW / 2) * APART, z + (n / ROW - count / ROW / 2) * APART)).collect()
            }
            Burst::Spread => spread_columns((x, z), &builders, usize::try_from(count).expect("a count")),
        };
        columns
            .into_iter()
            .map(|(x, z)| VoxelPos::new(x, (self.ground_top(x, z) + BURST_OVER_TOP_VOXELS).min(MAX_Y - 1), z))
            .collect()
    }

    /// Each player walks straight on, its own way round the compass, for `ticks`, the suite's span or
    /// more, so that they leave one another behind and each walks into ground that no one held, all
    /// of it held first. The steps stalled for chunks show whether the loads the content allows keep
    /// ahead of walkers who diverge.
    ///
    /// Returns the change in the network group's live-bytes floor across the walk, or `None` if a
    /// floor window went unsampled. Floors are compared rather than single instants so transient
    /// in-flight datagram buffers do not skew the figure (D-NQZOY45L24TQMRQ7).
    pub fn walk(&mut self, ticks: u64, checks: &mut Checks) -> Option<i64> {
        use mork_test_support::{Group, group_live_bytes};

        assert!(ticks >= SUITE.walk, "the walk's floor holds over the suite's span or a longer one");
        wait_for("the ground around every player to be held", || self.server.stats().residency_settled, |&held| held);
        let from: Vec<_> = self.players.iter_mut().map(|player| player.player().position).collect();
        let way = u16::try_from(65536 / self.players.len()).expect("a turn is shared among a few");
        let (before, took, inputs) = (self.server.stats(), Stopwatch::start(), self.inputs_sent());
        let mut floor = WalkFloor::new(before.ticks, ticks);
        let server = self.server;
        let peak = for_ticks(server, ticks, &mut self.players, |n, player| {
            let yaw = way * u16::try_from(n).expect("a few players");
            // Jumping, so that the hills of the terrain do not stop a walker for the run.
            player.walk_once_a_tick(MoveInput {
                forward: 127,
                strafe: 0,
                yaw,
                pitch: 0,
                jump: true,
                descend: false,
                ..MoveInput::neutral()
            });
            if n == 0 {
                floor.sample(server.stats().ticks, group_live_bytes(Group::Network));
            }
        });
        let (after, over) = (self.server.stats(), took.wall());
        let walked: Vec<f32> = self
            .players
            .iter_mut()
            .zip(&from)
            .map(|(player, from)| {
                let [x, _, z] = from.to(&player.player().position);
                x.hypot(z)
            })
            .collect();
        #[allow(clippy::cast_precision_loss)] // a few players
        let mean = walked.iter().sum::<f32>() / walked.len() as f32;
        let least = LEAST_MEAN_WALKED_M;
        let sent = bytes_sent(&before, &after);
        report("walk.mean_walked", f64::from(mean), "m");
        busiest(&before.connections, &after.connections, over).report("walk.steady");
        self.report_uplink_since("walk", (&before, &after), &inputs, checks);
        peak.report("walk.peak");
        checks.check("walk", mean >= least, || {
            format!("they walked {walked:?} m, {mean:.1} m on average, under {least:.1} m")
        });
        checks.check("walk", sent > 0, || "nothing was sent to the walkers".to_owned());
        let refused = after.inputs_refused - before.inputs_refused;
        checks.check("walk", refused == 0, || format!("{refused} inputs refused"));
        // Reported and compared, judged nowhere: where each walker is at a tick follows when the host
        // let it join and send, so whether the loads keep ahead of them all does too
        // (D-XZPKTZAKR3B25SHE).
        report("walk.steps_stalled", after.steps_stalled - before.steps_stalled, "steps");
        let growth = floor.growth();
        checks.check("walk", growth.is_some(), || "a network live-bytes floor window went unsampled".to_owned());
        growth
    }

    /// Every player leaves, and the server frees every seat.
    pub fn leave(&mut self) {
        for player in &mut self.players {
            player.disconnect();
        }
        for player in &mut self.players {
            player.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
        }
        self.wait_for_departures(0);
    }
}

/// Asks `spawn` again, after a `frame` of the players, for as long as it finds only held slots: a
/// slot freed this tick is free to take `hold_ticks + 1` ticks on, so that many asks are made again
/// at most, each counted in `retries`. What `spawn` last said is the answer.
pub fn spawn_through_the_hold<T>(
    hold_ticks: u64,
    retries: &mut u64,
    mut spawn: impl FnMut() -> Result<T, SpawnMobError>,
    mut frame: impl FnMut(),
) -> Result<T, SpawnMobError> {
    let mut waited = 0;
    loop {
        match spawn() {
            Err(SpawnMobError::Held) if waited <= hold_ticks => {
                waited += 1;
                *retries += 1;
                frame();
            }
            answer => return answer,
        }
    }
}

/// What one hunter's window (`Crowd::hunt_window`) saw: the server's figures before and after it, the
/// `perception_unavailable` counts that enclose the hunter's whole life, and its distance to the nearest player at
/// its start and its end.
struct HuntWindow {
    before: ServerStats,
    after: ServerStats,
    /// The hunt's figures over a positive multiple of `world.look_every_ticks` of its ticks, the longest seen.
    turns: Option<HuntWord>,
    unavail_before: u64,
    unavail_after: u64,
    dist_before: f32,
    dist_after: f32,
}

/// L512 as raised (`Crowd::raise_sites` or `Crowd::raise_sites_close`): its hunters and their players' pace, its
/// sites' centres, and each player's `(id, incarnation)` as clients are told of it.
pub struct Sites {
    pub horde: Horde,
    centres: [MorkPosition; 4],
    players: [(u16, u8); CROWD],
}

impl Sites {
    pub fn centres(&self) -> [MorkPosition; 4] {
        self.centres
    }
}

/// The hunters of a horde phase, which the desk spawned (`Crowd::raise_horde`), and the pace the
/// players keep among them.
pub struct Horde {
    hunters: Vec<ActorHandle>,
    /// Where the server placed each hunter when it was raised, in `hunters`'s order (`SpawnedMob::position`).
    placed: Vec<MorkPosition>,
    /// How far the farthest player stood from `centre` on any axis, `SPREAD_SLACK_M`, and for a spread horde its
    /// hunters' stroll: what it is spawned inside every client's interest by.
    margin: f32,
    layout: Layout,
    /// Where the crowd's midpoint was when the horde was raised about it.
    centre: MorkPosition,
    pace: Pace,
    /// The ticks a spawn waited for a held slot to be free, summed over the hunters.
    held_retries: u64,
}

/// Reports under `name` where the CPU of `ticks` went, in all and in the slowest of them. Each stage's mean in the
/// ticks at or over the p99 stands beside that stage's own p99, as the slowest ticks are not each stage's slowest.
/// The spin tells the processor's speed beside each tick: a tail that takes more of its own spins than the mean tick
/// did more work, and one that takes the same ran on a slower clock. No ticks, no figures.
pub(crate) fn report_tail(name: &str, ticks: &[&TickStages]) {
    if ticks.is_empty() {
        return;
    }
    let p99 = |mut values: Vec<Duration>| {
        values.sort_unstable();
        values[(values.len() * 99).div_ceil(100) - 1]
    };
    let slow = p99(ticks.iter().map(|tick| tick.busy_cpu).collect());
    let tail: Vec<&TickStages> = ticks.iter().copied().filter(|tick| tick.busy_cpu >= slow).collect();
    let mean_us = |over: &[&TickStages], of: &dyn Fn(&TickStages) -> Duration| {
        over.iter().map(|tick| of(tick).as_secs_f64()).sum::<f64>() / per(over.len() as u64, 1) * 1e6
    };
    // Against the spin beside its own tick, which compares two phases or two builds, as the processor's clock
    // differs from tick to tick.
    let mean_spins = |over: &[&TickStages], of: &dyn Fn(&TickStages) -> Duration| {
        let ratios: Vec<f64> = over
            .iter()
            .filter(|tick| !tick.spin.is_zero())
            .map(|tick| of(tick).as_secs_f64() / tick.spin.as_secs_f64())
            .collect();
        ratios.iter().sum::<f64>() / per(ratios.len() as u64, 1)
    };
    // Not `.ticks`: the harness takes a figure ending so for a phase of the scenario.
    report(&format!("{name}.tail_ticks"), tail.len() as u64, "ticks");
    report(&format!("{name}.tail.cpu"), mean_us(&tail, &|tick| tick.busy_cpu), "us");
    report(&format!("{name}.tail.cpu_spins"), mean_spins(&tail, &|tick| tick.busy_cpu), "spins");
    report(&format!("{name}.cpu.mean_spins"), mean_spins(ticks, &|tick| tick.busy_cpu), "spins");
    for stage in Stage::ALL {
        let cpu = |tick: &TickStages| tick.cpu[stage as usize];
        report(&format!("{name}.tail.{}", stage.name()), mean_us(&tail, &cpu), "us");
        report(&format!("{name}.tail.{}_spins", stage.name()), mean_spins(&tail, &cpu), "spins");
        report(&format!("{name}.{}.mean", stage.name()), mean_us(ticks, &cpu), "us");
        report(&format!("{name}.{}.mean_spins", stage.name()), mean_spins(ticks, &cpu), "spins");
        let own = p99(ticks.iter().map(|tick| cpu(tick)).collect());
        report(&format!("{name}.{}.p99", stage.name()), own.as_micros(), "us");
    }
    let mut spins: Vec<Duration> = ticks.iter().map(|tick| tick.spin).collect();
    spins.sort_unstable();
    let most_lit = ticks.iter().map(|tick| tick.lit).max().unwrap_or(0);
    report(&format!("{name}.light.most_in_a_tick"), most_lit, "lights");
    report(&format!("{name}.spin.p50"), spins[spins.len() / 2].as_micros(), "us");
    report(&format!("{name}.tail.spin"), mean_us(&tail, &|tick| tick.spin), "us");
}

/// Reports under `name` where the CPU of the ticks of `phase` went (`report_tail`), from `log`, which was kept
/// since before the horde was raised.
pub fn report_stages(name: &str, log: &StageLog, phase: RangeInclusive<u64>, counted: u64, checks: &mut Checks) {
    let ticks: Vec<&TickStages> = log.ticks().iter().filter(|tick| phase.contains(&tick.tick)).collect();
    // These are the ticks the phase's own figures are of, or the two say nothing of one another. Two apart at
    // most: a reading may fall while a tick is being counted, and have it in the range and not yet in the count,
    // or the other way about, once at each end of the phase.
    checks.check(name, (ticks.len() as u64).abs_diff(counted) <= 2, || {
        format!("the stages of {} ticks were kept, of {counted} counted", ticks.len())
    });
    if ticks.is_empty() {
        return;
    }
    report_tail(name, &ticks);
}

/// Reports an unjudged phase's tick CPU (`stage_cpu.{median,99th,max}`) and stage tail (`report_tail`), as
/// `p256.control` does: emits no `.ticks` or `.tick.cpu.*` figure and checks nothing, so nothing of it can fail
/// the scenario.
pub fn report_unjudged_times(name: &str, log: &StageLog, phase: RangeInclusive<u64>) {
    let ticks: Vec<&TickStages> = log.ticks().iter().filter(|tick| phase.contains(&tick.tick)).collect();
    if ticks.is_empty() {
        return;
    }
    let mut cpu: Vec<u128> = ticks.iter().map(|tick| tick.busy_cpu.as_micros()).collect();
    cpu.sort_unstable();
    let share = |hundredths: usize| {
        let at = (cpu.len() * hundredths).div_ceil(100).saturating_sub(1);
        u64::try_from(cpu.get(at).copied().unwrap_or(0)).expect("a tick's microseconds")
    };
    for (figure, hundredths) in [("median", 50), ("99th", 99), ("max", 100)] {
        report(&format!("{name}.stage_cpu.{figure}"), share(hundredths), "us");
    }
    report_tail(name, &ticks);
}

impl Horde {
    /// The (id, incarnation) of each hunter, as a client is told of it.
    fn expected(&self) -> Vec<(u16, u8)> {
        self.hunters.iter().map(|hunter| (hunter.id, hunter.incarnation())).collect()
    }

    /// What the layout owes, of the hold's `(hunting, waiting, unwanted, counted)` mob-ticks and ticks.
    ///
    /// A reached horde stands where the sim steps it, so a cheap tick is no frozen horde: no
    /// mob-tick waited for its ground over the span, and fewer went unwanted than one hunter has in
    /// it, since a hunt and its players move, and one at the edge of their reach may be out of it for
    /// a tick. How many held a target is reported (`hunters.active`), not judged; nor is either count
    /// of a concentrated or a stood horde (`mobs.waiting`, `mobs.unwanted`), though some hunter must hold a
    /// target.
    /// A spread one is mostly past the sim's reach, where no mob is stepped in full, and says so in its
    /// figures, not its checks: it is the told wire's load, and neither where its hunters stroll nor
    /// how evenly is judged.
    fn check_layout(
        &self,
        name: &str,
        (hunting, waiting, unwanted, counted): (u64, u64, u64, u64),
        checks: &mut Checks,
    ) {
        let hunters = self.hunters.len() as u64;
        match self.layout {
            Layout::Concentrated | Layout::Stood | Layout::StoodApart => {
                checks.check(name, hunting > 0, || format!("none of {hunters} hunters held a target"));
            }
            Layout::Reached => {
                checks.check(name, waiting == 0 && unwanted < counted, || {
                    format!(
                        "of {} mob-ticks, {waiting} waited for their ground and {unwanted} were not wanted, \
                         where every hunter was placed where it is stepped",
                        hunters * counted
                    )
                });
            }
            Layout::Spread | Layout::SpreadEven => {}
        }
    }
}

/// What one client of an L512 site was told over the samples of a hold: counts a sample only when the client's
/// newest tick moves past `last_tick`, tracks the longest gap without a newer tick (bounded by `world.told.expiry_ticks`),
/// and checks exact `(id, incarnation)` set equality against its own site's actors (`expected`, sorted).
pub struct SiteHearing {
    last_tick: u64,
    pub samples: u64,
    pub longest_silence: u64,
    pub lacking: u64,
    pub foreign: u64,
    pub fewest: usize,
    pub most: usize,
    pub first_lacking: Option<(u64, u16, u8)>,
    pub first_foreign: Option<(u64, u16, u8)>,
}

impl SiteHearing {
    pub fn new(start_tick: u64) -> Self {
        Self {
            last_tick: start_tick,
            samples: 0,
            longest_silence: 0,
            lacking: 0,
            foreign: 0,
            fewest: usize::MAX,
            most: 0,
            first_lacking: None,
            first_foreign: None,
        }
    }

    pub fn note(&mut self, newest: u64, actors: impl ExactSizeIterator<Item = (u16, u8)>, expected: &[(u16, u8)]) {
        if newest <= self.last_tick {
            return;
        }
        self.longest_silence = self.longest_silence.max(newest - self.last_tick);
        self.last_tick = newest;
        let count = actors.len();
        let mut seen = vec![false; expected.len()];
        let mut has_foreign = false;
        for pair in actors {
            if let Ok(index) = expected.binary_search(&pair) {
                if seen[index] {
                    has_foreign = true;
                    self.first_foreign.get_or_insert((newest, pair.0, pair.1));
                } else {
                    seen[index] = true;
                }
            } else {
                has_foreign = true;
                self.first_foreign.get_or_insert((newest, pair.0, pair.1));
            }
        }
        if let Some(missing) = seen.iter().position(|&found| !found) {
            let (id, incarnation) = expected[missing];
            self.lacking += 1;
            self.first_lacking.get_or_insert((newest, id, incarnation));
        }
        self.foreign += u64::from(has_foreign);
        self.samples += 1;
        (self.fewest, self.most) = (self.fewest.min(count), self.most.max(count));
    }

    fn sample(&mut self, player: &mut ScriptedClient, expected: &[(u16, u8)]) {
        let (newest, told) = player.told_actors();
        self.note(newest, told.iter().map(|(_, wire)| (wire.id, wire.incarnation)), expected);
    }

    pub fn finish(&mut self, end_tick: u64) {
        self.longest_silence = self.longest_silence.max(end_tick.saturating_sub(self.last_tick));
    }
}

/// What a client's told set held over the samples of a window.
struct Hearing {
    samples: u64,
    /// The most ticks any told actor's word was behind the client's newest tick.
    oldest: u64,
    /// The samples that lacked an expected actor (or held it as another incarnation).
    lacking: u64,
    /// The fewest and the most actors a sample held.
    fewest: usize,
    most: usize,
    /// The samples the floor interval holds, those of whole windows.
    windows: FloorWindows,
    /// Which of the expected actors the last sample held, and how many times one held was no longer.
    held: Vec<bool>,
    lost: u64,
}

impl Hearing {
    fn new(floor: u64) -> Self {
        Self {
            samples: 0,
            oldest: 0,
            lacking: 0,
            fewest: usize::MAX,
            most: 0,
            windows: FloorWindows::new(floor),
            held: Vec::new(),
            lost: 0,
        }
    }

    /// Notes `player`'s told set, which must hold each of the `expected` (id, incarnation) pairs, with the server's
    /// skipped periods read after it.
    fn sample(&mut self, player: &mut ScriptedClient, expected: &[(u16, u8)], server: &Server) {
        let (newest, told) = player.told_actors();
        self.held.resize(expected.len(), false);
        let mut missing = false;
        for (&(id, incarnation), held) in expected.iter().zip(&mut self.held) {
            let now = told.iter().any(|(_, wire)| (wire.id, wire.incarnation) == (id, incarnation));
            self.lost += u64::from(*held && !now);
            (*held, missing) = (now, missing || !now);
        }
        self.samples += 1;
        self.lacking += u64::from(missing);
        let silence = told.iter().map(|(word, _)| newest - word).max().unwrap_or(0);
        self.oldest = self.oldest.max(silence);
        self.windows.note_under(newest, silence, player.told_complete(), server);
        (self.fewest, self.most) = (self.fewest.min(told.len()), self.most.max(told.len()));
    }
}

/// Ticks of a leg the players pace before they turn back.
pub const PACE_LEG_TICKS: u64 = 30;
/// A half turn of the yaw's `u16`.
const HALF_TURN: u16 = 1 << 15;

/// The players walking, each its own way round the compass for a leg and then back the way it came,
/// jumping as `Crowd::walk` does: they keep moving, so that the light of a target that moved is
/// flooded again every tick, and stay within a few metres of where they gathered, so that the
/// ground under the hunters stays held (the walk's players would leave it behind).
///
/// A pace that is `still` has the players stand where they are instead, as a leg that ends in a pit
/// or at a ledge does not come back, and the pace drifts.
struct Pace {
    /// The inputs each player has sent, which say how far along its leg it is.
    sent: Vec<u64>,
    still: bool,
}

impl Pace {
    fn new(players: usize, still: bool) -> Self {
        Self { sent: vec![0; players], still }
    }

    /// Which way player `n` sets out along its leg.
    fn way(&self, n: usize) -> u16 {
        let way = u16::try_from(65536 / self.sent.len()).expect("a turn is shared among a few");
        way * u16::try_from(n).expect("a few players")
    }

    /// The two ends of the leg player `n` paces, which it is at `position` on; a player standing
    /// still has both where it is.
    #[allow(clippy::cast_precision_loss)] // ticks of a leg
    fn ends(&self, n: usize, position: &MorkPosition) -> [MorkPosition; 2] {
        if self.still {
            return [*position; 2];
        }
        let metres_a_tick = super::player_habitus().walk_speed / TICK_HZ as f32;
        let (leg, along) = (self.sent[n] / PACE_LEG_TICKS, self.sent[n] % PACE_LEG_TICKS);
        let walked = if leg.is_multiple_of(2) { along } else { PACE_LEG_TICKS - along };
        let (sin, cos) = (f32::from(self.way(n)) / 65536.0 * std::f32::consts::TAU).sin_cos();
        [0, PACE_LEG_TICKS].map(|at| {
            let metres = (at as f32 - walked as f32) * metres_a_tick;
            position.moved([sin * metres, 0.0, cos * metres]).expect("in the world")
        })
    }

    /// Player `n` offers its input for the next tick, unless it has done so.
    fn step(&mut self, n: usize, player: &mut ScriptedClient) {
        if self.still {
            player.walk_once_a_tick(MoveInput::default());
            return;
        }
        let outward = (self.sent[n] / PACE_LEG_TICKS).is_multiple_of(2);
        let yaw = self.way(n).wrapping_add(if outward { 0 } else { HALF_TURN });
        let input =
            MoveInput { forward: 127, strafe: 0, yaw, pitch: 0, jump: true, descend: false, ..MoveInput::neutral() };
        if player.walk_once_a_tick(input) {
            self.sent[n] += 1;
        }
    }

    /// Every player steps once.
    fn frame(&mut self, players: &mut [ScriptedClient]) {
        for (n, player) in players.iter_mut().enumerate() {
            self.step(n, player);
        }
    }
}

/// Where place `n` of `count` of a concentrated horde lies, in metres from the crowd's midpoint: on
/// a spiral that spreads the places evenly over the ground between `HORDE_NEAR_M` and
/// `HORDE_FAR_M`, within the sim's reach and inside the sight of a hunter facing the crowd (a 120°
/// field of view ahead of it).
#[allow(clippy::cast_precision_loss)] // a few hunters
fn horde_place(n: usize, count: usize) -> [f32; 2] {
    /// The angle between one hunter and the next, which no number of them lines up.
    const GOLDEN_ANGLE: f32 = 2.399_963_2;
    let share = (n as f32 + 0.5) / count as f32;
    let metres = HORDE_NEAR_M + (HORDE_FAR_M - HORDE_NEAR_M) * share.sqrt();
    let turn = n as f32 * GOLDEN_ANGLE;
    [metres * turn.sin(), metres * turn.cos()]
}

/// One square cell of the ground a spread horde stands over, in metres from the crowd's midpoint.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    /// The corner nearest the negative axes.
    pub min: [f32; 2],
    pub side: f32,
}

impl Cell {
    /// The `k`th place tried in the cell: the middle first, then a low-discrepancy sequence that
    /// covers the cell however few of them are tried.
    #[allow(clippy::cast_precision_loss)] // a few tries
    pub fn candidate(self, k: usize) -> [f32; 2] {
        /// The plastic number's reciprocal powers, whose fractional multiples fill a square evenly.
        const STEP: [f32; 2] = [0.754_877_7, 0.569_840_3];
        std::array::from_fn(|axis| self.min[axis] + self.side * (0.5 + k as f32 * STEP[axis]).fract())
    }

    /// Whether a hunter `offset` (x, y, z) metres from the midpoint stands in the cell.
    pub fn holds(self, offset: [f32; 3]) -> bool {
        [offset[0], offset[2]].iter().zip(self.min).all(|(at, min)| (min..=min + self.side).contains(at))
    }
}

/// How many hunters of a spread horde stand in each cell (`count_spread_cells`).
#[derive(Debug, PartialEq, Eq)]
pub struct SpreadCounts {
    pub per_cell: Vec<usize>,
    pub outside: usize,
}

impl SpreadCounts {
    pub fn holding_one(&self) -> usize {
        self.per_cell.iter().filter(|&&count| count == 1).count()
    }

    pub fn empty(&self) -> usize {
        self.per_cell.iter().filter(|&&count| count == 0).count()
    }

    pub fn overfull(&self) -> usize {
        self.per_cell.iter().filter(|&&count| count > 1).count()
    }
}

#[derive(Clone, Copy)]
enum SpreadTarget<'a> {
    /// Any cell of `Layout::Spread`: closed bounds `cell.holds(offset)` (R128 stays as it is).
    Loose(Cell),
    /// One specific cell `index` of `Layout::SpreadEven`, matched by `spread_cell_of` so a shared interior border
    /// never crosses between placement and `count_spread_cells`.
    Exact { cells: &'a [Cell], index: usize },
}

impl SpreadTarget<'_> {
    fn holds(self, offset: [f32; 3]) -> bool {
        match self {
            Self::Loose(cell) => cell.holds(offset),
            Self::Exact { cells, index } => spread_cell_of(cells, offset) == Some(index),
        }
    }
}

/// The unique index in `cells` containing `offset` (`[dx, dy, dz]` from the horde's midpoint): half-open
/// `[min, min + side)` first so a shared interior border belongs to one cell, then closed `[min, min + side]`
/// for the grid's far outer edge.
pub fn spread_cell_of(cells: &[Cell], offset: [f32; 3]) -> Option<usize> {
    let inside = |half_open: bool| {
        cells.iter().position(|cell| {
            [offset[0], offset[2]].iter().zip(cell.min).all(|(&at, min)| {
                let max = min + cell.side;
                at >= min && if half_open { at < max } else { at <= max }
            })
        })
    };
    inside(true).or_else(|| inside(false))
}

/// Counts how many `offsets` (each `[dx, dy, dz]` from the horde's midpoint) stand in each of `cells`.
/// Each offset is counted in at most one cell (`spread_cell_of`), so a hunter on a shared border is never counted
/// twice.
pub fn count_spread_cells(cells: &[Cell], offsets: &[[f32; 3]]) -> SpreadCounts {
    let mut per_cell = vec![0_usize; cells.len()];
    let mut outside = 0_usize;
    for &offset in offsets {
        if let Some(cell) = spread_cell_of(cells, offset) {
            per_cell[cell] += 1;
        } else {
            outside += 1;
        }
    }
    SpreadCounts { per_cell, outside }
}

/// The cells of the square a spread horde of `count` stands over, one a hunter: the horizontal interest
/// `horizontal_m` (`Interest::rank` tests each axis apart) less `margin` on every side, cut into the fewest equal
/// cells a side that number `count`, less the ones nearest the middle, where the crowd stands, when the grid holds
/// more.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few cells
pub fn spread_cells_for(count: usize, margin: f32, horizontal_m: u32) -> Vec<Cell> {
    let half = horizontal_m as f32 - margin;
    let side_cells = (count as f32).sqrt().ceil() as usize;
    let side = 2.0 * half / side_cells as f32;
    let line = |n: usize| -half + side * n as f32;
    let mut cells: Vec<Cell> = (0..side_cells * side_cells)
        .map(|n| Cell { min: [line(n % side_cells), line(n / side_cells)], side })
        .collect();
    let from_middle = |cell: &Cell| (cell.min[0] + cell.side / 2.0).hypot(cell.min[1] + cell.side / 2.0);
    cells.sort_by(|a, b| from_middle(b).total_cmp(&from_middle(a)));
    cells.truncate(count);
    cells
}

fn spread_cells(count: usize, margin: f32) -> Vec<Cell> {
    spread_cells_for(count, margin, super::server_content().world.interest.horizontal_m)
}

/// Whether all the ground a spread horde's hunter may stroll over from the voxel column `[x, z]` where it stands,
/// within `wander_radius`, lies within every client's vertical interest (`±(vertical_m - (margin - wander_radius))`):
/// a hunter walks off a ledge or climbs a slope as far as the ground goes, read as worldgen's topmost solid voxel.
pub fn ground_stays_within_at(
    ground: &Ground,
    centre: &MorkPosition,
    column: [i32; 2],
    bounds: (u32, f32, f32),
) -> bool {
    ground_stays_within_with(centre, column, bounds, |x, z| ground.top(x, z))
}

/// Like `ground_stays_within_at`, reading each column's topmost solid voxel through `column_top` (so offline seed
/// checks can cache repeated lookups across shifted midpoints).
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // a few metres of voxels
pub fn ground_stays_within_with(
    centre: &MorkPosition,
    [x, z]: [i32; 2],
    (vertical_m, margin, wander_radius): (u32, f32, f32),
    mut column_top: impl FnMut(i32, i32) -> i32,
) -> bool {
    let radius = wander_radius / VOXEL_METRES;
    let reach = radius.ceil() as i32;
    // The margin's stroll is for where a hunter walks to; the wander ground itself is judged on both sides.
    let bound = vertical_m as f32 - (margin - wander_radius);
    (-reach..=reach)
        .flat_map(|dx| (-reach..=reach).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx as f32).hypot(dz as f32) <= radius)
        .all(|(dx, dz)| {
            let (x, z) = (x + dx, z + dz);
            let top = column_top(x, z);
            let ground = centre.to(&MorkPosition::of_voxel_centre([x, top, z]))[1] + VOXEL_METRES / 2.0;
            (-bound..=bound).contains(&ground)
        })
}

fn ground_stays_within(horde: &Horde, seed: u64, column: [i32; 2]) -> bool {
    let vertical_m = super::server_content().world.interest.vertical_m;
    ground_stays_within_at(
        &super::ground::here(seed),
        &horde.centre,
        column,
        (vertical_m, horde.margin, wander_radius_m()),
    )
}

/// Standing-ground heights (`column_top + 1`) across a close group's `HORDE_FAR_M` disk around `column`.
#[derive(Clone, Copy, Debug)]
pub struct CloseRing {
    pub column: [i32; 2],
    pub centre_y: i32,
    pub lowest_y: i32,
    pub highest_y: i32,
}

impl CloseRing {
    /// Total vertical relief of the close ring, in voxels.
    pub const fn relief(self) -> i32 {
        self.highest_y - self.lowest_y
    }

    /// Worst vertical distance in voxels above or below `centre_y`.
    pub fn max_from_centre(self) -> i32 {
        (self.highest_y - self.centre_y).max(self.centre_y - self.lowest_y)
    }

    /// Worst vertical chunk difference between `centre_y` and any column in the close ring.
    pub fn chunk_gap(self) -> i32 {
        let edge = i32::try_from(EDGE).expect("chunk edge fits");
        let c = self.centre_y.div_euclid(edge);
        (self.highest_y.div_euclid(edge) - c).max(c - self.lowest_y.div_euclid(edge))
    }
}

/// Reads the ground's top across every column inside the `HORDE_FAR_M` disk around `[cx, cz]`.
#[allow(clippy::cast_possible_truncation)] // metres to voxels
pub fn close_ring_at(ground: &Ground, [cx, cz]: [i32; 2]) -> CloseRing {
    let ring_vox = (HORDE_FAR_M / VOXEL_METRES).ceil() as i32;
    let centre_y = ground.top(cx, cz) + 1;
    let (mut lowest_y, mut highest_y) = (centre_y, centre_y);
    for dx in -ring_vox..=ring_vox {
        for dz in -ring_vox..=ring_vox {
            if dx * dx + dz * dz <= ring_vox * ring_vox {
                let y = ground.top(cx + dx, cz + dz) + 1;
                lowest_y = lowest_y.min(y);
                highest_y = highest_y.max(y);
            }
        }
    }
    CloseRing { column: [cx, cz], centre_y, lowest_y, highest_y }
}

/// Chooses the column within `±CLOSE_SEARCH_M` (on each horizontal axis) of `site_centre`, on the coarse
/// `CLOSE_SEARCH_STEP_VOXELS` (half-chunk) grid, whose `HORDE_FAR_M` close ring has the least vertical relief
/// (`highest_y - lowest_y`), breaking ties by worst height offset from the centre and then horizontal distance to
/// `site_centre`. Deterministic function of `seed` and `site_centre`.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)] // small voxel radii
pub fn level_close_centre(ground: &Ground, site_centre: &MorkPosition) -> MorkPosition {
    let [cx, _, cz] = site_centre.voxel();
    let reach_vox = (CLOSE_SEARCH_M / VOXEL_METRES).floor() as i32;
    let ring_vox = (HORDE_FAR_M / VOXEL_METRES).ceil() as i32;
    let pad = reach_vox + ring_vox;
    let side = (2 * pad + 1) as usize;
    let mut heights = vec![0_i32; side * side];
    for ix in 0..side {
        for iz in 0..side {
            let x = cx - pad + ix as i32;
            let z = cz - pad + iz as i32;
            heights[ix * side + iz] = ground.top(x, z) + 1;
        }
    }
    let at = |dx: i32, dz: i32| heights[(dx + pad) as usize * side + (dz + pad) as usize];
    let mut best: Option<([i32; 3], [i32; 3])> = None;
    let mut ox = -reach_vox;
    while ox <= reach_vox {
        let mut oz = -reach_vox;
        while oz <= reach_vox {
            let cy = at(ox, oz);
            let (mut lo, mut hi) = (cy, cy);
            for dx in -ring_vox..=ring_vox {
                for dz in -ring_vox..=ring_vox {
                    if dx * dx + dz * dz <= ring_vox * ring_vox {
                        let y = at(ox + dx, oz + dz);
                        lo = lo.min(y);
                        hi = hi.max(y);
                    }
                }
            }
            let key = [hi - lo, (hi - cy).max(cy - lo), ox * ox + oz * oz];
            if best.is_none_or(|(best_key, _)| key < best_key) {
                best = Some((key, [ox, cy, oz]));
            }
            oz += CLOSE_SEARCH_STEP_VOXELS;
        }
        ox += CLOSE_SEARCH_STEP_VOXELS;
    }
    let (_, [ox, cy, oz]) = best.expect("search grid is non-empty");
    MorkPosition::of_voxel_centre([cx + ox, cy, cz + oz])
}

/// Picks the level close-group centre within `±CLOSE_SEARCH_M` of each L512 site centre.
pub fn level_close_centres(ground: &Ground, centres: [MorkPosition; 4]) -> [MorkPosition; 4] {
    centres.map(|centre| level_close_centre(ground, &centre))
}

/// `total` of each of `over`, as a mean; none over a span of none.
#[allow(clippy::cast_precision_loss)] // counts of a run
fn per(total: u64, over: u64) -> f64 {
    total as f64 / over.max(1) as f64
}

/// How much of the mobs' work a span held, reported under `name`: a crowd that is not stepped makes a cheap tick
/// that keeps every budget, so the share of its mob-ticks stepped in full stands beside what the reduced tier did for
/// the rest.
fn report_work(name: &str, before: &ServerStats, after: &ServerStats) {
    if let Some(share) = full_share(before, after) {
        report(&format!("{name}.mobs.full_share"), share, "share");
    }
    report(&format!("{name}.reduced.turns"), after.reduced_turns - before.reduced_turns, "turns");
    report(&format!("{name}.reduced.reads"), after.reduced_reads - before.reduced_reads, "voxels");
    report(&format!("{name}.reduced.walked"), (after.reduced_walked_mm - before.reduced_walked_mm) / 1000, "m");
}

/// The share of the mob-ticks between two readings that were stepped in full; none where there was no mob.
fn full_share(before: &ServerStats, after: &ServerStats) -> Option<f64> {
    let states = after.mob_states.since(&before.mob_states);
    (states.mob_ticks() > 0).then(|| per(states.full_steps(), states.mob_ticks()))
}

/// The least share of its mob-ticks a crowd that stands among its hunters has stepped in full.
const FULL_SHARE_LEAST: f64 = 0.98;

/// The share `l512` had on the trial's ground, which stepped a sixth fewer mobs in full than the old ground: the fault
/// its floor is for.
pub const TRIAL_SITES_SHARE: f64 = 0.147;

/// How far chance moves the share of one run of `l512`, as its standard deviation: players who jump on slopes drift
/// into other chunks, and counting for longer does not even it out.
const SITES_SHARE_SWING: f64 = 0.0025;

/// The least share of its mob-ticks one run of `l512` has stepped in full, most of whose mobs are past the sim's reach:
/// high enough to catch the trial's fault, low enough that chance does not fail a good ground. That a ground gives nine
/// tenths of the old one's share is judged by the means of four runs of each, which one run is too uncertain for.
pub const SITES_SHARE_LEAST: f64 = TRIAL_SITES_SHARE + 2.0 * SITES_SHARE_SWING;

/// Holds a measured run to `least` for the `share` of its mob-ticks that were stepped in full.
pub fn check_full_share(name: &str, share: Option<f64>, least: f64, checks: &mut Checks) {
    let share = share.unwrap_or(0.0);
    checks.check_measured(name, share >= least, || {
        format!("{share:.3} of the mob-ticks were stepped in full, under {least:.3}")
    });
}

/// The players' builds that changed the world between two readings, and the voxels they changed, which on natural
/// ground are not the same count.
pub fn builds_between(before: &ServerStats, after: &ServerStats) -> (u64, u64) {
    let built = |stats: &ServerStats| stats.breaks_applied + stats.placings_applied;
    (built(after) - built(before), edits_between(before, after, EditCause::Player))
}

/// Holds an edit burst to the work it means: each of the desk's `asked` edits changed its voxel (`changed`), as one
/// that found it as it wanted it cost the burst nothing, and on a floor laid for them the players' builds changed one
/// voxel each. Reports and returns the builds and the desk's voxels between the window's two readings.
fn check_burst_work(
    edits: &EditBurst<'_>,
    (before, after): (&ServerStats, &ServerStats),
    (asked, changed): (u64, u64),
    checks: &mut Checks,
) -> (u64, u64) {
    let (name, (builds, voxels)) = (edits.name, builds_between(before, after));
    let by_desk = edits_between(before, after, EditCause::Desk);
    report(&format!("{name}.player_builds"), builds, "builds");
    report(&format!("{name}.player_voxels"), voxels, "voxels");
    report(&format!("{name}.desk_voxels"), by_desk, "voxels");
    checks.check(name, changed == asked, || format!("the desk asked for {asked} edits and {changed} voxels changed"));
    checks.check(name, !edits.laid || builds.abs_diff(voxels) * 20 <= builds, || {
        format!("{builds} builds on a laid floor changed {voxels} voxels: the floor was not there")
    });
    (builds, by_desk)
}

/// The voxels the edits of `cause` changed between two readings.
pub fn edits_between(before: &ServerStats, after: &ServerStats, cause: EditCause) -> u64 {
    after.edits_by_cause[cause as usize] - before.edits_by_cause[cause as usize]
}

/// Where the mobs stood over a span of `ticks` and what the pack's push read, reported under `name` beside the
/// tick's own figures, and what navigation did where the hunters navigate.
fn report_pursuit(name: &str, before_all: &ServerStats, after_all: &ServerStats, ticks: u64) {
    report_work(name, before_all, after_all);
    let states = after_all.mob_states.since(&before_all.mob_states);
    for state in MobState::ALL {
        report(&format!("{name}.state.{}", state.name()), per(states.of(state), ticks), "mobs");
    }
    // The pack's push: candidates read a tick, which the content bounds at the hunters times its candidates.
    let (unpushed, pushed) = (&before_all.spacing, &after_all.spacing);
    report(
        &format!("{name}.spacing.candidates_per_tick"),
        per(pushed.candidates - unpushed.candidates, ticks),
        "reads",
    );
    // Of the pursuer-ticks that read the pack, those the push was left out for, at a passage one lane wide.
    report(&format!("{name}.spacing.spared_per_tick"), per(pushed.spared - unpushed.spared, ticks), "pushes");
}

/// The viewer: one client at the client's own view distance.
pub struct Viewer {
    pub client: ScriptedClient,
    pub view: View,
}

impl Viewer {
    pub fn start() -> Self {
        Self { client: ScriptedClient::start(None), view: super::client_view_distance() }
    }

    /// Leaves, and waits for the server to close the session.
    pub fn leave(&mut self) {
        self.client.disconnect();
        self.client.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    }

    /// Joins, alone, and stands until the view distance is drawn, timing the join to every chunk
    /// held in its steps (`ScriptedClient::join`, `stepping`, and `Opening`), with the meshing
    /// tail reported beside it.
    pub fn join(&mut self, server: &Server) {
        let client = &mut self.client;
        let mut join = client.enter(server.local_addr());
        client.stepping();
        join.lap("stepping");
        let meshing_tail = open(client, &mut join, self.view, ScriptedClient::stand);
        Opened { join, meshing_tail }.report_viewer();
        self.joined();
    }

    /// Reports what opening the view distance cost the client, once every chunk is drawn (the
    /// judged join through `held` plus the meshing tail): its inputs' latency, if it sent any
    /// while the view distance arrived, its pump's CPU over that time, and the session the view
    /// distance takes; and the workers' CPU on every job across the whole opening, the meshing tail
    /// included, which `join_to_playable` no longer judges, with their jobs and counts printed. The
    /// workers' CPU says where the opening's time went, so it is in seconds, which a comparison
    /// shows and never flags: flagged, a run whose join holds would need a confirming run over the
    /// account alone.
    pub fn joined(&mut self) {
        let (spec, _, view_distance) = self.view;
        println!("viewer view distance: {view_distance:?} chunks");
        let client = &mut self.client;
        let latency = client.take_input_latency();
        if !latency.is_empty() {
            Spread::of(latency).report("viewer.join.input_latency");
        }
        report("viewer.session.bytes", client.session_bytes(), "bytes");
        report("viewer.session.tables_bytes", Tables::bytes(&spec).expect("the spec is accepted"), "bytes");
        let pump = client.pump_timing();
        report("viewer.join.pump.p99_high", pump.p99_high_us, "us");
        let (jobs, _) = client.worker_timings();
        report("viewer.workers.cpu", jobs.total().as_secs_f64(), "s");
        let (world, workers) = {
            let view = client.view();
            (view.world, view.workers)
        };
        println!(
            "viewer join: pump {pump}; mesh jobs {}; column jobs {}; {world:?}; {workers:?}",
            client.mesh_timing(),
            client.column_timing()
        );
    }

    /// The view distance walked in a straight line, `WALKED_CHUNKS` chunks of `FRAMES_PER_CHUNK`
    /// frames each, with `each_frame` done on every frame besides: the chunks of each step arrive
    /// while the client draws, within its session, and the pump that takes them stays within a
    /// system's share of the frame.
    pub fn walk(&mut self, server: &Server, checks: &mut Checks, mut each_frame: impl FnMut()) {
        let (spec, start, view_distance) = self.view;
        let client = &mut self.client;
        client.take_input_latency();
        let first = client.view().world;
        let mut peak = PeakRate::start(server, PEAK_FRAMES);
        let mut most_pages = first.pages_live;
        let mut frame = |client: &mut ScriptedClient| {
            client.walk_once_a_tick(MoveInput::default());
            let world = client.view().world;
            most_pages = most_pages.max(world.pages_live);
            each_frame();
            peak.frame(server);
            std::thread::sleep(FRAME); // wall: pace
            world
        };
        let (mut missing_at_step, mut looks) = (Vec::new(), Vec::new());
        for step in 1..=WALKED_CHUNKS {
            // Saying where it looks from is a system of the client's frame too, reported rather than
            // held to a p99 that six samples cannot show.
            let looking = Stopwatch::start();
            client.look_from(ChunkPos::new(start.x + step, start.y, start.z), view_distance);
            looks.push(looking.wall());
            let mut world = first;
            for _ in 0..FRAMES_PER_CHUNK {
                world = frame(client);
            }
            missing_at_step.push(world.view_distance_chunks - world.view_distance_meshed);
        }
        let (mut guard, mut frames_behind) = (HangGuard::start(), 0_u32);
        loop {
            let world = frame(client);
            if is_drawn(&world) {
                break;
            }
            frames_behind += 1;
            guard.saw(drawn(&world));
            guard.check("the view distance to arrive after the walk");
        }
        let (world, workers, pumps) = {
            let view = client.view();
            (view.world, view.workers, view.pumps)
        };
        let pump = client.pump_timing();
        report("viewer.walk.frames_behind", frames_behind, "frames");
        report("viewer.pump.p99_high", pump.p99_high_us, "us");
        peak.peak().report("viewer.walk.peak");
        Spread::of(client.take_input_latency()).report("viewer.walk.input_latency");
        Spread::of(looks).report("viewer.walk.look_from");
        report("viewer.pages_live.drawn", first.pages_live, "pages");
        report("viewer.pages_live.most", most_pages, "pages");
        println!(
            "viewer walk: chunks of the view distance not drawn as each step ended {missing_at_step:?}; pump {pump}; \
             mesh jobs {}; column jobs {}",
            client.mesh_timing(),
            client.column_timing()
        );
        checks.check("viewer.walk", world.wants_refused == 0, || {
            format!("the server refused {} of what the view distance wants", world.wants_refused)
        });
        checks.check(
            "viewer.walk",
            world.chunks_wanted <= spec.resident_chunks && world.columns_held <= spec.columns,
            || format!("{} chunks wanted and {} columns held, past {spec:?}", world.chunks_wanted, world.columns_held),
        );
        checks.check("viewer.walk", world.chunks_let_go > 0, || "the walk let no chunk go".to_owned());
        checks.check("viewer.walk", pump.count == pumps, || {
            format!("the API thread's CPU went unread on some pumps: {pump}")
        });
        checks.check("viewer.walk", workers.out_of_pages == 0, || "the session's pages ran out on the walk".to_owned());
    }

    /// The server edits the chunk the viewer looks from, and the client lights and meshes it again,
    /// in frames counted from the one the edit arrives on, so that the link's latency is not in them:
    /// a figure, which the measured run holds to its budget (trials.json's `world.edit_drawn`). The
    /// surface it edits has faces to draw.
    pub fn edit_drawn(&mut self, server: &Server, checks: &mut Checks) {
        let client = &mut self.client;
        let (_, start, _) = self.view;
        checks.check("viewer.edit_drawn", client.live_pages() > 0, || "the surface has no faces to draw".to_owned());
        let centre = ChunkPos::new(start.x + WALKED_CHUNKS, start.y, start.z);
        let at = VoxelPos::new(centre.x * 16 + 5, centre.y * 16 + 5, centre.z * 16 + 5);
        let edit = server.edit(at, super::lamp()).expect("the edit is allowed").expect("the voxel was not a lamp");
        client.frames_until(FRAME, SETTLE_FRAMES, |client| {
            client.held(centre).is_some_and(|(state, _)| state.version >= edit.version)
        });
        let frames = client.frames_until(FRAME, SETTLE_FRAMES, |client| {
            client.mesh_version(centre).is_some_and(|version| version >= edit.version)
        });
        report("viewer.edit_drawn.frames", frames, "frames");
    }
}

/// The middles of the `count` chunk columns nearest `(x, z)` that no voxel of lies within a
/// build's reach of it.
fn spread_columns((x, z): (i32, i32), builders: &[(i32, i32)], count: usize) -> Vec<(i32, i32)> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // a chunk's edge
    const SIDE: i32 = EDGE as i32;
    const RING: i32 = 3;
    let gap = |at: i32, chunk: i32| (chunk * SIDE - at).max(at - (chunk * SIDE + SIDE - 1)).max(0);
    let (cx, cz) = (x.div_euclid(SIDE), z.div_euclid(SIDE));
    let mut found: Vec<(i32, (i32, i32))> = (cx - RING..=cx + RING)
        .flat_map(|chunk_x| (cz - RING..=cz + RING).map(move |chunk_z| (chunk_x, chunk_z)))
        .filter_map(|(chunk_x, chunk_z)| {
            let (dx, dz) = (gap(x, chunk_x), gap(z, chunk_z));
            let middle = (chunk_x * SIDE + SIDE / 2, chunk_z * SIDE + SIDE / 2);
            let clear = builders.iter().all(|&(x, z)| gap(x, chunk_x).max(gap(z, chunk_z)) > BUILD_REACH_VOXELS);
            clear.then_some((dx * dx + dz * dz, middle))
        })
        .collect();
    found.sort_unstable();
    assert!(found.len() >= count, "{} chunk columns lie out of reach, under the {count} asked", found.len());
    found.into_iter().take(count).map(|(_, middle)| middle).collect()
}
