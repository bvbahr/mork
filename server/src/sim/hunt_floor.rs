//! How well hunters are served, over P256's placement (the horde milestone's PLAN.md, Workloads and Sites), by
//! ticks alone: no server, network or clock, so a commit gives the same counts on a loaded host as on an idle one. A
//! change to what a field covers, or to whose turn it is, must serve them no worse, which a comparison with an earlier
//! run's lines judges.
//!
//! The `routing` set's ground, zombies and budget (`straight` hunts the base set over the same worlds and places):
//! four sites 200 m apart, each with two players pacing about the middle
//! of a chunk as the measured world's do and 64 hunters on its ring. A world is one terrain seed, and one sample,
//! since its hunters share fields. Each is hunted on cold ground, and again on routed ground, whose graphs about the
//! players are built beforehand.
mod straight;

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
use crate::actors::{ActorHandle, Interest, Reach, Stance, spawn_state};
use crate::desk::PerceptionState;

/// The worlds every run takes, and the ones added, once, to a run that is left open: the first terrain seeds from 1
/// on that hold the layout and whose hunters, by the code of step 1, hunt in half of their ticks or more, on both
/// grounds (`MORK_HUNT_SELECT` finds them).
const FIXTURES: [u64; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
const MORE: [u64; 32] = [
    17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45,
    46, 47, 48,
];
/// The worlds nobody chose by, which alone judge whether hunters are served in time, and those added, once, to a
/// run that is left open: the first terrain seeds from 155 on where the code of the tiers' first step keeps the
/// placement.
const UNCHOSEN: [u64; 32] = [
    155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177,
    178, 179, 181, 182, 183, 184, 185, 186, 187,
];
const UNCHOSEN_MORE: [u64; 32] = [
    188, 189, 190, 191, 192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210,
    211, 212, 213, 214, 215, 216, 217, 218, 219,
];
/// The tick by which a hunter's first heading is served in time: how long one remembers its prey.
const SERVED_BY: u32 = 150;
/// The share of a world's hunters, of those served by then or who could have been, that serving in time takes.
const SERVED_SHARE: f64 = 0.9;
/// The most seeds tried for each world selected before the layout is at fault.
const SEEDS_A_WORLD: u64 = 8;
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
/// The ticks within which a hunter sees a player, and asks for a heading where it routes, from its place. Long, as a
/// new mob stands until the reduced tier's round of turns reaches it, and the places are tried hundreds at once.
const SEEN_WITHIN_TICKS: u32 = 150;
/// The pace's leg, and a half turn of the yaw: the measured world's.
const PACE_LEG_TICKS: u64 = 30;
const HALF_TURN: u16 = 1 << 15;
/// The columns the base set's players are spread over when they join, which a spawn's search goes by.
const SPAWN_SPACING_VOXELS: i32 = 4;
/// How far from its site's middle an actor may be on each horizontal axis, and the actors in any player's interest.
const SITE_BOUND_M: f32 = 48.0;
const IN_INTEREST: usize = PLAYERS_A_SITE + HUNTERS_A_SITE;
/// The ticks a figure may be worse by, the mean difference and twice its standard error taken.
const WORSE_TICKS: f64 = 15.0;
/// What is judged of a hunter: the tick of its first heading; the ticks with neither a heading nor the player within
/// reach; those of them in lasting pursuits; and the ticks not hunted.
const FIGURES: [&str; 4] = ["first_heading", "no_heading", "lasting", "not_hunted"];
/// A spell without a heading longer than this is a lasting pursuit.
const LASTING_TICKS: u64 = 150;
/// The worst worlds printed of each figure.
const WORST: usize = 3;

/// A place of the ring, as the column a hunter is spawned on and the way it faces: to the site's middle.
#[derive(Clone, Copy)]
struct Place {
    x: i32,
    z: i32,
    heading_deg: f32,
}

/// The ground a world is hunted on: with no graph built, or with those of the players' boxes built beforehand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    Cold,
    Routed,
}

const GROUNDS: [Ground; 2] = [Ground::Cold, Ground::Routed];

/// What one world gave on one ground.
struct World {
    ground: Ground,
    seed: u64,
    /// What names the hunters' places, which a later run must share to be compared.
    places: u64,
    /// Sums over the hunters, in ticks, in the order of `FIGURES`.
    ticks: [u64; 4],
    /// The hunters with a heading by `SERVED_BY`, and those without one whom a whole field would then give one.
    headed_by_then: usize,
    could_have_been: usize,
    /// The first tick a player had fewer in its interest than the placement gives it, which player, and how many.
    thinned: Option<(u32, usize, usize)>,
}

impl World {
    #[allow(clippy::cast_precision_loss, reason = "a sum of at most 256 thousand ticks")]
    fn figures(&self) -> [f64; 4] {
        self.ticks.map(|sum| sum as f64 / HUNTERS as f64)
    }

    fn line(&self) -> String {
        let mut line = format!("world ground={:?} seed={} places={:016x}", self.ground, self.seed, self.places);
        for (name, figure) in FIGURES.iter().zip(self.figures()) {
            // A 256th is exact in eight places.
            let _ = write!(line, " {name}={figure:.8}");
        }
        let _ = write!(line, " served={:.8}", self.served());
        line
    }

    /// Of the hunters who had a heading by `SERVED_BY` or could have had one, the share who had it.
    #[allow(clippy::cast_precision_loss, reason = "a few hundred hunters")]
    fn served(&self) -> f64 {
        let could = self.headed_by_then + self.could_have_been;
        assert!(could > 0, "seed {}: no hunter could be served", self.seed);
        self.headed_by_then as f64 / could as f64
    }
}

/// What an earlier run's line says of a world.
struct Earlier {
    ground: Ground,
    seed: u64,
    places: u64,
    figures: [f64; 4],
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
                ground: GROUNDS.into_iter().find(|ground| format!("{ground:?}") == value("ground")).expect("a ground"),
                seed: value("seed").parse().expect("a seed"),
                places: u64::from_str_radix(value("places"), 16).expect("places"),
                figures: FIGURES.map(|name| value(name).parse().expect("a figure")),
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Judged {
    Holds,
    Fails,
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
        Judged::Holds
    } else if mean - 2.0 * error > WORSE_TICKS {
        Judged::Fails
    } else {
        Judged::Open
    }
}

/// What the worlds' shares served in time on one ground say of it.
fn judge_shares(shares: &[f64]) -> Judged {
    let (mean, error) = mean_and_error(shares);
    if mean - 2.0 * error >= SERVED_SHARE {
        Judged::Holds
    } else if mean + 2.0 * error < SERVED_SHARE {
        Judged::Fails
    } else {
        Judged::Open
    }
}

/// Holds if every one does, fails if any does: a figure on both grounds, and a run by every figure.
fn judge(figures: &[Judged]) -> Judged {
    if figures.contains(&Judged::Fails) {
        Judged::Fails
    } else if figures.iter().all(|&figure| figure == Judged::Holds) {
        Judged::Holds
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

/// Which zombie a hunt takes, and the set that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zombie {
    Routing,
    Straight,
}

impl Zombie {
    fn set(self) -> &'static str {
        match self {
            Self::Routing => "routing",
            Self::Straight => "base",
        }
    }
}

/// A world of seed `seed` under `zombie`'s set with room for `hunters`, its players joined at their sites' middles
/// and their ground held, and no mob yet.
fn stage(zombie: Zombie, seed: u64, hunters: usize) -> Result<(Arena, [ActorHandle; PLAYERS]), String> {
    let mut arena = Arena::generated_with(zombie.set(), |options| {
        options.content.world.terrain_seed = seed;
        options.content.capacity.actors = u32::try_from(PLAYERS + hunters + SPARE_ACTORS).expect("a few thousand");
        // For the obstructions a straight hunt reads.
        options.stage_ticks = if zombie == Zombie::Straight { HUNT_TICKS } else { 0 };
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

/// Spawns `zombie` on `place`, where the column has room for one.
fn spawn(arena: &mut Arena, zombie: Zombie, place: Place) -> Option<ActorHandle> {
    let shared = Arc::clone(&arena.shared);
    let is_it = |&kind: &u8| {
        shared.options.hunt_table.of(kind).is_some()
            && shared.options.hunt_table.navigation(kind).is_some() == (zombie == Zombie::Routing)
            && shared.options.hearing_table.of(kind).is_some()
    };
    let kind = (0..=u8::MAX).take(MORK_MAX_ACTOR_KINDS).find(is_it).expect("the set has the zombie");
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

/// Whether `mob` saw a player this tick and, where it routes, asked for a heading.
fn sought(arena: &Arena, mob: ActorHandle) -> bool {
    let Some(target) = arena.sim.mobs.get(mob).expect("mob").target() else { return false };
    matches!(arena.sim.perception(mob, target.handle).state, PerceptionState::Evaluated { verdict: Verdict::Seen, .. })
        && arena.sim.navigation.as_ref().is_none_or(|routes| routes.headed(usize::from(mob.id)).0)
}

/// The places of each site's hunters in the world of `seed`: the first of the ring's from which a hunter sees a
/// player and asks for a heading in time, judged in worlds of its own so that the hunt's begins unhunted.
fn places_of(zombie: Zombie, seed: u64, within: u32) -> Result<Vec<Place>, String> {
    let rings: Vec<Vec<Place>> = (0..SITES).map(ring).collect();
    let mut chosen: [Vec<Place>; SITES] = Default::default();
    for from in (0..RING_PLACES).step_by(PLACES_TRIED_AT_ONCE) {
        if chosen.iter().all(|places| places.len() >= HUNTERS_A_SITE) {
            break;
        }
        let (mut arena, _) = stage(zombie, seed, SITES * PLACES_TRIED_AT_ONCE)?;
        let mut tried = Vec::new();
        for (site, ring) in rings.iter().enumerate() {
            for &place in ring.iter().skip(from).take(PLACES_TRIED_AT_ONCE) {
                if chosen[site].len() < HUNTERS_A_SITE
                    && let Some(mob) = spawn(&mut arena, zombie, place)
                    && on_ring(&arena, mob, site)
                {
                    tried.push((site, place, mob, false));
                }
            }
        }
        for tick in 0..within {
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

/// Where the hunter `mob` stands, seen from the middle of its site's ring, on the two horizontal axes.
fn from_ring_middle(arena: &Arena, mob: ActorHandle, site: usize) -> [f32; 2] {
    let [x, z] = site_column(site);
    let at = arena.sim.actors.get(mob).expect("hunter").state.position;
    let [dx, _, dz] = MorkPosition::of_voxel_centre([x, at.voxel()[1], z]).to(&at);
    [dx, dz]
}

/// Whether the hunter `mob`, as spawned, stands on its site's ring: a place is rounded to a column, and a spawn
/// searches about it for room.
fn on_ring(arena: &Arena, mob: ActorHandle, site: usize) -> bool {
    let [x, z] = from_ring_middle(arena, mob, site);
    (RING_NEAR_M..=RING_FAR_M).contains(&x.hypot(z))
}

/// The first player with fewer actors in its interest than the placement gives it, and how many it has.
fn thin_interest(arena: &Arena, interest: &mut Interest, players: &[ActorHandle; PLAYERS]) -> Option<(usize, usize)> {
    players.iter().enumerate().find_map(|(n, &player)| {
        interest.rank(&arena.sim.actors, player, reach(arena), |_| Stance::Other);
        (interest.in_interest() < IN_INTEREST).then(|| (n, interest.in_interest()))
    })
}

/// The content's interest by distance alone, as who is in it is all that is asked.
fn reach(arena: &Arena) -> Reach {
    let extent = arena.shared.options.content.world.interest;
    Reach {
        horizontal: metres(extent.horizontal_m),
        vertical: metres(extent.vertical_m),
        near_player: 0.0,
        close_hunter: 0.0,
    }
}

/// The placement, asserted once, as the hunters are placed: each actor near its site's middle, each hunter on its
/// site's ring, and only its site's actors in each player's interest. Who is lost from an interest later is
/// behaviour, and is counted.
fn check_placement(
    arena: &Arena,
    interest: &mut Interest,
    players: &[ActorHandle; PLAYERS],
    hunters: &[ActorHandle],
    middles: &[MorkPosition; SITES],
) -> Result<(), String> {
    let near = |actor: ActorHandle, site: usize, who: &str, n: usize| {
        let at = arena.sim.actors.get(actor).expect("actor").state.position;
        let [x, y, z] = middles[site].to(&at);
        // Interest asks nothing of the height.
        if [x, z].iter().all(|offset| offset.abs() <= SITE_BOUND_M) {
            Ok(())
        } else {
            Err(format!("{who} {n} is {x:.1}, {y:.1}, {z:.1} m from its site's middle"))
        }
    };
    for (n, &player) in players.iter().enumerate() {
        near(player, n / PLAYERS_A_SITE, "player", n)?;
        interest.rank(&arena.sim.actors, player, reach(arena), |_| Stance::Other);
        if interest.in_interest() != IN_INTEREST {
            return Err(format!("player {n} has {} actors in its interest", interest.in_interest()));
        }
    }
    for (n, &hunter) in hunters.iter().enumerate() {
        near(hunter, n / HUNTERS_A_SITE, "hunter", n)?;
        if !on_ring(arena, hunter, n / HUNTERS_A_SITE) {
            let [x, z] = from_ring_middle(arena, hunter, n / HUNTERS_A_SITE);
            return Err(format!("hunter {n} is spawned {:.2} m from the middle of its ring", x.hypot(z)));
        }
    }
    Ok(())
}

/// Whether the mob that stood at `position` was stepped this tick, as `Sim::ready` judges it.
fn stepped(arena: &Arena, kind: u8, position: &MorkPosition) -> bool {
    let read = arena.sim.step_boxes[usize::from(kind)].expect("a mob's kind");
    let (low, high) = read.chunks(position);
    arena.sim.residency.wants(low, high) && arena.sim.residency.holds(low, high)
}

/// The hunters who have had a heading, by the tick of each one's `first`, and those who have not whom a whole field
/// of their goal would give one where they `stood` as this tick's headings were asked for, before it moved them.
fn served_by_then(arena: &Arena, hunters: &[ActorHandle], first: &[u64], stood: &[MorkPosition]) -> (usize, usize) {
    let without: Vec<(usize, MorkPosition)> = hunters
        .iter()
        .zip(first.iter().zip(stood))
        .filter(|&(_, (&first, _))| first > u64::from(SERVED_BY))
        .map(|(&hunter, (_, &stood))| (usize::from(hunter.id), stood))
        .collect();
    let routes = arena.sim.navigation.as_ref().expect("navigation");
    let ways = routes.would_head(&arena.sim.residency, &without);
    (hunters.len() - without.len(), ways.into_iter().filter(|&way| way == Some(true)).count())
}

/// A staged world, its players and its hunters.
type Placed = (Arena, [ActorHandle; PLAYERS], Vec<ActorHandle>);

/// The world of `seed` with `zombie` on each of `places`, the placement checked.
fn placed(zombie: Zombie, seed: u64, places: &[Place]) -> Result<Placed, String> {
    let (mut arena, players) = stage(zombie, seed, HUNTERS)?;
    let hunters: Vec<ActorHandle> = places
        .iter()
        .map(|&place| spawn(&mut arena, zombie, place).ok_or_else(|| "a chosen place has no room".to_owned()))
        .collect::<Result<_, _>>()?;
    let middles: [MorkPosition; SITES] = std::array::from_fn(|site| {
        let [x, z] = site_column(site);
        let y = arena.sim.actors.get(players[site * PLAYERS_A_SITE]).expect("player").state.position.voxel()[1];
        MorkPosition::of_voxel_centre([x, y, z])
    });
    check_placement(&arena, &mut Interest::new(arena.sim.actors.capacity()), &players, &hunters, &middles)?;
    Ok((arena, players, hunters))
}

/// The hunt of the world of `seed` on `ground`, its hunters on `places`, or why the world is passed over.
fn hunt(seed: u64, ground: Ground, places: &[Place]) -> Result<World, String> {
    let (mut arena, players, hunters) = placed(Zombie::Routing, seed, places)?;
    let kind = arena.sim.actors.get(hunters[0]).expect("hunter").kind;
    let reach = arena.shared.options.habitus_table.of(kind).expect("habitus").reach;
    let mut interest = Interest::new(arena.sim.actors.capacity());
    let mut thinned = None;
    if ground == Ground::Routed {
        for &player in &players {
            let at = arena.sim.actors.get(player).expect("player").state.position;
            arena.sim.navigation.as_mut().expect("navigation").warm_box(&arena.sim.residency, kind, &at);
        }
    }

    let mut first = vec![u64::from(HUNT_TICKS); HUNTERS];
    let (mut lost, mut lasting, mut unhunted) = (0u64, 0u64, 0u64);
    let mut spell = vec![0u64; HUNTERS];
    let mut fit = vec![false; HUNTERS];
    let (mut headed_by_then, mut could_have_been) = (0, 0);
    let mut stood = vec![MorkPosition::default(); HUNTERS];
    let ended = |spell: &mut u64| {
        let ticks = std::mem::take(spell);
        if ticks > LASTING_TICKS { ticks } else { 0 }
    };
    for tick in 1..=HUNT_TICKS {
        for (stood, &hunter) in stood.iter_mut().zip(&hunters) {
            *stood = arena.sim.actors.get(hunter).expect("hunter").state.position;
        }
        pace(&mut arena, u64::from(tick - 1));
        let routes = arena.sim.navigation.as_ref().expect("navigation");
        for (n, &hunter) in hunters.iter().enumerate() {
            // As the tick's mobs stepped: after the ground was kept, from where they stood, and the players
            // where they stand now.
            let before = stood[n];
            let target = arena.sim.mobs.get(hunter).expect("hunter").target();
            let hunting = stepped(&arena, kind, &before) && target.is_some();
            let headed = hunting && routes.headed(usize::from(hunter.id)).1;
            let in_reach = hunting
                && target.and_then(|target| arena.sim.actors.get(target.handle)).is_some_and(|player| {
                    let [x, y, z] = before.to(&player.state.position);
                    x * x + y * y + z * z <= reach * reach
                });
            if headed {
                first[n] = first[n].min(u64::from(tick));
            }
            if !headed && !in_reach {
                lost += 1;
                spell[n] += 1;
            } else {
                lasting += ended(&mut spell[n]);
            }
            unhunted += u64::from(!hunting);
            if tick <= SEEN_WITHIN_TICKS {
                fit[n] = fit[n] || sought(&arena, hunter);
            }
        }
        if tick == SEEN_WITHIN_TICKS && fit.contains(&false) {
            let missed = fit.iter().filter(|&&fit| !fit).count();
            return Err(format!("{missed} hunters do not see a player and ask for a heading in time"));
        }
        if tick == SERVED_BY {
            (headed_by_then, could_have_been) = served_by_then(&arena, &hunters, &first, &stood);
        }
        if thinned.is_none() {
            thinned = thin_interest(&arena, &mut interest, &players).map(|(player, holds)| (tick, player, holds));
        }
    }
    lasting += spell.iter_mut().map(ended).sum::<u64>();
    let ticks = [first.iter().sum(), lost, lasting, unhunted];
    Ok(World { ground, seed, places: name_of(places), ticks, headed_by_then, could_have_been, thinned })
}

/// The hunts of `seed` on both grounds, its hunters on the same places.
fn on_both_grounds(seed: u64) -> Result<[World; 2], String> {
    let places = places_of(Zombie::Routing, seed, SEEN_WITHIN_TICKS)?;
    let on = |ground| hunt(seed, ground, &places).map_err(|why| format!("{ground:?}: {why}"));
    Ok([on(Ground::Cold)?, on(Ground::Routed)?])
}

/// Whether the hunters hunted, holding a target and stepped, in half of their ticks or more.
fn hunted_enough(world: &World) -> Result<(), String> {
    let all = HUNTERS as u64 * u64::from(HUNT_TICKS);
    let unhunted = world.ticks[3];
    if unhunted * 2 <= all {
        Ok(())
    } else {
        Err(format!("{:?}: hunted in {} of {all} hunter ticks", world.ground, all - unhunted))
    }
}

/// What `one` gives of each of `seeds`, `threads` at a time, in their order.
fn each_of<T: Send>(seeds: &[u64], threads: usize, one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let one = &one;
    seeds
        .chunks(threads)
        .flat_map(|batch| {
            thread::scope(|scope| {
                let running: Vec<_> = batch.iter().map(|&seed| scope.spawn(move || one(seed))).collect();
                running.into_iter().map(|one| one.join().expect("a hunt ends")).collect::<Vec<_>>()
            })
        })
        .collect()
}

/// The hunts of `seeds`, `threads` at a time, in their order.
fn hunts(seeds: &[u64], threads: usize) -> Vec<Result<[World; 2], String>> {
    each_of(seeds, threads, on_both_grounds)
}

/// The hunts of `seeds` that keep the layout, the others named and left out.
fn hunted(seeds: &[u64], threads: usize) -> Vec<World> {
    seeds
        .iter()
        .zip(hunts(seeds, threads))
        .filter_map(|(&seed, worlds)| match worlds {
            Ok(worlds) => {
                for world in &worlds {
                    println!("{}", world.line());
                    if let Some((tick, player, holds)) = world.thinned {
                        let World { ground, .. } = world;
                        println!("interest ground={ground:?} seed={seed} tick={tick} player={player} holds={holds}");
                    }
                }
                Some(worlds)
            }
            Err(why) => {
                println!("left out seed={seed} {why}");
                None
            }
        })
        .flatten()
        .collect()
}

/// Prints the first `count` seeds from 1 on that the fixtures are taken from.
fn select(count: usize, threads: usize) {
    let mut taken = Vec::new();
    let mut seed = 1;
    let most = count as u64 * SEEDS_A_WORLD;
    while taken.len() < count {
        assert!(seed <= most, "fewer than one seed in {SEEDS_A_WORLD} is taken: {} of {}", taken.len(), seed - 1);
        let seeds: Vec<u64> = (seed..=most).take(threads).collect();
        for (&tried, worlds) in seeds.iter().zip(hunts(&seeds, threads)) {
            match worlds.and_then(|worlds| worlds.iter().try_for_each(hunted_enough)) {
                Ok(()) if taken.len() < count => taken.push(tried),
                Ok(()) => {}
                Err(why) => println!("passed seed={tried} {why}"),
            }
        }
        seed += seeds.len() as u64;
    }
    println!("selected {taken:?}");
}

#[allow(clippy::cast_precision_loss, reason = "a few worlds")]
fn print_totals(worlds: &[World]) {
    for ground in GROUNDS {
        for (at, name) in FIGURES.iter().enumerate() {
            let figures: Vec<f64> =
                worlds.iter().filter(|world| world.ground == ground).map(|world| world.figures()[at]).collect();
            let (mean, error) = mean_and_error(&figures);
            let deviation = error * (figures.len() as f64).sqrt();
            let least = figures.iter().copied().fold(f64::INFINITY, f64::min);
            let most = figures.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            println!(
                "total {ground:?} {name} worlds={} mean={mean:.4} deviation={deviation:.4} least={least:.4} most={most:.4}",
                figures.len()
            );
        }
    }
}

/// Judges each figure on each ground, later less earlier, over the worlds both runs have, and prints the worst of
/// them with every figure.
fn print_comparison(earlier: &[Earlier], worlds: &[World]) {
    let mut judged = Vec::new();
    for ground in GROUNDS {
        let pairs: Vec<(&Earlier, &World)> = worlds
            .iter()
            .filter(|world| world.ground == ground)
            .filter_map(|world| {
                let before = earlier.iter().find(|before| (before.ground, before.seed) == (ground, world.seed))?;
                assert_eq!(world.places, before.places, "seed {}: the hunters' places differ", world.seed);
                Some((before, world))
            })
            .collect();
        let differences = |at: usize| -> Vec<f64> {
            pairs.iter().map(|(before, now)| now.figures()[at] - before.figures[at]).collect()
        };
        for (at, name) in FIGURES.iter().enumerate() {
            let differences = differences(at);
            let (mean, error) = mean_and_error(&differences);
            let of_figure = judge_figure(&differences);
            println!(
                "judged {ground:?} {name} worlds={} mean={mean:+.4} twice_error={:.4} {of_figure:?}",
                differences.len(),
                2.0 * error
            );
            judged.push(of_figure);
            let mut worst: Vec<(&Earlier, &World)> = pairs.clone();
            worst.sort_by(|(a, b), (c, d)| {
                (d.figures()[at] - c.figures[at]).total_cmp(&(b.figures()[at] - a.figures[at]))
            });
            for (before, now) in worst.into_iter().take(WORST) {
                let each: Vec<String> = FIGURES
                    .iter()
                    .enumerate()
                    .map(|(at, name)| format!("{name}={:.2}->{:.2}", before.figures[at], now.figures()[at]))
                    .collect();
                println!("worst {ground:?} {name} seed={} {}", now.seed, each.join(" "));
            }
        }
    }
    println!("judged {:?}", judge(&judged));
}

/// Judges on each ground whether the worlds' hunters are served in time, and prints the worst of them.
fn print_served(worlds: &[World]) {
    let mut judged = Vec::new();
    for ground in GROUNDS {
        let mut worlds: Vec<&World> = worlds.iter().filter(|world| world.ground == ground).collect();
        worlds.sort_by(|a, b| a.served().total_cmp(&b.served()));
        let shares: Vec<f64> = worlds.iter().map(|world| world.served()).collect();
        let (mean, error) = mean_and_error(&shares);
        let of_ground = judge_shares(&shares);
        println!(
            "served {ground:?} worlds={} mean={mean:.4} twice_error={:.4} {of_ground:?}",
            shares.len(),
            2.0 * error
        );
        judged.push(of_ground);
        for world in worlds.into_iter().take(WORST) {
            let World { seed, headed_by_then, could_have_been, .. } = world;
            println!(
                "worst {ground:?} served seed={seed} share={:.4} headed={headed_by_then} could={could_have_been}",
                world.served()
            );
        }
    }
    println!("served {:?}", judge(&judged));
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
            sim::hunt_floor::how_well_hunters_are_served -- --ignored --nocapture, with MORK_HUNT_EARLIER=<the output of \
            an earlier run> to judge against it, MORK_HUNT_MORE=1 for the added worlds too, MORK_HUNT_SELECT=<count> \
            to find the fixtures' seeds instead, MORK_HUNT_SERVED=1 to judge serving in time on the worlds nobody chose \
            by (2 for the added ones too), and MORK_HUNT_THREADS"]
fn how_well_hunters_are_served() {
    let clock = Stopwatch::start();
    let parallel = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let threads = number("MORK_HUNT_THREADS", parallel.min(8)).max(1);
    let selected = number("MORK_HUNT_SELECT", 0);
    if selected > 0 {
        select(selected, threads);
    } else {
        let served = number("MORK_HUNT_SERVED", 0);
        let (mut seeds, more, added) = if served > 0 {
            (UNCHOSEN.to_vec(), UNCHOSEN_MORE, served > 1)
        } else {
            (FIXTURES.to_vec(), MORE, number("MORK_HUNT_MORE", 0) > 0)
        };
        if added {
            seeds.extend(more);
        }
        let worlds = hunted(&seeds, threads);
        print_totals(&worlds);
        print_served(&worlds);
        if let Some(path) = asked("MORK_HUNT_EARLIER") {
            let lines = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}"));
            print_comparison(&earlier_of(&lines), &worlds);
        }
    }
    println!("took {} on {threads} threads", clock.wall());
}

#[test]
fn the_shares_served_hold_fail_or_leave_open_by_their_mean_and_twice_its_standard_error() {
    assert_eq!(judge_shares(&[1.0, 1.0]), Judged::Holds);
    assert_eq!(judge_shares(&[SERVED_SHARE; 16]), Judged::Holds, "the mean less twice the error at the bound");
    assert_eq!(judge_shares(&[0.92, 0.98]), Judged::Open, "the mean is over it and its error is not small");
    assert_eq!(judge_shares(&[0.8, 0.88]), Judged::Open, "the mean is under it and twice the error reaches over");
    assert_eq!(judge_shares(&[0.5, 0.6]), Judged::Fails);
}

/// Two samples `m - h` and `m + h` have the mean `m` and the standard error `h`.
#[test]
fn a_figure_is_no_worse_wrong_or_open_by_its_mean_and_twice_its_standard_error() {
    assert_eq!(mean_and_error(&[0.0, 10.0]), (5.0, 5.0));
    assert_eq!(judge_figure(&[-40.0, -30.0]), Judged::Holds);
    assert_eq!(judge_figure(&[0.0, 10.0]), Judged::Holds, "the mean and twice the error at the bound");
    assert_eq!(judge_figure(&[0.0, 10.5]), Judged::Open, "just past it");
    assert_eq!(judge_figure(&[20.0, 30.0]), Judged::Open, "the mean less twice the error at the bound is not over");
    assert_eq!(judge_figure(&[20.5, 30.0]), Judged::Fails);
    assert_eq!(judge_figure(&[15.0; 16]), Judged::Holds);
    assert_eq!(judge_figure(&[15.5; 16]), Judged::Fails);
    // One world far worse among sixteen leaves it open: the mean is under the bound and its error is not small.
    let mut one_bad = [0.0; 16];
    one_bad[0] = 160.0;
    assert_eq!(judge_figure(&one_bad), Judged::Open);

    assert_eq!(judge(&[Judged::Holds; 3]), Judged::Holds);
    assert_eq!(judge(&[Judged::Holds, Judged::Open, Judged::Holds]), Judged::Open);
    assert_eq!(judge(&[Judged::Open, Judged::Holds, Judged::Fails]), Judged::Fails);
}
