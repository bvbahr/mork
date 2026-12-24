//! P256 pursuit (the horde milestone's PLAN.md, Workloads): four sites 200 m apart, two players and 64 hunters at
//! each, on a server of its own, and the edit burst laid as walls in the hunters' way.
//!
//! The walls are chosen from what the clients hold: across the line from each hunter to the player of its site nearest
//! it, then in rings about the players. A flat piece is met at an angle by a hunter whose player paces, which slides
//! along it and round its end, so those come first that can stand whole with a wing at each end.

use std::collections::{HashSet, VecDeque};

use mork_core::world::perception::Verdict;
use mork_core::world::worldgen::{block_at, column_top};
use mork_server::stages::EditCounts;
use mork_server::{EditAsked, PerceptionState, SpawnedMob};

use super::*;

/// Sites on each side of their grid, and how far apart its lines are: 200 m.
const SITES_A_SIDE: usize = 2;
const SITE_APART_CHUNKS: i32 = 25;
const SITES: usize = SITES_A_SIDE * SITES_A_SIDE;
const PLAYERS_A_SITE: usize = 2;
const PLAYERS: usize = SITES * PLAYERS_A_SITE;
const HUNTERS_A_SITE: usize = 64;
const HUNTERS: usize = SITES * HUNTERS_A_SITE;
/// The actors in every player's interest: its site's players and hunters.
const IN_INTEREST: usize = PLAYERS_A_SITE + HUNTERS_A_SITE;
/// How far from its site's centre an actor may be on each horizontal axis.
const SITE_BOUND_M: f32 = 48.0;
/// How far either side of its site's centre a player of a pair lands, along x.
const PAIR_HALF_VOXELS: i32 = 2;
/// The fewest hunters a tick, on average over each window of the judged phase, and the fewest different hunters the
/// burst's walls stop (DESIGN-straight, P256).
const HUNTING_LEAST: u64 = 200;
const BLOCKED_LEAST: usize = 32;
/// The ticks within which a hunter sees a player of its site from its place.
const SIGHT_WITHIN_TICKS: u64 = 4;
/// How high over the highest ground on the way the players fly.
const FLY_OVER_VOXELS: i32 = 24;
/// The callers that queue a burst ahead: between them they have two ticks' requests out at once, so that the desk
/// holds a tick's worth after each tick has taken its own.
const BURST_CALLERS: usize = 4;
/// The layers over its column's ground a wall stands in.
const WALL_VOXELS: i32 = 3;
/// How far along the line from a hunter to its player its walls cross it, how far to each side they reach, and how
/// far a whole wall's wings reach back toward the hunter from there.
const WALL_ALONG: [f32; 3] = [0.5, 0.3, 0.7];
const WALL_HALF_VOXELS: i32 = 2;
const WALL_WING_VOXELS: i32 = 2;
/// The ground a site takes: of the columns within the hunters' ring of its centre, looked at every so many voxels,
/// the least share, in percent, whose ground is so near the centre's. The world's hills and cliffs are steep, and
/// below or above them a hunter does not see its players.
const GROUND_STEP_VOXELS: usize = 2;
const GROUND_NEAR_VOXELS: i32 = 8;
const GROUND_SHARE: usize = 50;
/// The sites' grid is laid where the ground takes all of them: the first such origin, nearest the spawn first, of
/// those this many chunks apart, up to so many of those steps from it.
const ORIGIN_STEP_CHUNKS: i32 = 5;
const ORIGIN_STEPS: i32 = 8;
/// The radii, in voxels, of the rings about a player that fill a site's walls up.
const RINGS: RangeInclusive<i32> = 4..=48;

/// A server for the pursuit: a desk that takes the burst's cap, with room for the burst's queued requests, and with
/// room for the hunters and for the stages of `stage_ticks` ticks.
pub fn start_server(stage_ticks: u32) -> Server {
    start_world_server_over(HUNTERS, stage_ticks, |content| {
        let mut content = crate::support::laying_desk(content);
        // Two ticks' requests queued ahead, and as many places again for the test's own reads.
        let places = 4 * content.world.desk_requests_per_tick;
        content.capacity.operator_requests = content.capacity.operator_requests.max(places);
        content
    })
}

/// How a phase's edits are asked.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// The burst, queued ahead by a few callers that do not wait for one reply before the next request.
    Queued,
    /// The burst as the roof is laid: a thread for each request in flight.
    Together,
    /// The walls laid and lifted in turn, queued ahead, for the whole phase.
    EveryTick,
}

/// The players pacing as the measured world's do (`Pace`), a leg out their own way round the compass and a leg back,
/// but toward the two places rather than by the leg's time: on this ground a leg one way is stopped where the other is
/// not, and a pace by time would walk them off their sites.
struct HomePace {
    /// Where each player landed.
    homes: [MorkPosition; PLAYERS],
    sent: [u64; PLAYERS],
}

impl HomePace {
    /// Player `n` offers its input for the next tick, unless it has done so.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a pace
    fn step(&mut self, n: usize, player: &mut ScriptedClient) {
        let outward = (self.sent[n] / PACE_LEG_TICKS).is_multiple_of(2);
        let target = if outward {
            let metres = crate::support::player_habitus().walk_speed * PACE_LEG_TICKS as f32 / TICK_HZ as f32;
            let (sin, cos) = (std::f32::consts::TAU * n as f32 / PLAYERS as f32).sin_cos();
            self.homes[n].moved([sin * metres, 0.0, cos * metres]).expect("in the world")
        } else {
            self.homes[n]
        };
        let [dx, _, dz] = player.player().position.to(&target);
        let heading = dx.atan2(dz).rem_euclid(std::f32::consts::TAU);
        let input = MoveInput {
            forward: if dx.hypot(dz) > GATHER_RADIUS_M { i8::MAX } else { 0 },
            yaw: (heading / std::f32::consts::TAU * 65536.0) as u32 as u16,
            jump: true,
            ..MoveInput::neutral()
        };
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

pub struct Pursuers<'a> {
    crowd: Crowd<'a>,
    /// The sites' centres, `[x, z]` in voxels. Player `n` is of site `n / PLAYERS_A_SITE`.
    centres: [[i32; 2]; SITES],
    pace: HomePace,
}

/// The id of the player's own actor.
fn actor_of(player: &mut ScriptedClient) -> u16 {
    u16::try_from(player.view().player_actor).expect("an actor's id")
}

/// The layer of the highest solid voxel of the column at (`x`, `z`), as the world is generated.
fn ground(x: i32, z: i32) -> i32 {
    let shared = crate::support::shared();
    let (table, worldgen) = (shared.table(), shared.worldgen());
    let seed = crate::support::server_content().world.terrain_seed;
    column_top(&worldgen, seed, x, z, |block| table.solid(block))
}

/// Whether enough of the ground about (`x`, `z`) lies near its height for a site.
#[allow(clippy::cast_possible_truncation)] // metres to voxels
fn takes_a_site([x, z]: [i32; 2]) -> bool {
    let reach = (HORDE_FAR_M / VOXEL_METRES) as i32;
    let centre = ground(x, z);
    let span = || (-reach..=reach).step_by(GROUND_STEP_VOXELS);
    let ring =
        span().flat_map(|dx| span().map(move |dz| [dx, dz])).filter(|[dx, dz]| dx * dx + dz * dz <= reach * reach);
    let (near, of) = ring.fold((0, 0), |(near, of), [dx, dz]| {
        (near + usize::from((ground(x + dx, z + dz) - centre).abs() <= GROUND_NEAR_VOXELS), of + 1)
    });
    100 * near >= GROUND_SHARE * of
}

/// The sites' centres, `[x, z]` in voxels: a square grid on the first ground that takes all of them.
fn sites() -> [[i32; 2]; SITES] {
    let edge = i32::try_from(EDGE).expect("a chunk's edge");
    let mut origins: Vec<[i32; 2]> =
        (-ORIGIN_STEPS..=ORIGIN_STEPS).flat_map(|x| (-ORIGIN_STEPS..=ORIGIN_STEPS).map(move |z| [x, z])).collect();
    origins.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
    let at = |origin: [i32; 2]| -> [[i32; 2]; SITES] {
        std::array::from_fn(|site| {
            let grid = [site % SITES_A_SIDE, site / SITES_A_SIDE].map(|at| i32::try_from(at).expect("a few sites"));
            std::array::from_fn(|axis| {
                (origin[axis] * ORIGIN_STEP_CHUNKS + grid[axis] * SITE_APART_CHUNKS) * edge + edge / 2
            })
        })
    };
    origins
        .into_iter()
        .map(at)
        .find(|centres| centres.iter().all(|&centre| takes_a_site(centre)))
        .expect("ground for every site near the spawn")
}

/// The voxels of a wall's post at (`x`, `z`) that the generated world leaves empty.
fn post(x: i32, z: i32) -> impl Iterator<Item = VoxelPos> {
    let worldgen = crate::support::shared().worldgen();
    let seed = crate::support::server_content().world.terrain_seed;
    let top = ground(x, z);
    (top + 1..=(top + WALL_VOXELS).min(MAX_Y - 1))
        .map(move |y| VoxelPos::new(x, y, z))
        .filter(move |&at| block_at(&worldgen, seed, at) == AIR)
}

/// Whether `position` is within the site's bound of `centre` on both horizontal axes.
fn within_site(position: &MorkPosition, [x, z]: [i32; 2]) -> bool {
    let [dx, _, dz] = MorkPosition::of_voxel_centre([x, position.voxel()[1], z]).to(position);
    dx.abs() <= SITE_BOUND_M && dz.abs() <= SITE_BOUND_M
}

impl<'a> Pursuers<'a> {
    /// The players, seated and empty-handed, flown in pairs to the four sites, and the hunters raised about them.
    pub fn raise(server: &'a Server) -> Self {
        let mut crowd = Crowd::start_full_view(server, PLAYERS);
        crowd.seat();
        crowd.empty_hands();
        let centres = sites();
        for (site, [x, z]) in centres.iter().enumerate() {
            println!("pursuit: site {site} at voxel {x}, {z}, its ground at {}", ground(*x, *z));
        }
        let mut pursuers = Self {
            crowd,
            centres,
            pace: HomePace { homes: [MorkPosition::of_voxel_centre([0; 3]); PLAYERS], sent: [0; PLAYERS] },
        };
        pursuers.fly();
        for (home, player) in pursuers.pace.homes.iter_mut().zip(&mut pursuers.crowd.players) {
            *home = player.player().position;
        }
        for site in 0..SITES {
            pursuers.hunt_at(site);
        }
        pursuers
    }

    fn fly(&mut self) {
        let over: Vec<[i32; 2]> = (0..PLAYERS)
            .map(|n| {
                let [x, z] = self.centres[n / PLAYERS_A_SITE];
                let side = if n % PLAYERS_A_SITE == 0 { -PAIR_HALF_VOXELS } else { PAIR_HALF_VOXELS };
                [x + side, z]
            })
            .collect();
        // Over the highest ground on the straight line of every flight.
        let highest = self
            .crowd
            .players
            .iter_mut()
            .zip(&over)
            .map(|(player, &[x, z])| {
                let [from_x, _, from_z] = player.player().position.voxel();
                let steps = (x - from_x).abs().max((z - from_z).abs()) / 4 + 1;
                (0..=steps)
                    .map(|step| ground(from_x + (x - from_x) * step / steps, from_z + (z - from_z) * step / steps))
                    .max()
                    .expect("a step")
            })
            .max()
            .expect("players");
        let height = (highest + FLY_OVER_VOXELS).min(MAX_Y - 1);
        let targets: Vec<MorkPosition> =
            over.iter().map(|&[x, z]| MorkPosition::of_voxel_centre([x, height, z])).collect();
        self.crowd.fly_to(&targets, i8::MAX, true);
        let (_, _, view_distance) = self.crowd.view;
        for player in &mut self.crowd.players {
            let [x, y, z] = player.player().position.chunk;
            player.look_from(ChunkPos::new(x, y, z), view_distance);
        }
        self.all_held();
        self.crowd.settle();
    }

    /// Pumps the players until each holds every chunk of its view. Not until each has drawn them: the client's mesh
    /// pages do not hold the full view of the more rugged sites.
    fn all_held(&mut self) {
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

    /// The handle of player `n`'s actor, which the other player of its pair is told of.
    fn player_handle(&mut self, n: usize) -> ActorHandle {
        let id = actor_of(&mut self.crowd.players[n]);
        let other = &mut self.crowd.players[n ^ 1];
        let (_, wire) =
            wait_for("the other player of a pair to be told", || other.told_actor(id), Option::is_some).expect("told");
        self.crowd.server.occupant(wire.id, wire.incarnation).expect("a player holds its actor")
    }

    /// Spawns site `site`'s hunters on the ring about its centre, each kept where it sees one of the site's players
    /// and waits for no ground.
    fn hunt_at(&mut self, site: usize) {
        let prey: [ActorHandle; PLAYERS_A_SITE] =
            std::array::from_fn(|n| self.player_handle(site * PLAYERS_A_SITE + n));
        let [x, z] = self.centres[site];
        let held_ticks = u64::from(
            crate::support::server_content()
                .world
                .told
                .expiry_ticks(TICK_HZ)
                .expect("the content's trace holds at the world's tick rate"),
        );
        let server = self.crowd.server;
        let places = HUNTERS_A_SITE * HORDE_PLACES_PER_HUNTER;
        let mut next = (0..places).map(|n| n * HORDE_STRIDE % places);
        let (mut kept, mut retries) = (0, 0);
        while kept < HUNTERS_A_SITE {
            let (pace, players) = (&mut self.pace, &mut self.crowd.players);
            let wanted: Vec<usize> = next.by_ref().take(HUNTERS_A_SITE - kept).collect();
            assert!(!wanted.is_empty(), "site {site} has ground for only {kept} hunters");
            let tried: Vec<SpawnedMob> = wanted
                .into_iter()
                .filter_map(|place| {
                    let [dx, dz] = horde_place(place, places);
                    let heading = (-dx).atan2(-dz).to_degrees().rem_euclid(360.0);
                    #[allow(clippy::cast_possible_truncation)] // metres to voxels
                    let [dx, dz] = [dx, dz].map(|metres| (metres / VOXEL_METRES).round() as i32);
                    let spawned = spawn_through_the_hold(
                        held_ticks,
                        &mut retries,
                        || server.spawn_mob(crate::support::hunting_kind(), x + dx, z + dz, heading),
                        || pace.frame(players),
                    );
                    match spawned {
                        Ok(spawned) => Some(spawned),
                        Err(SpawnMobError::NoPlace(_)) => None,
                        Err(refused) => panic!("a hunter was refused: {refused:?}"),
                    }
                })
                .collect();
            self.pace(SIGHT_WITHIN_TICKS);
            let fit = crate::support::read_together(&tried, |mob| {
                let sees = prey.iter().any(|&prey| {
                    matches!(
                        server.perception(mob.handle, prey).state,
                        PerceptionState::Evaluated { verdict: Verdict::Seen, .. }
                    )
                });
                sees && server.mob_idle(mob.handle).is_some_and(|idle| idle.waited_ticks == 0)
            });
            for (mob, fit) in tried.iter().zip(fit) {
                if fit {
                    kept += 1;
                } else {
                    server.despawn_mob(mob.handle).expect("an unfit hunter despawns");
                }
            }
        }
    }

    /// The players pace about their sites for `ticks`.
    pub fn pace(&mut self, ticks: u64) {
        let pace = &mut self.pace;
        for_ticks(self.crowd.server, ticks, &mut self.crowd.players, |n, player| pace.step(n, player));
    }

    /// Checks under `name` that every player is within its site's bound, and is told of its site's other actors and
    /// no others, each within the bound too.
    pub fn check_placement(&mut self, name: &str, checks: &mut Checks) {
        self.pace(u64::from(TICK_HZ));
        for (n, player) in self.crowd.players.iter_mut().enumerate() {
            let centre = self.centres[n / PLAYERS_A_SITE];
            let own = player.player().position;
            checks.check(name, within_site(&own, centre), || format!("player {n} is at {own:?}, off its site"));
            let own_id = actor_of(player);
            let (_, told) = player.told_actors();
            let others: Vec<_> = told.iter().filter(|(_, actor)| actor.id != own_id).collect();
            checks.check(name, others.len() == IN_INTEREST - 1, || {
                format!("player {n} is told of {} others, not {}", others.len(), IN_INTEREST - 1)
            });
            let off = others.iter().filter(|(_, actor)| !within_site(&actor.state.position, centre)).count();
            checks.check(name, off == 0, || format!("player {n} is told of {off} actors off its site"));
        }
    }

    /// `volume` voxels of walls in the hunters' way, a site's share at each site and the sites in turn, none
    /// in or beside a column an actor stands in. Reports under `name` how many whole walls each site has.
    pub fn walls(&mut self, name: &str, volume: usize) -> Vec<VoxelPos> {
        let mut hunters: Vec<Vec<[i32; 3]>> = Vec::with_capacity(SITES);
        let mut players: Vec<[i32; 3]> = Vec::with_capacity(PLAYERS);
        let kind = crate::support::hunting_kind();
        for (n, player) in self.crowd.players.iter_mut().enumerate() {
            players.push(player.player().position.voxel());
            if n % PLAYERS_A_SITE == 0 {
                let (_, told) = player.told_actors();
                let of_site = told.iter().filter(|(_, actor)| actor.kind == kind);
                hunters.push(of_site.map(|(_, actor)| actor.state.position.voxel()).collect());
            }
        }
        let mut stood: HashSet<(i32, i32)> = HashSet::new();
        for [x, _, z] in players.iter().chain(hunters.iter().flatten()) {
            for dx in -1..=1 {
                stood.extend((-1..=1).map(|dz| (x + dx, z + dz)));
            }
        }
        let share = volume.div_ceil(SITES);
        let reach_m = crate::support::shared().actors().habitus_table().of(kind).expect("the hunter's habitus").reach;
        let sites: Vec<Vec<VoxelPos>> = hunters
            .iter()
            .zip(players.chunks(PLAYERS_A_SITE))
            .enumerate()
            .map(|(site, (hunters, prey))| {
                let (walls, whole) = site_walls(hunters, prey, &stood, share, reach_m);
                report(&format!("{name}.walls.whole.site{site}"), whole as u64, "walls");
                walls
            })
            .collect();
        (0..share).flat_map(|at| sites.iter().filter_map(move |site| site.get(at).copied())).take(volume).collect()
    }

    /// The players pace for `ticks` while `voxels` are edited as `asking` says.
    pub fn edit(&mut self, asking: Asking, voxels: &[VoxelPos], ticks: u64) {
        let (server, rock) = (self.crowd.server, crate::support::rock());
        let window = 2 * crate::support::laying_desk_requests_per_tick() as usize / BURST_CALLERS;
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let _stop = StopOnDrop(&stop);
            let stop = &stop;
            match asking {
                Asking::Together => {
                    scope.spawn(move || crate::support::lay(server, voxels, rock));
                }
                Asking::Queued | Asking::EveryTick => {
                    let on = move || asking == Asking::Queued || !stop.load(Ordering::Relaxed);
                    for caller in 0..BURST_CALLERS {
                        scope.spawn(move || {
                            let mut out = VecDeque::<EditAsked<'_>>::with_capacity(window);
                            for block in [rock, AIR].into_iter().cycle() {
                                let share = voxels.iter().skip(caller).step_by(BURST_CALLERS);
                                for &at in share.take_while(|_| on()) {
                                    if out.len() == window {
                                        let asked = out.pop_front().expect("a full window");
                                        asked.reply().expect("the edit is allowed");
                                    }
                                    out.push_back(server.ask_edit(at, block));
                                }
                                if asking == Asking::Queued || !on() {
                                    break;
                                }
                            }
                            for asked in out {
                                asked.reply().expect("the edit is allowed");
                            }
                        });
                    }
                }
            }
            self.pace(ticks);
        });
    }

    /// Takes the walls down, leaving the world as it was.
    pub fn lift(&mut self, voxels: &[VoxelPos]) {
        let server = self.crowd.server;
        std::thread::scope(|scope| {
            let lifting = scope.spawn(move || crate::support::lay(server, voxels, AIR));
            while !lifting.is_finished() {
                self.pace(1);
            }
        });
        self.crowd.settle();
    }

    /// Reports under `name` what the phase's edits, asked as `asking`, came to, tick by tick and in all, with the
    /// ticks' CPU beside the spin and the hunt over the span since `before`; and checks that the burst's volume was
    /// all asked, and in the judged phase that the desk had a full tick's work at each tick of its edits but the
    /// first and the last, that each edit changed a voxel, and that every tick told every client.
    pub fn report(
        &mut self,
        name: &str,
        asking: Asking,
        voxels: &[VoxelPos],
        before: &ServerStats,
        log: &StageLog,
        checks: &mut Checks,
    ) {
        let after = self.crowd.server.stats();
        let cap = crate::support::laying_desk_requests_per_tick();
        let mut all = EditCounts::default();
        let edited: Vec<&TickStages> = log.ticks().iter().filter(|tick| tick.edits.attempted > 0).collect();
        for tick in &edited {
            let edits = tick.edits;
            all.attempted += edits.attempted;
            all.applied += edits.applied;
            all.changed += edits.changed;
            println!(
                "{name}.tick {} attempted {} applied {} changed {} cpu_us {} spin_us {}",
                tick.tick,
                edits.attempted,
                edits.applied,
                edits.changed,
                tick.busy_cpu.as_micros(),
                tick.spin.as_micros(),
            );
        }
        // Ticks one after another, so that a tick that took none counts as short too.
        let at_edits = |tick: &TickStages| tick.edits.attempted > 0;
        let short = match (log.ticks().iter().position(at_edits), log.ticks().iter().rposition(at_edits)) {
            (Some(first), Some(last)) if last > first => {
                log.ticks()[first + 1..last].iter().filter(|tick| tick.edits.attempted < cap).count()
            }
            _ => 0,
        };
        for (figure, count) in
            [("edits.attempted", all.attempted), ("edits.applied", all.applied), ("edits.changed", all.changed)]
        {
            report(&format!("{name}.{figure}"), count, "count");
        }
        report(&format!("{name}.edits.on"), edited.len() as u64, "ticks");
        report(&format!("{name}.edits.short"), short as u64, "ticks");
        // `short` looks between the first edit and the last: this takes in the whole phase, its ends too.
        report(&format!("{name}.edits.off"), (log.ticks().len() - edited.len()) as u64, "ticks");
        report_times(name, &log.ticks().iter().collect::<Vec<_>>());
        report_times(&format!("{name}.edits"), &edited);
        let counted = after.ticks - before.ticks;
        let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
        let in_interest = after.actors_in_interest - before.actors_in_interest;
        report(&format!("{name}.hunters.active"), per(after.mobs_hunting - before.mobs_hunting, counted), "hunters");
        report(&format!("{name}.interest.within"), per(in_interest, client_ticks), "actors");
        report_pursuit(name, before, &after, counted);
        checks.check(name, in_interest == client_ticks * IN_INTEREST as u64, || {
            format!("{in_interest} actors within {client_ticks} client ticks' interest, not {IN_INTEREST} each")
        });
        if asking != Asking::EveryTick {
            checks.check(name, all.attempted as usize == voxels.len(), || {
                format!("{} edits attempted of the burst's {}", all.attempted, voxels.len())
            });
        }
        // The judged phase alone: the others' figures are reported.
        if asking == Asking::Queued {
            checks.check(name, all.changed as usize == voxels.len(), || {
                format!("{} edits changed a voxel of the burst's {}", all.changed, voxels.len())
            });
            checks.check(name, short == 0, || format!("the desk was short of work on {short} ticks of its edits"));
            // A client counts as told though its full outbox dropped what it was told, so none may be dropped.
            let dropped = after.datagrams_dropped - before.datagrams_dropped;
            checks.check(name, dropped == 0, || format!("{dropped} datagrams dropped at a full outbox"));
            // By the ticks' own figures, which the sim takes at its tick boundaries, and not by the server's counts,
            // which are read while a tick runs.
            let untold = log.ticks().iter().filter(|tick| tick.told as usize != PLAYERS).count();
            checks.check(name, untold == 0, || format!("{untold} ticks did not tell all {PLAYERS} clients"));
        }
    }
}

/// The server's stage log of `run`, checked under `name` to hold every tick run meanwhile. A tick under way as the
/// log is started or taken belongs to neither side for sure: it may be counted as run and not be in the log, or be
/// in the log and not yet counted, which is one tick at each end. The ticks' numbers may skip only the periods the
/// server missed.
pub fn recorded(server: &Server, name: &str, checks: &mut Checks, run: impl FnOnce()) -> StageLog {
    let around = server.stats();
    server.record_stages();
    let started = server.stats();
    run();
    let ended = server.stats();
    let log = server.take_stages().expect("kept");
    let after = server.stats();
    let kept = log.ticks().len() as u64;
    let (least, most) = ((ended.ticks - started.ticks).saturating_sub(1), after.ticks - around.ticks + 1);
    checks.check(name, (least..=most).contains(&kept), || {
        format!("the log kept {kept} ticks of the {least} to {most} run")
    });
    let skipped: u64 = log.ticks().windows(2).map(|pair| pair[1].tick - pair[0].tick - 1).sum();
    // No bound on the host's speed: each period a slow host misses adds one to both sides.
    // wall: guard
    let missed = after.missed_ticks - around.missed_ticks;
    checks.check(name, skipped <= missed, || {
        format!("the log's ticks skip {skipped} numbers where the server missed {missed}")
    });
    log
}

/// Reports under `name` how many hunted in each of the phase's three windows: the ticks of `before`, the span of
/// the ticks of `log` with edits, and those of `log` after it; and how many hunters a voxel of `walls` blocked once
/// the edits were done. The judged phase is checked for them.
pub fn check_hunt(
    name: &str,

    asking: Asking,
    walls: &[VoxelPos],
    before: &StageLog,
    log: &StageLog,
    checks: &mut Checks,
) {
    let edits = |tick: &TickStages| tick.edits.attempted > 0;
    let (Some(first), Some(last)) = (log.ticks().iter().position(edits), log.ticks().iter().rposition(edits)) else {
        panic!("{name}: no tick took an edit");
    };
    let windows: [(&str, Vec<&TickStages>); 3] = [
        ("before", before.ticks().iter().collect()),
        ("edits", log.ticks()[first..=last].iter().collect()),
        ("after", log.ticks()[last + 1..].iter().collect()),
    ];
    let judged = asking == Asking::Queued;
    for (window, ticks) in windows {
        let count = ticks.len() as u64;
        let of = |state| ticks.iter().map(|tick| tick.states.of(state)).sum::<u64>();
        for state in MobState::ALL {
            report(&format!("{name}.{window}.state.{}", state.name()), per(of(state), count), "mobs");
        }
        // Those of the full tier that hold a target.
        let hunting = MobState::ALL
            .into_iter()
            .filter(|state| !matches!(state, MobState::Far | MobState::WithoutTarget))
            .map(of)
            .sum::<u64>();
        report(&format!("{name}.{window}.hunting"), per(hunting, count), "hunters");
        if !judged {
            continue;
        }
        checks.check(name, count > 0 && hunting >= HUNTING_LEAST * count, || {
            format!("{hunting} hunter-ticks in the {count} ticks of `{window}`, under {HUNTING_LEAST} a tick")
        });
        let unaccounted = ticks
            .iter()
            .filter(|tick| MobState::ALL.into_iter().map(|state| tick.states.of(state)).sum::<u64>() != HUNTERS as u64)
            .count();
        checks.check(name, unaccounted == 0, || {
            format!("{unaccounted} ticks of `{window}` did not account for {HUNTERS} hunters")
        });
    }
    let dropped = log.obstructions_dropped();
    checks.check(name, dropped == 0, || format!("the log had no room for {dropped} obstructions"));
    let walls: HashSet<VoxelPos> = walls.iter().copied().collect();
    // An obstruction is kept apart from its tick, so it counts only where the log kept both.
    let settled: HashSet<u64> = log.ticks()[last + 1..].iter().map(|tick| tick.tick).collect();
    let blocked: HashSet<u16> = log
        .obstructions()
        .iter()
        .filter(|seen| settled.contains(&seen.tick) && walls.contains(&seen.voxel))
        .map(|seen| seen.mob.id)
        .collect();
    report(&format!("{name}.blocked_by_walls"), blocked.len() as u64, "hunters");
    if judged {
        checks.check(name, blocked.len() >= BLOCKED_LEAST, || {
            format!("the walls blocked {} hunters, fewer than {BLOCKED_LEAST}", blocked.len())
        });
        let at_player = log.ticks().iter().any(|tick| tick.states.of(MobState::AtPlayer) > 0);
        checks.check(name, at_player, || "no hunter was ever at a player".to_owned());
    }
}

/// The CPU of `ticks` in the stage log, where it went and the spin beside them, reported under `name`.
fn report_times(name: &str, ticks: &[&TickStages]) {
    let sorted = |time: fn(&TickStages) -> Duration| {
        let mut times: Vec<u128> = ticks.iter().map(|tick| time(tick).as_micros()).collect();
        times.sort_unstable();
        times
    };
    let share = |times: &[u128], hundredths: usize| {
        let at = (times.len() * hundredths).div_ceil(100).saturating_sub(1);
        u64::try_from(times.get(at).copied().unwrap_or(0)).expect("a tick's microseconds")
    };
    let cpu = sorted(|tick| tick.busy_cpu);
    for (figure, hundredths) in [("median", 50), ("99th", 99), ("max", 100)] {
        report(&format!("{name}.stage_cpu.{figure}"), share(&cpu, hundredths), "us");
    }
    report_tail(name, ticks);
}

/// The columns, `[x, z]` in voxels, from one to the other, both among them, each sharing a face with the next, so
/// that no body passes between two.
fn columns_between([mut x, mut z]: [i32; 2], [to_x, to_z]: [i32; 2]) -> Vec<[i32; 2]> {
    let (across_x, across_z) = ((to_x - x).abs(), (to_z - z).abs());
    let (step_x, step_z) = ((to_x - x).signum(), (to_z - z).signum());
    let (mut along_x, mut along_z) = (0, 0);
    let mut columns = vec![[x, z]];
    while along_x < across_x || along_z < across_z {
        // Whichever axis the straight line leaves the column by.
        if (2 * along_x + 1) * across_z < (2 * along_z + 1) * across_x {
            (x, along_x) = (x + step_x, along_x + 1);
        } else {
            (z, along_z) = (z + step_z, along_z + 1);
        }
        columns.push([x, z]);
    }
    columns
}

/// A whole wall across the line from `hunter` to `prey`, `[x, z]` in voxels, `along` of the way: the piece across and
/// a wing at each end of it back toward the hunter, from one wing's end to the other's. None where the two share a
/// column.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // voxels of one site
pub fn wall_columns([x, z]: [i32; 2], prey: [i32; 2], along: f32) -> Vec<[i32; 2]> {
    let (dx, dz) = ((prey[0] - x) as f32, (prey[1] - z) as f32);
    let length = dx.hypot(dz);
    if length < 1.0 {
        return Vec::new();
    }
    let (ahead, left) = ([dx / length, dz / length], [-dz / length, dx / length]);
    let corner = |side: i32, back: i32| {
        let (side, back) = (side as f32, back as f32);
        let at_x = x as f32 + dx * along + left[0] * side - ahead[0] * back;
        let at_z = z as f32 + dz * along + left[1] * side - ahead[1] * back;
        [at_x.round() as i32, at_z.round() as i32]
    };
    let corners = [
        corner(-WALL_HALF_VOXELS, WALL_WING_VOXELS),
        corner(-WALL_HALF_VOXELS, 0),
        corner(WALL_HALF_VOXELS, 0),
        corner(WALL_HALF_VOXELS, WALL_WING_VOXELS),
    ];
    let mut columns = vec![corners[0]];
    for side in corners.windows(2) {
        // Each side starts where the one before ended.
        columns.extend(columns_between(side[0], side[1]).into_iter().skip(1));
    }
    columns
}

/// `share` voxels of one site's walls, and how many of them are whole: first a whole wall for each of its `hunters`
/// out of `reach_m` of the player of `prey` nearest it that can have one, the hunters in turn; then flat pieces
/// across those lines, and rings about the players. None in a column of `stood`, and no column twice.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // voxels of one site
fn site_walls(
    hunters: &[[i32; 3]],
    prey: &[[i32; 3]],
    stood: &HashSet<(i32, i32)>,
    share: usize,
    reach_m: f32,
) -> (Vec<VoxelPos>, usize) {
    let nearest = |[x, _, z]: [i32; 3]| {
        *prey.iter().min_by_key(|[px, _, pz]| (px - x).pow(2) + (pz - z).pow(2)).expect("a player")
    };
    let mut walls = Vec::with_capacity(share);
    let mut columns = HashSet::new();
    let mut whole = 0;
    for along in WALL_ALONG {
        for &[x, y, z] in hunters {
            let [to_x, to_y, to_z] = nearest([x, y, z]);
            let apart = [to_x - x, to_y - y, to_z - z].map(|voxels| voxels as f32 * VOXEL_METRES);
            if apart[0].hypot(apart[1]).hypot(apart[2]) <= reach_m {
                continue;
            }
            let wall: Vec<(i32, i32)> =
                wall_columns([x, z], [to_x, to_z], along).into_iter().map(|[x, z]| (x, z)).collect();
            if wall.is_empty() || wall.iter().any(|column| stood.contains(column)) {
                continue;
            }
            let posts: Vec<VoxelPos> =
                wall.iter().filter(|column| !columns.contains(*column)).flat_map(|&(x, z)| post(x, z)).collect();
            if !posts.is_empty() && walls.len() + posts.len() <= share {
                columns.extend(wall);
                walls.extend(posts);
                whole += 1;
            }
        }
    }
    let mut raise = |x: i32, z: i32, walls: &mut Vec<VoxelPos>| {
        if walls.len() < share && !stood.contains(&(x, z)) && columns.insert((x, z)) {
            walls.extend(post(x, z));
        }
    };
    for along in WALL_ALONG {
        for &[x, _, z] in hunters {
            let [to_x, _, to_z] = nearest([x, 0, z]);
            let (dx, dz) = ((to_x - x) as f32, (to_z - z) as f32);
            let length = dx.hypot(dz);
            if length < 1.0 {
                continue;
            }
            for side in -WALL_HALF_VOXELS..=WALL_HALF_VOXELS {
                let side = side as f32;
                let at_x = x as f32 + dx * along - dz / length * side;
                let at_z = z as f32 + dz * along + dx / length * side;
                raise(at_x.round() as i32, at_z.round() as i32, &mut walls);
            }
        }
    }
    for radius in RINGS {
        for &[x, _, z] in prey {
            for at in -radius..radius {
                for (dx, dz) in [(at, -radius), (radius, at), (-at, radius), (-radius, -at)] {
                    raise(x + dx, z + dz, &mut walls);
                }
            }
        }
    }
    walls.truncate(share);
    (walls, whole)
}
