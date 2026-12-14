//! The player's own walk as the core runs it: which tick each input is stamped for, and where the player is
//! shown, which is where the server will say it stands by that tick (`mork_core::predict`). The client's
//! controls come in once a frame; whether an input goes with them, and the pose that follows, are the
//! core's to say, so that no second sender or second replay is made anywhere.

use mork_core::content::MorkHabitusTable;
use mork_core::held::Held;
use mork_core::movement::{ActorState, step_seconds};
use mork_core::predict::{Base, MorkPredictionCounts, Predictor, Rules, Schedule, Sent, Shown, Stamp, Terrain};
use mork_core::protocol::ActorsHeader;

/// What the walk's inputs came to, as the view shows it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkPrediction {
    /// The transport's smoothed round trip, in nanoseconds; 0 until it has a sample.
    pub rtt_ns: u64,
    /// The lead the last input was stamped with, in ticks, and how many stamps the server's allowance cut short.
    pub lead_ticks: u32,
    pub clipped: u64,
    /// How many inputs wait for the server to apply them.
    pub pending: u32,
    /// What the replays came to.
    pub counts: MorkPredictionCounts,
}

/// The pose to show the player, and how long after the one shown before it.
#[derive(Clone, Copy, Debug)]
pub struct Showing {
    pub pose: ActorState,
    /// Seconds since the pose shown before this one, to judge how far it may have moved.
    pub seconds: f32,
}

pub struct Walking {
    predictor: Predictor,
    schedule: Schedule,
    stale_after_ticks: u32,
    /// The kind of actor the player is, as the server last told it.
    kind: Option<u8>,
    /// What the server last said of the player, the pose to show where it cannot be predicted from.
    told: Option<ActorState>,
    /// The tick the pose shown last is for.
    shown_tick: Option<u64>,
}

impl Walking {
    pub const fn new() -> Self {
        Self {
            predictor: Predictor::new(),
            schedule: Schedule::new(),
            stale_after_ticks: 0,
            kind: None,
            told: None,
            shown_tick: None,
        }
    }

    /// A join, whose server lets an intent go on for `stale_after_ticks` steps: nothing of the last session is kept.
    pub fn begin_session(&mut self, stale_after_ticks: u32) {
        *self = Self { stale_after_ticks, ..Self::new() };
    }

    /// The server put the player somewhere or faced it: what was sent is of a place left, and no input is
    /// stamped for a tick before the send horizon of the new placement, though one attempt for a clock holds still.
    pub fn restart(&mut self) {
        self.predictor.reset();
        self.schedule.restart();
        self.told = None;
        self.shown_tick = None;
    }

    /// The world session ended while the connection stays up: drop what belongs to that world's replay,
    /// keeping the connection's schedule, actor kind, rules and counts.
    pub fn end_world(&mut self) {
        self.predictor.end_world();
        self.told = None;
        self.shown_tick = None;
    }

    /// The session ended: nothing is replayed or stamped until the next welcome.
    pub fn end_session(&mut self) {
        *self = Self::new();
    }

    /// Clears the replay counters and high-waters at a measured window's start, keeping the ring and horizon.
    #[cfg(feature = "test-inputs")]
    pub fn clear_counts(&mut self) {
        self.predictor.clear_counts();
    }

    /// The server tells the player is an actor of `kind`, whose habitus its steps are of.
    pub fn hear_kind(&mut self, kind: u8) {
        self.kind = Some(kind);
    }

    /// The rules of a step for the player, on a server ticking at `tick_hz`; none until the server has told what
    /// kind of actor the player is, nor for a kind the content has no habitus for.
    pub fn rules<'a>(&self, habitus: &'a MorkHabitusTable, tick_hz: u32) -> Option<Rules<'a>> {
        Some(Rules {
            habitus: habitus.of(self.kind?)?,
            step_seconds: step_seconds(tick_hz),
            stale_after_ticks: self.stale_after_ticks,
        })
    }

    /// The attempt for `clock` (`Schedule::claim`).
    pub fn claim(&mut self, clock: u64, allowed: u32, tick_hz: u32, rtt_ns: Option<u64>) -> Stamp {
        self.schedule.claim(clock, allowed, tick_hz, rtt_ns)
    }

    /// An input was queued, whoever stamped it.
    pub fn record(&mut self, sent: Sent) {
        self.predictor.record(sent);
    }

    /// The player is shown up to `tick`, for the inputs recorded: the pose to show, if there is one to go on from.
    pub fn extend<T: Terrain>(&mut self, tick: u64, rules: &Rules<'_>, terrain: &T) -> Option<Showing> {
        let shown = self.predictor.extend(tick, rules, terrain)?;
        Some(self.showing(shown, tick, rules.step_seconds))
    }

    /// The server's word on the player: the replay goes on from it to the horizon of the inputs stamped.
    pub fn heard<T: Terrain>(
        &mut self,
        header: &ActorsHeader,
        told: ActorState,
        rules: &Rules<'_>,
        terrain: &T,
    ) -> Showing {
        let held = Held::from_wire(header.held, told.yaw, told.pitch, self.stale_after_ticks);
        let base = Base {
            tick: header.tick,
            state: told,
            held,
            applied_seq: header.applied_seq,
            refused_seq: header.refused_seq,
        };
        self.told = Some(told);
        let target = self.schedule.horizon().unwrap_or(header.tick);
        let shown = self.predictor.rebase(&base, target, rules, terrain);
        self.showing(shown, header.tick, rules.step_seconds)
    }

    /// The pose `shown` says, from the server's word where it names none, at `tick` unless the replay is further.
    fn showing(&mut self, shown: Shown, tick: u64, step_seconds: f32) -> Showing {
        let (pose, tick) = match shown {
            Shown::Predicted(pose) => (pose, self.predictor.horizon().unwrap_or(tick)),
            Shown::Authority(_) => (self.told.expect("a pose is told before it is replayed"), tick),
        };
        let behind = self.shown_tick.map_or(0, |last| tick.saturating_sub(last));
        self.shown_tick = Some(tick);
        // A few ticks between two poses shown, at most.
        #[allow(clippy::cast_precision_loss)]
        let seconds = behind.min(u64::from(u16::MAX)) as f32 * step_seconds;
        Showing { pose, seconds }
    }

    /// The view's account of the walk.
    pub fn prediction(&self, rtt_ns: Option<u64>) -> MorkPrediction {
        MorkPrediction {
            rtt_ns: rtt_ns.unwrap_or(0),
            lead_ticks: self.schedule.lead(),
            clipped: self.schedule.clipped(),
            pending: u32::try_from(self.predictor.pending()).unwrap_or(u32::MAX),
            counts: *self.predictor.counts(),
        }
    }
}

impl Default for Walking {
    fn default() -> Self {
        Self::new()
    }
}
