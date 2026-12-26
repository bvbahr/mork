//! B256, bashing's tick (slice/bashing, "The runs"): P256's four sites, each pair of players ringed by a wall of
//! wood and glass that its hunters see it through and break, while the players build and the desk lays P256's volume
//! of edits out of the hunters' way. It runs on a server of its own and on a content set of its own (`besieged`), where
//! the scenarios' hunter bashes.
//!
//! The ground about each site is laid level, so that every hunter comes to the wall at its foot and none is stopped
//! by a hill on the way there.

use std::collections::{BTreeSet, VecDeque};

use mork_core::content::MorkHabitus;
use mork_core::movement::{SKIN, duration_ticks};
use mork_core::protocol::OFFSET_QUANTUM_METRES;
use mork_core::world::coords::ChunkPos;
use mork_core::world::perception::Verdict;
use mork_core::world::worldgen::block_at;
use mork_server::stages::ToldTick;
use mork_server::{EditAsked, PerceptionState, SpawnedMob};

use super::pursuit::{check_queued_burst, grid_columns};
use super::*;

pub mod downlink;

/// Sites on each side of their grid, and how far apart its lines are, as P256's.
const SITES_A_SIDE: usize = 2;
const SITE_APART_CHUNKS: i32 = 25;
const SITES: usize = SITES_A_SIDE * SITES_A_SIDE;
/// The grids of sites looked at: origins this many chunks apart, up to so many of those steps from the spawn.
const ORIGIN_STEP_CHUNKS: i32 = 5;
const ORIGIN_STEPS: i32 = 4;
const PLAYERS_A_SITE: usize = 2;
const PLAYERS: usize = SITES * PLAYERS_A_SITE;
const HUNTERS_A_SITE: usize = 64;
const HUNTERS: usize = SITES * HUNTERS_A_SITE;
/// How far either side of its site's centre a player of a pair lands, along x: so near it that a flight which stops
/// a voxel off leaves both clear of the wall.
const PAIR_HALF_VOXELS: i32 = 1;
/// The wall: a square ring, 4 m a side within, twelve voxels thick and six high, wood below and glass above, the
/// glass as tough as the wood in the run's set. A hunter looks over the wood, through the glass.
///
/// Six high, so that a hunter, 1.8 m tall, can neither climb it nor cut stairs into it, and thick enough that the
/// passage it can cut along the ground does not come through before the window ends; small within, so that the outer
/// side leaves the hunters ground to be raised on within their reach.
const INNER_HALF_VOXELS: i32 = 4;
const WALL_THICK_VOXELS: i32 = 12;
const WALL_HIGH_VOXELS: i32 = 6;
const WOOD_HIGH_VOXELS: i32 = 3;
const WOOD: &str = "mork.building-blocks:wood";
const GLASS: &str = "mork.structures:glass";
/// The ticks after a tick within which each site's player is told anew of all its hunters.
const FRESH_WITHIN_TICKS: u64 = 2 * TICK_HZ as u64;
/// The hunters each site is given in a round of the raise.
const ROUND: usize = 8;
/// How far from its site's centre the level ground reaches, past the hunters' ring.
const FLOOR_REACH_VOXELS: i32 = 24;
const FLOOR_HEADROOM_VOXELS: i32 = 8;
/// How high over the highest ground on the way the players fly.
const FLY_OVER_VOXELS: i32 = 24;
/// The ticks within which a hunter sees a player of its site from its place.
const SIGHT_WITHIN_TICKS: u64 = 4;
/// How far before its feet along z a player builds, and every how many ticks: it lays a block and digs it in turn.
const BUILD_AHEAD_VOXELS: i32 = 2;
const BUILD_EVERY_TICKS: u64 = 2 * TICK_HZ as u64;
/// The callers that queue the burst ahead, as P256's judged burst's do.
const BURST_CALLERS: usize = 4;
/// The layers over its column's ground a post of the burst stands in.
const POST_VOXELS: i32 = 3;
/// The run is judged by fifths of its ticks, and the design's floors for each.
const FIFTHS: usize = 5;
const HUNTING_LEAST: f64 = 200.0;
const BLOCKED_LEAST: f64 = 100.0;
const HITS_A_SECOND_LEAST: f64 = 100.0;
const BREAK_TICKS_SHARE_LEAST: f64 = 0.5;
/// What one player builds: a block on the ground ahead of it, then that block dug again.
struct Builder {
    at: VoxelPos,
    look: [f32; 3],
    due: u64,
}

impl Builder {
    fn build(&mut self, client: &mut ScriptedClient, tick: u64, placed: MorkBlockId) -> Option<Build> {
        if tick < self.due {
            return None;
        }
        let aim = client.aim(self.look)?;
        let build = if aim.hit == self.at {
            Some(aim.breaking())
        } else if aim.before == Some(self.at) {
            aim.placing(placed)
        } else {
            None
        };
        if build.is_some() {
            self.due = tick + BUILD_EVERY_TICKS;
        }
        build
    }
}

pub struct Besieged<'a> {
    crowd: Crowd<'a>,
    /// The sites' centres, `[x, z]` in voxels, and the layer of each one's ground. Player `n` is of site
    /// `n / PLAYERS_A_SITE`.
    centres: [[i32; 2]; SITES],
    floors: [i32; SITES],
    shape: Shape,
    /// The voxels of the rings laid, a ring's after another's, and how many there are.
    ring: Vec<VoxelPos>,
    rings: usize,
    builders: Vec<Builder>,
    /// How deep each hunter with a standing voxel of a wall inside its body was in it, as the siege began; none where
    /// a site's player was not told anew of all its hunters.
    buried_at_start: Option<Vec<f32>>,
    /// The frames that found a hunter inside a ring.
    breached: u64,
    /// How far past the outer face of its site's ring the centre of any hunter has come in the siege, in metres.
    deepest: [f32; SITES],
    /// The tick the raise of the hunters began on.
    raised_from: u64,
    /// The hits on each site's ring and the voxels of it broken, as the siege began.
    at_start: [(u64, u64); SITES],
    /// The server's figures as the siege began and ended.
    around: Option<(ServerStats, ServerStats)>,
    /// The ticks the siege was run for.
    window: u64,
}

/// The size of a site's square ring: half its inner side and its wall's thickness, in voxels.
#[derive(Clone, Copy)]
struct Shape {
    inner_half: i32,
    thick: i32,
}

const B256_SHAPE: Shape = Shape { inner_half: INNER_HALF_VOXELS, thick: WALL_THICK_VOXELS };

impl Shape {
    /// Half the ring's outer side.
    fn outer_half(self) -> i32 {
        self.inner_half + self.thick
    }

    /// Whether the column `[x, z]`, counted from a site's centre, is within the ring's inner side grown by `by`.
    fn within(self, [x, z]: [i32; 2], by: i32) -> bool {
        let half = self.inner_half + by;
        (-half..half).contains(&x) && (-half..half).contains(&z)
    }

    /// Whether a hunter raised at `place`, in metres from a site's centre, stands clear of the wall: by a voxel, which
    /// its body does not reach across. One whose body reaches into the wall's columns is stood on the wall's top, and
    /// walks over it.
    fn clear_of_wall(self, place: [f32; 2]) -> bool {
        #[allow(clippy::cast_possible_truncation)] // metres to voxels
        let at = place.map(|metres| (metres / VOXEL_METRES).round() as i32);
        !self.within(at, self.thick + 1)
    }

    /// How many of `hunters` are within the inner face of the ring about `centre`, and how far past its outer face
    /// the centre of any has come, in metres.
    fn come_to<'a>(self, [cx, cz]: [i32; 2], hunters: impl Iterator<Item = &'a MorkPosition>) -> (usize, f32) {
        #[allow(clippy::cast_precision_loss)] // a wall's few voxels
        let outer_m = self.outer_half() as f32 * VOXEL_METRES;
        // The voxel whose low corner is the ring's middle.
        let middle = MorkPosition::of_voxel_centre([cx, 0, cz]);
        let half = VOXEL_METRES / 2.0;
        hunters.fold((0, 0.0), |(inside, deepest), position| {
            let [x, _, z] = position.voxel();
            let [dx, _, dz] = position.to(&middle);
            let depth = outer_m - (half - dx).abs().max((half - dz).abs());
            (inside + usize::from(self.within([x - cx, z - cz], 0)), deepest.max(depth))
        })
    }
}

/// `Shape::come_to` of B256's rings.
fn come_to<'a>(centre: [i32; 2], hunters: impl Iterator<Item = &'a MorkPosition>) -> (usize, f32) {
    B256_SHAPE.come_to(centre, hunters)
}

/// The block the run's set names `name`.
fn block(name: &str) -> MorkBlockId {
    crate::support::shared().blocks().id(name).unwrap_or_else(|| panic!("the run's set has no {name}"))
}

/// What the content makes of one of the hunter's hits against a block of the wall.
struct Blows {
    /// The damage one hit does.
    strength: u64,
    /// The hits a block takes.
    hits: u64,
    /// The ticks one hunter alone takes to break a block.
    ticks: u64,
}

fn blows() -> Blows {
    let shared = crate::support::shared();
    let bash = shared.actors().hunt_table().bash(crate::support::hunting_kind()).expect("the hunter bashes");
    let table = shared.toughness();
    let [wood, glass] = [WOOD, GLASS].map(|name| table[usize::from(block(name))].expect("a wall's block breaks"));
    assert_eq!(glass, wood, "the glass is as tough as the wood");
    assert!(bash.strength > wood.threshold, "a hit damages the wall");
    let hits = u64::from(wood.durability.div_ceil(bash.strength));
    Blows { strength: u64::from(bash.strength), hits, ticks: hits * duration_ticks(bash.interval_s, TICK_HZ) }
}

/// The columns about a centre out to `reach` voxels, each as its offset from it.
fn disc(reach: i32) -> impl Iterator<Item = [i32; 2]> {
    let span = move || -reach..=reach;
    span().flat_map(move |dx| span().map(move |dz| [dx, dz])).filter(move |[dx, dz]| dx * dx + dz * dz <= reach * reach)
}

/// The layer of the highest solid voxel of the column at (`x`, `z`), as the world is generated.
fn generated_top(x: i32, z: i32) -> i32 {
    ground_top(&HashMap::new(), x, z)
}

/// The sites' centres, `[x, z]` in voxels, and the layer each one's ground is laid at out to `reach`, its highest, so
/// that none is over it. The sites' grid is the one, of those near the spawn, whose highest ground is lowest: the players fly over
/// it, and the world's mountains are far up.
fn sites(reach: i32) -> ([[i32; 2]; SITES], [i32; SITES]) {
    let edge = i32::try_from(EDGE).expect("a chunk's edge");
    let floor = |[x, z]: [i32; 2]| disc(reach).map(|[dx, dz]| generated_top(x + dx, z + dz)).max().expect("columns");
    let mut origins: Vec<[i32; 2]> =
        (-ORIGIN_STEPS..=ORIGIN_STEPS).flat_map(|x| (-ORIGIN_STEPS..=ORIGIN_STEPS).map(move |z| [x, z])).collect();
    origins.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
    origins
        .into_iter()
        .map(|origin| {
            let centres: [[i32; 2]; SITES] = std::array::from_fn(|site| {
                let grid = [site % SITES_A_SIDE, site / SITES_A_SIDE].map(|at| i32::try_from(at).expect("a few sites"));
                std::array::from_fn(|axis| {
                    (origin[axis] * ORIGIN_STEP_CHUNKS + grid[axis] * SITE_APART_CHUNKS) * edge + edge / 2
                })
            });
            (centres, centres.map(floor))
        })
        .min_by_key(|(_, floors)| floors.iter().copied().max())
        .expect("origins")
}

/// How deep in `voxel` a body of `habitus` is that a client is told stands at `at`: the metres it would have to go
/// along one axis to be out of it. `None` where the sim may have the body in no block: it lets one overlap a block by
/// up to `SKIN`, on its way or at rest, and a told position is off by up to half a step of the wire.
pub fn depth_in(habitus: &MorkHabitus, at: &MorkPosition, voxel: VoxelPos) -> Option<f32> {
    let [dx, dy, dz] = at.to(&MorkPosition::of_voxel_centre([voxel.x, voxel.y, voxel.z]));
    let half = VOXEL_METRES / 2.0;
    let across = habitus.radius + half;
    let depth = (across - dx.abs()).min(across - dz.abs()).min(dy + half).min(habitus.height - (dy - half));
    (depth > SKIN + OFFSET_QUANTUM_METRES).then_some(depth)
}

/// Checks under `name` that no hunter was inside a wall as the siege began, nor as it ended, by the depths of those
/// that were.
fn check_buried(name: &str, start: Option<&[f32]>, end: Option<&[f32]>, checks: &mut Checks) {
    for (when, buried) in [("start", start), ("end", end)] {
        let Some(buried) = buried else { continue };
        let count = buried.len();
        checks.check(name, count == 0, || {
            format!("{count} hunters were inside a wall at the {when}, {buried:.4?} m deep")
        });
        report(&format!("{name}.buried.{when}"), count as u64, "hunters");
    }
}

/// Lays level the ground about the site at `[x, z]`, out to `reach` voxels, at `floor`.
fn level_site(server: &Server, [x, z]: [i32; 2], floor: i32, reach: i32) {
    let columns: Vec<(i32, i32)> = disc(reach).map(|[dx, dz]| (x + dx, z + dz)).collect();
    crate::support::lay_level_columns(server, &columns, floor, FLOOR_HEADROOM_VOXELS);
}

/// Reports the figures of each fifth of a siege's `ticks`, under `name`, and checks that enough hunt in it and, with
/// `floors_of_work`, the design's floors on the tick's work; and that every tick accounted for `hunters`.
fn check_fifths(name: &str, ticks: &[&TickStages], hunters: usize, floors_of_work: bool, checks: &mut Checks) {
    for fifth in 0..FIFTHS {
        let of = &ticks[ticks.len() * fifth / FIFTHS..ticks.len() * (fifth + 1) / FIFTHS];
        let name = format!("{name}.fifth{}", fifth + 1);
        let count = of.len() as u64;
        let states = |wanted: &dyn Fn(MobState) -> bool| {
            of.iter()
                .flat_map(|tick| {
                    MobState::ALL.into_iter().filter(|&state| wanted(state)).map(|state| tick.states.of(state))
                })
                .sum::<u64>()
        };
        // Those of the full tier that hold a target.
        let hunting = per(states(&|state| !matches!(state, MobState::Far | MobState::WithoutTarget)), count);
        let blocked = per(states(&|state| state == MobState::Blocked), count);
        let hits = of.iter().map(|tick| u64::from(tick.bashes.hits)).sum::<u64>();
        let hits_a_second = per(hits, count) * f64::from(TICK_HZ);
        let breaking = of.iter().filter(|tick| tick.bashes.breaks > 0).count();
        let share = per(breaking as u64, count);
        let breaks = of.iter().map(|tick| u64::from(tick.bashes.breaks)).sum::<u64>();
        report(&format!("{name}.ticks"), count, "count");
        report(&format!("{name}.hunting"), hunting, "hunters");
        report(&format!("{name}.blocked"), blocked, "hunters");
        // What the hunters that are not blocked are at.
        for state in MobState::ALL.into_iter().filter(|&state| state != MobState::Blocked) {
            let hunters = per(states(&|one| one == state), count);
            report(&format!("{name}.state.{state:?}"), hunters, "hunters");
        }
        report(&format!("{name}.hits_per_second"), hits_a_second, "hits");
        report(&format!("{name}.breaks"), breaks, "blocks");
        report(&format!("{name}.ticks_with_a_break"), share, "share");
        checks.check(&name, hunting >= HUNTING_LEAST, || format!("{hunting} hunt, under {HUNTING_LEAST}"));
        if !floors_of_work {
            continue;
        }
        checks.check(&name, blocked >= BLOCKED_LEAST, || format!("{blocked} blocked, under {BLOCKED_LEAST}"));
        checks.check(&name, hits_a_second >= HITS_A_SECOND_LEAST, || {
            format!("{hits_a_second} hits a second, under {HITS_A_SECOND_LEAST}")
        });
        checks.check(&name, share >= BREAK_TICKS_SHARE_LEAST, || {
            format!("a break in {share} of the ticks, under {BREAK_TICKS_SHARE_LEAST}")
        });
    }
    let unaccounted = ticks
        .iter()
        .filter(|tick| MobState::ALL.into_iter().map(|state| tick.states.of(state)).sum::<u64>() != hunters as u64)
        .count();
    checks.check(name, unaccounted == 0, || format!("{unaccounted} ticks did not account for {hunters} hunters"));
}

/// Checks under `name` that each client of `own`, the clients' actors, was told cracks in nine of ten of its turns
/// over the ticks `of`, one turn every second tick run whether or not a message came of it, and reports what a turn
/// carried. Over an odd number of ticks half the seats have one turn more than the others: the larger number is
/// counted for all, so that the check errs toward voiding a run.
fn check_cracks(name: &str, of: &[&TickStages], told: &[ToldTick], own: &[u16], checks: &mut Checks) {
    let ticks: BTreeSet<u64> = of.iter().map(|tick| tick.tick).collect();
    let turns = (of.len() as u64).div_ceil(2);
    let (mut cracks, mut chunks, mut choices) = (0, 0, 0);
    for &own in own {
        let mut had = 0;
        for told in told.iter().filter(|told| told.own == own && ticks.contains(&told.tick)) {
            had += u64::from(told.cracks.told > 0);
            cracks += u64::from(told.cracks.told);
            chunks += u64::from(told.cracks.chunks);
            choices += u64::from(told.cracks.chose);
        }
        checks.check(name, turns > 0 && had * 10 >= turns * 9, || {
            format!("the client of actor {own} was told cracks in {had} of its {turns} turns: the run is void")
        });
    }
    let turns = turns * own.len() as u64;
    report(&format!("{name}.cracks.a_turn"), per(cracks, turns), "cracks");
    report(&format!("{name}.cracks.chunks_a_turn"), per(chunks, turns), "chunks");
    report(&format!("{name}.cracks.choices"), choices, "choices");
}

/// Checks under `name` that the players' builds landed over the `window` ticks between two readings, and says how
/// many did.
fn check_builds_land(name: &str, before: &ServerStats, after: &ServerStats, window: u64, checks: &mut Checks) -> u64 {
    let built = |stats: &ServerStats| stats.breaks_applied + stats.placings_applied;
    let builds = built(after) - built(before);
    // Each player's periods in the window, less the one it may be short of at the window's ends.
    let due = PLAYERS as u64 * (window / BUILD_EVERY_TICKS - 1);
    checks.check(name, builds >= due, || format!("{builds} builds of the players landed, under {due}"));
    builds
}

/// The id of the player's own actor.
fn actor_of(player: &mut ScriptedClient) -> u16 {
    u16::try_from(player.view().player_actor).expect("an actor's id")
}

/// Every player stands where it is, an input for the next tick.
fn stand_all(players: &mut [ScriptedClient]) {
    for player in players {
        player.walk_once_a_tick(MoveInput::neutral());
    }
}

impl<'a> Besieged<'a> {
    /// The players, seated and flown in pairs to the four sites, the level ground and the rings laid about them, and
    /// then the hunters raised between each ring and the edge of their reach.
    pub fn raise(server: &'a Server) -> Self {
        let mut crowd = Crowd::start_full_view(server, PLAYERS);
        crowd.seat();
        let (centres, floors) = sites(FLOOR_REACH_VOXELS);
        for (site, ([x, z], floor)) in centres.iter().zip(floors).enumerate() {
            println!("besieged: site {site} at voxel {x}, {z}, its ground laid at {floor}");
        }
        let mut besieged = Self::of(crowd, centres, floors);
        // Laid before the players come, so that each is let down onto its site's.
        for (&centre, floor) in centres.iter().zip(floors) {
            level_site(server, centre, floor, FLOOR_REACH_VOXELS);
        }
        besieged.fly();
        besieged.crowd.settle();
        besieged.lay_rings(SITES);
        // As P256's, so that no light in a hand changes what a hunter sees or what a tick lights.
        besieged.crowd.empty_hands();
        besieged.take_aim();
        besieged.hunt();
        // For as long as one hunter takes over a block, so that what is judged is a siege that stands, and not hunters
        // still arriving at its walls.
        for_ticks(server, blows().ticks, &mut besieged.crowd.players, |_, player| {
            player.walk_once_a_tick(MoveInput::neutral());
        });
        let heard = besieged.crowd.players.iter_mut().map(|player| player.view().last_server_tick).max();
        let hunters = besieged.fresh_hunters(heard.expect("players"));
        besieged.buried_at_start = hunters.and_then(|hunters| besieged.buried(&hunters));
        besieged
    }

    /// A siege yet to be raised, of `crowd` about `centres`.
    fn of(crowd: Crowd<'a>, centres: [[i32; 2]; SITES], floors: [i32; SITES]) -> Self {
        Self {
            crowd,
            centres,
            floors,
            shape: B256_SHAPE,
            ring: Vec::new(),
            rings: 0,
            builders: Vec::new(),
            buried_at_start: None,
            breached: 0,
            deepest: [0.0; SITES],
            raised_from: 0,
            at_start: [(0, 0); SITES],
            around: None,
            window: 0,
        }
    }

    /// Flies each player to high over its place and lets it down to stand there, every chunk of its view held.
    fn fly(&mut self) {
        let over: Vec<[i32; 2]> = (0..PLAYERS)
            .map(|n| {
                let [x, z] = self.centres[n / PLAYERS_A_SITE];
                let side = if n % PLAYERS_A_SITE == 0 { -PAIR_HALF_VOXELS } else { PAIR_HALF_VOXELS };
                [x + side, z]
            })
            .collect();
        self.fly_to_columns(&over);
    }

    /// Flies each player to high over its column of `over` and lets it down there, its whole view held.
    fn fly_to_columns(&mut self, over: &[[i32; 2]]) {
        // Over the highest ground on the straight line of every flight, and over every site's.
        let on_the_way = self
            .crowd
            .players
            .iter_mut()
            .zip(over)
            .map(|(player, &[x, z])| {
                let [from_x, _, from_z] = player.player().position.voxel();
                let steps = (x - from_x).abs().max((z - from_z).abs()) / 4 + 1;
                (0..=steps)
                    .map(|step| {
                        generated_top(from_x + (x - from_x) * step / steps, from_z + (z - from_z) * step / steps)
                    })
                    .max()
                    .expect("a step")
            })
            .chain(self.floors)
            .max()
            .expect("players");
        let height = (on_the_way + FLY_OVER_VOXELS).min(MAX_Y - 1);
        let targets: Vec<MorkPosition> =
            over.iter().map(|&[x, z]| MorkPosition::of_voxel_centre([x, height, z])).collect();
        self.crowd.fly_to(&targets, i8::MAX, true);
        let (_, _, view_distance) = self.crowd.view;
        for player in &mut self.crowd.players {
            let [x, y, z] = player.player().position.chunk;
            player.look_from(ChunkPos::new(x, y, z), view_distance);
        }
        let mut guard = HangGuard::start();
        loop {
            let holding = self
                .crowd
                .players
                .iter_mut()
                .filter_map(|player| {
                    player.stand_if_placed();
                    let world = player.view().world;
                    let held =
                        world.view_distance_chunks > 0 && world.view_distance_resident == world.view_distance_chunks;
                    held.then_some(())
                })
                .count();
            if holding == PLAYERS {
                return;
            }
            guard.saw((holding as u64, PLAYERS as u64));
            guard.check("the chunks around each site");
        }
    }

    /// Lays the rings about the first `rings` sites.
    fn lay_rings(&mut self, rings: usize) {
        let shape = self.shape;
        let outer = shape.outer_half();
        let columns = || (-outer..outer).flat_map(move |dx| (-outer..outer).map(move |dz| [dx, dz]));
        self.ring = self
            .centres
            .iter()
            .zip(self.floors)
            .take(rings)
            .flat_map(|(&[x, z], floor)| {
                columns().filter(move |&at| !shape.within(at, 0)).flat_map(move |[dx, dz]| {
                    (floor + 1..=floor + WALL_HIGH_VOXELS).map(move |y| VoxelPos::new(x + dx, y, z + dz))
                })
            })
            .collect();
        self.rings = rings;
        let [wood, glass] = [WOOD, GLASS].map(block);
        for (floor, ring) in self.floors.into_iter().zip(self.ring.chunks(self.ring.len() / rings)) {
            let (below, above): (Vec<VoxelPos>, Vec<VoxelPos>) =
                ring.iter().partition(|at| at.y <= floor + WOOD_HIGH_VOXELS);
            crate::support::lay(self.crowd.server, &below, wood);
            crate::support::lay(self.crowd.server, &above, glass);
        }
    }

    /// The hits on each site's ring and the voxels of it broken: what its blocks still stand damaged by, and a
    /// block's worth of hits for each that is gone.
    fn walls(&mut self) -> [(u64, u64); SITES] {
        let outer = self.shape.outer_half();
        let Blows { strength, hits: hits_a_block, .. } = blows();
        std::array::from_fn(|site| {
            let ring = &self.ring[site * (self.ring.len() / SITES)..][..self.ring.len() / SITES];
            let player = &mut self.crowd.players[site * PLAYERS_A_SITE];
            let broken =
                ring.iter().filter(|&&at| player.held_voxel(at).is_none_or(|voxel| voxel.block() == AIR)).count();
            let ([x, z], floor) = (self.centres[site], self.floors[site]);
            let damage = self.crowd.server.damage_within(
                VoxelPos::new(x - outer, floor + 1, z - outer),
                VoxelPos::new(x + outer - 1, floor + WALL_HIGH_VOXELS, z + outer - 1),
            );
            (damage / strength + broken as u64 * hits_a_block, broken as u64)
        })
    }

    /// Each player's plot: the voxel ahead of it on its site's ground, towards the middle from a player far to one
    /// side of it along z, and the look that meets it.
    fn take_aim(&mut self) {
        let habitus = crate::support::player_habitus();
        let shape = self.shape;
        for (n, player) in self.crowd.players.iter_mut().enumerate() {
            let [cx, cz] = self.centres[n / PLAYERS_A_SITE];
            let floor = self.floors[n / PLAYERS_A_SITE];
            let from = player.player().position;
            let [x, y, z] = from.voxel();
            assert!(
                shape.within([x - cx, z - cz], -1) && y == floor + 1,
                "player {n} stands at {x}, {y}, {z}, not on the ground within its ring"
            );
            let ahead = if z - cz > shape.inner_half / 2 { -BUILD_AHEAD_VOXELS } else { BUILD_AHEAD_VOXELS };
            let at = VoxelPos::new(x, floor + 1, z + ahead);
            let [dx, dy, dz] = from.to(&MorkPosition::of_voxel_centre([at.x, floor, at.z]));
            let look = [dx, dy + PLOT_AIM_UP_M - habitus.eye_height, dz];
            self.builders.push(Builder { at, look, due: 0 });
        }
    }

    /// The handle of player `n`'s actor, which the other player of its pair is told of.
    fn player_handle(&mut self, n: usize) -> ActorHandle {
        let id = actor_of(&mut self.crowd.players[n]);
        let other = &mut self.crowd.players[n ^ 1];
        let (_, wire) =
            wait_for("the other player of a pair to be told", || other.told_actor(id), Option::is_some).expect("told");
        self.crowd.server.occupant(wire.id, wire.incarnation).expect("a player holds its actor")
    }

    /// Raises each site's hunters.
    fn hunt(&mut self) {
        let prey: [[ActorHandle; PLAYERS_A_SITE]; SITES] =
            std::array::from_fn(|site| std::array::from_fn(|n| self.player_handle(site * PLAYERS_A_SITE + n)));
        let places = HUNTERS_A_SITE * HORDE_PLACES_PER_HUNTER;
        let shape = self.shape;
        let ground: Vec<[f32; 2]> = (0..places)
            .map(|n| horde_place(n * HORDE_STRIDE % places, places))
            .filter(|&place| shape.clear_of_wall(place))
            .collect();
        self.raise_hunters(self.centres, prey, HUNTERS_A_SITE, &ground);
    }

    /// Spawns `each` hunters about each wall of `centres`, on the places of `ground`, in metres from a site's centre
    /// and in the order given, each kept where it sees one of the site's `prey` through the glass and waits for no
    /// ground; the handles of those kept. They come in rounds, a hunter of each site in turn, so that no wall is
    /// under attack much longer than another.
    fn raise_hunters<const S: usize, const P: usize>(
        &mut self,
        centres: [[i32; 2]; S],
        prey: [[ActorHandle; P]; S],
        each: usize,
        ground: &[[f32; 2]],
    ) -> Vec<ActorHandle> {
        let held_ticks = u64::from(
            crate::support::server_content()
                .world
                .told
                .expiry_ticks(TICK_HZ)
                .expect("the content's trace holds at the world's tick rate"),
        );
        let server = self.crowd.server;
        let mut next: [_; S] = std::array::from_fn(|_| ground.iter().copied());
        let (mut kept, mut retries) = ([0; S], 0);
        let mut raised = Vec::with_capacity(S * each);
        self.raised_from = server.stats().ticks;
        while kept.iter().any(|&kept| kept < each) {
            let round: [Vec<[f32; 2]>; S] = std::array::from_fn(|site| {
                let short = each - kept[site];
                let places: Vec<[f32; 2]> = next[site].by_ref().take(short.min(ROUND)).collect();
                assert!(short == 0 || !places.is_empty(), "site {site} has ground for only {} hunters", kept[site]);
                places
            });
            let wanted = (0..ROUND)
                .flat_map(|n| round.iter().enumerate().filter_map(move |(site, of)| Some((site, *of.get(n)?))));
            let players = &mut self.crowd.players;
            let tried: Vec<(usize, SpawnedMob)> = wanted
                .filter_map(|(site, [dx, dz])| {
                    let [x, z] = centres[site];
                    let heading = (-dx).atan2(-dz).to_degrees().rem_euclid(360.0);
                    #[allow(clippy::cast_possible_truncation)] // metres to voxels
                    let [dx, dz] = [dx, dz].map(|metres| (metres / VOXEL_METRES).round() as i32);
                    let spawned = spawn_through_the_hold(
                        held_ticks,
                        &mut retries,
                        || server.spawn_mob(crate::support::hunting_kind(), x + dx, z + dz, heading),
                        || stand_all(players),
                    );
                    match spawned {
                        Ok(spawned) => Some((site, spawned)),
                        Err(SpawnMobError::NoPlace(_)) => None,
                        Err(refused) => panic!("a hunter was refused: {refused:?}"),
                    }
                })
                .collect();
            for_ticks(server, SIGHT_WITHIN_TICKS, &mut self.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
            let fit = crate::support::read_together(&tried, |(site, mob)| {
                let sees = prey[*site].iter().any(|&prey| {
                    matches!(
                        server.perception(mob.handle, prey).state,
                        PerceptionState::Evaluated { verdict: Verdict::Seen, .. }
                    )
                });
                sees && server.mob_idle(mob.handle).is_some_and(|idle| idle.waited_ticks == 0)
            });
            for ((site, mob), fit) in tried.iter().zip(fit) {
                if fit {
                    kept[*site] += 1;
                    raised.push(mob.handle);
                } else {
                    server.despawn_mob(mob.handle).expect("an unfit hunter despawns");
                }
            }
        }
        raised
    }

    /// Where one player of each site is told its hunters are, by records all from after the server's tick `after`;
    /// none where one is not told anew of every one of its site's within `FRESH_WITHIN_TICKS`.
    fn fresh_hunters(&mut self, after: u64) -> Option<[Vec<MorkPosition>; SITES]> {
        let kind = crate::support::hunting_kind();
        let server = self.crowd.server;
        let until = server.stats().ticks + FRESH_WITHIN_TICKS;
        loop {
            let hunters: [Vec<MorkPosition>; SITES] = std::array::from_fn(|site| {
                let (_, told) = self.crowd.players[site * PLAYERS_A_SITE].told_actors();
                told.iter()
                    .filter(|(word, actor)| *word > after && actor.kind == kind)
                    .map(|(_, actor)| actor.state.position)
                    .collect()
            });
            if hunters.iter().all(|of_site| of_site.len() == HUNTERS_A_SITE) {
                return Some(hunters);
            }
            if server.stats().ticks >= until {
                return None;
            }
            for_ticks(server, 1, &mut self.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
        }
    }

    /// Pumps until the player of each site with a ring holds every chunk of it at the version the server has it at now, and so
    /// with every break up to the tick of any record it has been told: a record comes by datagram and can overtake the
    /// edits of the ticks before it. `None` where one does not within `FRESH_WITHIN_TICKS`.
    fn hold_the_walls(&mut self) -> Option<()> {
        let server = self.crowd.server;
        let wanted: Vec<Vec<(ChunkPos, u32)>> = self
            .ring
            .chunks(self.ring.len() / self.rings)
            .map(|ring| {
                let chunks: Vec<ChunkPos> =
                    ring.iter().map(|at| at.chunk()).collect::<BTreeSet<_>>().into_iter().collect();
                // Together: one ask after another would cost a tick each, in which the hunters break on.
                crate::support::read_together(&chunks, |&at| (at, server.chunk_state(at).version))
            })
            .collect();
        let until = server.stats().ticks + FRESH_WITHIN_TICKS;
        loop {
            let held = self.crowd.players.iter_mut().step_by(PLAYERS_A_SITE).zip(&wanted).all(|(player, chunks)| {
                chunks.iter().all(|&(at, version)| player.held(at).is_some_and(|(state, _)| state.version >= version))
            });
            if held {
                return Some(());
            }
            if server.stats().ticks >= until {
                return None;
            }
            for_ticks(server, 1, &mut self.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
        }
    }

    /// How deep each hunter of `hunters`, a site's in turn, is in a voxel of a wall that still stands, of those that
    /// are in one, as the site's player holds the ground; `None` where the walls could not be held as the server has
    /// them.
    fn buried(&mut self, hunters: &[Vec<MorkPosition>; SITES]) -> Option<Vec<f32>> {
        self.hold_the_walls()?;
        let kind = crate::support::hunting_kind();
        let habitus_table = crate::support::shared().actors().habitus_table();
        let habitus = habitus_table.of(kind).expect("the hunter's habitus");
        let ring = &self.ring;
        let mut buried = Vec::new();
        for (player, of_site) in self.crowd.players.iter_mut().step_by(PLAYERS_A_SITE).zip(hunters) {
            for position in of_site {
                let depths = ring.iter().filter_map(|&at| {
                    depth_in(habitus, position, at)
                        .filter(|_| player.held_voxel(at).is_some_and(|voxel| voxel.block() != AIR))
                });
                buried.extend(depths.reduce(f32::max));
            }
        }
        Some(buried)
    }

    /// The burst: P256's volume of posts, a site's share at each site and the sites in turn, on the ground past the
    /// level ground, nearest first.
    fn burst(&self, volume: usize) -> Vec<VoxelPos> {
        let shared = crate::support::shared();
        let worldgen = shared.worldgen();
        let seed = crate::support::server_content().world.terrain_seed;
        let share = volume.div_ceil(SITES);
        let sites: Vec<Vec<VoxelPos>> = self
            .centres
            .iter()
            .map(|&[cx, cz]| {
                #[allow(clippy::cast_precision_loss)] // voxels of one site
                let middle = [cx as f32 + 0.5, cz as f32 + 0.5];
                grid_columns([cx, cz], &[[middle, middle]])
                    .into_iter()
                    .filter(|&[x, z]| (x - cx).abs().max((z - cz).abs()) > FLOOR_REACH_VOXELS + 1)
                    .flat_map(|[x, z]| {
                        let top = generated_top(x, z);
                        let worldgen = &worldgen;
                        (top + 1..=(top + POST_VOXELS).min(MAX_Y - 1))
                            .map(move |y| VoxelPos::new(x, y, z))
                            .filter(move |&at| block_at(worldgen, seed, at) == AIR)
                    })
                    .take(share)
                    .collect()
            })
            .collect();
        (0..share).flat_map(|at| sites.iter().filter_map(move |site| site.get(at).copied())).take(volume).collect()
    }

    /// The siege, for `ticks`: the hunters at the walls, the players building, and the desk laying the burst of
    /// `volume` voxels from the start, queued ahead at its cap.
    pub fn besiege(&mut self, volume: usize, ticks: u64) {
        let voxels = self.burst(volume);
        assert_eq!(voxels.len(), volume, "the burst's volume");
        let (server, rock, placed) = (self.crowd.server, crate::support::rock(), crate::support::placed_block());
        let window = 2 * crate::support::laying_desk_requests_per_tick() as usize / BURST_CALLERS;
        let before = server.stats();
        self.at_start = self.walls();
        let kind = crate::support::hunting_kind();
        self.window = ticks;
        let (centres, builders) = (self.centres, &mut self.builders);
        let (breached, deepest) = (&mut self.breached, &mut self.deepest);
        std::thread::scope(|scope| {
            for caller in 0..BURST_CALLERS {
                let voxels = &voxels;
                scope.spawn(move || {
                    let mut out = VecDeque::<EditAsked<'_>>::with_capacity(window);
                    for &at in voxels.iter().skip(caller).step_by(BURST_CALLERS) {
                        if out.len() == window {
                            out.pop_front().expect("a full window").reply().expect("the edit is allowed");
                        }
                        out.push_back(server.ask_edit(at, rock));
                    }
                    for asked in out {
                        asked.reply().expect("the edit is allowed");
                    }
                });
            }
            for_ticks(server, ticks, &mut self.crowd.players, |n, player| {
                player.build_once_a_tick(|player, tick| builders[n].build(player, tick, placed));
                if n % PLAYERS_A_SITE == 0 {
                    let site = n / PLAYERS_A_SITE;
                    let (_, told) = player.told_actors();
                    let hunters = told.iter().filter(|(_, actor)| actor.kind == kind);
                    let (inside, depth) = come_to(centres[site], hunters.map(|(_, actor)| &actor.state.position));
                    *breached += u64::from(inside > 0);
                    deepest[site] = deepest[site].max(depth);
                }
            });
        });
        self.around = Some((before, server.stats()));
    }

    /// Checks under `name`, by records from after the last tick of `log`, that every site's hunters are all outside
    /// its ring, and that none was inside a wall then or as the siege began.
    fn check_where_the_hunters_ended(&mut self, name: &str, log: &StageLog, checks: &mut Checks) {
        let hunters = self.fresh_hunters(log.ticks().last().expect("a tick of the siege").tick);
        let buried_at_end = hunters.as_ref().and_then(|hunters| self.buried(hunters));
        checks.check(name, buried_at_end.is_some() && self.buried_at_start.is_some(), || {
            "a site's player was not told anew of all its hunters and walls: the run is void".to_owned()
        });
        for (site, of_site) in hunters.iter().flatten().enumerate() {
            let (inside, depth) = come_to(self.centres[site], of_site.iter());
            checks.check(name, inside == 0, || {
                format!("{inside} hunters ended inside site {site}'s ring: the run is void")
            });
            self.deepest[site] = self.deepest[site].max(depth);
        }
        check_buried(name, self.buried_at_start.as_deref(), buried_at_end.as_deref(), checks);
    }

    /// Reports the siege's figures from its ticks in `log`, and checks each fifth of them against the design's
    /// floors.
    pub fn report(&mut self, log: &StageLog, volume: usize, checks: &mut Checks) {
        const NAME: &str = "b256";
        let (before, after) = self.around.take().expect("the siege was run");
        // Taken first of all, as the hunters go on at the walls.
        self.check_where_the_hunters_ended(NAME, log, checks);
        let ticks: Vec<&TickStages> = log.ticks().iter().collect();
        check_fifths(NAME, &ticks, HUNTERS, true, checks);
        let own: [u16; PLAYERS] = std::array::from_fn(|n| actor_of(&mut self.crowd.players[n]));
        for fifth in 0..FIFTHS {
            let of = &ticks[ticks.len() * fifth / FIFTHS..ticks.len() * (fifth + 1) / FIFTHS];
            check_cracks(&format!("{NAME}.fifth{}", fifth + 1), of, log.told(), &own, checks);
        }
        checks.check(NAME, self.breached == 0, || {
            format!("a ring was breached, seen on {} frames: the run is void", self.breached)
        });
        let attempted = ticks.iter().map(|tick| u64::from(tick.edits.attempted)).sum::<u64>();
        checks.check(NAME, attempted == volume as u64, || format!("{attempted} edits attempted of {volume}"));
        let last_edit = ticks.iter().rposition(|tick| tick.edits.attempted > 0).map_or(0, |at| at + 1);
        checks.check(NAME, last_edit <= ticks.len() / FIFTHS, || {
            format!("the burst ran to tick {last_edit} of {}, past the first fifth", ticks.len())
        });
        let builds = check_builds_land(NAME, &before, &after, self.window, checks);
        let dropped = after.datagrams_dropped - before.datagrams_dropped;
        check_queued_burst(NAME, &ticks, volume, dropped, checks);
        report(&format!("{NAME}.wall.voxels"), self.ring.len() as u64, "voxels");
        report(&format!("{NAME}.raise.under_attack"), before.ticks - self.raised_from, "ticks");
        for (site, ((hits, broken), (_, broken_at_end))) in self.at_start.into_iter().zip(self.walls()).enumerate() {
            let name = format!("{NAME}.site{site}");
            report(&format!("{name}.hits_at_start"), hits, "hits");
            report(&format!("{name}.broken_at_start"), broken, "voxels");
            report(&format!("{name}.broken_at_end"), broken_at_end, "voxels");
            report(&format!("{name}.deepest"), f64::from(self.deepest[site]), "m");
        }
        report(&format!("{NAME}.hits_before"), before.bash_hits, "hits");
        report(&format!("{NAME}.hits"), after.bash_hits - before.bash_hits, "hits");
        report(&format!("{NAME}.builds"), builds, "builds");
        // Most are denied where a breach has let a hunter stand where a player would lay.
        report(&format!("{NAME}.builds_ignored"), after.builds_ignored() - before.builds_ignored(), "builds");
        report(&format!("{NAME}.burst.ticks"), last_edit as u64, "count");
        report(&format!("{NAME}.damage_forgotten"), after.bash_damage_forgotten, "blocks");
        report(&format!("{NAME}.breaks_refused"), after.bash_breaks_refused, "blocks");
        report(&format!("{NAME}.datagrams_dropped"), dropped, "datagrams");
        let changed = ticks.iter().map(|tick| u64::from(tick.edits.changed)).sum::<u64>();
        report(&format!("{NAME}.edits.changed"), changed, "count");
        let edited_chunks = ticks.iter().map(|tick| tick.edited_chunks).max().unwrap_or(0);
        report(&format!("{NAME}.edited_chunks"), u64::from(edited_chunks), "chunks");
        let p99 = |time: &dyn Fn(&TickStages) -> Duration| {
            let mut times: Vec<Duration> = ticks.iter().map(|tick| time(tick)).collect();
            times.sort_unstable();
            let at = (times.len() * 99).div_ceil(100).saturating_sub(1);
            u64::try_from(times.get(at).map_or(0, Duration::as_micros)).expect("a tick's microseconds")
        };
        report(&format!("{NAME}.stage_cpu.99th"), p99(&|tick| tick.busy_cpu), "us");
        // The desk's edits are in no stage: they are in what a tick's stages leave of its CPU.
        report(&format!("{NAME}.unstaged.p99"), p99(&|tick| tick.busy_cpu.saturating_sub(tick.cpu.iter().sum())), "us");
        report_tail(NAME, &ticks);
    }
}
