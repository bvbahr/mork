//! How well hunters are served, over P256's placement (the horde milestone's PLAN.md, Workloads and Sites), by
//! ticks alone: no server, network or clock, so a run's counts are the same on a loaded host as on an idle one. A
//! change to what a field covers must not serve them worse, which a comparison with an earlier run's lines judges.
//! Beside it, what a field that ended at its followers could save, read as each field is placed: a hint, since a
//! follower may walk on or off reachable ground while a build runs.
//!
//! The base set's ground, zombies and budget: four sites 200 m apart, each with two players pacing about the middle
//! of a chunk as the measured world's do and 64 hunters on its ring. A world is one terrain seed, and one sample,
//! since its hunters share fields.
use std::fmt::Write as _;
use std::thread;

use mork_core::content::MORK_MAX_ACTOR_KINDS;
use mork_core::movement::MoveInput;
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::perception::Verdict;
use mork_test_support::wall::Stopwatch;

use super::hearing::send;
use super::tests::Arena;
use super::*;
use crate::actors::{ActorHandle, Interest, spawn_state};
use crate::desk::PerceptionState;
use crate::nav::proto::{Mark, Unmarked};

/// The worlds of a run, and of the longer one a run that is left open is settled by.
const WORLDS: usize = 16;
/// The most seeds tried for each world taken before the layout is at fault.
const SEEDS_A_WORLD: u64 = 6;
const HUNT_TICKS: u32 = 1000;
const SITES: usize = 4;
const PLAYERS_A_SITE: usize = 2;
const PLAYERS: usize = SITES * PLAYERS_A_SITE;
const HUNTERS_A_SITE: usize = 64;
const HUNTERS: usize = SITES * HUNTERS_A_SITE;
/// Actor slots beyond the players and hunters, as the measured world keeps.
const SPARE_ACTORS: usize = 16;
/// The sites' centres are this far apart on each axis of their grid: 200 m.
const SITE_APART_CHUNKS: i32 = 25;
/// The ring the hunters stand on about a site's middle, and how its places are walked: the measured world's
/// (`server/tests/support/world.rs#horde_place`).
const RING_NEAR_M: f32 = 3.0;
const RING_FAR_M: f32 = 11.0;
const RING_PLACES: usize = 16 * HUNTERS_A_SITE;
const RING_STRIDE: usize = 7;
/// The ring's places tried at once, as many as the hunters' ground can be judged over in one world.
const PLACES_TRIED_AT_ONCE: usize = 512;
/// The ticks within which a hunter sees a player and asks for a heading from its place.
const SIGHT_WITHIN_TICKS: u32 = 4;
/// The pace's leg, and a half turn of the yaw: the measured world's.
const PACE_LEG_TICKS: u64 = 30;
const HALF_TURN: u16 = 1 << 15;
/// The columns the base set's players are spread over when they join, which a spawn's search goes by.
const SPAWN_SPACING_VOXELS: i32 = 4;
/// How far from its site's middle an actor may be on any axis, and the actors in any player's interest.
const SITE_BOUND_M: f32 = 48.0;
const IN_INTEREST: usize = PLAYERS_A_SITE + HUNTERS_A_SITE;
/// The ticks a figure may be worse by, the mean difference and twice its standard error taken.
const WORSE_TICKS: f64 = 15.0;
const FIGURES: [&str; 3] = ["first_heading", "no_heading", "not_hunted"];

/// A place of the ring, as the column a hunter is spawned on and the way it faces: to the site's middle.
#[derive(Clone, Copy)]
struct Place {
    x: i32,
    z: i32,
    heading_deg: f32,
}

/// What one world gave.
struct World {
    seed: u64,
    /// What names the hunters' places, which a later run must share to be compared.
    places: u64,
    /// Sums over the hunters, in ticks, in the order of `FIGURES`.
    ticks: [u64; 3],
    fields: usize,
    out_of_reach: usize,
    /// The farthest follower's cost over the largest, of the fields with every follower within reach.
    ratios: Vec<f64>,
    kept: Kept,
}

/// Prototype: what a hunt keeps beside the floor's figures.
#[derive(Default)]
struct Kept {
    /// The tick of each hunter's first heading, and the ticks since it last had one or its player within reach, as
    /// each such spell ended.
    first: Vec<u64>,
    spells: Vec<u64>,
    /// Hunter ticks hunted, headed, within reach.
    hunted: u64,
    headed: u64,
    reached: u64,
    builds: Vec<crate::nav::proto::Built>,
    lost: [u64; 5],
    to_goal: u64,
    to_old: u64,
    mend_units: u64,
    mended: u32,
    idle_ticks: u64,
    idle_units: u64,
    /// Of each field: its followers' costs, sorted, how many it misses, its cells, its largest cost.
    fields: Vec<(Vec<u32>, usize, usize, u32, usize)>,
    /// Hunter ticks headed, by hundreds of ticks.
    by_hundred: [u64; 10],
    whys: Vec<String>,
    /// Of the fields that stopped: the cells they settled, and those a search drawn to its followers would have; their
    /// followers; and those a whole field reaches and they do not, by mob, cost and the farthest found.
    settled: (usize, usize),
    stopped_followers: usize,
    detours: Vec<(usize, u32, u32)>,
    /// How long each of those then went without a heading or its player within reach, and how many still did at the end.
    waits: Vec<u64>,
    waiting: usize,
    /// Those of them who went so for longer than they remember.
    let_down: std::collections::BTreeSet<u16>,
    /// Of the hunters with no heading yet at `REMEMBERS`: those with a way, those without, those with no goal.
    late: [usize; 3],
    /// The goals held between them, tick by tick, and routes taken from their followers for want of a field.
    goals: Vec<usize>,
    evicted: u64,
    /// The spells hunters held a goal and no route, in ticks, those still open at the end among them.
    without: Vec<u32>,
    /// The changes of ground made, the marks they left on followed slots, and the ticks followers spent on a slot,
    /// marked and any.
    edits: u64,
    /// The world's tick as the hunt ended, which its settling had gone before.
    ended: u64,
    /// The ticks from a hunter's slot being marked until it followed a field built since, and how many still waited
    /// as the hunt ended.
    stale: Vec<u64>,
    stale_to_the_end: usize,
    marks: Vec<Mark>,
    marked_ticks: u64,
    followed_ticks: u64,
    /// The marks of followers a stopped field gave no way, and headings an unbuilt column took.
    misses: Vec<Mark>,
    past_unbuilt: u64,
    /// What headings and looks asked for that no search had built, and the units headings' took.
    heading_asks: u64,
    heading_units: u64,
    look_asks: u64,
    /// The hunters who came to have gone longer than they remember with no heading and their player out of reach: those
    /// a whole field of their goal then reaches, those none does, those with no goal; and of the first, those with a slot.
    long: [usize; 3],
    long_with_a_slot: usize,
    /// Hunter ticks not hunted, by `IDLE_FOR`, and how often a target was given up with the ticks on a route since it
    /// was last sensed and the metres come since.
    idle_for: [u64; 4],
    given_up: Vec<(u32, f64)>,
}

/// Prototype: why a hunter does not hunt, by what it did before.
const IDLE_FOR: [&str; 4] =
    ["ground not held, had a heading", "ground not held, had none", "gave up, on a route", "gave up, on none"];

/// Prototype: what a hunter did since it last sensed its target.
#[derive(Clone, Copy, Default)]
struct Since {
    held: bool,
    from: MorkPosition,
    ticks: u32,
    headed: u32,
    /// Its last heading as it was last stepped, and the reason it does not hunt now.
    had_heading: bool,
    why: usize,
    /// Whether its ground was not held as it was last to be stepped, and its target as it last held one.
    stalled: bool,
    target: Option<crate::mobs::Target>,
    /// The ticks of those headed that it stood in the goal of what it went by, that this was not its own goal, and
    /// that it came less than a centimetre a tick.
    arrived: u32,
    to_old: u32,
    waits: u32,
    still: u32,
    was: MorkPosition,
}

impl Kept {
    /// How long each mark lasted: as somebody followed it, and with one no newer field replaced lasting to the end.
    fn marked(&self, to_the_end: bool) -> Vec<f64> {
        let mut waits: Vec<f64> = self
            .marks
            .iter()
            .map(|mark| {
                let ended = if to_the_end && mark.end != Unmarked::Replaced { self.ended } else { mark.ended };
                #[allow(clippy::cast_precision_loss, reason = "at most a thousand ticks")]
                let wait = (ended - mark.since) as f64;
                wait
            })
            .collect();
        waits.sort_by(f64::total_cmp);
        waits
    }
}

impl World {
    #[allow(clippy::cast_precision_loss, reason = "a sum of at most 256 thousand ticks")]
    fn figures(&self) -> [f64; 3] {
        self.ticks.map(|sum| sum as f64 / HUNTERS as f64)
    }

    fn line(&self) -> String {
        let mut line = format!("world seed={} places={:016x}", self.seed, self.places);
        for (name, figure) in FIGURES.iter().zip(self.figures()) {
            // A 256th is exact in eight places.
            let _ = write!(line, " {name}={figure:.8}");
        }
        let _ = write!(line, " fields={} out_of_reach={}", self.fields, self.out_of_reach);
        line
    }
}

/// What an earlier run's line says of a world.
struct Earlier {
    seed: u64,
    places: u64,
    figures: [f64; 3],
}

fn earlier_of(lines: &str) -> Vec<Earlier> {
    lines
        .lines()
        .filter_map(|line| line.strip_prefix("world "))
        .map(|line| {
            let value = |name: &str| {
                line.split(' ')
                    .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
                    .unwrap_or_else(|| panic!("{name} in {line}"))
            };
            Earlier {
                seed: value("seed").parse().expect("a seed"),
                places: u64::from_str_radix(value("places"), 16).expect("places"),
                figures: FIGURES.map(|name| value(name).parse().expect("a figure")),
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Judged {
    NoWorse,
    Wrong,
    Open,
}

/// The mean of the samples and its standard error.
#[allow(clippy::cast_precision_loss, reason = "a few worlds")]
fn mean_and_error(samples: &[f64]) -> (f64, f64) {
    let count = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / count;
    let spread = samples.iter().map(|sample| (sample - mean).powi(2)).sum::<f64>() / (count - 1.0);
    (mean, (spread / count).sqrt())
}

/// What one figure's differences, later less earlier, say of it.
fn judge_figure(differences: &[f64]) -> Judged {
    let (mean, error) = mean_and_error(differences);
    if mean + 2.0 * error <= WORSE_TICKS {
        Judged::NoWorse
    } else if mean - 2.0 * error > WORSE_TICKS {
        Judged::Wrong
    } else {
        Judged::Open
    }
}

/// No worse if every figure is, wrong if any is.
fn judge(figures: &[Judged]) -> Judged {
    if figures.contains(&Judged::Wrong) {
        Judged::Wrong
    } else if figures.iter().all(|&figure| figure == Judged::NoWorse) {
        Judged::NoWorse
    } else {
        Judged::Open
    }
}

/// The middle of site `site`'s chunk, in voxels across.
fn site_column(site: usize) -> [i32; 2] {
    let grid = |at: usize| i32::try_from(at).expect("a few sites") * SITE_APART_CHUNKS * 16 + 8;
    [grid(site % 2), grid(site / 2)]
}

/// The ring's places about site `site`, in the order they are tried.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "a ring of a few metres")]
fn ring(site: usize) -> Vec<Place> {
    /// The angle between one place and the next, which no number of them lines up.
    const GOLDEN_ANGLE: f32 = 2.399_963_2;
    let [centre_x, centre_z] = site_column(site);
    (0..RING_PLACES)
        .map(|n| n * RING_STRIDE % RING_PLACES)
        .map(|n| {
            let share = (n as f32 + 0.5) / RING_PLACES as f32;
            let metres = RING_NEAR_M + (RING_FAR_M - RING_NEAR_M) * share.sqrt();
            let turn = n as f32 * GOLDEN_ANGLE;
            let [dx, dz] = [metres * turn.sin(), metres * turn.cos()];
            Place {
                x: centre_x + (dx / VOXEL_METRES).round() as i32,
                z: centre_z + (dz / VOXEL_METRES).round() as i32,
                heading_deg: (-dx).atan2(-dz).to_degrees().rem_euclid(360.0),
            }
        })
        .collect()
}

/// A world of seed `seed` with room for `hunters`, its players joined at their sites' middles and their ground
/// held, and no mob yet.
fn stage(seed: u64, hunters: usize) -> Result<(Arena, [ActorHandle; PLAYERS]), String> {
    let mut arena = Arena::generated_with("base", |options| {
        options.content.world.terrain_seed = seed;
        options.content.capacity.actors = u32::try_from(PLAYERS + hunters + SPARE_ACTORS).expect("a few thousand");
    });
    let shared = Arc::clone(&arena.shared);
    let kind = shared.options.habitus_table.player_kind();
    let mut players = [ActorHandle::NONE; PLAYERS];
    for (seat, player) in players.iter_mut().enumerate() {
        let [spawn_x, spawn_z] = site_column(seat / PLAYERS_A_SITE);
        let mut spawn = shared.options.content.players;
        (spawn.spawn_x, spawn.spawn_z, spawn.spawn_spacing_voxels) = (spawn_x, spawn_z, SPAWN_SPACING_VOXELS);
        let habitus = shared.options.habitus_table.player();
        let state = spawn_state(&spawn, habitus, 0, &arena.sim.store, &shared.options.blocks)
            .ok_or_else(|| format!("no place for the players of site {}", seat / PLAYERS_A_SITE))?;
        *player = arena.sim.actors.spawn(Actor::new(kind, state)).expect("actor room");
        (arena.sim.clients[seat].seat, arena.sim.clients[seat].actor) = (Seat::Occupied, Some(*player));
    }
    arena.settle();
    Ok((arena, players))
}

/// Spawns a zombie on `place`, where the column has room for one.
fn spawn(arena: &mut Arena, place: Place) -> Option<ActorHandle> {
    let shared = Arc::clone(&arena.shared);
    let zombie = |&kind: &u8| {
        shared.options.hunt_table.navigation(kind).is_some() && shared.options.hearing_table.of(kind).is_some()
    };
    let kind = (0..=u8::MAX).take(MORK_MAX_ACTOR_KINDS).find(zombie).expect("the base set has a zombie");
    arena.sim.spawn_mob(&shared, kind, place.x, place.z, place.heading_deg).ok().map(|mob| mob.handle)
}

/// One tick in which every player walks its own way round the compass, a leg out and a leg back, jumping, as the
/// measured world's players pace. `paced` is how many ticks they have.
fn pace(arena: &mut Arena, paced: u64) {
    let way = u16::try_from(65536 / PLAYERS).expect("a turn is shared among a few");
    let outward = (paced / PACE_LEG_TICKS).is_multiple_of(2);
    for seat in 0..PLAYERS {
        let yaw = (way * u16::try_from(seat).expect("a few players")).wrapping_add(if outward { 0 } else { HALF_TURN });
        let input = MoveInput { forward: 127, yaw, jump: true, ..MoveInput::neutral() };
        send(arena, seat, input, None);
    }
    arena.step_tick();
}

/// Whether `mob` saw a player this tick and asked for a heading.
fn sought(arena: &Arena, mob: ActorHandle) -> bool {
    let Some(target) = arena.sim.mobs.get(mob).expect("mob").target else { return false };
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    matches!(arena.sim.perception(mob, target.handle).state, PerceptionState::Evaluated { verdict: Verdict::Seen, .. })
        && routes.headed(usize::from(mob.id)).0
}

/// The places of each site's hunters in the world of `seed`: the first of the ring's from which a hunter sees a
/// player and asks for a heading in time, judged in worlds of its own so that the hunt's begins unhunted.
fn places_of(seed: u64) -> Result<Vec<Place>, String> {
    let rings: Vec<Vec<Place>> = (0..SITES).map(ring).collect();
    let mut chosen: [Vec<Place>; SITES] = Default::default();
    for from in (0..RING_PLACES).step_by(PLACES_TRIED_AT_ONCE) {
        if chosen.iter().all(|places| places.len() >= HUNTERS_A_SITE) {
            break;
        }
        let (mut arena, _) = stage(seed, SITES * PLACES_TRIED_AT_ONCE)?;
        let mut tried = Vec::new();
        for (site, ring) in rings.iter().enumerate() {
            for &place in ring.iter().skip(from).take(PLACES_TRIED_AT_ONCE) {
                if chosen[site].len() < HUNTERS_A_SITE
                    && let Some(mob) = spawn(&mut arena, place)
                {
                    tried.push((site, place, mob, false));
                }
            }
        }
        for tick in 0..SIGHT_WITHIN_TICKS {
            pace(&mut arena, u64::from(tick));
            for (_, _, mob, fit) in &mut tried {
                *fit = *fit || sought(&arena, *mob);
            }
        }
        for (site, place, _, _) in tried.into_iter().filter(|&(_, _, _, fit)| fit) {
            if chosen[site].len() < HUNTERS_A_SITE {
                chosen[site].push(place);
            }
        }
    }
    if let Some((site, places)) = chosen.iter().enumerate().find(|(_, places)| places.len() < HUNTERS_A_SITE) {
        return Err(format!("site {site}: {} of {HUNTERS_A_SITE} places see a player", places.len()));
    }
    Ok(chosen.into_iter().flatten().collect())
}

/// What names `places` (FNV-1a over their columns).
fn name_of(places: &[Place]) -> u64 {
    places
        .iter()
        .flat_map(|place| [place.x, place.z])
        .flat_map(i32::to_le_bytes)
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3))
}

/// The layout's promise, held on every tick: each actor near its site's middle, and only its site's actors in each
/// player's interest.
fn check_layout(
    arena: &Arena,
    interest: &mut Interest,
    players: &[ActorHandle; PLAYERS],
    hunters: &[ActorHandle],
    middles: &[MorkPosition; SITES],
) -> Result<(), String> {
    let near = |actor: ActorHandle, site: usize, who: &str, n: usize| {
        let at = arena.sim.actors.get(actor).expect("actor").state.position;
        let [x, y, z] = middles[site].to(&at);
        let y = if asked("P_ACROSS").is_some() { 0.0 } else { y };
        if [x, y, z].iter().all(|offset| offset.abs() <= SITE_BOUND_M) {
            Ok(())
        } else {
            Err(format!("{who} {n} is {x:.1}, {y:.1}, {z:.1} m from its site's middle"))
        }
    };
    for (n, &player) in players.iter().enumerate() {
        near(player, n / PLAYERS_A_SITE, "player", n)?;
        let extent = arena.shared.options.content.world.interest;
        interest.rank(&arena.sim.actors, player, metres(extent.horizontal_m), metres(extent.vertical_m), |_| false);
        if interest.in_interest() != IN_INTEREST {
            return Err(format!("player {n} has {} actors in its interest", interest.in_interest()));
        }
    }
    for (n, &hunter) in hunters.iter().enumerate() {
        near(hunter, n / HUNTERS_A_SITE, "hunter", n)?;
    }
    Ok(())
}

/// Prototype: the ticks between one change of a voxel at a site and the next, and how much later each site's is.
const EDIT_EVERY: u32 = 30;
const EDIT_APART: u32 = 7;

/// Prototype: for each site, the voxels a stone can be set in on the way of its hunters: on the ground half way from
/// where each starts to the site's middle, under open air.
fn ways(arena: &Arena, places: &[Place], middles: &[MorkPosition; SITES]) -> Vec<Vec<VoxelPos>> {
    let solid = |x: i32, y: i32, z: i32| {
        arena.shared.options.blocks.solid(arena.sim.store.voxel(VoxelPos::new(x, y, z)).block())
    };
    places
        .chunks(HUNTERS_A_SITE)
        .enumerate()
        .map(|(site, places)| {
            let [middle_x, middle_z] = site_column(site);
            let level = middles[site].voxel()[1];
            places
                .iter()
                .filter_map(|place| {
                    let (x, z) = (i32::midpoint(place.x, middle_x), i32::midpoint(place.z, middle_z));
                    (level - 12..level + 8)
                        .filter(|&y| solid(x, y, z) && (1..=4).all(|up| !solid(x, y + up, z)))
                        .min_by_key(|y| (y - level).abs())
                        .map(|y| VoxelPos::new(x, y + 1, z))
                })
                .collect()
        })
        .collect()
}

/// Prototype: the changes of ground of one tick. Each site's stone is set, and dug away at its next turn; `set` holds
/// the stones that lie and `turn` the next of `ways` to be used.
fn edit(arena: &mut Arena, tick: u32, ways: &[Vec<VoxelPos>], set: &mut [Option<VoxelPos>], turn: &mut [usize]) -> u64 {
    let mut edits = 0;
    for site in 0..SITES {
        let later = u32::try_from(site).expect("a few sites") * EDIT_APART;
        if tick <= later || !(tick - later).is_multiple_of(EDIT_EVERY) {
            continue;
        }
        let shared = Arc::clone(&arena.shared);
        if let Some(at) = set[site].take() {
            let event = arena.sim.edit(at, mork_core::world::block::AIR, &shared).expect("a stone dug");
            assert!(event.is_some(), "the stone was there");
            edits += 1;
            continue;
        }
        let free = |at: &VoxelPos| {
            let at = MorkPosition::of_voxel_centre([at.x, at.y, at.z]);
            !arena.sim.actors.iter().any(|(_, actor)| {
                let [x, y, z] = at.to(&actor.state.position);
                x.abs() < 1.0 && z.abs() < 1.0 && y.abs() < 3.0
            })
        };
        let ways = &ways[site];
        let Some(next) = (0..ways.len()).find(|ahead| free(&ways[(turn[site] + ahead) % ways.len()])) else { continue };
        let at = ways[(turn[site] + next) % ways.len()];
        turn[site] += next + 1;
        let under = arena.sim.store.voxel(VoxelPos::new(at.x, at.y - 1, at.z)).block();
        let event = arena.sim.edit(at, under, &shared).expect("a stone set");
        assert!(event.is_some(), "there was air");
        set[site] = Some(at);
        edits += 1;
    }
    edits
}

/// The hunt of the world of `seed`, or why the world is passed over.
fn hunt(seed: u64) -> Result<World, String> {
    let places = places_of(seed)?;
    let (mut arena, players) = stage(seed, HUNTERS)?;
    let hunters: Vec<ActorHandle> = places
        .iter()
        .map(|&place| spawn(&mut arena, place).ok_or_else(|| "a chosen place has no room".to_owned()))
        .collect::<Result<_, _>>()?;
    let middles: [MorkPosition; SITES] = std::array::from_fn(|site| {
        let [x, z] = site_column(site);
        let y = arena.sim.actors.get(players[site * PLAYERS_A_SITE]).expect("player").state.position.voxel()[1];
        MorkPosition::of_voxel_centre([x, y, z])
    });
    let kind = arena.sim.actors.get(hunters[0]).expect("hunter").kind;
    let reach = arena.shared.options.habitus_table.of(kind).expect("habitus").reach;
    let mut interest = Interest::new(arena.sim.actors.capacity());
    check_layout(&arena, &mut interest, &players, &hunters, &middles)?;

    let mut first = vec![u64::from(HUNT_TICKS); HUNTERS];
    let (mut lost, mut unhunted) = (0u64, 0u64);
    let mut fit = vec![false; HUNTERS];
    let (mut fields, mut out_of_reach, mut ratios) = (0, 0, Vec::new());
    let mut stood = vec![MorkPosition::default(); arena.sim.actors.capacity()];
    let mut kept = Kept::default();
    let mut spell = vec![0u64; HUNTERS];
    let mut pending: Vec<Option<u64>> = vec![None; arena.sim.actors.capacity()];
    let mut whole = arena.sim.navigation.as_ref().expect("navigation").scratch();
    let explain = asked("P_WHY").is_some();
    let mut scratch = explain.then(|| arena.sim.navigation.as_ref().expect("navigation").scratch());
    let mut beside = asked("P_LOST").map(|_| arena.sim.navigation.as_ref().expect("navigation").scratch());
    if asked("P_WARM").is_some() {
        for &player in &players {
            let at = arena.sim.actors.get(player).expect("player").state.position;
            arena.sim.navigation.as_mut().expect("navigation").warm_box(&arena.sim.residency, kind, &at);
        }
    }
    let mut without = vec![0; hunters.len()];
    let stones = asked("P_EDIT").map(|_| ways(&arena, &places, &middles));
    let (mut set, mut turn) = ([None; SITES], [0; SITES]);
    let mut stale = vec![0u64; HUNTERS];
    let mut since = vec![Since::default(); HUNTERS];
    for tick in 1..=HUNT_TICKS {
        let mut over = Vec::new();
        for &hunter in &hunters {
            stood[usize::from(hunter.id)] = arena.sim.actors.get(hunter).expect("hunter").state.position;
        }
        if let Some(stones) = &stones {
            kept.edits += edit(&mut arena, tick, stones, &mut set, &mut turn);
        }
        pace(&mut arena, u64::from(tick - 1));
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        for placed in routes.placed_fields(&arena.sim.residency, |id| stood[id]) {
            fields += 1;
            if placed.out_of_reach {
                out_of_reach += 1;
            } else {
                ratios.extend(placed.farthest_over_largest);
            }
            if let Some(beside) = beside.as_mut().filter(|_| placed.stopped) {
                let (costs, differing, toward) =
                    routes.beside_whole(beside, &arena.sim.residency, placed.slot, &placed.missed, &placed.near);
                assert_eq!(differing, 0, "seed {seed}: a stopped field gives the whole one's costs");
                kept.settled.0 += placed.cells;
                kept.settled.1 += toward;
                kept.stopped_followers += placed.costs.len() + placed.missed.len();
                let farthest = placed.costs.iter().copied().max().unwrap_or(0);
                for (&(id, _), _) in placed.missed.iter().zip(&costs).filter(|(_, cost)| cost.is_some()) {
                    pending[id].get_or_insert(u64::from(tick));
                }
                let ids = placed.missed.iter().map(|&(id, _)| id);
                kept.detours.extend(ids.zip(costs).filter_map(|(id, cost)| cost.map(|cost| (id, cost, farthest))));
            }
            if let Some(scratch) = scratch.as_mut().filter(|_| !placed.missed.is_empty()) {
                for place in 0..crate::nav::Held::places(&arena.sim.residency) {
                    scratch.release(place);
                }
                let step = placed.missed.len().div_ceil(8);
                for &(id, from) in placed.missed.iter().step_by(step) {
                    let extent = routes.field_box();
                    let why = crate::nav::why_not(scratch, &arena.sim.residency, extent, placed.goal, from);
                    let [dx, dy, dz] = arena.sim.actors.get(players[0]).map_or([0.0; 3], |_| {
                        let anchor = |cell: crate::nav::CellRef| {
                            MorkPosition::of_voxel_centre([
                                cell.chunk.x * 16 + i32::from(cell.column) % 16,
                                cell.chunk.y * 16 + i32::from(cell.rest),
                                cell.chunk.z * 16 + i32::from(cell.column) / 16,
                            ])
                        };
                        anchor(placed.goal).to(&anchor(from))
                    });
                    kept.whys.push(format!(
                        "why seed={seed} tick={tick} mob={id} missed={} of={} stopped={} off={dx:.1},{dy:.1},{dz:.1} from_here={} to_goal={} rise={:?} drop={:?} {} goal={:?} from={from:?}",
                        placed.missed.len(),
                        placed.missed.len() + placed.costs.len(),
                        placed.stopped,
                        why.from_here,
                        why.to_goal,
                        why.rise,
                        why.drop,
                        why.shown,
                        placed.goal,
                    ));
                }
            }
            let mut costs = placed.costs;
            costs.sort_unstable();
            kept.fields.push((costs, placed.missed.len(), placed.cells, placed.largest, placed.no_cell));
        }
        for (n, &hunter) in hunters.iter().enumerate() {
            let before = stood[usize::from(hunter.id)];
            let [cx, cy, cz] = before.chunk;
            // As the tick's mobs stepped: after the ground was kept, from where they stood, and the players
            // where they stand now.
            let stepped = arena.sim.residency.holds_around(ChunkPos::new(cx, cy, cz));
            let target = arena.sim.mobs.get(hunter).expect("hunter").target;
            let hunting = stepped && target.is_some();
            let headed = hunting && routes.headed(usize::from(hunter.id)).1;
            let in_reach = hunting
                && target.and_then(|target| arena.sim.actors.get(target.handle)).is_some_and(|player| {
                    let [x, y, z] = before.to(&player.state.position);
                    x * x + y * y + z * z <= reach * reach
                });
            if headed {
                first[n] = first[n].min(u64::from(tick));
            }
            lost += u64::from(!headed && !in_reach);
            unhunted += u64::from(!hunting);
            kept.hunted += u64::from(hunting);
            kept.headed += u64::from(headed);
            kept.reached += u64::from(in_reach);
            kept.by_hundred[usize::try_from((tick - 1) / 100).expect("a hundred")] += u64::from(headed || in_reach);
            if headed || in_reach {
                let since = pending[usize::from(hunter.id)].take();
                kept.waits.extend(since.map(|since| u64::from(tick) - since));
                if since.is_some_and(|since| u64::from(tick) - since > REMEMBERS) {
                    kept.let_down.insert(hunter.id);
                }
            }
            if headed || in_reach || !hunting {
                if spell[n] > 0 {
                    kept.spells.push(spell[n]);
                }
                spell[n] = 0;
            } else {
                spell[n] += 1;
                if spell[n] == REMEMBERS + 1 {
                    over.push((usize::from(hunter.id), before));
                }
            }
            let since = &mut since[n];
            if stepped == since.stalled {
                since.stalled = !stepped;
                if asked("P_STALL").is_some() {
                    let nearest = players
                        .iter()
                        .map(|&player| arena.sim.actors.get(player).expect("player").state.position)
                        .min_by(|a, b| {
                            let far =
                                |to: &MorkPosition| before.to(to).iter().map(|metres| metres * metres).sum::<f32>();
                            far(a).total_cmp(&far(b))
                        })
                        .expect("a player");
                    let away: [i32; 3] = std::array::from_fn(|axis| before.chunk[axis] - nearest.chunk[axis]);
                    println!(
                        "stall seed={seed} tick={tick} mob={} {} headed={} chunks_away={away:?} metres={:?}",
                        hunter.id,
                        if stepped { "moves" } else { "stops" },
                        since.had_heading,
                        nearest.to(&before).map(|metres| metres.round()),
                    );
                }
            }
            match target {
                _ if !stepped => {
                    since.why = usize::from(!since.had_heading);
                    kept.idle_for[since.why] += 1;
                }
                Some(target) => {
                    if target.ticks_unseen == 0 || !since.held {
                        *since = Since { held: true, from: before, ..Since::default() };
                    }
                    since.ticks += 1;
                    since.headed += u32::from(headed);
                    since.had_heading = headed;
                    since.target = Some(target);
                    let (arrived, to_old, waits) = routes.went(usize::from(hunter.id));
                    since.arrived += u32::from(arrived);
                    since.waits += u32::from(headed && waits);
                    since.to_old += u32::from(to_old);
                    since.still += u32::from(headed && since.was.to(&before).iter().all(|metres| metres.abs() < 0.01));
                    since.was = before;
                }
                None => {
                    if let Some(target) = since.target.filter(|_| since.held && asked("P_STALL").is_some()) {
                        let flat = |[x, _, z]: [f32; 3]| x.hypot(z);
                        let sensed = before.to(&target.last_seen);
                        let player =
                            arena.sim.actors.get(target.handle).map(|player| before.to(&player.state.position));
                        println!(
                            "gave_up seed={seed} tick={tick} mob={} of={} headed={} arrived={} to_old={} waits={} still={} came={:.1} left={:.1} left_up={:.1} player={:.1} player_up={:.1}",
                            hunter.id,
                            since.ticks,
                            since.headed,
                            since.arrived,
                            since.to_old,
                            since.waits,
                            since.still,
                            flat(since.from.to(&before)),
                            flat(sensed),
                            sensed[1],
                            player.map_or(f32::NAN, flat),
                            player.map_or(f32::NAN, |player| player[1]),
                        );
                    }
                    if since.held {
                        let [x, _, z] = since.from.to(&before);
                        kept.given_up.push((since.headed, f64::from(x.hypot(z))));
                        since.why = 2 + usize::from(since.headed * 2 < since.ticks);
                        (since.held, since.had_heading) = (false, false);
                    }
                    kept.idle_for[since.why.max(2)] += 1;
                }
            }
            if tick <= SIGHT_WITHIN_TICKS {
                fit[n] = fit[n] || sought(&arena, hunter);
            }
        }
        for (&hunter, wait) in hunters.iter().zip(&mut stale) {
            let hunting = arena.sim.mobs.get(hunter).expect("hunter").target.is_some();
            match routes.on_marked(usize::from(hunter.id)) {
                Some(true) => *wait += 1,
                None if *wait > 0 && hunting => *wait += 1,
                _ if *wait > 0 => kept.stale.push(std::mem::take(wait)),
                _ => {}
            }
        }
        if !over.is_empty() {
            for (way, &(id, _)) in routes.have_a_way(&mut whole, &arena.sim.residency, &over).iter().zip(&over) {
                kept.long[way.map_or(2, |way| usize::from(!way))] += 1;
                kept.long_with_a_slot += usize::from(*way == Some(true) && routes.route_of(id).is_some());
            }
        }
        kept.goals.push(routes.goals_alive());
        for (hunter, before) in hunters.iter().zip(&mut without) {
            let now = routes.without(usize::from(hunter.id));
            if now < *before || tick == HUNT_TICKS {
                kept.without.extend(Some((*before).max(now)).filter(|&ticks| ticks > 0));
            }
            *before = now;
        }
        if u64::from(tick) == REMEMBERS {
            let late: Vec<(usize, MorkPosition)> = hunters
                .iter()
                .zip(&first)
                .filter(|&(_, &first)| first > REMEMBERS)
                .map(|(hunter, _)| usize::from(hunter.id))
                .map(|id| (id, stood[id]))
                .collect();
            for way in routes.have_a_way(&mut whole, &arena.sim.residency, &late) {
                kept.late[way.map_or(2, |way| usize::from(!way))] += 1;
            }
        }
        if tick == SIGHT_WITHIN_TICKS && fit.contains(&false) {
            let missed = fit.iter().filter(|&&fit| !fit).count();
            return Err(format!("{missed} hunters do not see a player and ask for a heading in time"));
        }
        check_layout(&arena, &mut interest, &players, &hunters, &middles)
            .map_err(|why| format!("tick {tick}: {why}"))?;
    }
    let built = arena.stats().nav.builds_completed;
    let read = u64::try_from(fields).expect("a count");
    // A tick that goes on to the next build can fill a slot twice, and only the last is there to read.
    let carries = crate::nav::proto::SWITCHES.carry && read <= built;
    assert!(read == built || carries, "seed {seed}: every field placed was read");
    kept.waiting = pending.iter().filter(|since| since.is_some()).count();
    for (id, _) in pending
        .iter()
        .enumerate()
        .filter(|(_, since)| since.is_some_and(|since| u64::from(HUNT_TICKS) - since > REMEMBERS))
    {
        kept.let_down.insert(u16::try_from(id).expect("an actor's id"));
    }
    kept.stale_to_the_end = stale.iter().filter(|&&ticks| ticks > 0).count();
    kept.stale.extend(stale.into_iter().filter(|&ticks| ticks > 0));
    kept.evicted = arena.stats().nav.routes_released_by_saturation;
    kept.first.clone_from(&first);
    kept.spells.extend(spell.into_iter().filter(|&ticks| ticks > 0));
    let routes = arena.sim.navigation.as_mut().expect("navigation");
    kept.ended = routes.now();
    for trace in routes.traces() {
        kept.builds.extend(&trace.builds);
        for (sum, lost) in kept.lost.iter_mut().zip(trace.lost) {
            *sum += lost;
        }
        kept.to_goal += trace.to_goal;
        kept.to_old += trace.to_old;
        kept.mend_units += trace.mend_units;
        kept.mended += trace.mended;
        kept.idle_ticks += trace.idle_ticks;
        kept.idle_units += trace.idle_units;
        // A mark on a slot nobody followed at the next count was on no followed slot.
        kept.marks
            .extend(trace.marks.iter().filter(|mark| mark.end != Unmarked::Unfollowed || mark.ended - mark.since > 1));
        kept.marked_ticks += trace.marked_ticks;
        kept.followed_ticks += trace.followed_ticks;
        kept.misses.extend(&trace.misses);
        kept.past_unbuilt += trace.past_unbuilt;
        kept.heading_asks += trace.heading_asks;
        kept.heading_units += trace.heading_units;
        kept.look_asks += trace.look_asks;
    }
    Ok(World {
        seed,
        places: name_of(&places),
        ticks: [first.iter().sum(), lost, unhunted],
        fields,
        out_of_reach,
        ratios,
        kept,
    })
}

/// Prototype: the ticks a hunter remembers a place it no longer sees.
const REMEMBERS: u64 = 150;

#[allow(clippy::cast_precision_loss, clippy::too_many_lines, reason = "a prototype")]
fn print_kept(worlds: &[World]) {
    use crate::nav::proto::{Built, End, LOST, SWITCHES};
    println!("kept switches {:?}", *SWITCHES);
    let kept: Vec<&Kept> = worlds.iter().map(|world| &world.kept).collect();
    let sum = |of: &dyn Fn(&Kept) -> u64| kept.iter().map(|&kept| of(kept)).sum::<u64>();
    let firsts: Vec<u64> = kept.iter().flat_map(|kept| kept.first.iter().copied()).collect();
    let within = |ticks: u64| firsts.iter().filter(|&&first| first <= ticks).count() as f64 / firsts.len() as f64;
    let each: Vec<f64> = kept
        .iter()
        .map(|kept| kept.first.iter().filter(|&&first| first <= REMEMBERS).count() as f64 / HUNTERS as f64)
        .collect();
    let (_, error) = mean_and_error(&each);
    println!(
        "kept first within 30/75/150/300/999 {:.3} {:.3} {:.3} {:.3} {:.3} error150={error:.3} worst={:.3}",
        within(30),
        within(75),
        within(150),
        within(300),
        within(999),
        each.iter().copied().fold(1.0, f64::min),
    );
    let hunted = sum(&|kept| kept.hunted) as f64;
    println!(
        "kept of hunted: headed {:.3} within reach {:.3}; ticks served by hundreds {:?}",
        sum(&|kept| kept.headed) as f64 / hunted,
        sum(&|kept| kept.reached) as f64 / hunted,
        (0..10)
            .map(|at| sum(&|kept| kept.by_hundred[at]) as f64 / (worlds.len() * HUNTERS * 100) as f64)
            .map(|share| format!("{share:.2}"))
            .collect::<Vec<_>>()
    );
    // A lasting pursuit: what hunters go without a heading and their player out of reach in one go, past what they
    // remember.
    let in_long = |kept: &Kept| kept.spells.iter().filter(|&&spell| spell > REMEMBERS).sum::<u64>();
    let long = |at: usize| kept.iter().map(|kept| kept.long[at]).sum::<usize>();
    println!(
        "kept spells over {REMEMBERS}: {}, {:.3} of the hunted ticks; hunters who came to one {} with a way ({} of them with a slot), {} without, {} with no goal",
        kept.iter().map(|kept| kept.spells.iter().filter(|&&spell| spell > REMEMBERS).count()).sum::<usize>(),
        sum(&in_long) as f64 / hunted,
        long(0),
        kept.iter().map(|kept| kept.long_with_a_slot).sum::<usize>(),
        long(1),
        long(2),
    );
    let mut lasting: Vec<(f64, u64)> =
        worlds.iter().map(|world| (in_long(&world.kept) as f64 / HUNTERS as f64, world.seed)).collect();
    for (ticks, seed) in &lasting {
        println!("each lasting seed={seed} {ticks:.4}");
    }
    for world in worlds {
        println!("each long_with_a_way seed={} {}", world.seed, world.kept.long[0]);
    }
    lasting.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "kept lasting: {:.1} ticks a hunter in spells over {REMEMBERS}; the worst worlds {}",
        lasting.iter().map(|(ticks, _)| ticks).sum::<f64>() / worlds.len() as f64,
        lasting.iter().take(3).map(|(ticks, seed)| format!("{seed}: {ticks:.0}")).collect::<Vec<_>>().join(", "),
    );
    let all_hunters = (worlds.len() * HUNTERS) as f64;
    let on_a_route: Vec<f64> =
        kept.iter().flat_map(|kept| kept.given_up.iter()).filter(|one| one.0 >= 75).map(|one| one.1).collect();
    println!(
        "kept not hunted, ticks a hunter: {}; given up {} times, {} of them after 75 ticks or more on a route, by then {:.1} m from where they last sensed it on average",
        IDLE_FOR
            .iter()
            .enumerate()
            .map(|(at, why)| format!("{why} {:.1}", sum(&|kept| kept.idle_for[at]) as f64 / all_hunters))
            .collect::<Vec<_>>()
            .join(", "),
        kept.iter().map(|kept| kept.given_up.len()).sum::<usize>(),
        on_a_route.len(),
        on_a_route.iter().sum::<f64>() / on_a_route.len().max(1) as f64,
    );
    for (at, name) in
        ["idle_not_held_headed", "idle_not_held", "idle_gave_up_routed", "idle_gave_up"].iter().enumerate()
    {
        for world in worlds {
            println!("each {name} seed={} {:.4}", world.seed, world.kept.idle_for[at] as f64 / HUNTERS as f64);
        }
    }
    let mut misses: Vec<(u64, Unmarked)> =
        kept.iter().flat_map(|kept| kept.misses.iter().map(|mark| (mark.ended - mark.since, mark.end))).collect();
    misses.sort_by_key(|miss| miss.0);
    if !misses.is_empty() {
        let ended = |end: Unmarked, over: u64| misses.iter().filter(|miss| miss.1 == end && miss.0 > over).count();
        println!(
            "kept slots marked by one with no way {}: median {} p90 {} p99 {} most {}; replaced {} evicted {} unfollowed {} open {}; over {REMEMBERS}: replaced {} evicted {} unfollowed {} open {}",
            misses.len(),
            misses[misses.len() / 2].0,
            misses[misses.len() * 9 / 10].0,
            misses[misses.len() * 99 / 100].0,
            misses[misses.len() - 1].0,
            ended(Unmarked::Replaced, 0),
            ended(Unmarked::Evicted, 0),
            ended(Unmarked::Unfollowed, 0),
            ended(Unmarked::Open, 0),
            ended(Unmarked::Replaced, REMEMBERS),
            ended(Unmarked::Evicted, REMEMBERS),
            ended(Unmarked::Unfollowed, REMEMBERS),
            ended(Unmarked::Open, REMEMBERS),
        );
    }
    let mut without: Vec<u32> = kept.iter().flat_map(|kept| kept.without.iter().copied()).collect();
    without.sort_unstable();
    let at = |share: usize| without.get(without.len() * share / 1000).copied().unwrap_or(0);
    println!(
        "kept late without a route: {} spells, median {} p90 {} p99 {} p99.9 {} most {}; over {REMEMBERS} {}",
        without.len(),
        at(500),
        at(900),
        at(990),
        at(999),
        without.last().copied().unwrap_or(0),
        without.iter().filter(|&&ticks| u64::from(ticks) > REMEMBERS).count(),
    );
    let headings = sum(&|kept| kept.to_goal + kept.to_old + kept.lost.iter().sum::<u64>()) as f64;
    print!(
        "kept headings: to the goal {:.3} to an older place {:.3}",
        sum(&|kept| kept.to_goal) as f64 / headings,
        sum(&|kept| kept.to_old) as f64 / headings
    );
    for (at, why) in LOST.iter().enumerate() {
        print!(" {why} {:.3}", sum(&|kept| kept.lost[at]) as f64 / headings);
    }
    println!(
        "; for an unbuilt column where one past it had a way {:.5}",
        sum(&|kept| kept.past_unbuilt) as f64 / headings
    );
    let builds: Vec<&Built> = kept.iter().flat_map(|kept| kept.builds.iter()).collect();
    let all = |of: &dyn Fn(&Built) -> u64| builds.iter().map(|&built| of(built)).sum::<u64>();
    let mend = sum(&|kept| kept.mend_units);
    let idle = sum(&|kept| kept.idle_units);
    let answers = sum(&|kept| kept.heading_units);
    let spent = all(&|built| built.graph_units + built.field_units) + mend + answers;
    let share = |units: u64| units as f64 / (spent + idle) as f64;
    println!(
        "kept asked: {} times by headings, {:.4} of the units; {} times by looks",
        sum(&|kept| kept.heading_asks),
        share(answers),
        sum(&|kept| kept.look_asks),
    );
    println!(
        "kept units: spent {spent} idle {:.3} mending {:.3} ({} graphs) thrown field {:.3}",
        share(idle),
        share(mend),
        kept.iter().map(|kept| kept.mended).sum::<u32>(),
        share(all(&|built| built.thrown_units)),
    );
    for end in [End::Placed, End::Discarded, End::NoGoal, End::Running] {
        for moved in [false, true] {
            let these: Vec<&&Built> =
                builds.iter().filter(|built| built.end == end && (built.still == 0) == moved).collect();
            if these.is_empty() {
                continue;
            }
            let sum = |of: &dyn Fn(&Built) -> u64| these.iter().map(|built| of(built)).sum::<u64>();
            let count = these.len() as f64;
            println!(
                "kept builds {end:?}{}: {} graphs' units {:.3} field's {:.3} | each: ticks {:.1} graphs {:.1} columns {:.0} graph units {:.0} field units {:.0} restarts {:.2} cohort {:.1} still {:.1} stopped {:.2}",
                if moved { " goal left" } else { "" },
                these.len(),
                share(sum(&|built| built.graph_units)),
                share(sum(&|built| built.field_units)),
                sum(&|built| built.ended - built.started) as f64 / count,
                sum(&|built| u64::from(built.graphs)) as f64 / count,
                sum(&|built| u64::from(built.columns)) as f64 / count,
                sum(&|built| built.graph_units) as f64 / count,
                sum(&|built| built.field_units) as f64 / count,
                sum(&|built| u64::from(built.restarts)) as f64 / count,
                sum(&|built| u64::from(built.cohort)) as f64 / count,
                sum(&|built| u64::from(built.still)) as f64 / count,
                sum(&|built| u64::from(built.stopped_at != u32::MAX)) as f64 / count,
            );
        }
    }
    // Builds that found nobody, as they looked: with somebody missing at the last look, and with nobody to look for.
    // Then what the others spent past the last follower they found, while another was missing.
    let of_spent = |units: u64| units as f64 / spent as f64;
    let alone = |missing: Option<bool>, end: Option<End>| {
        let these = || {
            builds.iter().filter(move |built| {
                built.found == 0 && built.missing == missing && end.is_none_or(|end| built.end == end)
            })
        };
        let units = these().map(|built| built.units()).sum::<u64>();
        let restarts = these().map(|built| built.restarts).sum::<u32>();
        format!("{} builds {:.4} of the units, {restarts} restarts", these().count(), of_spent(units))
    };
    let tails: u64 = builds
        .iter()
        .filter(|built| built.found > 0 && built.missing == Some(true))
        .map(|built| built.units() - built.found_at)
        .sum();
    println!(
        "kept found nobody: somebody missing {} | nobody to look for {} | never looked {} | past the last found, another missing {:.4} | of {} builds",
        alone(Some(true), None),
        alone(Some(false), None),
        alone(None, None),
        of_spent(tails),
        builds.len(),
    );
    for end in [End::Placed, End::Discarded, End::NoGoal, End::Running] {
        println!(
            "kept nobody {end:?}: missing {} | none to look for {} | never looked {}",
            alone(Some(true), Some(end)),
            alone(Some(false), Some(end)),
            alone(None, Some(end))
        );
    }
    // The same by where followers stood as fields were placed, which today's code, that never looks, can be asked too.
    let (mut nobody, mut units) = (0, 0);
    for kept in &kept {
        let placed = kept.builds.iter().filter(|built| built.end == End::Placed);
        for (built, _) in placed.zip(&kept.fields).filter(|(_, field)| field.0.is_empty()) {
            nobody += 1;
            units += built.units();
        }
    }
    println!("kept placed with nobody in reach: {nobody} fields, {:.4} of the units spent", of_spent(units));
    if kept.iter().any(|kept| !kept.marks.is_empty()) {
        for to_the_end in [true, false] {
            let mut waits: Vec<f64> = kept.iter().flat_map(|kept| kept.marked(to_the_end)).collect();
            waits.sort_by(f64::total_cmp);
            println!(
                "kept marked {}: mean {:.1} median {} p90 {} p99 {}",
                if to_the_end { "to the end" } else { "as followed" },
                waits.iter().sum::<f64>() / waits.len() as f64,
                percentile(&waits, 0.5),
                percentile(&waits, 0.9),
                percentile(&waits, 0.99),
            );
            for world in worlds {
                let waits = world.kept.marked(to_the_end);
                let name = if to_the_end { "marked_to_the_end" } else { "marked_as_followed" };
                println!("each {name} seed={} {:.4}", world.seed, waits.iter().sum::<f64>() / waits.len() as f64);
            }
        }
        let mut waits: Vec<f64> = kept.iter().flat_map(|kept| kept.stale.iter().map(|&ticks| ticks as f64)).collect();
        waits.sort_by(f64::total_cmp);
        println!(
            "kept hunters' waits for newer ground: {} mean {:.1} median {} p90 {} p99 {}, {} to the end; {:.1} ticks a hunter",
            waits.len(),
            waits.iter().sum::<f64>() / waits.len() as f64,
            percentile(&waits, 0.5),
            percentile(&waits, 0.9),
            percentile(&waits, 0.99),
            kept.iter().map(|kept| kept.stale_to_the_end).sum::<usize>(),
            waits.iter().sum::<f64>() / (worlds.len() * HUNTERS) as f64,
        );
        for world in worlds {
            let all = world.kept.stale.iter().sum::<u64>() as f64;
            println!("each hunters_wait seed={} {:.4}", world.seed, all / world.kept.stale.len() as f64);
        }
        let ended = |end: Unmarked| {
            kept.iter().map(|kept| kept.marks.iter().filter(|mark| mark.end == end).count()).sum::<usize>()
        };
        println!(
            "kept marks {} by {} edits: replaced {} evicted {} unfollowed {} no goal {} open {}; of followers' ticks on a slot, on a marked one {:.3}",
            kept.iter().map(|kept| kept.marks.len()).sum::<usize>(),
            sum(&|kept| kept.edits),
            ended(Unmarked::Replaced),
            ended(Unmarked::Evicted),
            ended(Unmarked::Unfollowed),
            ended(Unmarked::NoGoal),
            ended(Unmarked::Open),
            sum(&|kept| kept.marked_ticks) as f64 / sum(&|kept| kept.followed_ticks) as f64,
        );
    }
    let fields: Vec<_> = kept.iter().flat_map(|kept| kept.fields.iter()).collect();
    let followers: usize = fields.iter().map(|field| field.0.len() + field.1).sum();
    let missed: usize = fields.iter().map(|field| field.1).sum();
    let mut cells: Vec<f64> = fields.iter().map(|field| field.2 as f64).collect();
    cells.sort_by(f64::total_cmp);
    println!(
        "kept fields {} followers {followers} missed {missed} ({:.3}); no cell {}; none found {}; cells median {:.0} p10 {:.0} p90 {:.0}",
        fields.len(),
        missed as f64 / followers as f64,
        fields.iter().map(|field| field.4).sum::<usize>(),
        fields.iter().filter(|field| field.0.is_empty()).count(),
        percentile(&cells, 0.5),
        percentile(&cells, 0.1),
        percentile(&cells, 0.9),
    );
    // Of the followers found, how many a bound past the nearer ones would lose.
    let costs: Vec<f64> = {
        let mut costs: Vec<f64> = fields.iter().flat_map(|field| field.0.iter().map(|&cost| f64::from(cost))).collect();
        costs.sort_by(f64::total_cmp);
        costs
    };
    println!(
        "kept follower costs median {:.0} p90 {:.0} p99 {:.0} most {:.0}",
        percentile(&costs, 0.5),
        percentile(&costs, 0.9),
        percentile(&costs, 0.99),
        percentile(&costs, 1.0)
    );
    for (percent, least) in [(0, 60), (0, 120), (0, 200), (25, 60), (50, 60), (100, 60), (100, 120), (200, 60)] {
        let (mut lost, mut from) = (0, 0);
        for field in &fields {
            let mut farthest = 0;
            for (at, &cost) in field.0.iter().enumerate() {
                if at > 0 && cost > farthest + least.max(farthest * percent / 100) {
                    lost += field.0.len() - at;
                    from += 1;
                    break;
                }
                farthest = cost;
            }
        }
        println!("kept bound {percent}% least {least}: loses {lost} of {} found, in {from} fields", costs.len());
    }
    let late = |at: usize| kept.iter().map(|kept| kept.late[at]).sum::<usize>();
    let hunters = worlds.len() * HUNTERS;
    // Of those with a heading or a way by then, those with a heading.
    let served: Vec<f64> = kept
        .iter()
        .map(|kept| {
            let headed = HUNTERS - kept.late.iter().sum::<usize>();
            headed as f64 / (headed + kept.late[0]) as f64
        })
        .collect();
    for (world, served) in worlds.iter().zip(&served) {
        println!(
            "each served seed={} {served:.4} late {:?} edges {} builds {}",
            world.seed,
            world.kept.late,
            world.kept.evicted,
            world.kept.builds.len()
        );
    }
    let (mean, error) = mean_and_error(&served);
    println!(
        "kept late at {REMEMBERS}: of {hunters} hunters {} with a way, {} without, {} with no goal; of those with a way or a heading, headed {mean:.3} less 2 errors {:.3}, worst {:.3}",
        late(0),
        late(1),
        late(2),
        mean - 2.0 * error,
        served.iter().copied().fold(1.0, f64::min),
    );
    let mut goals: Vec<f64> = kept.iter().flat_map(|kept| kept.goals.iter().map(|&goals| goals as f64)).collect();
    goals.sort_by(f64::total_cmp);
    println!(
        "kept goals alive median {} p90 {} most {}; routes evicted {}; builds {}",
        percentile(&goals, 0.5),
        percentile(&goals, 0.9),
        percentile(&goals, 1.0),
        kept.iter().map(|kept| kept.evicted).sum::<u64>(),
        builds.len(),
    );
    if asked("P_LOST").is_some() {
        let mut waits: Vec<f64> = kept.iter().flat_map(|kept| kept.waits.iter().map(|&ticks| ticks as f64)).collect();
        waits.sort_by(f64::total_cmp);
        if !waits.is_empty() {
            println!(
                "kept detours wait median {} p90 {} most {}, {} over {REMEMBERS} of {}; still waiting at the end {}; hunters let down {}",
                percentile(&waits, 0.5),
                percentile(&waits, 0.9),
                percentile(&waits, 1.0),
                waits.iter().filter(|&&ticks| ticks > REMEMBERS as f64).count(),
                waits.len(),
                kept.iter().map(|kept| kept.waiting).sum::<usize>(),
                kept.iter().map(|kept| kept.let_down.len()).sum::<usize>(),
            );
        }
        let (cells, toward) = kept.iter().fold((0, 0), |sum, kept| (sum.0 + kept.settled.0, sum.1 + kept.settled.1));
        println!("kept toward: {toward} of {cells} cells settled, {:.3}", toward as f64 / cells as f64);
        let followers = kept.iter().map(|kept| kept.stopped_followers).sum::<usize>();
        let detours: Vec<_> = kept.iter().flat_map(|kept| kept.detours.iter()).collect();
        let hunters: usize = kept
            .iter()
            .map(|kept| kept.detours.iter().map(|detour| detour.0).collect::<std::collections::BTreeSet<_>>().len())
            .sum();
        let past = |percent: u32| detours.iter().filter(|(_, cost, far)| *cost > far + far * percent / 100).count();
        println!(
            "kept detours: {} of {followers} followers of stopped fields, {:.4}; {hunters} hunters of {}, in {} worlds; past the farthest by 50/100/200%: {} {} {}; fields with none found {}",
            detours.len(),
            detours.len() as f64 / followers as f64,
            worlds.len() * HUNTERS,
            kept.iter().filter(|kept| !kept.detours.is_empty()).count(),
            past(50),
            past(100),
            past(200),
            detours.iter().filter(|detour| detour.2 == 0).count(),
        );
    }
    for why in kept.iter().flat_map(|kept| kept.whys.iter()) {
        println!("{why}");
    }
}

/// Whether the hunters hunted, holding a target and stepped, in half of their ticks or more.
fn hunted_enough(world: &World) -> Result<(), String> {
    let all = HUNTERS as u64 * u64::from(HUNT_TICKS);
    let unhunted = world.ticks[2];
    if unhunted * 2 <= all { Ok(()) } else { Err(format!("hunted in {} of {all} hunter ticks", all - unhunted)) }
}

/// The hunts of `seeds`, `threads` at a time, in their order.
fn hunts(seeds: &[u64], threads: usize) -> Vec<Result<World, String>> {
    seeds
        .chunks(threads)
        .flat_map(|batch| {
            thread::scope(|scope| {
                let running: Vec<_> = batch.iter().map(|&seed| scope.spawn(move || hunt(seed))).collect();
                running.into_iter().map(|one| one.join().expect("a hunt ends")).collect::<Vec<_>>()
            })
        })
        .collect()
}

/// The first `count` worlds from seed 1 on that hold the layout and hunt enough.
fn first_worlds(count: usize, threads: usize) -> Vec<World> {
    let mut worlds = Vec::new();
    let from = number("P_FROM", 1) as u64;
    let mut seed = from;
    let most = from - 1 + count as u64 * SEEDS_A_WORLD;
    while worlds.len() < count {
        assert!(
            seed <= most,
            "fewer than one seed in {SEEDS_A_WORLD} holds the layout: {} of {}",
            worlds.len(),
            seed - 1
        );
        let seeds: Vec<u64> = (seed..=most).take(threads).collect();
        for (&tried, world) in seeds.iter().zip(hunts(&seeds, threads)) {
            if worlds.len() == count {
                break;
            }
            match world.and_then(|world| hunted_enough(&world).map(|()| world)) {
                Ok(world) => {
                    println!("{}", world.line());
                    worlds.push(world);
                }
                Err(why) => println!("passed seed={tried} {why}"),
            }
        }
        seed += seeds.len() as u64;
    }
    worlds
}

/// The worlds an earlier run took, on its places. Prototype: one that breaks the layout is named and left out.
fn same_worlds(earlier: Vec<Earlier>, threads: usize) -> (Vec<Earlier>, Vec<World>) {
    let seeds: Vec<u64> = earlier.iter().map(|world| world.seed).collect();
    earlier
        .into_iter()
        .zip(hunts(&seeds, threads))
        .filter_map(|(before, world)| match world {
            Ok(world) => {
                println!("{}", world.line());
                assert_eq!(world.places, before.places, "seed {}: the hunters' places differ", before.seed);
                Some((before, world))
            }
            Err(why) => {
                println!("left out seed={} {why}", before.seed);
                None
            }
        })
        .unzip()
}

/// The value below or at which `share` of the sorted values lie, by the nearest rank.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a rank")]
fn percentile(sorted: &[f64], share: f64) -> f64 {
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted.get(rank.saturating_sub(1)).copied().unwrap_or(f64::NAN)
}

#[allow(clippy::cast_precision_loss, reason = "a few worlds and fields")]
fn print_totals(worlds: &[World]) {
    println!("total worlds={}", worlds.len());
    for (at, name) in FIGURES.iter().enumerate() {
        let figures: Vec<f64> = worlds.iter().map(|world| world.figures()[at]).collect();
        let (mean, error) = mean_and_error(&figures);
        let deviation = error * (figures.len() as f64).sqrt();
        let least = figures.iter().copied().fold(f64::INFINITY, f64::min);
        let most = figures.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        println!("total {name} mean={mean:.4} deviation={deviation:.4} least={least:.4} most={most:.4}");
    }
    let fields: usize = worlds.iter().map(|world| world.fields).sum();
    let out_of_reach: usize = worlds.iter().map(|world| world.out_of_reach).sum();
    println!("total fields={fields} out_of_reach={out_of_reach} share={:.4}", out_of_reach as f64 / fields as f64);
    let mut ratios: Vec<f64> = worlds.iter().flat_map(|world| world.ratios.iter().copied()).collect();
    ratios.sort_by(f64::total_cmp);
    println!(
        "total farthest_over_largest median={:.4} p90={:.4} fields={}",
        percentile(&ratios, 0.5),
        percentile(&ratios, 0.9),
        ratios.len()
    );
}

fn print_comparison(earlier: &[Earlier], worlds: &[World]) {
    let judged: Vec<Judged> = FIGURES
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let differences: Vec<f64> =
                earlier.iter().zip(worlds).map(|(before, now)| now.figures()[at] - before.figures[at]).collect();
            let (mean, error) = mean_and_error(&differences);
            let judged = judge_figure(&differences);
            let each: Vec<String> = differences.iter().map(|difference| format!("{difference:+.2}")).collect();
            println!("difference {name} {}", each.join(" "));
            println!("judged {name} mean={mean:+.4} error={error:.4} {judged:?}");
            judged
        })
        .collect();
    println!("judged {:?}", judge(&judged));
}

/// What the run is asked by `name`.
#[allow(clippy::disallowed_methods, reason = "a measurement run by hand takes what it is asked from the environment")]
fn asked(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The number `name` asks for, or `unasked`.
fn number(name: &str, unasked: usize) -> usize {
    asked(name).map_or(unasked, |value| value.parse().unwrap_or_else(|_| panic!("{name} is a number: {value}")))
}

#[test]
#[ignore = "a measurement, run by hand: cargo test --release -p mork-server --lib \
            sim::hunt_floor::how_well_hunters_are_served -- --ignored --nocapture, with MORK_HUNT_WORLDS=48 for the \
            longer run, MORK_HUNT_EARLIER=<the output of an earlier run> to judge against it, and \
            MORK_HUNT_THREADS"]
fn how_well_hunters_are_served() {
    let clock = Stopwatch::start();
    let parallel = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let threads = number("MORK_HUNT_THREADS", parallel.min(8)).max(1);
    if let Some(path) = asked("MORK_HUNT_EARLIER") {
        let lines = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}"));
        let earlier = earlier_of(&lines);
        assert!(earlier.len() > 1, "{path} has the lines of two worlds or more");
        let (earlier, worlds) = same_worlds(earlier, threads);
        print_totals(&worlds);
        print_kept(&worlds);
        print_comparison(&earlier, &worlds);
    } else {
        let worlds = first_worlds(number("MORK_HUNT_WORLDS", WORLDS), threads);
        print_totals(&worlds);
        print_kept(&worlds);
    }
    println!("took {} on {threads} threads", clock.wall());
}

/// Two samples `m - h` and `m + h` have the mean `m` and the standard error `h`.
#[test]
fn a_figure_is_no_worse_wrong_or_open_by_its_mean_and_twice_its_standard_error() {
    assert_eq!(mean_and_error(&[0.0, 10.0]), (5.0, 5.0));
    assert_eq!(judge_figure(&[-40.0, -30.0]), Judged::NoWorse);
    assert_eq!(judge_figure(&[0.0, 10.0]), Judged::NoWorse, "the mean and twice the error at the bound");
    assert_eq!(judge_figure(&[0.0, 10.5]), Judged::Open, "just past it");
    assert_eq!(judge_figure(&[20.0, 30.0]), Judged::Open, "the mean less twice the error at the bound is not over");
    assert_eq!(judge_figure(&[20.5, 30.0]), Judged::Wrong);
    assert_eq!(judge_figure(&[15.0; 16]), Judged::NoWorse);
    assert_eq!(judge_figure(&[15.5; 16]), Judged::Wrong);
    // One world far worse among sixteen leaves it open: the mean is under the bound and its error is not small.
    let mut one_bad = [0.0; 16];
    one_bad[0] = 160.0;
    assert_eq!(judge_figure(&one_bad), Judged::Open);

    assert_eq!(judge(&[Judged::NoWorse; 3]), Judged::NoWorse);
    assert_eq!(judge(&[Judged::NoWorse, Judged::Open, Judged::NoWorse]), Judged::Open);
    assert_eq!(judge(&[Judged::Open, Judged::NoWorse, Judged::Wrong]), Judged::Wrong);
}
