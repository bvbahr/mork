//! The predicted walk's acceptance route (slice/predict-walk, task 3): one player on a made course, walking it
//! through the production path (`CoreApi::walk`, which stamps by the round trip and replays the sent inputs over
//! the world held), once on a clean link and once on the owner's `rtt-100` impairment, from one commit. The
//! evidence is DESIGN's: what each phase of the route came to in replays compared with what was shown and by how
//! far, moving apart from stationary, and the manoeuvres the server's own states show the player made
//! (`predict::evidence`). A run that stood still, whose replays were never compared, or that never met the wall,
//! the ledge, the jump, a turn, the ladder or the release proves nothing and fails. It asserts no speed and no distance
//! (D-XZPKTZAKR3B25SHE): the figures are printed for the evidence and judged by a reader. Run by name through
//! `scripts/world.sh`: `--ignored --exact predicted_walk::route`, measured on the reference machine through
//! `mise run deploy <unit> world --ignored --exact predicted_walk::route`.

use std::collections::HashMap;
use std::ops::Range;

use mork_capi::state::{MorkPlayer, MorkWalkOutcome};
use mork_core::actors::position::MorkPosition;
use mork_core::movement::{Action, ActorState, MorkMovementMode, MoveInput};
use mork_core::predict::MorkPredictionCounts;
use mork_core::predict::evidence::{Manoeuvres, Observer, Pace, Phase, Rejection, Requirements, Totals, judge};
use mork_core::protocol::OFFSET_QUANTUM_METRES;
use mork_core::world::coords::VOXEL_METRES;

use super::*;

/// The owner's `prediction-latency: rtt-100`, as what each sending endpoint adds: 50 ms (100 ms round trip) and 2%
/// loss, each way, with the two ends' seeds recorded.
const ADDED: Duration = Duration::from_millis(50);
const LOSS: f64 = 0.02;
const SEEDS: [u64; 2] = [1, 2];

/// The route's walk: full speed ahead along +z (yaw 0) or +x (a quarter turn), standing, jumping as it runs.
const fn keys(forward: i8, yaw: u16, jump: bool) -> MoveInput {
    MoveInput { forward, strafe: 0, yaw, pitch: 0, jump, descend: false, ..MoveInput::neutral() }
}
const STILL: MoveInput = keys(0, 0, false);
const AHEAD: MoveInput = keys(127, 0, false);
const EAST: MoveInput = keys(127, 16_384, false);
const JUMPING: MoveInput = keys(127, 0, true);
/// The grab the client's hold of F fires once, and the level it then holds while the climb goes on: forward is the
/// way up.
const GRAB: MoveInput = MoveInput { action: Action::Grab, grabbing: true, ..STILL };
const CLIMBING: MoveInput = MoveInput { grabbing: true, ..AHEAD };

/// A leg of the route: keys held for ticks, one input a tick, and whether the player is going somewhere in it (its
/// release to rest included) or standing.
struct Leg {
    name: &'static str,
    pace: Pace,
    keys: &'static [(MoveInput, u32)],
    /// Whether the leg is a climb to the roof, which the server's own states of the player must show it complete.
    climbs: bool,
}

/// The ticks of rest the route ends in and begins with, enough for every input to be told and applied.
const REST_TICKS: u32 = 45;
/// How many times the cycle is walked: enough bases for the distances' tail to rest on more than a handful.
const CYCLES: usize = 3;

const SOUTH: MoveInput = keys(127, 32_768, false);
const WEST: MoveInput = keys(127, 49_152, false);

const STAND: Leg = Leg { name: "stand", pace: Pace::Stationary, climbs: false, keys: &[(STILL, REST_TICKS)] };
const REST: Leg = Leg { name: "rest", pace: Pace::Stationary, climbs: false, keys: &[(STILL, REST_TICKS)] };

/// One cycle of the route, from the player's standing place, facing +z over the course (`Course`): a stop from a
/// run, a jump and its landing, a turn to the east and to the west and back, then on up the ledge, off its far end
/// and into the wall until held at it, the release to rest, the ladder against the wall up to its roof and off its
/// top, and the way back over the ledge to where it began.
const CYCLE: &[Leg] = &[
    Leg { name: "run", pace: Pace::Moving, climbs: false, keys: &[(AHEAD, 18), (STILL, 10)] },
    Leg { name: "jump", pace: Pace::Moving, climbs: false, keys: &[(JUMPING, 3), (AHEAD, 25), (STILL, 12)] },
    Leg {
        name: "turn",
        pace: Pace::Moving,
        climbs: false,
        keys: &[(AHEAD, 6), (EAST, 10), (AHEAD, 6), (WEST, 10), (AHEAD, 6), (STILL, 10)],
    },
    Leg { name: "ledge-and-wall", pace: Pace::Moving, climbs: false, keys: &[(AHEAD, 75), (STILL, 12)] },
    // The ascent is the grab and the hold of it, forward to the roof's level, and the walk off onto the roof; the return
    // is off the roof's edge down to the floor, and back to the ladder's foot at the wall, where the cycle goes on
    // from. They are phases of their own, so that what the ascent's replays came to is not the return's to carry.
    Leg {
        name: "ascent",
        pace: Pace::Moving,
        climbs: true,
        keys: &[(GRAB, 1), (CLIMBING, 70), (EAST, 14), (STILL, 8)],
    },
    Leg {
        name: "return",
        pace: Pace::Moving,
        climbs: false,
        keys: &[(SOUTH, 9), (STILL, 20), (WEST, 14), (AHEAD, 25), (STILL, 12)],
    },
    Leg { name: "back", pace: Pace::Moving, climbs: false, keys: &[(SOUTH, 125), (STILL, 10)] },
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
    squares: 0,
    square_buildings: 0,
    square_doors: 0,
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
/// The ladder against the wall: `RUN` high and four voxels wide about the player's column, wide enough that the drift
/// of a cycle's turns and of the inputs the impaired link delays still finds it where it was grabbed from, with a roof
/// level with its top, east of it, `ROOF_DEEP` voxels deep along the wall.
const RUN: i32 = 6;
const LADDER: Range<i32> = -1..3;
const ROOF: Range<i32> = 3..11;
const ROOF_DEEP: i32 = 2;
/// The player's half width, in metres, which an ascent's end must clear the run's column by to be on the roof.
const BODY_RADIUS_METRES: f32 = 0.35;
/// The compared bases of an ascent, at least, whose authoritative state is rising along the ladder: the replays the
/// climb is measured by, which the walk before it and the roof after it do not make up.
const MIN_CLIMBING_COMPARABLE: u64 = 10;
/// The first bin of `MorkPredictionCounts::distances` that is a correction of more than 64 quanta, which an input taken
/// late is looked for behind.
const LARGE_BIN: usize = 7;

/// Where the course lies in the world: the voxel the player stands in.
struct Course {
    start: [i32; 3],
}

impl Course {
    /// Levels the ground to the course, lays the ledge, a voxel above the ground across the whole width, and the wall,
    /// from below the ground to above the head, across the way ahead of it, with a ladder and a roof against it. All
    /// are server edits, as the world's terrain is nowhere flat for long, and a walk that a slope changes is not the
    /// route the evidence means.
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
        let run: Vec<VoxelPos> =
            LADDER.flat_map(|x| (0..RUN).map(move |up| VoxelPos::new(vx + x, vy + up, vz + WALL - 1))).collect();
        let roof: Vec<VoxelPos> = ROOF
            .flat_map(|x| (1..=ROOF_DEEP).map(move |back| VoxelPos::new(vx + x, vy + RUN - 1, vz + WALL - back)))
            .collect();
        support::fill(server, &ledge, support::lamp());
        support::fill(server, &wall, support::lamp());
        support::fill(server, &roof, support::lamp());
        support::fill(server, &run, support::ladder());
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

    /// The centre of the roof's first voxel against the run, which a climb's walk off must end clear of the run's column
    /// beyond.
    fn roof_edge(&self) -> MorkPosition {
        let [vx, vy, vz] = self.start;
        MorkPosition::of_voxel_centre([vx + ROOF.start, vy, vz])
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
        ..ActorState::default()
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
    /// The ladder action an attempt was spent on without sending it, which the next frame offers again, as the
    /// client's firing queue does, so that a skipped grab is not a grab never pressed.
    owed: Action,
    /// The server's last word of the player, and its words since the leg began.
    latest: Option<ActorState>,
    previous: Option<ActorState>,
    leg_states: Vec<ActorState>,
    /// The link's name and the roof's first voxel, which an ascent ends past.
    link: &'static str,
    roof: MorkPosition,
    /// The tick each input not yet acknowledged was stamped for.
    stamps: HashMap<u32, u64>,
    /// For each input the server's acknowledgement names that it took after the tick it was stamped for, that stamp
    /// and the tick it took it at; and for each input an acknowledgement passed over, which says nothing of when that
    /// was taken, its stamp and the tick of the acknowledgement it was passed over by.
    late: Vec<[u64; 2]>,
    passed_over: Vec<[u64; 2]>,
    /// What the predictor's counts and the clock were at the last tick's one read of the core, the base the last
    /// compared replay began at, and what the leg's replays came to by the authoritative state they began at.
    last_counts: MorkPredictionCounts,
    clock: u64,
    last_base: u64,
    climbing_comparable: u64,
    large: Vec<Large>,
}

/// A correction of more than 64 quanta, with what the server's word it replayed from and the pose it left were.
struct Large {
    /// The bin of the correction's size in `MorkPredictionCounts::distances`, a power of two of quanta.
    bin: usize,
    /// The base it was replayed from, where the pump it was compared in compared that one base and no other; none
    /// where it compared several, and which of them this was is not known.
    base: Option<u64>,
    /// The base the replay before it began at.
    since: u64,
    mode: MorkMovementMode,
    told: MorkPosition,
    shown: MorkPosition,
}

impl<'a> Drive<'a> {
    fn new(client: &'a mut ScriptedClient, server: &'a Server, link: &'static str, roof: MorkPosition) -> Self {
        let clock = client.view().clock_tick;
        Self {
            client,
            server,
            sent: HashMap::new(),
            observer: Observer::new(),
            observed: 0,
            inputs: 0,
            skipped: 0,
            pending_most: 0,
            owed: Action::None,
            latest: None,
            previous: None,
            leg_states: Vec::new(),
            link,
            roof,
            stamps: HashMap::new(),
            late: Vec::new(),
            passed_over: Vec::new(),
            clock,
            last_counts: MorkPredictionCounts::default(),
            last_base: 0,
            climbing_comparable: 0,
            large: Vec::new(),
        }
    }

    /// One tick of the route: waits for the clock to move, offers the keys, and reads the server's word of the player
    /// if a new one came.
    fn tick(&mut self, mut input: MoveInput) {
        if input.action == Action::None {
            input.action = self.owed;
        }
        let heard = self.client.view().clock_tick;
        self.client.pump_until("the next tick", |view| view.clock_tick > heard);
        let walked = self.client.play(input);
        match walked.outcome {
            MorkWalkOutcome::Sent => {
                self.sent.insert(walked.seq, input);
                self.stamps.insert(walked.seq, walked.tick);
                self.inputs += 1;
                self.owed = Action::None;
            }
            MorkWalkOutcome::Skipped | MorkWalkOutcome::Full => {
                self.skipped += 1;
                self.owed = input.action;
            }
        }
        // The one read of the core this tick: what is observed, compared and attributed below is of its one state.
        let view = self.client.view();
        let (player, counts, clock) = (view.player, view.prediction.counts, view.clock_tick);
        self.pending_most = self.pending_most.max(view.prediction.pending);
        self.clock = clock;
        let fresh = player.tick > self.observed;
        if fresh {
            self.observed = player.tick;
            let keys = self.sent.get(&player.applied_seq).copied().unwrap_or_default();
            let state = told(&player);
            self.observer.observe(state, keys);
            self.previous = self.latest;
            self.latest = Some(state);
            self.leg_states.push(state);
            self.acknowledge(&player);
        }
        self.attribute(&player, &counts, fresh);
    }

    /// Takes the inputs the server's word of the player acknowledges off the ones awaited: the one it names was taken
    /// late if it was taken at a later tick than it was stamped for, which the word says; those before it that no
    /// word named were taken at some tick between, and are kept apart as unknown.
    fn acknowledge(&mut self, player: &MorkPlayer) {
        let (late, passed_over) = (&mut self.late, &mut self.passed_over);
        self.stamps.retain(|&seq, &mut stamp| {
            if seq > player.applied_seq {
                return true;
            }
            if seq < player.applied_seq {
                passed_over.push([stamp, player.applied_tick]);
            } else if player.applied_tick > stamp {
                late.push([stamp, player.applied_tick]);
            }
            false
        });
    }

    /// Reads what this tick's compared replays came to: those that began at a state of the server's rising along the
    /// ladder are the climb's own, and each correction of more than 64 quanta is kept to be looked for behind an input
    /// the server took late.
    fn attribute(&mut self, player: &MorkPlayer, counts: &MorkPredictionCounts, fresh: bool) {
        let last = std::mem::replace(&mut self.last_counts, *counts);
        let compared = counts.comparable.saturating_sub(last.comparable);
        if compared == 0 {
            return;
        }
        // The counts are the core's own, over every pump since the last read: a base is the one this read shows only
        // where exactly one base was taken up in all of them and it was compared, as a base the predictor took up
        // and did not compare would be, or an earlier one, a replay of the wrong word.
        let rebased = |counts: &MorkPredictionCounts| counts.eligible + counts.seeds;
        let known = compared == 1 && fresh && rebased(counts) - rebased(&last) == 1;
        let rising = |state: &ActorState, before: &ActorState| {
            state.mode == MorkMovementMode::Climb && before.position.to(&state.position)[1] > 0.0
        };
        if let (true, Some(state), Some(before)) = (known, &self.latest, &self.previous)
            && rising(state, before)
        {
            self.climbing_comparable += 1;
        }
        for bin in LARGE_BIN..counts.distances.len() {
            for _ in 0..counts.distances[bin].saturating_sub(last.distances[bin]) {
                self.large.push(Large {
                    bin,
                    base: known.then_some(player.tick),
                    since: self.last_base,
                    mode: player.mode,
                    told: player.told_position,
                    shown: player.position,
                });
            }
        }
        self.last_base = player.tick;
    }

    fn counts(&mut self) -> MorkPredictionCounts {
        self.client.view().prediction.counts
    }

    /// Fails the run unless the server's words of the player in the leg just played show a climb: a rise along the
    /// ladder in the climbing mode, the compared replays that began at such a rise, and then the player walking,
    /// grounded, at the roof's level and clear of the run's column, which the ladder's top, where a body also walks
    /// at that level, is not. A climb that missed its grab or fell short, or whose replays all came after it, proves
    /// nothing of the prediction over one, whatever the leg's counts came to.
    fn assert_climbed(&self, name: &str, start: ActorState) {
        let roof = f32::from(u8::try_from(RUN).expect("a short run")) * VOXEL_METRES;
        let states = &self.leg_states;
        let risen: f32 = states
            .windows(2)
            .filter(|pair| pair[0].mode == MorkMovementMode::Climb && pair[1].mode == MorkMovementMode::Climb)
            .map(|pair| pair[0].position.to(&pair[1].position)[1].max(0.0))
            .sum();
        let last = states.last().expect("the leg was heard");
        let height = start.position.to(&last.position)[1];
        let past = self.roof.to(&last.position)[0] + VOXEL_METRES / 2.0;
        assert!(
            risen > roof - 1.0
                && last.mode == MorkMovementMode::Walk
                && last.grounded
                && (height - roof).abs() < 0.1
                && past >= BODY_RADIUS_METRES,
            "the {name} leg climbed {risen} m to a roof {roof} m up, and ended {height} m up and {past} m past the \
             roof's edge, {:?}, grounded {}",
            last.mode,
            last.grounded
        );
        assert!(
            self.climbing_comparable >= MIN_CLIMBING_COMPARABLE,
            "the {name} leg compared {} replays that began on the climb, of {MIN_CLIMBING_COMPARABLE} at least",
            self.climbing_comparable
        );
    }

    /// Says what the leg's large corrections came to beside the late inputs, and prints each that has no input behind
    /// it, with the states it replayed from and left. An input is behind a correction when it was stamped for a tick
    /// up to the replay's base and taken after the replay before it, which is the server's word lacking an input the
    /// replay, which has every input at its stamp, has had, or having it since. One the server's acknowledgements
    /// name was taken late or not as they say; one they passed over has no known tick, and a correction that only
    /// such an input is behind is counted apart, as is one compared with others in a pump, whose base is not known.
    /// It does not fail the run on an unexplained one: whether a correction has such an input behind it rests on the
    /// link's timing and on which of the server's words arrived, so a count that is not zero is a figure for a reader
    /// to judge, as the sizes are.
    fn account_for_large(&self, name: &str) {
        let behind = |inputs: &[[u64; 2]], base: u64, large: &Large| {
            inputs.iter().any(|&[stamp, taken]| stamp <= base && taken > large.since)
        };
        let (mut explained, mut unknown, mut unlocated) = (0, 0, 0);
        let mut unexplained = Vec::new();
        for large in &self.large {
            match large.base {
                None => unlocated += 1,
                Some(base) if behind(&self.late, base, large) => explained += 1,
                Some(base) if behind(&self.passed_over, base, large) => unknown += 1,
                Some(_) => unexplained.push(large),
            }
        }
        println!(
            "predicted walk {}: {name}: {} compared replays began on the climb; {} corrections over 64 quanta: {explained} \
             with a late input behind them, {} with none, {unknown} with only inputs an acknowledgement passed over, \
             {unlocated} of a pump that compared several bases",
            self.link,
            self.climbing_comparable,
            self.large.len(),
            unexplained.len()
        );
        for large in unexplained {
            println!(
                "predicted walk {}: {name}: unexplained at base {:?} (after the base {}), of up to {} quanta: {:?}, server \
                 at {:?}, shown at {:?}",
                self.link,
                large.base,
                large.since,
                1_u32 << large.bin,
                large.mode,
                large.told,
                large.shown
            );
        }
    }

    /// Plays a leg and says what it came to, and how many of its inputs the server took late, which it folds into the
    /// next it applies: the cause of a correction that the replay, which has each input applied at its stamp, cannot
    /// know. Clears the predictor's counts at the leg's start so each leg's `distance_max` and `steps_high_water`
    /// belong to that leg alone.
    fn leg(&mut self, leg: &Leg) -> (Phase, u64) {
        self.observer.take_path();
        self.client.clear_prediction_counts();
        self.leg_states.clear();
        self.large.clear();
        self.climbing_comparable = 0;
        self.last_counts = MorkPredictionCounts::default();
        let start = self.latest;
        let late_before = self.server.stats().inputs_late;
        let from = self.clock;
        for &(input, ticks) in leg.keys {
            for _ in 0..ticks {
                self.tick(input);
            }
        }
        let (counts, to) = (self.last_counts, self.clock);
        let late = self.server.stats().inputs_late - late_before;
        if leg.climbs {
            self.assert_climbed(leg.name, start.expect("the player was heard before the leg"));
        }
        if leg.pace == Pace::Moving {
            self.account_for_large(leg.name);
        }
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

    let mut drive = Drive::new(&mut client, &server, link.name, course.roof_edge());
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
