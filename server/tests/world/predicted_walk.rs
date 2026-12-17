//! The predicted walk's acceptance route (slice/predict-walk, task 3): one player on a made course, walking it
//! through the production path (`CoreApi::walk`, which stamps by the round trip and replays the sent inputs over
//! the world held), once on a clean link and once on the owner's `rtt-100` impairment, from one commit. The
//! evidence is DESIGN's: what each phase of the route came to in replays compared with what was shown and by how
//! far, moving apart from stationary, and the manoeuvres the server's own states show the player made
//! (`predict::evidence`). A run that stood still, whose replays were never compared, or that never met the wall,
//! the ledge, the jump, a turn or the release proves nothing and fails. It asserts no speed and no distance
//! (D-XZPKTZAKR3B25SHE): the figures are printed for the evidence and judged by a reader. Run by name through
//! `scripts/world.sh`: `--ignored --exact predicted_walk::route`, measured on the reference machine through
//! `mise run deploy <unit> world --ignored --exact predicted_walk::route`.

use std::collections::HashMap;
use std::ops::Range;

use mork_capi::state::{MorkPlayer, MorkWalkOutcome};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{ActorState, MoveInput};
use mork_core::predict::MorkPredictionCounts;
use mork_core::predict::evidence::{Manoeuvres, Observer, Pace, Phase, Rejection, Requirements, Totals, judge};
use mork_core::protocol::OFFSET_QUANTUM_METRES;

use super::*;

/// The owner's `prediction-latency: rtt-100`, as what each sending endpoint adds: 50 ms (100 ms round trip) and 2%
/// loss, each way, with the two ends' seeds recorded.
const ADDED: Duration = Duration::from_millis(50);
const LOSS: f64 = 0.02;
const SEEDS: [u64; 2] = [1, 2];

/// The route's walk: full speed ahead along +z (yaw 0) or +x (a quarter turn), standing, jumping as it runs.
const fn keys(forward: i8, yaw: u16, jump: bool) -> MoveInput {
    MoveInput { forward, strafe: 0, yaw, pitch: 0, jump, descend: false }
}
const STILL: MoveInput = keys(0, 0, false);
const AHEAD: MoveInput = keys(127, 0, false);
const EAST: MoveInput = keys(127, 16_384, false);
const JUMPING: MoveInput = keys(127, 0, true);

/// A leg of the route: keys held for ticks, one input a tick, and whether the player is going somewhere in it (its
/// release to rest included) or standing.
struct Leg {
    name: &'static str,
    pace: Pace,
    keys: &'static [(MoveInput, u32)],
}

/// The ticks of rest the route ends in and begins with, enough for every input to be told and applied.
const REST_TICKS: u32 = 45;
/// How many times the cycle is walked: enough bases for the distances' tail to rest on more than a handful.
const CYCLES: usize = 3;

const SOUTH: MoveInput = keys(127, 32_768, false);
const WEST: MoveInput = keys(127, 49_152, false);

const STAND: Leg = Leg { name: "stand", pace: Pace::Stationary, keys: &[(STILL, REST_TICKS)] };
const REST: Leg = Leg { name: "rest", pace: Pace::Stationary, keys: &[(STILL, REST_TICKS)] };

/// One cycle of the route, from the player's standing place, facing +z over the course (`Course`): a stop from a
/// run, a jump and its landing, a turn to the east and to the west and back, then on up the ledge, off its far end
/// and into the wall until held at it, the release to rest, and the way back over the ledge to where it began.
const CYCLE: &[Leg] = &[
    Leg { name: "run", pace: Pace::Moving, keys: &[(AHEAD, 18), (STILL, 10)] },
    Leg { name: "jump", pace: Pace::Moving, keys: &[(JUMPING, 3), (AHEAD, 25), (STILL, 12)] },
    Leg {
        name: "turn",
        pace: Pace::Moving,
        keys: &[(AHEAD, 6), (EAST, 10), (AHEAD, 6), (WEST, 10), (AHEAD, 6), (STILL, 10)],
    },
    Leg { name: "ledge-and-wall", pace: Pace::Moving, keys: &[(AHEAD, 75), (STILL, 12)] },
    Leg { name: "back", pace: Pace::Moving, keys: &[(SOUTH, 125), (STILL, 10)] },
];

/// The route: the player stands, walks the cycle `CYCLES` times, and stands again. The two stationary legs hold
/// the still denominators, the cycles' the moving ones.
fn legs() -> Vec<&'static Leg> {
    let cycles = std::iter::repeat_n(CYCLE, CYCLES).flatten();
    std::iter::once(&STAND).chain(cycles).chain(std::iter::once(&REST)).collect()
}

/// What a moving leg must come to, and the route between them: the least compared bases and path walked in each
/// moving leg, below which its matches are isolated or it stood about, and every manoeuvre made.
const REQUIRED: Requirements = Requirements { min_comparable: 20, min_path_metres: 1.0, manoeuvres: Manoeuvres::ALL };

/// The chunks' room in the client's session for the course, with some to spare.
const SPEC: MorkSessionSpec = MorkSessionSpec {
    resident_chunks: 96,
    spare_slots: 16,
    actors: 0,
    remote_actors: 0,
    columns: 64,
    mesh_pages: 1024,
    predicted_builds: 0,
    predicted_slots: 0,
};

/// The ground made flat and cleared above for the route, its ledge and its wall, in voxels from where the player
/// stands: across, along the route, and up. A voxel is half a metre, the ledge a voxel high.
const ACROSS: Range<i32> = -6..15;
const ALONG: Range<i32> = -3..49;
const LEDGE: Range<i32> = 28..34;
const WALL: i32 = 41;
const CLEARED: i32 = 12;

/// Where the course lies in the world: the voxel the player stands in.
struct Course {
    start: [i32; 3],
}

impl Course {
    /// Levels the ground to the course, lays the ledge, a voxel above the ground across the whole width, and the wall,
    /// from below the ground to above the head, across the way ahead of it. The world's terrain is nowhere flat for
    /// long, and a walk that a slope changes is not the route the evidence means.
    fn lay(server: &Server, standing: &MorkPosition) -> Self {
        let [vx, vy, vz] = standing.voxel();
        let course = Self { start: [vx, vy, vz] };
        support::level(
            server,
            vx + ACROSS.start..=vx + ACROSS.end - 1,
            vz + ALONG.start..=vz + ALONG.end - 1,
            vy - 1,
            CLEARED,
        );
        let across = || (vx + ACROSS.start..vx + ACROSS.end).collect::<Vec<_>>();
        let ledge: Vec<VoxelPos> =
            across().into_iter().flat_map(|x| LEDGE.map(move |z| VoxelPos::new(x, vy, vz + z))).collect();
        let wall: Vec<VoxelPos> = across()
            .into_iter()
            .flat_map(|x| (vy - 2..vy + CLEARED).map(move |y| VoxelPos::new(x, y, vz + WALL)))
            .collect();
        support::fill(server, &ledge, support::lamp());
        support::fill(server, &wall, support::lamp());
        course
    }

    /// The chunks the player can walk the course in, the ground below and the room above included.
    fn chunks(&self) -> Vec<ChunkPos> {
        let [vx, vy, vz] = self.start;
        let low = VoxelPos::new(vx + ACROSS.start, vy - 2, vz + ALONG.start).chunk();
        let high = VoxelPos::new(vx + ACROSS.end, vy + CLEARED + 1, vz + ALONG.end).chunk();
        (low.x..=high.x)
            .flat_map(|x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| ChunkPos::new(x, y, z))))
            .collect()
    }

    /// Has the client hold the chunks of the course as the server has them now, which the walk is predicted over.
    fn open(&self, server: &Server, client: &mut ScriptedClient) {
        client.begin_world(&SPEC);
        let chunks = self.chunks();
        for &pos in &chunks {
            client.want(pos);
        }
        let truth = support::read_together(&chunks, |&pos| (pos, server.chunk_state(pos)));
        wait_for(
            "the client to hold the course as the server has it",
            || {
                client.view();
                truth.iter().all(|&(pos, state)| client.held(pos) == Some((state, state.hash)))
            },
            |&held| held,
        );
    }
}

/// The player as the server last told it, as the evidence reads the server's word.
fn told(player: &MorkPlayer) -> ActorState {
    ActorState {
        position: player.told_position,
        velocity: player.velocity,
        grounded: player.grounded != 0,
        yaw: player.yaw,
        pitch: player.pitch,
        mode: player.mode,
    }
}

/// One link of the run: its name, a plain description of its settings and seeds, and what each end adds.
struct Link {
    name: &'static str,
    settings: String,
    conditions: [Option<LinkConditions>; 2],
}

impl Link {
    fn clean() -> Self {
        Self { name: "clean", settings: "none".to_owned(), conditions: [None, None] }
    }

    fn rtt_100() -> Self {
        let end = |seed| Some(LinkConditions::new(ADDED, LOSS, seed).expect("the impaired link is valid"));
        let settings =
            format!("{} ms + {:.0}% loss per end, seeds {}, {}", ADDED.as_millis(), LOSS * 100.0, SEEDS[0], SEEDS[1]);
        Self { name: "rtt-100", settings, conditions: [end(SEEDS[0]), end(SEEDS[1])] }
    }
}

/// A scripted player on the course: the route's keys offered each tick as the C client's frame offers them, and the
/// server's word of the player read as it comes.
struct Drive<'a> {
    client: &'a mut ScriptedClient,
    server: &'a Server,
    /// The keys of each input sent, by sequence, so that the keys the server goes on with are what it last applied.
    sent: HashMap<u32, MoveInput>,
    observer: Observer,
    /// The tick of the last word of the player observed.
    observed: u64,
    /// Inputs sent, and attempts the core spent without sending one (a stamp not later than the last).
    inputs: u64,
    skipped: u64,
    /// The most inputs that waited for the server to apply them, at any tick.
    pending_most: u32,
}

impl<'a> Drive<'a> {
    fn new(client: &'a mut ScriptedClient, server: &'a Server) -> Self {
        Self {
            client,
            server,
            sent: HashMap::new(),
            observer: Observer::new(),
            observed: 0,
            inputs: 0,
            skipped: 0,
            pending_most: 0,
        }
    }

    /// One tick of the route: waits for the clock to move, offers the keys, and reads the server's word of the player
    /// if a new one came.
    fn tick(&mut self, input: MoveInput) {
        let heard = self.client.view().clock_tick;
        self.client.pump_until("the next tick", |view| view.clock_tick > heard);
        let walked = self.client.play(input);
        match walked.outcome {
            MorkWalkOutcome::Sent => {
                self.sent.insert(walked.seq, input);
                self.inputs += 1;
            }
            MorkWalkOutcome::Skipped | MorkWalkOutcome::Full => self.skipped += 1,
        }
        let view = self.client.view();
        self.pending_most = self.pending_most.max(view.prediction.pending);
        let player = view.player;
        if player.tick > self.observed {
            self.observed = player.tick;
            let keys = self.sent.get(&player.applied_seq).copied().unwrap_or_default();
            self.observer.observe(told(&player), keys);
        }
    }

    fn counts(&mut self) -> MorkPredictionCounts {
        self.client.view().prediction.counts
    }

    /// Plays a leg and says what it came to, and how many of its inputs the server took late, which it folds into the
    /// next it applies: the cause of a correction that the replay, which has each input applied at its stamp, cannot
    /// know. Clears the predictor's counts at the leg's start so each leg's `distance_max` and `steps_high_water`
    /// belong to that leg alone.
    fn leg(&mut self, leg: &Leg) -> (Phase, u64) {
        self.observer.take_path();
        self.client.clear_prediction_counts();
        let late_before = self.server.stats().inputs_late;
        let from = self.client.view().clock_tick;
        for &(input, ticks) in leg.keys {
            for _ in 0..ticks {
                self.tick(input);
            }
        }
        let (counts, to) = (self.counts(), self.client.view().clock_tick);
        let late = self.server.stats().inputs_late - late_before;
        let phase =
            Phase { name: leg.name, pace: leg.pace, ticks: to - from, path_metres: self.observer.take_path(), counts };
        (phase, late)
    }
}

/// What a run of a link came to, over the measured window after warm-up.
struct Run {
    link: &'static str,
    settings: String,
    content_full: u64,
    warm_up_ticks: u64,
    window: [u64; 2],
    phases: Vec<Phase>,
    /// The inputs the server took late in each phase.
    late: Vec<u64>,
    manoeuvres: Manoeuvres,
    verdict: Result<Totals, Rejection>,
    /// The client's and the server's own account of the measured window, for the figures beside the counts.
    inputs: u64,
    skipped: u64,
    pending_most: u32,
    lead_ticks: u32,
    clipped: u64,
    rtt_ms: u64,
    client_link: [u64; 2],
    server_link: [u64; 2],
    inputs_late: u64,
    inputs_refused: u64,
    ticks: u64,
}

/// The route on `link`: a server of its own on the link's server end, the player's on its client end, the course laid
/// and held, the player warmed up until it is predicting against current authority over the world held, and then
/// the legs, each leg's counts and the server's own states of the player.
fn run(link: &Link) -> Run {
    let [at_server, at_client] = link.conditions;
    let server = start_server_with(TICK_HZ, at_server, support::laying_desk);
    let mut client = ScriptedClient::start(at_client);
    client.enter(server.local_addr());
    let standing = client.stepping();
    let content_full = client.view().announcement.content.full;
    let course = Course::lay(&server, &standing.position);
    course.open(&server, &mut client);

    let mut drive = Drive::new(&mut client, &server);
    let warm_up_ticks = warm_up(&mut drive, &server);
    drive.inputs = 0;
    drive.skipped = 0;
    drive.pending_most = 0;
    let window_from = drive.client.view().clock_tick;
    let client_link_before = drive.client.view().link;
    let clipped_before = drive.client.view().prediction.clipped;
    let server_before = server.stats();
    let (phases, late): (Vec<Phase>, Vec<u64>) = legs().into_iter().map(|leg| drive.leg(leg)).unzip();
    let window_to = drive.client.view().clock_tick;
    let manoeuvres = drive.observer.manoeuvres();
    let (inputs, skipped, pending_most) = (drive.inputs, drive.skipped, drive.pending_most);
    let prediction = drive.client.view().prediction;
    let link_of_client = drive.client.view().link;
    let stats = server.stop();
    let verdict = judge(&phases, manoeuvres, &REQUIRED, TICK_HZ);
    Run {
        link: link.name,
        settings: link.settings.clone(),
        content_full,
        warm_up_ticks,
        window: [window_from, window_to],
        phases,
        late,
        manoeuvres,
        verdict,
        inputs,
        skipped,
        pending_most,
        lead_ticks: prediction.lead_ticks,
        clipped: prediction.clipped.saturating_sub(clipped_before),
        rtt_ms: prediction.rtt_ns / 1_000_000,
        client_link: [
            link_of_client.datagrams_sent.saturating_sub(client_link_before.datagrams_sent),
            link_of_client.datagrams_dropped.saturating_sub(client_link_before.datagrams_dropped),
        ],
        server_link: [
            stats.link.datagrams_sent.saturating_sub(server_before.link.datagrams_sent),
            stats.link.datagrams_dropped.saturating_sub(server_before.link.datagrams_dropped),
        ],
        inputs_late: stats.inputs_late.saturating_sub(server_before.inputs_late),
        inputs_refused: stats.inputs_refused.saturating_sub(server_before.inputs_refused),
        ticks: stats.ticks.saturating_sub(server_before.ticks),
    }
}

/// Stands the player still, as the frame does, until the walk is predicting over the course against the server's
/// current word of it: the player is on the ground and has had an input applied, its word is within the lead and a
/// few ticks of the server's tick, and replays of that word have been compared with what was shown for some ticks
/// running with none given up. Returns the clock ticks spent in warm-up; the counts of the warm-up are cleared
/// before the route begins.
fn warm_up(drive: &mut Drive<'_>, server: &Server) -> u64 {
    const SETTLED_TICKS: u64 = 20;
    const WARM_LIMIT: u32 = 600;
    let from = drive.client.view().clock_tick;
    let mut steady = 0;
    let mut last = drive.counts();
    for _ in 0..WARM_LIMIT {
        drive.tick(STILL);
        let counts = drive.counts();
        let player = drive.client.view().player;
        let lead = u64::from(drive.client.view().prediction.lead_ticks);
        let behind = server.stats().last_tick().saturating_sub(player.tick);
        let given_up = (counts.stalls, counts.fallbacks_entered, counts.holes, counts.fenced);
        let predicting = counts.comparable > last.comparable
            && given_up == (last.stalls, last.fallbacks_entered, last.holes, last.fenced);
        steady = if predicting && player.grounded != 0 && player.applied_seq > 0 && behind <= lead + 10 {
            steady + 1
        } else {
            0
        };
        last = counts;
        if steady >= SETTLED_TICKS {
            return drive.client.view().clock_tick.saturating_sub(from);
        }
    }
    panic!("the walk was not predicting against the server's current word within {WARM_LIMIT} ticks: {last:?}");
}

/// The figures of one run, as `figure` lines the measured run reads and a plain account beside them.
fn print(run: &Run) {
    let name = run.link;
    println!(
        "predicted walk {name}: {TICK_HZ} Hz, content {:#018x}, impairment {}, warm-up {} ticks, window {}..{} ({} clock ticks); \
         {} inputs sent, {} attempts spent, at most {} pending, lead {} ticks (clipped {}), round trip {} ms; \
         the client's link sent {} datagrams and dropped {}, the server's sent {} and dropped {}; the server counted {} ticks, \
         {} inputs late and {} refused; manoeuvres seen {:?}",
        run.content_full,
        run.settings,
        run.warm_up_ticks,
        run.window[0],
        run.window[1],
        run.window[1].saturating_sub(run.window[0]),
        run.inputs,
        run.skipped,
        run.pending_most,
        run.lead_ticks,
        run.clipped,
        run.rtt_ms,
        run.client_link[0],
        run.client_link[1],
        run.server_link[0],
        run.server_link[1],
        run.ticks,
        run.inputs_late,
        run.inputs_refused,
        run.manoeuvres,
    );
    for (phase, late) in run.phases.iter().zip(&run.late) {
        let stats = phase.statistics(TICK_HZ);
        println!(
            "predicted walk {name}: {} ({:?}): {} ticks, {:.2} m walked, {late} inputs taken late; eligible {}, comparable {} \
             (coverage {:.3}), corrected {} ({} on the wire, {} state only; {:.3} per comparable, {:.3} a second), mean {:.5} m, \
             farthest bin {} and p50 {} and p95 {} quanta of {OFFSET_QUANTUM_METRES} m; {:?}",
            phase.name,
            phase.pace,
            phase.ticks,
            phase.path_metres,
            stats.eligible,
            stats.comparable,
            stats.coverage,
            stats.corrections,
            stats.corrections_on_wire,
            stats.state_corrections,
            stats.per_comparable,
            stats.per_second,
            stats.mean_metres,
            stats.worst_bin_quanta,
            stats.p50_quanta,
            stats.p95_quanta,
            phase.counts,
        );
    }
    match &run.verdict {
        Ok(totals) => {
            for (pace, stats, counts, ticks, path) in [
                ("moving", totals.moving, totals.moving_counts, totals.moving_ticks, totals.moving_path_metres),
                ("stationary", totals.stationary, totals.stationary_counts, totals.stationary_ticks, 0.0),
            ] {
                println!(
                    "predicted walk {name}: {pace} in all: {ticks} ticks, {path:.2} m walked, the largest correction {:.5} m; {stats:?}; fallbacks {} entered, {} left, \
                     {} jumps; {} stalls, {} holes, {} fenced, {} ring overflows, {} too far, {} refusals; {} replay steps, at most {} \
                     for one base; {} bases unmatched unshown, {} overtaken; distances {:?}",
                    counts.distance_max,
                    counts.fallbacks_entered,
                    counts.fallbacks_exited,
                    counts.fallback_jumps,
                    counts.stalls,
                    counts.holes,
                    counts.fenced,
                    counts.ring_overflows,
                    counts.too_far,
                    counts.refusals,
                    counts.steps,
                    counts.steps_high_water,
                    counts.unmatched_unshown,
                    counts.unmatched_overtaken,
                    counts.distances,
                );
                report(&format!("predicted_walk.{name}.{pace}.comparable"), stats.comparable, "bases");
                report(&format!("predicted_walk.{name}.{pace}.coverage"), stats.coverage, "ratio");
                report(&format!("predicted_walk.{name}.{pace}.corrections_per_second"), stats.per_second, "1/s");
                report(&format!("predicted_walk.{name}.{pace}.distance.p95"), stats.p95_quanta, "quanta");
                report(&format!("predicted_walk.{name}.{pace}.steps_high_water"), counts.steps_high_water, "steps");
            }
        }
        Err(rejection) => println!("predicted walk {name}: REJECTED, it proves nothing: {rejection:?}"),
    }
}

#[test]
#[ignore = "a measurement, run by name through scripts/world.sh"]
fn route() {
    let runs = [run(&Link::clean()), run(&Link::rtt_100())];
    for run in &runs {
        print(run);
    }
    for run in &runs {
        assert!(run.verdict.is_ok(), "{}: the route proves nothing: {:?}", run.link, run.verdict);
    }
}
