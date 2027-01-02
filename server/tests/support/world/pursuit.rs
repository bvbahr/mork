//! P256 pursuit (the horde milestone's PLAN.md, Workloads): four sites 200 m apart, two players and 64 hunters at
//! each, on a server of its own, and the edit burst laid as walls in the hunters' way.
//!
//! The walls are a grid of rooms fixed to each site's ground, open along the players' legs: a hunter in a room is
//! held whichever way its player goes, and how many are does not hang on where the pack stood as the walls were
//! chosen.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::AtomicUsize;
use std::thread::Scope;

use mork_core::content::MorkHabitus;
use mork_core::movement::{Solids, overlaps_solid};
use mork_core::world::perception::Verdict;
use mork_server::stages::{EditCounts, Obstruction};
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
/// The fewest hunters a tick, on average over each window of the judged phase (P256).
const HUNTING_LEAST: u64 = 200;
/// The ticks within which a hunter sees a player of its site from its place.
const SIGHT_WITHIN_TICKS: u64 = 4;
/// How high over the highest ground on the way the players fly.
const FLY_OVER_VOXELS: i32 = 24;
/// The callers that queue a burst ahead: between them they have two ticks' requests out at once, so that the desk
/// holds a tick's worth after each tick has taken its own.
const BURST_CALLERS: u32 = 4;
/// The layers over its column's ground a wall stands in.
const WALL_VOXELS: i32 = 3;
/// The walls' grid: a column is in it where its x or its z, counted from its site's centre, is a multiple of the
/// pitch, so rooms of 1.5 m between walls a voxel thick. It is laid this far from the centre on each axis, which is
/// far more than a site's share takes, and leaves the ground open this far from a player's leg.
const ROOM_PITCH_VOXELS: i32 = 4;
const GRID_REACH_VOXELS: i32 = 48;
const LEG_CLEAR_VOXELS: f32 = 2.0;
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
    /// Where player `n`'s leg out from its home ends.
    #[allow(clippy::cast_precision_loss)] // a pace
    fn turning_place(&self, n: usize) -> MorkPosition {
        let metres = crate::support::player_habitus().walk_speed * PACE_LEG_TICKS as f32 / TICK_HZ as f32;
        let (sin, cos) = (std::f32::consts::TAU * n as f32 / PLAYERS as f32).sin_cos();
        self.homes[n].moved([sin * metres, 0.0, cos * metres]).expect("in the world")
    }

    /// Player `n` offers its input for the next tick, unless it has done so.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a heading
    fn step(&mut self, n: usize, player: &mut ScriptedClient) {
        let outward = (self.sent[n] / PACE_LEG_TICKS).is_multiple_of(2);
        let target = if outward { self.turning_place(n) } else { self.homes[n] };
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
    crate::support::ground::here(crate::support::server_content().world.terrain_seed).top(x, z)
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

/// The sites' centres, `[x, z]` in voxels: a square grid on the first ground that takes all of them, its origins taken
/// from the chunk the spawn is in.
fn sites() -> [[i32; 2]; SITES] {
    let edge = i32::try_from(EDGE).expect("a chunk's edge");
    let spawn = crate::support::ground::spawn().map(|at| at.div_euclid(edge));
    let mut origins: Vec<[i32; 2]> =
        (-ORIGIN_STEPS..=ORIGIN_STEPS).flat_map(|x| (-ORIGIN_STEPS..=ORIGIN_STEPS).map(move |z| [x, z])).collect();
    origins.sort_by_key(|&[x, z]| (x * x + z * z, x, z));
    let at = |origin: [i32; 2]| -> [[i32; 2]; SITES] {
        std::array::from_fn(|site| {
            let grid = [site % SITES_A_SIDE, site / SITES_A_SIDE].map(|at| i32::try_from(at).expect("a few sites"));
            std::array::from_fn(|axis| {
                (spawn[axis] + origin[axis] * ORIGIN_STEP_CHUNKS + grid[axis] * SITE_APART_CHUNKS) * edge + edge / 2
            })
        })
    };
    origins.into_iter().map(at).find(|centres| centres.iter().all(|&centre| takes_a_site(centre))).unwrap_or_else(
        || {
            panic!(
                "no grid of {SITES} sites within {ORIGIN_STEPS} steps of the spawn has {GROUND_SHARE} of 100 columns \
                 about each within {GROUND_NEAR_VOXELS} voxels of its centre's height"
            )
        },
    )
}

/// The voxels of a wall's post at (`x`, `z`) that the generated world leaves empty.
fn post(x: i32, z: i32) -> impl Iterator<Item = VoxelPos> {
    let generated = crate::support::ground::here(crate::support::server_content().world.terrain_seed);
    let top = ground(x, z);
    (top + 1..=(top + WALL_VOXELS).min(MAX_Y - 1))
        .map(move |y| VoxelPos::new(x, y, z))
        .filter(move |&at| generated.block(at) == AIR)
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
        crowd.seat("p256");
        phase("p256.hands", Kind::SetUp, || crowd.empty_hands());
        let centres = phase("p256.sites", Kind::SetUp, sites);
        for (site, [x, z]) in centres.iter().enumerate() {
            println!("pursuit: site {site} at voxel {x}, {z}, its ground at {}", ground(*x, *z));
        }
        let mut pursuers = Self {
            crowd,
            centres,
            pace: HomePace { homes: [MorkPosition::of_voxel_centre([0; 3]); PLAYERS], sent: [0; PLAYERS] },
        };
        phase("p256.fly", Kind::SetUp, || pursuers.fly());
        phase("p256.held", Kind::SetUp, || {
            pursuers.all_held();
            pursuers.crowd.settle();
        });
        for (home, player) in pursuers.pace.homes.iter_mut().zip(&mut pursuers.crowd.players) {
            *home = player.player().position;
        }
        for site in 0..SITES {
            phase(&format!("p256.hunt.site{site}"), Kind::SetUp, || pursuers.hunt_at(site));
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
                        || server.spawn_mob(crate::support::straight_kind(), x + dx, z + dz, heading),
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
            let unfit: Vec<ActorHandle> =
                tried.iter().zip(&fit).filter(|&(_, &fit)| !fit).map(|(mob, _)| mob.handle).collect();
            kept += tried.len() - unfit.len();
            for outcome in crate::support::read_together(&unfit, |&mob| server.despawn_mob(mob)) {
                outcome.expect("an unfit hunter despawns");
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

    /// `volume` voxels of walls in the hunters' way, a site's share at each site and the sites in turn: its grid of
    /// rooms, open along its players' legs, none in or beside a column an actor stands in.
    #[allow(clippy::cast_precision_loss)] // voxels of one site
    pub fn walls(&mut self, volume: usize) -> Vec<VoxelPos> {
        let mut stood: HashSet<(i32, i32)> = HashSet::new();
        let kind = crate::support::straight_kind();
        for (n, player) in self.crowd.players.iter_mut().enumerate() {
            let mut actors = vec![player.player().position.voxel()];
            if n % PLAYERS_A_SITE == 0 {
                let (_, told) = player.told_actors();
                let of_site = told.iter().filter(|(_, actor)| actor.kind == kind);
                actors.extend(of_site.map(|(_, actor)| actor.state.position.voxel()));
            }
            for [x, _, z] in actors {
                for dx in -1..=1 {
                    stood.extend((-1..=1).map(|dz| (x + dx, z + dz)));
                }
            }
        }
        let share = volume.div_ceil(SITES);
        let sites: Vec<Vec<VoxelPos>> = self
            .centres
            .iter()
            .enumerate()
            .map(|(site, &[cx, cz])| {
                let in_voxels = |at: MorkPosition| {
                    let [dx, _, dz] = MorkPosition::of_voxel_centre([cx, at.voxel()[1], cz]).to(&at);
                    [(cx, dx), (cz, dz)].map(|(column, metres)| column as f32 + 0.5 + metres / VOXEL_METRES)
                };
                let legs: [[[f32; 2]; 2]; PLAYERS_A_SITE] = std::array::from_fn(|of_site| {
                    let n = site * PLAYERS_A_SITE + of_site;
                    [self.pace.homes[n], self.pace.turning_place(n)].map(in_voxels)
                });
                grid_columns([cx, cz], &legs)
                    .into_iter()
                    .filter(|&[x, z]| !stood.contains(&(x, z)))
                    .flat_map(|[x, z]| post(x, z))
                    .take(share)
                    .collect()
            })
            .collect();
        (0..share).flat_map(|at| sites.iter().filter_map(move |site| site.get(at).copied())).take(volume).collect()
    }

    /// The sites' centres, `[x, z]` in voxels.
    pub fn centres(&self) -> [[i32; 2]; SITES] {
        self.centres
    }

    /// The players pace for `ticks` while `voxels` are edited as `asking` says.
    pub fn edit(&mut self, asking: Asking, voxels: &[VoxelPos], ticks: u64) {
        let (server, rock) = (self.crowd.server, crate::support::rock());
        let (stop, next) = (AtomicBool::new(false), AtomicUsize::new(0));
        let asked = || next.fetch_add(1, Ordering::Relaxed);
        std::thread::scope(|scope| {
            let _stop = StopOnDrop(&stop);
            let (stop, asked) = (&stop, &asked);
            match asking {
                Asking::Together => {
                    scope.spawn(move || crate::support::lay(server, voxels, rock));
                }
                Asking::Queued => {
                    queue_ahead(scope, server, || voxels.get(asked()).map(|&at| (at, rock)));
                }
                Asking::EveryTick => queue_ahead(scope, server, || {
                    let nth = asked();
                    let block = if (nth / voxels.len()).is_multiple_of(2) { rock } else { AIR };
                    (!stop.load(Ordering::Relaxed)).then(|| (voxels[nth % voxels.len()], block))
                }),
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
    /// all asked, and in the judged phase that the desk was short of work on no tick of it (`short_ticks`), that each
    /// edit changed a voxel, and that every tick told every client.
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
        let mut all = EditCounts::default();
        let ticks: Vec<&TickStages> = log.ticks().iter().filter(|tick| tick.tick > before.last_tick()).collect();
        let edited: Vec<&TickStages> = ticks.iter().copied().filter(|tick| tick.edits.attempted > 0).collect();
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
        let short = short_ticks(&taken(&ticks));
        for (figure, count) in
            [("edits.attempted", all.attempted), ("edits.applied", all.applied), ("edits.changed", all.changed)]
        {
            report(&format!("{name}.{figure}"), count, "count");
        }
        report(&format!("{name}.edits.on"), edited.len() as u64, "ticks");
        report(&format!("{name}.edits.short"), short as u64, "ticks");
        // `short` leaves out the first tick with edits and those after the last: this takes in the whole phase.
        report(&format!("{name}.edits.off"), (ticks.len() - edited.len()) as u64, "ticks");
        report_times(name, &ticks);
        report_times(&format!("{name}.edits"), &edited);
        let counted = after.ticks - before.ticks;
        let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
        let in_interest = after.actors_in_interest - before.actors_in_interest;
        report(&format!("{name}.hunters.active"), per(after.mobs_hunting - before.mobs_hunting, counted), "hunters");
        report(&format!("{name}.interest.within"), per(in_interest, client_ticks), "actors");
        report_pursuit(name, before, &after, counted);
        check_full_share(name, full_share(before, &after), FULL_SHARE_LEAST, checks);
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
            let dropped = after.datagrams_dropped - before.datagrams_dropped;
            check_queued_burst(name, &ticks, voxels.len(), dropped, checks);
        }
    }
}

/// Asks `server` for the edits `next` gives until it gives none, from `BURST_CALLERS` threads of `scope` that queue
/// them ahead. A caller takes the next edit there is once it has a place for it: with a share of its own, one that
/// fell behind the others would keep the burst's last edits back from a tick that had room for them.
pub fn queue_ahead<'scope>(
    scope: &'scope Scope<'scope, '_>,
    server: &'scope Server,
    next: impl Fn() -> Option<(VoxelPos, MorkBlockId)> + Copy + Send + 'scope,
) {
    let window = (2 * crate::support::laying_desk_requests_per_tick() / BURST_CALLERS) as usize;
    for _ in 0..BURST_CALLERS {
        scope.spawn(move || {
            let mut out = VecDeque::<EditAsked<'_>>::with_capacity(window);
            loop {
                if out.len() == window {
                    out.pop_front().expect("a full window").reply().expect("the edit is allowed");
                }
                let Some((at, block)) = next() else { break };
                out.push_back(server.ask_edit(at, block));
            }
            for asked in out {
                asked.reply().expect("the edit is allowed");
            }
        });
    }
}

/// The edits the desk took on each of `ticks`.
fn taken(ticks: &[&TickStages]) -> Vec<u32> {
    ticks.iter().map(|tick| tick.edits.attempted).collect()
}

/// Of the ticks that took `taken` edits each, those after the first with edits that took fewer than the desk could
/// have: the laying desk's cap, or all that was left where that is less. One edit for each caller is let off what was
/// left, since a caller held up between taking an edit and asking it (`queue_ahead`) has that one in hand.
pub fn short_ticks(taken: &[u32]) -> usize {
    let cap = crate::support::laying_desk_requests_per_tick();
    let mut left = taken.iter().sum::<u32>();
    let mut short = 0;
    // Ticks one after another, so that a tick that took none counts as short too.
    for (nth, &edits) in taken.iter().skip_while(|&&edits| edits == 0).enumerate() {
        short += usize::from(nth > 0 && edits < cap.min(left.saturating_sub(BURST_CALLERS)));
        left -= edits;
    }
    short
}

/// Checks under `name` that a burst of `volume` voxels queued ahead (`Asking::Queued`) over `ticks` was the work a
/// judged phase is to carry: each edit changed a voxel, the desk was short of work on no tick of it, none of the
/// `dropped` datagrams was, and every tick told every player's client.
pub fn check_queued_burst(name: &str, ticks: &[&TickStages], volume: usize, dropped: u64, checks: &mut Checks) {
    let changed = ticks.iter().map(|tick| u64::from(tick.edits.changed)).sum::<u64>();
    checks.check(name, changed == volume as u64, || format!("{changed} edits changed a voxel of the burst's {volume}"));
    let short = short_ticks(&taken(ticks));
    checks.check(name, short == 0, || format!("the desk was short of work on {short} ticks of its edits"));
    // A client counts as told though its full outbox dropped what it was told, so none may be dropped.
    checks.check(name, dropped == 0, || format!("{dropped} datagrams dropped at a full outbox"));
    // By the ticks' own figures, which the sim takes at its tick boundaries, and not by the server's counts, which
    // are read while a tick runs.
    let untold = ticks.iter().filter(|tick| tick.told as usize != PLAYERS).count();
    checks.check(name, untold == 0, || format!("{untold} ticks did not tell all {PLAYERS} clients"));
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
    // wall: measure
    let missed = after.missed_ticks - around.missed_ticks;
    checks.check(name, skipped <= missed, || {
        format!("the log's ticks skip {skipped} numbers where the server missed {missed}")
    });
    log
}

/// One voxel as the only solid ground, to ask whether a body overlaps it.
struct Block(VoxelPos);

impl Solids for Block {
    fn solid(&self, [x, y, z]: [i32; 3]) -> bool {
        VoxelPos::new(x, y, z) == self.0
    }
}

/// Hunters, each as its site and its actor's id.
pub type Hunters = HashSet<(usize, u16)>;

/// The hunters that `obstructions` show blocked by a voxel of `walls` on a tick of `settled`: those the walls
/// stopped, and apart from them those buried, whose recorded obstruction is itself a voxel of `walls` inside their
/// body at any of those readings. Judging each reading by its own recorded voxel rather than the whole set laid by
/// the burst avoids calling a hunter buried when it stands in a hole it broke through a wall.
pub fn held_by_walls(
    obstructions: &[Obstruction],
    settled: &HashSet<u64>,
    walls: &HashSet<VoxelPos>,
    habitus: &MorkHabitus,
    centres: [[i32; 2]; SITES],
) -> [Hunters; 2] {
    let site_of = |at: VoxelPos| {
        let apart = |site: usize| (at.x - centres[site][0]).abs() + (at.z - centres[site][1]).abs();
        (0..SITES).min_by_key(|&site| apart(site)).expect("a site")
    };
    let read = || obstructions.iter().filter(|seen| settled.contains(&seen.tick) && walls.contains(&seen.voxel));
    let buried: HashSet<u16> =
        read().filter(|seen| overlaps_solid(habitus, &seen.body, &Block(seen.voxel))).map(|seen| seen.mob.id).collect();
    let (buried, stopped): (Hunters, Hunters) =
        read().map(|seen| (site_of(seen.voxel), seen.mob.id)).partition(|(_, id)| buried.contains(id));
    [stopped, buried]
}

/// Reports under `name` how many hunted in each of the phase's three windows: the ticks of `log` before the edits,
/// the span of those with edits, and those after it; and how many hunters of each site a voxel of `walls` blocked
/// once the edits were done, and how many more were buried by a still-solid voxel of `walls` inside their body.
/// The judged phase is checked for how many hunted; the walls may stop any number, few or many.
pub fn check_hunt(
    name: &str,
    asking: Asking,
    walls: &[VoxelPos],
    log: &StageLog,
    centres: [[i32; 2]; SITES],
    checks: &mut Checks,
) {
    let edits = |tick: &TickStages| tick.edits.attempted > 0;
    let (Some(first), Some(last)) = (log.ticks().iter().position(edits), log.ticks().iter().rposition(edits)) else {
        panic!("{name}: no tick took an edit");
    };
    let windows: [(&str, Vec<&TickStages>); 3] = [
        ("before", log.ticks()[..first].iter().collect()),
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
        // The design compares the windows' CPU.
        report_times(&format!("{name}.window.{window}"), &ticks);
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
    let shared = crate::support::shared();
    let habitus_table = shared.actors().habitus_table();
    let habitus = habitus_table.of(crate::support::straight_kind()).expect("the hunter's habitus");
    let [blocked, buried] = held_by_walls(log.obstructions(), &settled, &walls, habitus, centres);
    for (figure, hunters) in [("blocked_by_walls", &blocked), ("buried_by_walls", &buried)] {
        report(&format!("{name}.{figure}"), hunters.len() as u64, "hunters");
        for site in 0..SITES {
            let of_site = hunters.iter().filter(|&&(at, _)| at == site).count();
            report(&format!("{name}.{figure}.site{site}"), of_site as u64, "hunters");
        }
    }
    if judged {
        let at_player = log.ticks()[first..].iter().any(|tick| tick.states.of(MobState::AtPlayer) > 0);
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

/// How far `point` is from the line between the ends of `leg`, all `[x, z]` in voxels.
fn from_leg([x, z]: [f32; 2], [[ax, az], [bx, bz]]: [[f32; 2]; 2]) -> f32 {
    let (dx, dz) = (bx - ax, bz - az);
    let along = (((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz).max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
    (x - ax - along * dx).hypot(z - az - along * dz)
}

/// The columns, `[x, z]` in voxels, of the grid of walls about `centre` that stand clear of every one of `legs`,
/// nearest a leg first. A leg's ends are in voxels too, a column's middle half a voxel on from its number.
#[allow(clippy::cast_precision_loss)] // voxels of one site
pub fn grid_columns([cx, cz]: [i32; 2], legs: &[[[f32; 2]; 2]]) -> Vec<[i32; 2]> {
    let span = || -GRID_REACH_VOXELS..=GRID_REACH_VOXELS;
    let mut columns: Vec<(f32, [i32; 2])> = span()
        .flat_map(|dx| span().map(move |dz| [dx, dz]))
        .filter(|at| at.iter().any(|at| at.rem_euclid(ROOM_PITCH_VOXELS) == 0))
        .map(|[dx, dz]| {
            let middle = [(cx + dx) as f32 + 0.5, (cz + dz) as f32 + 0.5];
            let from = legs.iter().map(|&leg| from_leg(middle, leg)).fold(f32::INFINITY, f32::min);
            (from, [cx + dx, cz + dz])
        })
        .filter(|&(from, _)| from > LEG_CLEAR_VOXELS)
        .collect();
    columns.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    columns.into_iter().map(|(_, column)| column).collect()
}
