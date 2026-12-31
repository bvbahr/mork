//! A replay of the stance: the server's word of it goes through the encoder and the decoder, late, twice and not at
//! all, and past a stall and a placement, and the client's own count agrees with the server's on every tick.

use super::faceted_tests::FacetScene;
use super::tests::Scene;
use super::*;
use crate::actors::position::MorkPosition;
use crate::build::{self, Denied, Look, judge_strike_plant, plan_faceted, reaches};
use crate::content::{MorkLying, MorkProne};
use crate::movement::facets::{Cells, Limit, step_actor};
use crate::movement::{Action, MorkMovementMode};
use crate::protocol::{ActorWire, ActorsHeader, ExactBody, Message, actors_in};
use crate::world::block::AIR;
use crate::world::coords::{ColumnPos, VOXEL_METRES};
use crate::world::plants::PlantId;

const HZ: u32 = 30;
const DT: f32 = 1.0 / 30.0;
const STALE: u32 = 8;
const START: u64 = 100;
/// The ticks an input is stamped ahead, and a frame takes to arrive.
const LEAD: u64 = 3;
const DELAY: u64 = 4;
/// 0.18 degrees in the pitch's units, the most the short pitch of a change rounds by.
const PITCH_TOLERANCE: u16 = 33;

fn crawler() -> MorkHabitus {
    let prone = MorkProne { able: 1, speed: 0.8, acceleration: 10.0, down_s: 0.5, up_s: 1.0 };
    let player = crate::content::tests_support::test_habitus();
    // A reach that ends inside a voxel of the floor for the lying eye and short of it for the standing one.
    MorkHabitus { lying: MorkLying { able: 1, eye_height: 0.29 }, prone, reach: 4.25, ..player }
}

/// The wishes of a script, at the tick they are stamped for: down, back up half way, down again, a crawl, up.
fn wish_at(tick: u64) -> Action {
    match tick - START {
        6 | 35 => Action::LieDown,
        13 | 60 => Action::GetUp,
        _ => Action::None,
    }
}

fn input_at(tick: u64) -> MoveInput {
    let after = u16::try_from(tick - START).expect("a short script");
    // A pitch that moves by less than a step of the short one, so that rounding would show.
    let pitch = -3001 - i16::try_from(after * 7).expect("a short script");
    MoveInput { forward: 127, pitch, action: wish_at(tick), ..MoveInput::neutral() }
}

#[derive(Clone, Copy, Default)]
struct Trouble {
    /// Every frame whose tick this divides is lost.
    lose_every: u64,
    /// Every frame whose tick this divides arrives twice, and one of them late.
    repeat_every: u64,
    /// The server takes no step on this tick.
    stall_at: Option<u64>,
    /// The server puts the player elsewhere, standing, before this tick's step.
    place_at: Option<u64>,
    /// What befalls the input stamped this many ticks after `START`.
    input: Option<(u64, Fate)>,
}

/// The inputs travel an ordered stream, so one that is late holds up every one behind it, and the server takes none
/// it has seen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    Lost,
    /// Arrives this many ticks after it was sent: in time up to `LEAD`.
    Late(u64),
    Twice,
}

enum Ground {
    Blocks(Box<Scene>),
    Facets(Box<FacetScene>, Box<Cells>),
}

impl Ground {
    fn step(&mut self, habitus: &MorkHabitus, state: &ActorState, input: MoveInput) -> ActorState {
        match self {
            Self::Blocks(scene) => step(habitus, DT, state, input, scene.as_ref()),
            Self::Facets(scene, cells) => {
                let reach = facets::Reach::of(habitus, HZ, Limit::FIFTY_DEGREES);
                step_actor(cells, &reach, state, input, scene.as_ref()).state
            }
        }
    }

    fn rebase(&self, predictor: &mut Predictor, base: &Base, to: u64, rules: &Rules<'_>) -> Shown {
        match self {
            Self::Blocks(scene) => predictor.rebase(base, to, rules, scene.as_ref()),
            Self::Facets(scene, _) => predictor.rebase(base, to, rules, scene.as_ref()),
        }
    }

    fn extend(&self, predictor: &mut Predictor, to: u64, rules: &Rules<'_>) -> Option<Shown> {
        match self {
            Self::Blocks(scene) => predictor.extend(to, rules, scene.as_ref()),
            Self::Facets(scene, _) => predictor.extend(to, rules, scene.as_ref()),
        }
    }
}

/// Both grounds, level on blocks and rising by `slope` voxels a voxel towards +x on facets.
fn grounds(slope: f64) -> [(&'static str, Ground, ActorState); 2] {
    let habitus = crawler();
    let at = MorkPosition { chunk: [0, 0, 0], offset: [6.0, 4.0, 2.0] };
    let on_blocks = ActorState { position: at, grounded: true, ..ActorState::default() };
    let facets = FacetScene::from_height([-1, 0, -1], [1, 1, 2], |x, _| 8.0 + slope * (x - 12.0));
    let on_facets = facets.stand_at(&habitus, [6.0, 6.0, 2.0]);
    [
        ("blocks", Ground::Blocks(Box::new(Scene::new())), on_blocks),
        ("facets", Ground::Facets(Box::new(facets), Box::new(Cells::new(Limit::FIFTY_DEGREES))), on_facets),
    ]
}

/// The player's own actor as a frame tells it, decoded, and the base a client makes of it.
fn told(header: ActorsHeader, state: ActorState) -> Vec<u8> {
    let wire = ActorWire { id: 1, incarnation: 1, kind: 0, state, last_deed: None, chasing: false, wielded: 0 };
    Message::Actors { header, actors: vec![wire], departures: Vec::new() }.encode()
}

fn base_of(bytes: &[u8]) -> (ActorsHeader, Base) {
    let (header, records) = actors_in(bytes).expect("a frame of one actor");
    let told = records.actors().next().expect("the player").state;
    let exact = ActorState {
        position: MorkPosition { offset: header.exact.offset, ..told.position },
        velocity: header.exact.velocity,
        grab_pending: header.grab_pending,
        ..told
    };
    let held = Held::from_wire(header.held, told.yaw, told.pitch, STALE);
    let base = Base {
        tick: header.tick,
        state: exact,
        held,
        applied_seq: header.applied_seq,
        refused_seq: header.refused_seq,
        stalled_seq: header.stalled_seq,
    };
    (header, base)
}

fn agrees(server: &ActorState, client: &ActorState) -> bool {
    (server.mode, server.changing, server.position) == (client.mode, client.changing, client.position)
        && server.pitch.abs_diff(client.pitch) <= PITCH_TOLERANCE
}

/// What a run shows: the ticks compared, the modes passed through and the client's counts.
struct Ran {
    compared: u64,
    modes: Vec<MorkMovementMode>,
    counts: MorkPredictionCounts,
    /// The ticks on which the client's pose was not the server's, all of them among the unsettled.
    off: Vec<u64>,
    /// The tick the first replay from a word of a stall was for.
    after_stall: Option<u64>,
}

/// The server of a run: what is on the way to it, what it has of the player and what it tells.
#[derive(Default)]
struct Served {
    state: ActorState,
    held: Held,
    applied: u32,
    stalled: u32,
    placement: u32,
    /// Inputs on the stream, each with the tick it arrives and the placement it was made for.
    wire: Vec<(u64, u32, Sent)>,
    last_arrival: u64,
    newest: u32,
    queue: Vec<(u32, Sent)>,
}

impl Served {
    /// Puts `sent`, made at `tick` for the placement `made_for`, on the stream.
    fn send(&mut self, tick: u64, made_for: u32, sent: Sent, fate: Option<Fate>) {
        let delay = if let Some(Fate::Late(delay)) = fate { delay } else { 0 };
        self.last_arrival = self.last_arrival.max(tick + delay);
        let copies = match fate {
            Some(Fate::Lost) => 0,
            Some(Fate::Twice) => 2,
            _ => 1,
        };
        for _ in 0..copies {
            self.wire.push((self.last_arrival, made_for, sent));
        }
    }

    /// One tick of the server, which applies the inputs as its pilot does, and the frame that tells of it.
    fn tick(&mut self, tick: u64, trouble: &Trouble, ground: &mut Ground, start: &ActorState) -> Vec<u8> {
        let (arrived, waiting) = std::mem::take(&mut self.wire).into_iter().partition(|(at, ..)| *at <= tick);
        self.wire = waiting;
        let arrived: Vec<_> = arrived;
        for (_, made_for, sent) in arrived {
            if sent.seq > self.newest {
                self.newest = sent.seq;
                self.queue.push((made_for, sent));
            }
        }
        if trouble.place_at == Some(tick) {
            self.placement += 1;
            self.state =
                ActorState { position: start.position, velocity: [0.0; 3], grounded: true, ..ActorState::default() };
            (self.held, self.applied, self.stalled) = (Held::default(), 0, 0);
        }
        // An input made for an earlier placement is not applied to this one.
        let placement = self.placement;
        self.queue.retain(|(made_for, _)| *made_for == placement);
        let due = applied_at(self.queue.iter().map(|(_, sent)| (sent.stamp, sent.keeps_place())), tick);
        if trouble.stall_at == Some(tick) {
            // The tick takes no step, and what is due loses its action.
            for (_, sent) in self.queue.iter_mut().filter(|(_, sent)| sent.stamp <= tick) {
                sent.input.action = Action::None;
                self.stalled = sent.seq;
            }
        } else {
            let intent = if due > 0 {
                let last = self.queue[due - 1].1;
                self.queue.drain(..due);
                self.applied = last.seq;
                self.held.apply(last.input)
            } else {
                self.held.go_quiet(STALE);
                self.held.intent()
            };
            self.state = ground.step(&crawler(), &self.state, intent);
        }
        let header = ActorsHeader {
            tick,
            exact: ExactBody::of(&self.state),
            placement,
            applied_seq: self.applied,
            stalled_seq: self.stalled,
            held: self.held.to_wire(STALE),
            grab_pending: self.state.grab_pending,
            ..ActorsHeader::default()
        };
        told(header, self.state)
    }
}

/// A server and a client in step, both walking the script. Every tick the server steps, the client's pose for that
/// tick is held against its own. `unsettled` are the ticks on which what befell the run leaves the client with no way
/// to know yet.
fn run(label: &str, ground: &mut Ground, start: ActorState, trouble: Trouble, unsettled: std::ops::Range<u64>) -> Ran {
    let habitus = crawler();
    let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
    let mut predictor = Predictor::new();
    let seed =
        Base { tick: START, state: start, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    ground.rebase(&mut predictor, &seed, START, &rules);
    let mut served = Served { state: start, ..Served::default() };
    let mut frames = Vec::<(u64, Vec<u8>)>::new();
    let mut predicted = std::collections::BTreeMap::new();
    let (mut heard_tick, mut heard_placement) = (START, 0);
    let mut ran = Ran {
        compared: 0,
        modes: Vec::new(),
        counts: MorkPredictionCounts::default(),
        off: Vec::new(),
        after_stall: None,
    };
    for (seq, tick) in (1..).zip(START + 1..START + 110) {
        let stamp = tick + LEAD;
        let sent = Sent { seq, stamp, input: input_at(stamp), build: None };
        predictor.record(sent);
        let fate = trouble.input.filter(|&(at, _)| START + at == stamp).map(|(_, fate)| fate);
        served.send(tick, heard_placement, sent, fate);
        if let Some(Shown::Predicted(pose)) = ground.extend(&mut predictor, stamp, &rules) {
            predicted.insert(stamp, pose);
        }

        let bytes = served.tick(tick, &trouble, ground, &start);
        ran.modes.push(served.state.mode);
        if let Some(client) = predicted.get(&tick) {
            if !agrees(&served.state, client) {
                assert!(unsettled.contains(&tick), "{label}: tick {tick}: {:?}, shown {client:?}", served.state);
                ran.off.push(tick);
            }
            ran.compared += 1;
        }

        let every = |n: u64| n != 0 && tick % n == 0;
        if !every(trouble.lose_every) {
            frames.push((tick + DELAY, bytes.clone()));
        }
        if every(trouble.repeat_every) {
            frames.push((tick + DELAY, bytes.clone()));
            frames.push((tick + DELAY + 2, bytes));
        }
        let (arrived, waiting) = frames.into_iter().partition::<Vec<_>, _>(|(at, _)| *at <= tick);
        frames = waiting;
        for (_, bytes) in arrived {
            let (header, base) = base_of(&bytes);
            // A client takes no frame older than what it heard.
            if header.tick < heard_tick {
                continue;
            }
            heard_tick = header.tick;
            if header.placement != heard_placement {
                heard_placement = header.placement;
                predictor.reset();
                predicted.clear();
            }
            if header.stalled_seq != 0 {
                ran.after_stall.get_or_insert(stamp);
            }
            if let Shown::Predicted(pose) = ground.rebase(&mut predictor, &base, stamp, &rules) {
                predicted.insert(stamp, pose);
            }
        }
    }
    ran.counts = *predictor.counts();
    ran
}

fn passed_through(ran: &Ran) {
    use MorkMovementMode::{GettingUp, LyingDown, Prone, Walk};
    let mut modes = ran.modes.clone();
    modes.dedup();
    assert_eq!(modes, [Walk, LyingDown, GettingUp, Walk, LyingDown, Prone, GettingUp, Walk]);
}

#[test]
fn a_replay_of_the_stance_agrees_with_the_server_through_late_lost_and_repeated_frames() {
    for (label, mut ground, start) in grounds(0.1) {
        let trouble = Trouble { lose_every: 5, repeat_every: 7, ..Trouble::default() };
        let ran = run(label, &mut ground, start, trouble, 0..0);
        passed_through(&ran);
        assert!(ran.compared > 90, "{label}: {} ticks compared", ran.compared);
        assert!(ran.counts.comparable > 50, "{label}: {:?}", ran.counts);
        assert_eq!((ran.counts.corrections, ran.counts.state_corrections), (0, 0), "{label}: {:?}", ran.counts);
    }
}

#[test]
fn a_replay_drops_the_wish_a_stall_took_and_counts_on_from_the_server_after_a_placement() {
    // The stall takes the first lying down, so that the player walks on until the second. The client hears of it with
    // the word of that tick, and its replay from that word is right.
    let stall = START + 6;
    let unheard = stall..stall + DELAY + LEAD;
    for (label, mut ground, start) in grounds(0.1) {
        let trouble = Trouble { stall_at: Some(stall), ..Trouble::default() };
        let ran = run(label, &mut ground, start, trouble, unheard.clone());
        assert_eq!(ran.off, unheard.clone().collect::<Vec<_>>(), "{label}");
        assert_eq!(ran.after_stall, Some(unheard.end), "{label}: the first replay from the stalled word");
        assert!(ran.compared > 100, "{label}: {} ticks compared", ran.compared);
        let counts = ran.counts;
        assert_eq!((counts.corrections, counts.state_corrections, counts.stalls), (1, 0, 0), "{label}: {counts:?}");
    }
    // A placement in the middle of the crawl stands the player up. Until the client hears of it, it crawls on; then it
    // starts over, which is no correction.
    let place = START + 55;
    let unheard = place..place + DELAY + 1;
    for (label, mut ground, start) in grounds(0.1) {
        let trouble = Trouble { place_at: Some(place), ..Trouble::default() };
        let ran = run(label, &mut ground, start, trouble, unheard.clone());
        assert_eq!(ran.modes[usize::try_from(place - START).expect("short") - 1], MorkMovementMode::Walk);
        assert_eq!(ran.off, unheard.clone().collect::<Vec<_>>(), "{label}");
        assert!(ran.compared > 100, "{label}: {} ticks compared", ran.compared);
        let counts = ran.counts;
        assert_eq!((counts.corrections, counts.state_corrections, counts.resets), (0, 0, 1), "{label}: {counts:?}");
    }
}

#[test]
fn the_two_actions_late_lost_and_repeated_are_put_right_by_the_next_words() {
    // The inputs that lie down and get up, by the tick each is stamped for.
    for (at, action) in [(6, Action::LieDown), (13, Action::GetUp), (35, Action::LieDown), (60, Action::GetUp)] {
        assert_eq!(wish_at(START + at), action);
        for fate in [Fate::Twice, Fate::Late(LEAD), Fate::Late(LEAD + 2), Fate::Lost] {
            for (label, mut ground, start) in grounds(0.1) {
                let what = format!("{label}: {action:?} at {at}, {fate:?}");
                // One that comes in time, or twice, is nothing. One that does not is wrong on the client from its tick
                // until the word of the next is in. A lying down shows in the position; a getting up, which changes
                // the mode and nothing else at first, in the state.
                let missed = !matches!(fate, Fate::Twice | Fate::Late(LEAD));
                let unheard = START + at..START + at + if missed { 1 + DELAY + LEAD } else { 0 };
                let trouble = Trouble { input: Some((at, fate)), ..Trouble::default() };
                let ran = run(&what, &mut ground, start, trouble, unheard.clone());
                assert_eq!(ran.off, unheard.collect::<Vec<_>>(), "{what}");
                let expected = match (missed, action) {
                    (false, _) => (0, 0),
                    (true, Action::LieDown) => (2, 0),
                    (true, _) => (0, 2),
                };
                let counts = ran.counts;
                assert_eq!((counts.corrections, counts.state_corrections), expected, "{what}: {counts:?}");
            }
        }
    }
}

fn lying_at(start: ActorState, mode: MorkMovementMode) -> ActorState {
    let changing = if mode.changes() { 5 } else { 0 };
    ActorState { mode, changing, ..start }
}

impl Ground {
    fn table(&self) -> &MorkBlockTable {
        match self {
            Self::Blocks(scene) => scene.table(),
            Self::Facets(scene, _) => scene.table(),
        }
    }

    fn voxel(&self, at: VoxelPos) -> Option<Voxel> {
        match self {
            Self::Blocks(scene) => scene.voxel(at),
            Self::Facets(scene, _) => scene.voxel(at),
        }
    }

    /// What the server says of `build` by the one who stands, lies or changes as `actor` does.
    fn server_judges(&self, habitus: &MorkHabitus, build: Build, actor: &ActorState) -> Result<(), Denied> {
        let one = std::iter::once((habitus, actor));
        match self {
            Self::Blocks(scene) => {
                let read = |at| scene.voxel(at).map(Voxel::block);
                build::judge(habitus, scene.table(), build, actor, read, one).map(drop)
            }
            Self::Facets(scene, _) => {
                let read = |at| scene.voxel(at);
                if let Build::StrikePlant { plant, look } = build {
                    let table = scene.table();
                    return judge_strike_plant(habitus, table, plant, look, actor, scene.as_ref(), read).map(drop);
                }
                plan_faceted(habitus, scene.table(), build, actor, scene.as_ref(), read, one).map(drop)
            }
        }
    }

    /// The voxel `look` meets from where `actor` stands.
    fn hit(&mut self, habitus: &MorkHabitus, look: Look, actor: &ActorState) -> VoxelPos {
        let unheard = predicting(self, *actor, None);
        self.aim(&unheard, habitus, look, actor).expect("the floor below")
    }

    fn aim(&self, predictor: &Predictor, habitus: &MorkHabitus, look: Look, server: &ActorState) -> Option<VoxelPos> {
        match self {
            Self::Blocks(scene) => predictor.aim(habitus, look, server, scene.as_ref()),
            Self::Facets(scene, _) => predictor.aim(habitus, look, server, scene.as_ref()),
        }
        .map(|aim| aim.hit)
    }
}

/// A floor voxel ahead of `actor` that the eyes of one lying reach and those of one standing don't, and the look at
/// the near edge of its top from the lying eye.
fn far_floor(habitus: &MorkHabitus, ground: &Ground, actor: &ActorState) -> (VoxelPos, Look) {
    let lying = lying_at(*actor, MorkMovementMode::Prone);
    let feet = MorkPosition::default().to(&actor.position);
    #[allow(clippy::cast_possible_truncation)] // a few voxels from the origin
    let [x, y, z] = [feet[0], feet[1] - 0.1, feet[2]].map(|metres| (metres / VOXEL_METRES).floor() as i32);
    let at = (1..40)
        .map(|ahead| VoxelPos::new(x + ahead, y, z))
        .find(|&at| reaches(habitus, &lying, at) && !reaches(habitus, actor, at))
        .expect("the lying eye reaches further along the floor");
    assert!(ground.voxel(at).is_some_and(|voxel| voxel.block() != AIR), "the floor");
    #[allow(clippy::cast_precision_loss)] // a few voxels
    let near =
        [at.x as f32 * VOXEL_METRES + 0.05, (at.y + 1) as f32 * VOXEL_METRES, (at.z as f32 + 0.5) * VOXEL_METRES];
    let eye = [feet[0], feet[1] + 0.29, feet[2]];
    let look = Look::along([near[0] - eye[0], near[1] - eye[1], near[2] - eye[2]]).expect("a direction");
    (at, look)
}

/// A predictor that has heard `state` of the player and then sent `build` for the next tick.
fn predicting(ground: &mut Ground, state: ActorState, build: Option<Build>) -> Predictor {
    let habitus = crawler();
    let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
    let mut predictor = Predictor::new();
    predictor.begin_world(16, ground.table());
    let base = Base { tick: START, state, held: Held::default(), applied_seq: 0, refused_seq: 0, stalled_seq: 0 };
    ground.rebase(&mut predictor, &base, START, &rules);
    if build.is_some() {
        predictor.record(Sent { seq: 1, stamp: START + 1, input: MoveInput::neutral(), build });
        ground.extend(&mut predictor, START + 1, &rules);
    }
    predictor
}

#[test]
fn lying_the_aim_starts_from_the_lying_eye_shown_or_told() {
    for (label, mut ground, start) in grounds(0.0) {
        let habitus = crawler();
        let (at, look) = far_floor(&habitus, &ground, &start);
        let prone = lying_at(start, MorkMovementMode::Prone);
        let shown = predicting(&mut ground, prone, None);
        assert_eq!(ground.aim(&shown, &habitus, look, &start), Some(at), "{label}: from what is shown");
        let mut fenced = predicting(&mut ground, start, None);
        assert_ne!(ground.aim(&fenced, &habitus, look, &prone), Some(at), "{label}: standing, it is out of reach");
        fenced.fence = 1;
        assert_eq!(ground.aim(&fenced, &habitus, look, &prone), Some(at), "{label}: from the server's word");
    }
}

#[test]
fn one_lying_builds_and_in_a_change_or_striking_it_is_denied_by_the_server_and_the_prediction_alike() {
    use MorkMovementMode::{GettingUp, LyingDown, Prone};
    for (label, mut ground, start) in grounds(0.0) {
        let habitus = crawler();
        let (floor, look) = far_floor(&habitus, &ground, &start);
        let on_it = VoxelPos::new(floor.x, floor.y + 1, floor.z);
        let block = ground.voxel(floor).expect("the floor").block();
        let strike = Build::StrikePlant { plant: PlantId { column: ColumnPos::new(0, 0), cell: 0 }, look };
        let builds = [Build::Break { at: floor, look }, Build::Place { at: on_it, block, look }];
        for mode in [LyingDown, Prone, GettingUp] {
            let actor = lying_at(start, mode);
            for build in builds.into_iter().chain([strike]) {
                let what = format!("{label}: {mode:?}: {build:?}");
                let allowed = mode == Prone && build != strike;
                let server = ground.server_judges(&habitus, build, &actor);
                assert_eq!(server, if allowed { Ok(()) } else { Err(Denied::Stance) }, "{what}");
                // The prediction judges no strike at a plant: the server alone does.
                if build == strike {
                    continue;
                }
                let predictor = predicting(&mut ground, actor, Some(build));
                let counts = predictor.build_counts();
                let denied = counts.judged_denied[Denied::Stance.index()];
                assert_eq!((counts.judged_landed, denied), (u64::from(allowed), u64::from(!allowed)), "{what}");
            }
        }
    }
}

impl Ground {
    /// Sets what the client is told of the others: a bystander, and whether the told set is whole.
    fn crowd(&mut self, bystander: Option<(MorkHabitus, ActorState)>, incomplete: bool) {
        match self {
            Self::Blocks(scene) => (scene.bystander, scene.incomplete) = (bystander, incomplete),
            Self::Facets(scene, _) => (scene.bystander, scene.incomplete) = (bystander, incomplete),
        }
    }
}

/// A placing that might be another's to refuse is a guess, but not one refused for the stance of who places.
#[test]
fn a_build_in_a_change_is_denied_for_certain_whatever_the_client_cannot_see_of_others() {
    use MorkMovementMode::{GettingUp, LyingDown};
    for (label, mut ground, start) in grounds(0.0) {
        let habitus = crawler();
        let (floor, look) = far_floor(&habitus, &ground, &start);
        let on_it = VoxelPos::new(floor.x, floor.y + 1, floor.z);
        let block = ground.voxel(floor).expect("the floor").block();
        let place = Build::Place { at: on_it, block, look };
        let position = MorkPosition::of_voxel_centre([on_it.x, on_it.y, on_it.z]);
        let near = (habitus, ActorState { position, ..start });
        for (who, bystander, incomplete) in [("a bystander", Some(near), false), ("a full frame", None, true)] {
            ground.crowd(bystander, incomplete);
            let standing = predicting(&mut ground, start, Some(place));
            let counts = standing.build_counts();
            assert_eq!((counts.judged_landed, counts.judged_denied), (0, [0; 9]), "{label}: {who}: a guess");
            for mode in [LyingDown, GettingUp] {
                for build in [place, Build::Break { at: floor, look }] {
                    let predictor = predicting(&mut ground, lying_at(start, mode), Some(build));
                    let denied = predictor.build_counts().judged_denied[Denied::Stance.index()];
                    assert_eq!(denied, 1, "{label}: {who}: {mode:?}: {build:?}");
                }
            }
        }
        // A placing guessed to land is taken back once the server's word has its player in a change.
        ground.crowd(None, false);
        let aim = Look::along([1.0, -1.0, 0.0]).expect("a direction");
        let under = ground.hit(&habitus, aim, &start);
        let dug = Build::Break { at: under, look: aim };
        let mut predictor = predicting(&mut ground, start, Some(dug));
        assert_eq!(predictor.build_counts().judged_landed, 1, "{label}: standing, it digs");
        assert!(predictor.builds().iter().any(super::builds::Entry::writes), "{label}");
        ground.crowd(Some(near), true);
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let base = Base {
            tick: START,
            state: lying_at(start, GettingUp),
            held: Held::default(),
            applied_seq: 0,
            refused_seq: 0,
            stalled_seq: 0,
        };
        ground.rebase(&mut predictor, &base, START + 1, &rules);
        assert!(!predictor.builds().iter().any(super::builds::Entry::writes), "{label}: and it writes no more");
        ground.crowd(None, false);
    }
}

/// A change that ends on a tick with no input leaves the client the short pitch its base told, and the server its
/// exact one: the next word, which tells the exact one, is no correction. After an input the pitch is exact again.
#[test]
fn the_short_pitch_of_a_base_is_no_correction_until_an_input_brings_an_exact_one() {
    use MorkMovementMode::{GettingUp, LyingDown, Prone, Walk};
    let habitus = crawler();
    let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
    let heard = |tick, state: ActorState| {
        let header = ActorsHeader { tick, exact: ExactBody::of(&state), ..ActorsHeader::default() };
        base_of(&told(header, state)).1
    };
    for (mode, ends) in [(LyingDown, Prone), (GettingUp, Walk)] {
        for (label, mut ground, start) in grounds(0.0) {
            let what = format!("{label}: {mode:?}");
            let server = ActorState { mode, changing: 1, pitch: 1, ..start };
            let looking = MoveInput { pitch: 1, ..MoveInput::neutral() };
            let mut predictor = Predictor::new();
            let base = heard(START, server);
            assert_eq!(base.state.pitch, 0, "{what}: told on the short grid");
            ground.rebase(&mut predictor, &base, START, &rules);
            ground.extend(&mut predictor, START + 1, &rules);
            let after = ground.step(&habitus, &server, looking);
            assert_eq!((after.mode, after.pitch), (ends, 1), "{what}");
            ground.rebase(&mut predictor, &heard(START + 1, after), START + 1, &rules);
            let counts = *predictor.counts();
            assert_eq!((counts.comparable, counts.state_corrections), (1, 0), "{what}: {counts:?}");

            // From a base in the change again, then an input: what differs by one now is a correction.
            let mut predictor = Predictor::new();
            ground.rebase(&mut predictor, &heard(START, server), START, &rules);
            predictor.record(Sent { seq: 1, stamp: START + 1, input: looking, build: None });
            ground.extend(&mut predictor, START + 1, &rules);
            let other = ActorState { pitch: 2, ..after };
            let base = Base { applied_seq: 1, ..heard(START + 1, other) };
            ground.rebase(&mut predictor, &base, START + 1, &rules);
            let counts = *predictor.counts();
            assert_eq!((counts.comparable, counts.state_corrections), (1, 1), "{what}: {counts:?}");
        }
    }
}

#[test]
fn the_prediction_offers_no_swing_while_one_lies_or_changes() {
    use MorkMovementMode::{GettingUp, LyingDown, Prone, Walk};
    for (label, mut ground, start) in grounds(0.0) {
        let habitus = crawler();
        let rules = Rules { habitus: &habitus, step_seconds: DT, stale_after_ticks: STALE };
        let (floor, look) = far_floor(&habitus, &ground, &start);
        let strike = Build::StrikePlant { plant: PlantId { column: ColumnPos::new(0, 0), cell: 0 }, look };
        let dig = Build::Break { at: floor, look };
        for mode in [Walk, LyingDown, Prone, GettingUp] {
            let actor = lying_at(start, mode);
            let mut predictor = predicting(&mut ground, actor, Some(strike));
            let offered = (mode == Walk).then_some((1, strike.kind()));
            assert_eq!(predictor.take_strike(), offered, "{label}: {mode:?}: a strike");
        }
        // One lying digs, with no swing: the far floor is within the lying eye's reach alone.
        let mut predictor = predicting(&mut ground, lying_at(start, Prone), Some(dig));
        assert_eq!(predictor.build_counts().judged_landed, 1, "{label}: it digs");
        assert_eq!(predictor.take_strike(), None, "{label}: and swings at nothing");

        // Sent after a lying down that no replay has taken yet, and with one in the same input, which the server
        // judges standing.
        let mut predictor = predicting(&mut ground, start, None);
        let down = MoveInput { action: Action::LieDown, ..MoveInput::neutral() };
        predictor.record(Sent { seq: 1, stamp: START + 1, input: down, build: Some(strike) });
        assert_eq!(predictor.take_strike(), Some((1, strike.kind())), "{label}: as it lies down");
        predictor.record(Sent { seq: 2, stamp: START + 2, input: MoveInput::neutral(), build: Some(strike) });
        assert_eq!(predictor.take_strike(), None, "{label}: behind a lying down on its way");
        ground.extend(&mut predictor, START + 2, &rules);
        predictor.record(Sent { seq: 3, stamp: START + 3, input: MoveInput::neutral(), build: Some(strike) });
        assert_eq!(predictor.take_strike(), None, "{label}: and once it is shown");
    }
}

#[test]
fn what_is_told_of_a_change_is_its_mode_and_ticks_left_also_turned_back_stalled_or_seen_first() {
    use MorkMovementMode::LyingDown;
    let wishes = |tick| match tick {
        1 | 7 => Action::LieDown,
        4 => Action::GetUp,
        _ => Action::None,
    };
    let habitus = crawler();
    for stall in [None, Some(5)] {
        for (label, mut ground, start) in grounds(0.0) {
            // The server's states by tick, and what a frame of each tells a watcher of it.
            let mut server = vec![start];
            for tick in 1..40u64 {
                let was = *server.last().expect("seeded");
                let input = MoveInput { action: wishes(tick), ..MoveInput::neutral() };
                server.push(if stall == Some(tick) { was } else { ground.step(&habitus, &was, input) });
            }
            let heard: Vec<ActorState> = (0..)
                .zip(&server)
                .map(|(tick, &state)| base_of(&told(ActorsHeader { tick, ..ActorsHeader::default() }, state)).1.state)
                .collect();
            assert_eq!((heard[2].mode, heard[9].mode), (LyingDown, LyingDown), "{label}: down, up and down again");
            assert_ne!(heard[9].changing, heard[2].changing - 7, "{label}: the first word can't be counted on from");
            // Counted on from the second word alone, as by one who sees the player first there.
            let mut counted = heard[9];
            for (tick, truth) in server.iter().enumerate().skip(9) {
                assert_eq!((counted.mode, counted.changing), (truth.mode, truth.changing), "{label}: {tick} {stall:?}");
                counted = ground.step(&habitus, &counted, MoveInput::neutral());
            }
        }
    }
}
