//! Where each tick's CPU went, stage by stage, and what each pursuer had of its route: kept tick by tick, and only
//! whole, a tick with its pursuits, as the sim leaves one out rather than wait for the log. It is for the
//! measured scenario, as which ticks are at or over a p99 is known only once the phase is over, which no histogram
//! can answer. The log's room is declared before the server starts (`ServerOptions::stage_ticks`, none by default)
//! and is in the block's bytes, so keeping allocates nothing on the running server (D-PSG42SGCEEZ762OS); only the
//! copy `Server::take_stages` hands out is allocated then, and it is the caller's. Nothing is kept, and no stage's
//! clock is read, until `Server::record_stages` asks, so a server nobody asks pays one load a tick and a branch at
//! each stage's boundary. The clocks read here are for the figures alone: nothing the sim does depends on them
//! (D-276Z5EFVMZJ73CIW).

use std::time::{Duration, Instant};

use mork_core::actors::position::MorkPosition;
use mork_core::world::VoxelPos;

use crate::actors::ActorHandle;
use crate::squares::IN_FLIGHT;
use crate::stats::{HerdRefusals, MobStates};

/// The ticks, by the sim's numbers, on which the obstructions of blocked hunters are kept: as far apart as a hunter
/// stands before it counts as stuck (`stuck_s`, 0.5 s at 30 Hz), as rarer readings miss hunters between two.
pub(crate) const OBSTRUCTIONS_EVERY: u64 = 15;
/// The room for obstructions on each of those ticks, a mob of all there is room for. A hunter's body (0.7 m wide,
/// 1.8 m tall on 0.5 m voxels) touches at most 3 × 3 × 5 = 45 voxels (36 on a floor). Because a buried hunter
/// (`held`) stands with zero velocity, `obstructions` can log its own body (up to 45), two shifted probes when it
/// wishes diagonally (up to 2 × 45) and one block in line of sight (up to 1): at most 136 entries on a sampled tick
/// (45 from the body alone). Among 256 hunters, 3 a mob (768) bears only 17 buried from body overlaps alone and 5 at
/// the 136-entry worst case, whereas pursuit runs have seen up to 42 buried alongside hunters stopped at walls; 32 a
/// mob (8,192) bears 60 worst-case buried (182 from body overlaps alone), or 42 with 2,480 entries left for the
/// stopped hunters.
const OBSTRUCTIONS_A_MOB: usize = 32;
/// Room for herd placements per recorded tick: one tick's read budget fits roughly a dozen bodies
/// on open ground, and a flat buffer across all recorded ticks absorbs occasional bursts; none
/// when no ticks are kept.
const HERD_PLACEMENTS_A_TICK: usize = 16;
/// Most mobs one tick's herd pass can place, bounded by its per-tick spot try limit.
const MAX_HERD_PLACEMENTS_IN_TICK: usize = crate::sim::herds::MAX_TRIES_PER_TICK as usize;

/// A solid block in the way of a blocked hunter, as it was read on the tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstruction {
    pub tick: u64,
    pub mob: ActorHandle,
    pub voxel: VoxelPos,
    /// Where the tick's step left the hunter.
    pub body: MorkPosition,
}

/// The stages a tick's CPU is split into. What a tick does besides them (the operator's requests, joins, what
/// clients ask) is in the tick's CPU and in none of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The light on the bodies of the players mobs look at, as they perceive it: the world light (flooded or kept),
    /// the sky's part, the lights others carry and their beams.
    Light,
    /// Finding the cells of the places pursuers remember, with what changes of ground make stale.
    Goals,
    /// Graph and field builds.
    Builds,
    /// What mobs see and hear, the light apart.
    Sensing,
    /// Players' and mobs' steps, with the pack's push and the headings.
    Stepping,
    /// The reduced tier: the edits' pass over its ways, its round of turns, falls and checks, and its mobs' walk.
    Reduced,
    /// Herd looks, folding live mobs into herds, and unfolding folded members into live mobs.
    Herds,
    /// Holding the ground around players.
    Ground,
    /// Telling the clients.
    Telling,
}

impl Stage {
    pub const COUNT: usize = 9;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Light,
        Self::Goals,
        Self::Builds,
        Self::Sensing,
        Self::Stepping,
        Self::Reduced,
        Self::Herds,
        Self::Ground,
        Self::Telling,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Goals => "goals",
            Self::Builds => "builds",
            Self::Sensing => "sensing",
            Self::Stepping => "stepping",
            Self::Reduced => "reduced",
            Self::Herds => "herds",
            Self::Ground => "ground",
            Self::Telling => "telling",
        }
    }
}

/// What the pursuers held of routes at one tick: how many followed one, and how long since each was given its
/// field, in ticks, added up and at most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteAges {
    pub routed: u32,
    pub age_sum: u64,
    pub age_max: u64,
}

/// What one tick's edits through the desk came to. Players' builds are not among them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditCounts {
    /// Edits the tick took from the desk; of them, those the world accepted; and of those, the ones that changed
    /// their voxel.
    pub attempted: u32,
    pub applied: u32,
    pub changed: u32,
}

/// What one tick's mobs did to blocks: the hits they dealt, and the blocks those hits made air of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BashCounts {
    pub hits: u32,
    pub breaks: u32,
}

/// What one tick's herd pass did: spots tried, what it spent on them (voxels read, or on faceted
/// ground units of `herds::cost`), mobs placed, live
/// members folded, and unfolding spot tries refused by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdCounts {
    pub tries: u32,
    pub reads: u32,
    pub placed: u32,
    pub folded: u32,
    pub refused: HerdRefusals,
}

/// The parts of a tick's herd pass, in the order they run; a try's run once a try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerdPart {
    /// The herds' way.
    Travel,
    /// Where the players are.
    Players,
    /// The looks at live herds, and the folding.
    Folds,
    /// Which herds have somebody to come out.
    Active,
    /// The live bodies, gathered for the tick's first try.
    Bodies,
    /// The checks of a spot that ask nothing of the ground, with the try's start and the end of the one before.
    Checks,
    /// How high the ground lies under a spot.
    Ground,
    /// Readying the chunks and plant columns that letting a body down reads.
    Ready,
    /// Letting the body down.
    LetDown,
    /// The waits counted and the figures put out, with the last try's end.
    Close,
}

impl HerdPart {
    pub const COUNT: usize = 10;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Travel,
        Self::Players,
        Self::Folds,
        Self::Active,
        Self::Bodies,
        Self::Checks,
        Self::Ground,
        Self::Ready,
        Self::LetDown,
        Self::Close,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Travel => "travel",
            Self::Players => "players",
            Self::Folds => "folds",
            Self::Active => "active",
            Self::Bodies => "bodies",
            Self::Checks => "checks",
            Self::Ground => "ground",
            Self::Ready => "ready",
            Self::LetDown => "let_down",
            Self::Close => "close",
        }
    }
}

/// What a tick's herd pass spent on each of its parts, by `HerdPart`. By the clock on the wall: a tick tries a score
/// of spots, and to ask the thread's own clock at each part's end would cost as much as some of the parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HerdParts {
    pub took: [Duration; HerdPart::COUNT],
    /// The longest of a part's runs.
    pub longest: [Duration; HerdPart::COUNT],
    pub runs: [u32; HerdPart::COUNT],
    /// What each part of a faceted try paid, in units of `herds::cost`; the builds are paid in readying.
    pub paid: [u32; HerdPart::COUNT],
    /// The columns of ground cells that the spots asked for their height lie on, one to four a spot.
    pub cells: u32,
    /// The sweeps that letting bodies down made.
    pub sweeps: u32,
}

/// A mob placed by the herd pass on a recorded tick, kept so tests can check exclusion radii
/// against the exact tick and position of placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HerdPlacement {
    pub tick: u64,
    pub mob: ActorHandle,
    pub position: MorkPosition,
}

/// What one tick did with the squares of the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SquareTick {
    /// The square handed to the squares' threads on the tick, in squares along x and z.
    pub handed: Option<[i64; 2]>,
    /// The squares that waited for a hand-out once the tick's was made.
    pub waiting: u32,
    /// The squares somebody asked for on the tick, whether there, being built or waiting.
    pub wanted: u32,
    /// The squares that were due and were taken in, in the order they were handed out.
    pub taken: [Option<TakenSquare>; IN_FLIGHT],
}

/// A square taken in, with what its thread took over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakenSquare {
    pub square: [i64; 2],
    /// From its hand-out until the thread was done with it.
    pub done_after: Duration,
    /// What the thread took over it by itself.
    pub took: Duration,
    /// Whether the sim waited for it: the thread was not done with it when it was due.
    pub waited: bool,
    /// Whether somebody still asked for it: else it was let go as it was taken in.
    pub wanted: bool,
}

/// One tick's figures.
#[derive(Clone, Copy, Debug)]
pub struct TickStages {
    pub tick: u64,
    /// The sim thread's CPU on the tick's work, as the tick budget is judged.
    pub busy_cpu: Duration,
    /// The CPU a fixed loop took right after the tick, outside `busy_cpu`: a processor that idles between ticks
    /// runs slower at a light tick than at a heavy one, and this tells by how much.
    pub spin: Duration,
    /// The CPU of each stage, by `Stage`.
    pub cpu: [Duration; Stage::COUNT],
    pub routes: RouteAges,
    /// The targets lit on the tick: several where the players whose turn it is are in mobs' sight.
    pub lit: u32,
    /// The clients the tick told of their actors.
    pub told: u32,
    pub edits: EditCounts,
    /// The answers the tick started for what clients want.
    pub answers_started: u32,
    /// The chunks the tick sent to the generation threads for the sim to hold.
    pub chunks_sent: u32,
    pub squares: SquareTick,
    pub bashes: BashCounts,
    pub herds: HerdCounts,
    pub herd_parts: HerdParts,
    /// Mobs of the reduced tier checked for promotion to full care on this tick.
    pub full_care_checks: u32,
    /// The edited chunks the world's store held at the tick's end.
    pub edited_chunks: u32,
    /// The mobs of the tick by where each stood.
    pub states: MobStates,
}

/// What one tick told one client of the actors.
#[derive(Clone, Copy, Debug)]
pub struct ToldTick {
    pub tick: u64,
    /// The actor id of the client's own player.
    pub own: u16,
    /// The bytes the client's actors took of the tick's.
    pub bytes: u32,
    pub left: Left,
    pub cracks: Cracks,
}

/// What one tick told one client of cracked blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cracks {
    /// The cracks sent.
    pub told: u8,
    /// The chunks they were of.
    pub chunks: u8,
    /// Whether the blocks to tell of were chosen anew.
    pub chose: bool,
}

/// What one tick's records left a client waiting for, by what the actors were ranked by on that tick: judged here, as
/// what a client never hears, and whom a mob hunted between two words, cannot be told from its side.
#[derive(Clone, Copy, Debug, Default)]
pub struct Left {
    /// Whether another actor's record would still have gone into the tick without a part more: where none would, a
    /// word due early waits.
    pub room: bool,
    /// The near players and close hunters whose last deed the client has not been told of.
    pub waiting: u16,
    /// How many ticks ago the oldest of those deeds began.
    pub oldest: u32,
    /// The close hunters that began a swing on this tick.
    pub swings: u16,
}

/// A mob that has wanted a route: since when, and since when it has been given one.
#[derive(Clone, Copy, Debug)]
pub struct Pursuit {
    pub mob: ActorHandle,
    pub wanted_at: u64,
    /// The first tick the pursuer was given a field's slot. The field may not cover the cell the mob stands on, so
    /// this is no proof that it had a heading.
    pub routed_at: Option<u64>,
}

/// The ticks kept since `Server::record_stages`, and the pursuits seen over them.
#[derive(Clone, Debug, Default)]
pub struct StageLog {
    ticks: Vec<TickStages>,
    /// By actor id: a slot taken by another mob starts over.
    pursuits: Box<[Option<Pursuit>]>,
    obstructions: Vec<Obstruction>,
    obstructions_dropped: u64,
    herd_placements: Vec<HerdPlacement>,
    herd_placements_dropped: u64,
    told: Vec<ToldTick>,
}

/// A mob that wants a route at a tick, and whether it has been given one.
pub(crate) type Pursued = (ActorHandle, bool);

impl StageLog {
    /// Room for `ticks` ticks and for the pursuits of `actors` actor slots; none at all for no ticks.
    pub(crate) fn new(ticks: usize, actors: usize) -> Self {
        let actors = if ticks == 0 { 0 } else { actors };
        Self {
            ticks: Vec::with_capacity(ticks),
            pursuits: vec![None; actors].into_boxed_slice(),
            obstructions: Vec::with_capacity(Self::obstruction_room(ticks, actors)),
            obstructions_dropped: 0,
            herd_placements: Vec::with_capacity(Self::herd_placement_room(ticks)),
            herd_placements_dropped: 0,
            told: Vec::new(),
        }
    }

    /// With room besides for what each of `clients` clients is told on each of `ticks` ticks.
    pub(crate) fn telling(mut self, ticks: usize, clients: usize) -> Self {
        self.told = Vec::with_capacity(ticks * clients);
        self
    }

    /// The bytes `new` and `telling` take from the heap.
    pub(crate) fn bytes(ticks: usize, actors: usize, clients: usize) -> usize {
        let actors = if ticks == 0 { 0 } else { actors };
        ticks * size_of::<TickStages>()
            + actors * size_of::<Option<Pursuit>>()
            + Self::obstruction_room(ticks, actors) * size_of::<Obstruction>()
            + Self::herd_placement_room(ticks) * size_of::<HerdPlacement>()
            + ticks * clients * size_of::<ToldTick>()
    }

    /// What the clients were told on the ticks kept, as far as the room for it goes.
    pub fn told(&self) -> &[ToldTick] {
        &self.told
    }

    pub(crate) fn keep_told(&mut self, told: ToldTick) {
        if self.told.len() < self.told.capacity() {
            self.told.push(told);
        }
    }

    #[allow(clippy::cast_possible_truncation)] // a small constant
    fn obstruction_room(ticks: usize, actors: usize) -> usize {
        ticks.div_ceil(OBSTRUCTIONS_EVERY as usize) * actors * OBSTRUCTIONS_A_MOB
    }

    fn herd_placement_room(ticks: usize) -> usize {
        ticks * HERD_PLACEMENTS_A_TICK
    }

    pub(crate) fn has_room(&self) -> bool {
        self.ticks.capacity() > 0
    }

    pub(crate) fn clear(&mut self) {
        self.ticks.clear();
        self.pursuits.fill(None);
        self.obstructions.clear();
        self.obstructions_dropped = 0;
        self.herd_placements.clear();
        self.herd_placements_dropped = 0;
        self.told.clear();
    }

    /// The obstructions of the hunters blocked on the ticks of `OBSTRUCTIONS_EVERY`, oldest first, as far as the
    /// room for them goes.
    pub fn obstructions(&self) -> &[Obstruction] {
        &self.obstructions
    }

    /// How many obstructions there was no room for. Who reads what blocked a hunter has to see none.
    pub fn obstructions_dropped(&self) -> u64 {
        self.obstructions_dropped
    }

    pub(crate) fn keep_obstruction(&mut self, obstruction: Obstruction) {
        if self.obstructions.len() < self.obstructions.capacity() {
            self.obstructions.push(obstruction);
        } else {
            self.obstructions_dropped += 1;
        }
    }

    /// Mobs placed by the herd pass on recorded ticks, oldest first, as far as the room for them
    /// goes.
    pub fn herd_placements(&self) -> &[HerdPlacement] {
        &self.herd_placements
    }

    /// How many herd placements there was no room for.
    pub fn herd_placements_dropped(&self) -> u64 {
        self.herd_placements_dropped
    }

    /// The ticks kept, oldest first. Ticks past the room asked for are not kept, nor are their pursuits.
    pub fn ticks(&self) -> &[TickStages] {
        &self.ticks
    }

    /// The pursuit of `mob`, if it wanted a route on any tick kept.
    pub fn pursuit(&self, mob: ActorHandle) -> Option<&Pursuit> {
        self.pursuits.get(usize::from(mob.id))?.as_ref().filter(|pursuit| pursuit.mob == mob)
    }

    /// Keeps `tick`, what its pursuers held, and the mobs its herd pass placed, where there is room
    /// for the tick.
    pub(crate) fn keep(
        &mut self,
        tick: &TickStages,
        pursuits: impl IntoIterator<Item = Pursued>,
        placements: &[(ActorHandle, MorkPosition)],
    ) {
        if self.ticks.len() == self.ticks.capacity() {
            return;
        }
        for (mob, routed) in pursuits {
            self.pursues(mob, tick.tick, routed);
        }
        for &(mob, position) in placements {
            if self.herd_placements.len() < self.herd_placements.capacity() {
                self.herd_placements.push(HerdPlacement { tick: tick.tick, mob, position });
            } else {
                self.herd_placements_dropped += 1;
            }
        }
        self.ticks.push(*tick);
    }

    /// Notes that `mob` wants a route at `tick`, and has been given one where `routed`.
    fn pursues(&mut self, mob: ActorHandle, tick: u64, routed: bool) {
        let Some(slot) = self.pursuits.get_mut(usize::from(mob.id)) else { return };
        if slot.is_none_or(|pursuit| pursuit.mob != mob) {
            *slot = Some(Pursuit { mob, wanted_at: tick, routed_at: None });
        }
        if let Some(pursuit) = slot
            && routed
        {
            pursuit.routed_at.get_or_insert(tick);
        }
    }
}

/// The sim's stopwatch over one tick: each boundary charges the CPU since the last one to the stage that ends
/// there, so a boundary is one reading. Every `note_*` method writes only while a recording is under way, so
/// unrecorded ticks neither accumulate nor overflow counters.
#[derive(Debug)]
pub(crate) struct Laps {
    /// The recording the tick began in, where one was under way.
    recording: Option<u64>,
    at: Option<Duration>,
    pub(crate) cpu: [Duration; Stage::COUNT],
    #[cfg(test)]
    pub(crate) lapped: [u32; Stage::COUNT],
    routes: RouteAges,
    edits: EditCounts,
    bashes: BashCounts,
    herds: HerdCounts,
    herd_parts: HerdParts,
    /// Where the running part of the herd pass began.
    herd_part_at: Option<Instant>,
    full_care_checks: u32,
    told: u32,
    herd_placements: [(ActorHandle, MorkPosition); MAX_HERD_PLACEMENTS_IN_TICK],
    herd_placements_len: usize,
    pub(crate) answers_started: u32,
    pub(crate) chunks_sent: u32,
    /// Written whether or not the tick is recorded, and so emptied on every tick.
    pub(crate) squares: SquareTick,
}

impl Default for Laps {
    fn default() -> Self {
        Self {
            recording: None,
            at: None,
            cpu: [Duration::ZERO; Stage::COUNT],
            #[cfg(test)]
            lapped: [0; Stage::COUNT],
            routes: RouteAges::default(),
            edits: EditCounts::default(),
            bashes: BashCounts::default(),
            herds: HerdCounts::default(),
            herd_parts: HerdParts::default(),
            herd_part_at: None,
            full_care_checks: 0,
            told: 0,
            herd_placements: [(ActorHandle::NONE, MorkPosition::default()); MAX_HERD_PLACEMENTS_IN_TICK],
            herd_placements_len: 0,
            answers_started: 0,
            chunks_sent: 0,
            squares: SquareTick::default(),
        }
    }
}

impl Laps {
    /// Starts a tick's stages, reading the clock from here on only where a recording is under way.
    pub(crate) fn start(&mut self, recording: Option<u64>) {
        self.recording = recording;
        self.at = None;
        (self.answers_started, self.chunks_sent, self.squares) = (0, 0, SquareTick::default());
        #[cfg(test)]
        {
            self.lapped = [0; Stage::COUNT];
        }
        if recording.is_some() {
            self.cpu = [Duration::ZERO; Stage::COUNT];
            self.routes = RouteAges::default();
            self.edits = EditCounts::default();
            self.bashes = BashCounts::default();
            self.herds = HerdCounts::default();
            self.herd_parts = HerdParts::default();
            self.full_care_checks = 0;
            self.told = 0;
            self.herd_placements_len = 0;
            self.skip();
        }
    }

    pub(crate) fn recording(&self) -> Option<u64> {
        self.recording
    }

    pub(crate) fn cpu(&self) -> [Duration; Stage::COUNT] {
        self.cpu
    }

    pub(crate) fn routes(&self) -> RouteAges {
        self.routes
    }

    pub(crate) fn edits(&self) -> EditCounts {
        self.edits
    }

    pub(crate) fn bashes(&self) -> BashCounts {
        self.bashes
    }

    pub(crate) fn herds(&self) -> HerdCounts {
        self.herds
    }

    pub(crate) fn herd_parts(&self) -> HerdParts {
        self.herd_parts
    }

    pub(crate) fn full_care_checks(&self) -> u32 {
        self.full_care_checks
    }

    pub(crate) fn told(&self) -> u32 {
        self.told
    }

    pub(crate) fn note_told(&mut self) {
        if self.recording.is_some() {
            self.told += 1;
        }
    }

    pub(crate) fn note_edit(&mut self, applied: bool, changed: bool) {
        if self.recording.is_some() {
            self.edits.attempted += 1;
            self.edits.applied += u32::from(applied);
            self.edits.changed += u32::from(changed);
        }
    }

    pub(crate) fn note_bash_hit(&mut self) {
        if self.recording.is_some() {
            self.bashes.hits += 1;
        }
    }

    pub(crate) fn note_bash_break(&mut self) {
        if self.recording.is_some() {
            self.bashes.breaks += 1;
        }
    }

    pub(crate) fn note_herds(&mut self, herds: HerdCounts) {
        if self.recording.is_some() {
            self.herds = herds;
        }
    }

    /// Starts the clock of the herd pass's parts.
    pub(crate) fn start_herd_parts(&mut self) {
        self.herd_part_at = self.recording.map(|_| wall_now());
    }

    /// Charges what the herd pass ran since the last part's end to `part`.
    pub(crate) fn end_herd_part(&mut self, part: HerdPart) {
        let Some(before) = self.herd_part_at else { return };
        let now = wall_now();
        let took = now - before;
        let (parts, part) = (&mut self.herd_parts, part as usize);
        parts.took[part] += took;
        parts.longest[part] = parts.longest[part].max(took);
        parts.runs[part] += 1;
        self.herd_part_at = Some(now);
    }

    pub(crate) fn note_herd_paid(&mut self, part: HerdPart, units: u32) {
        if self.recording.is_some() {
            self.herd_parts.paid[part as usize] += units;
        }
    }

    pub(crate) fn note_herd_cells(&mut self, cells: u32) {
        if self.recording.is_some() {
            self.herd_parts.cells += cells;
        }
    }

    pub(crate) fn note_herd_sweeps(&mut self, sweeps: u32) {
        if self.recording.is_some() {
            self.herd_parts.sweeps += sweeps;
        }
    }

    pub(crate) fn note_full_care_checks(&mut self, checks: u32) {
        if self.recording.is_some() {
            self.full_care_checks = checks;
        }
    }

    pub(crate) fn note_routes(&mut self, routes: RouteAges) {
        if self.recording.is_some() {
            self.routes = routes;
        }
    }

    /// Notes a mob placed by the herd pass on the current tick while a recording is under way.
    pub(crate) fn note_herd_placement(&mut self, mob: ActorHandle, position: MorkPosition) {
        if self.recording.is_some() && self.herd_placements_len < self.herd_placements.len() {
            self.herd_placements[self.herd_placements_len] = (mob, position);
            self.herd_placements_len += 1;
        }
    }

    pub(crate) fn herd_placements(&self) -> &[(ActorHandle, MorkPosition)] {
        &self.herd_placements[..self.herd_placements_len]
    }

    /// Ends what is running without charging it to a stage.
    pub(crate) fn skip(&mut self) {
        if self.recording.is_some() {
            self.at = cpu_now();
        }
    }

    /// Charges what ran since the last boundary to `stage`.
    pub(crate) fn lap(&mut self, stage: Stage) {
        if self.recording.is_none() {
            return;
        }
        #[cfg(test)]
        {
            self.lapped[stage as usize] += 1;
        }
        let now = cpu_now();
        if let (Some(now), Some(before)) = (now, self.at) {
            self.cpu[stage as usize] += now.saturating_sub(before);
        }
        self.at = now;
    }
}

#[allow(clippy::disallowed_methods, reason = "read for the figures alone: nothing the sim does depends on it")]
fn cpu_now() -> Option<Duration> {
    mork_core::thread_cpu::used()
}

#[allow(clippy::disallowed_methods, reason = "read for the figures alone: nothing the sim does depends on it")]
fn wall_now() -> Instant {
    Instant::now()
}

/// The steps of the spin beside a tick: tens of microseconds, long enough to time and short enough to leave the
/// period alone.
const SPIN_STEPS: u32 = 10_000;

/// The CPU a fixed chain of dependent steps takes, which only the processor's speed changes.
pub(crate) fn spin() -> Duration {
    let started = cpu_now();
    let mut value = 1_u64;
    for _ in 0..SPIN_STEPS {
        value = std::hint::black_box(value.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1));
    }
    cpu_now().zip(started).map_or(Duration::ZERO, |(now, started)| now.saturating_sub(started))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figures(tick: u64) -> TickStages {
        let cpu = [Duration::ZERO; Stage::COUNT];
        TickStages {
            tick,
            busy_cpu: Duration::ZERO,
            spin: Duration::ZERO,
            cpu,
            routes: RouteAges::default(),
            lit: 0,
            told: 0,
            edits: EditCounts::default(),
            answers_started: 0,
            chunks_sent: 0,
            squares: SquareTick::default(),
            bashes: BashCounts::default(),
            herds: HerdCounts::default(),
            herd_parts: HerdParts::default(),
            full_care_checks: 0,
            edited_chunks: 0,
            states: MobStates::default(),
        }
    }

    #[test]
    fn a_full_log_counts_the_obstructions_it_has_no_room_for_until_it_is_cleared() {
        let mut log = StageLog::new(1, 1);
        let (mob, voxel) = (ActorHandle { id: 0, generation: 1 }, VoxelPos::new(0, 0, 0));
        let seen = Obstruction { tick: 1, mob, voxel, body: MorkPosition::default() };
        for _ in 0..OBSTRUCTIONS_A_MOB + 2 {
            log.keep_obstruction(seen);
        }
        assert_eq!((log.obstructions().len(), log.obstructions_dropped()), (OBSTRUCTIONS_A_MOB, 2));
        log.clear();
        assert_eq!((log.obstructions().len(), log.obstructions_dropped()), (0, 0));
    }

    #[test]
    fn a_full_log_takes_no_pursuits_from_the_ticks_it_refuses() {
        let [waiting, late] = [0, 1].map(|id| ActorHandle { id, generation: 1 });
        let mut log = StageLog::new(1, 2);
        log.keep(&figures(1), [(waiting, false)], &[]);
        log.keep(&figures(2), [(waiting, true), (late, true)], &[]);
        assert_eq!(log.ticks().len(), 1);
        let waiting = log.pursuit(waiting).expect("wanted on the tick kept");
        assert_eq!((waiting.wanted_at, waiting.routed_at), (1, None));
        assert!(log.pursuit(late).is_none(), "a pursuit first wanted after the log was full");
    }

    #[test]
    fn herd_figures_and_placements_are_kept_counted_on_overflow_cleared_and_zero_when_unrecorded() {
        assert_eq!(StageLog::bytes(0, 64, 8), 0);
        assert_eq!(StageLog::new(0, 64).herd_placements.capacity(), 0);

        let mut log = StageLog::new(1, 2);
        let herds = HerdCounts { tries: 12, reads: 96, placed: 5, folded: 3, refused: HerdRefusals::default() };
        let tick = TickStages { herds, full_care_checks: 4, ..figures(7) };
        let placements: Vec<(ActorHandle, MorkPosition)> = (0..HERD_PLACEMENTS_A_TICK + 3)
            .map(|i| {
                let id = u16::try_from(i).expect("small index fits u16");
                let chunk_x = i32::try_from(i).expect("small index fits i32");
                let mob = ActorHandle { id, generation: 1 };
                let pos = MorkPosition { chunk: [chunk_x, 0, 0], offset: [0.5, 0.0, 0.5] };
                (mob, pos)
            })
            .collect();
        log.keep(&tick, std::iter::empty(), &placements);

        assert_eq!(log.ticks().len(), 1);
        assert_eq!(log.ticks()[0].herds, herds);
        assert_eq!(log.ticks()[0].full_care_checks, 4);
        assert_eq!((log.herd_placements().len(), log.herd_placements_dropped()), (HERD_PLACEMENTS_A_TICK, 3));
        let (first_mob, first_pos) = placements[0];
        assert_eq!(log.herd_placements()[0], HerdPlacement { tick: 7, mob: first_mob, position: first_pos });
        let last = HERD_PLACEMENTS_A_TICK - 1;
        let (last_mob, last_pos) = placements[last];
        assert_eq!(log.herd_placements()[last], HerdPlacement { tick: 7, mob: last_mob, position: last_pos });

        log.keep(&figures(8), std::iter::empty(), &placements[..2]);
        assert_eq!((log.herd_placements().len(), log.herd_placements_dropped()), (HERD_PLACEMENTS_A_TICK, 3));

        log.clear();
        assert_eq!(log.herd_placements(), []);
        assert_eq!(log.herd_placements_dropped(), 0);

        let mut laps = Laps::default();
        laps.note_herd_placement(first_mob, first_pos);
        assert_eq!(laps.herd_placements(), []);

        laps.start(Some(1));
        for i in 0..MAX_HERD_PLACEMENTS_IN_TICK + 2 {
            let id = u16::try_from(i).expect("small index fits u16");
            laps.note_herd_placement(ActorHandle { id, generation: 1 }, MorkPosition::default());
        }
        assert_eq!(laps.herd_placements().len(), MAX_HERD_PLACEMENTS_IN_TICK);

        laps.note_herds(herds);
        laps.note_full_care_checks(4);
        laps.start(Some(1));
        assert_eq!(laps.herd_placements(), []);
        assert_eq!(laps.herds(), HerdCounts::default());
        assert_eq!(laps.full_care_checks(), 0);
    }

    #[test]
    fn unrecorded_ticks_leave_lap_counters_zero_and_do_not_bleed_into_a_recording() {
        let mut laps = Laps::default();
        {
            let ignored_refused = HerdRefusals {
                player: 1,
                body: 2,
                changed_ground: 3,
                no_ground: 4,
                in_block: 5,
                reads: 6,
                no_slot: 7,
                held: 8,
            };
            let ignored_herds = HerdCounts { tries: 20, reads: 100, placed: 3, folded: 4, refused: ignored_refused };
            let ignored_routes = RouteAges { routed: 5, age_sum: 50, age_max: 20 };
            let ignored_mob = ActorHandle { id: 9, generation: 2 };
            let ignored_pos = MorkPosition { chunk: [3, 0, -2], offset: [1.0, 0.0, 2.0] };
            for _ in 0..100 {
                laps.start(None);
                laps.note_told();
                laps.note_edit(true, true);
                laps.note_bash_hit();
                laps.note_bash_break();
                laps.note_herds(ignored_herds);
                laps.note_full_care_checks(11);
                laps.note_routes(ignored_routes);
                laps.note_herd_placement(ignored_mob, ignored_pos);
            }
        }

        assert_eq!(laps.told(), 0);
        assert_eq!(laps.edits(), EditCounts::default());
        assert_eq!(laps.bashes(), BashCounts::default());
        assert_eq!(laps.herds(), HerdCounts::default());
        assert_eq!(laps.full_care_checks(), 0);
        assert_eq!(laps.routes(), RouteAges::default());
        assert_eq!(laps.herd_placements(), []);

        let expected_refused = HerdRefusals {
            player: 2,
            body: 1,
            changed_ground: 4,
            no_ground: 3,
            in_block: 6,
            reads: 5,
            no_slot: 8,
            held: 9,
        };
        let expected_herds = HerdCounts { tries: 9, reads: 72, placed: 1, folded: 2, refused: expected_refused };
        let expected_routes = RouteAges { routed: 3, age_sum: 21, age_max: 10 };
        let expected_mob = ActorHandle { id: 4, generation: 1 };
        let expected_pos = MorkPosition { chunk: [-1, 0, 5], offset: [0.5, 0.0, 1.5] };

        laps.start(Some(1));
        laps.note_told();
        laps.note_told();
        laps.note_edit(true, true);
        laps.note_edit(true, false);
        laps.note_edit(false, false);
        laps.note_bash_hit();
        laps.note_bash_hit();
        laps.note_bash_hit();
        laps.note_bash_break();
        laps.note_herds(expected_herds);
        laps.note_full_care_checks(7);
        laps.note_routes(expected_routes);
        laps.note_herd_placement(expected_mob, expected_pos);

        let tick = TickStages {
            cpu: laps.cpu(),
            routes: laps.routes(),
            told: laps.told(),
            edits: laps.edits(),
            bashes: laps.bashes(),
            herds: laps.herds(),
            full_care_checks: laps.full_care_checks(),
            ..figures(101)
        };
        let mut log = StageLog::new(2, 16);
        log.keep(&tick, std::iter::empty(), laps.herd_placements());

        assert_eq!(log.ticks().len(), 1);
        let kept = &log.ticks()[0];
        assert_eq!(kept.tick, 101);
        assert_eq!(kept.told, 2);
        assert_eq!(kept.edits, EditCounts { attempted: 3, applied: 2, changed: 1 });
        assert_eq!(kept.bashes, BashCounts { hits: 3, breaks: 1 });
        assert_eq!(kept.herds, expected_herds);
        assert_eq!(kept.herds.refused.total(), 38);
        assert_eq!(kept.full_care_checks, 7);
        assert_eq!(kept.routes, expected_routes);
        assert_eq!(
            log.herd_placements(),
            [HerdPlacement { tick: 101, mob: expected_mob, position: expected_pos }].as_slice()
        );
    }
}
