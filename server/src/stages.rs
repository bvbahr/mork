//! Where each tick's CPU went, stage by stage, and what each pursuer had of its route: kept tick by tick, and only
//! whole, a tick with its pursuits, as the sim leaves one out rather than wait for the log. It is for the
//! measured scenario, as which ticks are at or over a p99 is known only once the phase is over, which no histogram
//! can answer. The log's room is declared before the server starts (`ServerOptions::stage_ticks`, none by default)
//! and is in the block's bytes, so keeping allocates nothing on the running server (D-PSG42SGCEEZ762OS); only the
//! copy `Server::take_stages` hands out is allocated then, and it is the caller's. Nothing is kept, and no stage's
//! clock is read, until `Server::record_stages` asks, so a server nobody asks pays one load a tick and a branch at
//! each stage's boundary. The clocks read here are for the figures alone: nothing the sim does depends on them
//! (D-276Z5EFVMZJ73CIW).

use std::time::Duration;

use mork_core::actors::position::MorkPosition;
use mork_core::world::VoxelPos;

use crate::actors::ActorHandle;
use crate::stats::MobStates;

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
    pub bashes: BashCounts,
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

    pub(crate) fn has_room(&self) -> bool {
        self.ticks.capacity() > 0
    }

    pub(crate) fn clear(&mut self) {
        self.ticks.clear();
        self.pursuits.fill(None);
        self.obstructions.clear();
        self.obstructions_dropped = 0;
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

    /// The ticks kept, oldest first. Ticks past the room asked for are not kept, nor are their pursuits.
    pub fn ticks(&self) -> &[TickStages] {
        &self.ticks
    }

    /// The pursuit of `mob`, if it wanted a route on any tick kept.
    pub fn pursuit(&self, mob: ActorHandle) -> Option<&Pursuit> {
        self.pursuits.get(usize::from(mob.id))?.as_ref().filter(|pursuit| pursuit.mob == mob)
    }

    /// Keeps `tick` and what its pursuers held, where there is room for the tick.
    pub(crate) fn keep(&mut self, tick: &TickStages, pursuits: impl IntoIterator<Item = Pursued>) {
        if self.ticks.len() == self.ticks.capacity() {
            return;
        }
        for (mob, routed) in pursuits {
            self.pursues(mob, tick.tick, routed);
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
/// there, so a boundary is one reading.
#[derive(Debug, Default)]
pub(crate) struct Laps {
    /// The recording the tick began in, where one was under way.
    recording: Option<u64>,
    at: Option<Duration>,
    pub(crate) cpu: [Duration; Stage::COUNT],
    #[cfg(test)]
    pub(crate) lapped: [u32; Stage::COUNT],
    pub(crate) routes: RouteAges,
    pub(crate) edits: EditCounts,
    pub(crate) bashes: BashCounts,
    pub(crate) told: u32,
}

impl Laps {
    /// Starts a tick's stages, reading the clock from here on only where a recording is under way.
    pub(crate) fn start(&mut self, recording: Option<u64>) {
        *self = Self { recording, ..Self::default() };
        self.skip();
    }

    pub(crate) fn recording(&self) -> Option<u64> {
        self.recording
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
            bashes: BashCounts::default(),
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
        log.keep(&figures(1), [(waiting, false)]);
        log.keep(&figures(2), [(waiting, true), (late, true)]);
        assert_eq!(log.ticks().len(), 1);
        let waiting = log.pursuit(waiting).expect("wanted on the tick kept");
        assert_eq!((waiting.wanted_at, waiting.routed_at), (1, None));
        assert!(log.pursuit(late).is_none(), "a pursuit first wanted after the log was full");
    }
}
