use super::{
    ActorsContent, BashContent, HearingContent, HerdContent, HuntContent, KindContent, KindModel, NavigationContent,
    NoiseContent, SpacingContent, StrikeContent, WanderContent,
};
use crate::content::MorkHabitus;
use crate::movement::FULL_INPUT;
use crate::world::light::MAX_LIGHT;

/// The most actor kinds the content block holds: every kind is a draw call a frame.
pub const MORK_MAX_ACTOR_KINDS: usize = 64;

/// The farthest any kind may see at full light, in metres: a bound of the mechanism that keeps
/// line-of-sight walks bounded in voxels around the viewer's chunk.
pub const MAX_SIGHT_METRES: f32 = 64.0;

/// The farthest any kind's route may drop, in metres: a bound of the mechanism, under a chunk's edge, which
/// is as far down as a graph's cells reach.
pub const MAX_DROP_LIMIT_M: f32 = 4.0;

/// The dearest any one part of an edge's cost may be: a bound of the mechanism, which keeps a field's costs
/// within the integers it adds up in.
pub const MAX_EDGE_COST: u16 = 1000;

/// The longest any kind may wait between hits: past a minute a hit is no attack.
pub const MAX_BASH_INTERVAL_S: f32 = 60.0;

/// The farthest apart, in metres, any kind may ask its pursuers to keep: a bound of the mechanism, which keeps the
/// grid of a pack's positions to a bucket and its neighbours.
pub const MAX_SEPARATION_M: f32 = 4.0;

/// The nearest, in metres, any kind may ask its pursuers to keep: a bound of the mechanism, which keeps a pack's
/// grid cells, a push's reach over this, within the integers they are counted in at the world's farthest chunk.
pub const MIN_SEPARATION_M: f32 = 0.05;

/// The strongest any kind's push may weigh against its route: a bound of the mechanism.
pub const MAX_SEPARATION_WEIGHT: f32 = 8.0;

/// The most other pursuers any kind may read a tick: a bound of the mechanism, which keeps a pack's cost to
/// pursuers × candidates.
pub const MAX_SEPARATION_CANDIDATES: u16 = 64;

/// The farthest along the wall that stops it a hunter without a route may step to a door, in metres: a bound of the
/// mechanism, the reach the door search's bound on voxel reads is worked out for.
pub const MAX_DOOR_REACH_M: f32 = 1.0;

/// The least a goal must move, in metres, before a kind may forget the doors it stepped to: a bound of the mechanism.
/// `Across` splits a metre into 4,096 wrapping units (about 0.24 mm each), and zero (or a value whose square
/// underflows) matches a goal that stands still on every tick, breaking the promise that door steps end; 0.05 m
/// (~205 units) sits cleanly above `Across`'s quantisation and sub-voxel jitter so a still or barely shifted goal
/// never wipes door memory and brings back corner loops.
pub const MIN_DOOR_AGAIN_M: f32 = 0.05;

/// The farthest a goal may be required to move, in metres, before a kind forgets the doors it stepped to: a bound of
/// the mechanism. `Across` wraps signed `i32` differences at 2^31 / 4,096 = 524,288 m and converts them to `f32` in
/// `distance_sq`; 4,096 m is the exact limit (2^24 units / 4,096 units/m) where every `Across` unit difference stays
/// exact in `f32`, one unit shy still squares below the bound, and wrap-around stays 128× away.
pub const MAX_DOOR_AGAIN_M: f32 = 4096.0;

/// The most route steps any kind may look ahead for a one-lane passage to give way at: a bound of the mechanism,
/// which keeps a pursuer's look-ahead to this many descents of its field a tick.
pub const MAX_SQUEEZE_CELLS: u8 = 8;

/// The farthest from home any kind may wander, in metres: a bound of the mechanism.
pub const MAX_WANDER_RADIUS_M: f32 = 64.0;

/// The longest pause between wander legs any kind may declare, in seconds: a bound of the mechanism.
pub const MAX_WANDER_PAUSE_S: f32 = 600.0;

/// Half-voxel arrival tolerance in metres for an idle wander leg: below this distance a discrete-tick
/// walker can overshoot and orbit its goal rather than settle on it.
pub const WANDER_ARRIVAL_M: f32 = 0.25;

/// Slowest pace any kind's herd may declare, in metres a second: a bound of the mechanism so a
/// herd's per-tick step stays strictly positive in integer micrometres even at `MAX_TICK_HZ`.
pub const MIN_HERD_PACE_M_PER_S: f32 = 0.01;

/// Longest rest between a herd's trips any kind may declare, in seconds (one day): a bound of the
/// mechanism that keeps saved remaining rest ticks within a `u32` even at `MAX_TICK_HZ`.
pub const MAX_HERD_REST_S: f32 = 86_400.0;

/// Farthest from home any kind's herd may draw a trip's goal, in metres: a bound of the mechanism.
pub const MAX_HERD_ROAM_RADIUS_M: f32 = 65_536.0;

impl WanderContent {
    /// Quantized `MoveInput::forward` in `1..=FULL_INPUT` matching `pace_m_per_s` against `habitus.walk_speed`.
    #[allow(clippy::cast_possible_truncation, reason = "clamped to 1.0..=FULL_INPUT before casting to i8")]
    pub fn forward_input(&self, habitus: &MorkHabitus) -> i8 {
        let full = f32::from(FULL_INPUT);
        let share = (self.pace_m_per_s / habitus.walk_speed).clamp(0.0, 1.0);
        (share * full).round().clamp(1.0, full) as i8
    }

    /// Effective walking speed in metres a second produced by `forward_input` on `habitus`.
    pub fn effective_pace_m_per_s(&self, habitus: &MorkHabitus) -> f32 {
        habitus.walk_speed * (f32::from(self.forward_input(habitus)) / f32::from(FULL_INPUT))
    }

    /// Deceleration stopping distance in metres from `effective_pace_m_per_s` at `habitus.ground_acceleration`.
    pub fn brake_distance_m(&self, habitus: &MorkHabitus) -> f32 {
        let pace = self.effective_pace_m_per_s(habitus);
        (pace * pace) / (2.0 * habitus.ground_acceleration)
    }

    /// Ticks a mob walking at up to `habitus.walk_speed` (a chase's speed, not only the wander pace)
    /// takes to come to rest on the ground at `tick_hz`: each axis sheds `ground_acceleration`
    /// times one tick's seconds a tick, so the fastest axis, the walk speed itself, takes this many.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive tick count of finite validated habitus values, saturating at the cast"
    )]
    pub fn braking_ticks(&self, habitus: &MorkHabitus, tick_hz: u32) -> u64 {
        let dt = crate::movement::step_seconds(tick_hz);
        (habitus.walk_speed / (habitus.ground_acceleration * dt)).ceil() as u64
    }

    /// Maximum distance from home for a wander goal at `tick_hz`, reserving one step plus braking
    /// distance so open-ground wander stays inside `radius_m`.
    pub fn goal_radius_m(&self, habitus: &MorkHabitus, tick_hz: u32) -> f32 {
        let pace = self.effective_pace_m_per_s(habitus);
        let dt = crate::movement::step_seconds(tick_hz);
        let stop_margin = pace * dt + self.brake_distance_m(habitus);
        (self.radius_m - stop_margin).max(0.0)
    }
}

/// How many distinct perceived light levels there are (`0..=MAX_LIGHT`).
pub const LIGHT_LEVELS: usize = MAX_LIGHT as usize + 1;

/// A sighted kind's squared sight range in metres for each perceived light level `0..=MAX_LIGHT`,
/// built at load from its `range_m`, `seen_from_level` and `seen_range_at_threshold`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightRanges {
    squared_m: [f32; LIGHT_LEVELS],
}

impl SightRanges {
    /// Builds the per-level squared range table from full-light `range_m`, the shared
    /// `seen_from_level` threshold (`1..=MAX_LIGHT`) and `seen_range_at_threshold` share (`(0, 1]`).
    #[allow(clippy::float_arithmetic)] // derived once at load from content values
    pub fn new(range_m: f32, seen_from_level: u8, seen_range_at_threshold: f32) -> Self {
        let squared_m = std::array::from_fn(|level| {
            let level = u8::try_from(level).expect("0..=MAX_LIGHT fits in u8");
            let range = if level < seen_from_level {
                0.0
            } else if level == MAX_LIGHT {
                range_m
            } else {
                let frac = f32::from(level - seen_from_level) / f32::from(MAX_LIGHT - seen_from_level);
                range_m * (seen_range_at_threshold + (1.0 - seen_range_at_threshold) * frac)
            };
            range * range
        });
        Self { squared_m }
    }

    /// Squared sight range in metres for a voxel lit at `level`.
    pub fn squared_m(&self, level: u8) -> f32 {
        self.squared_m[usize::from(level.min(MAX_LIGHT))]
    }

    /// Sight range in metres for a voxel lit at `level`.
    pub fn range_m(&self, level: u8) -> f32 {
        self.squared_m(level).sqrt()
    }

    /// Full-light (`MAX_LIGHT`) squared sight range in metres.
    pub fn full_squared_m(&self) -> f32 {
        self.squared_m[usize::from(MAX_LIGHT)]
    }

    /// Full-light (`MAX_LIGHT`) sight range in metres.
    pub fn full_m(&self) -> f32 {
        self.full_squared_m().sqrt()
    }
}

/// A sighted kind's resolved sight parameters: its per-level squared range table and field of view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindSight {
    pub ranges: SightRanges,
    pub field_of_view_deg: f32,
}

/// Each sighted kind's `KindSight` and the shared `seen_from_level`, indexed by kind number;
/// `None` for kinds without sight or past the loaded kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightTable {
    seen_from_level: u8,
    entries: [Option<KindSight>; MORK_MAX_ACTOR_KINDS],
}

impl SightTable {
    /// The sight range table of the kind numbered `kind`; `None` for an unsighted or unknown kind.
    pub fn of(&self, kind: u8) -> Option<&SightRanges> {
        self.spec(kind).map(|spec| &spec.ranges)
    }

    /// The full sight specification of the kind numbered `kind`; `None` for an unsighted or unknown kind.
    pub fn spec(&self, kind: u8) -> Option<&KindSight> {
        self.entries.get(usize::from(kind)).and_then(Option::as_ref)
    }

    /// The shared lowest perceived light level at which a body voxel can be seen.
    pub fn seen_from_level(&self) -> u8 {
        self.seen_from_level
    }
}

/// Each hunting kind's `HuntContent`, and the `SpacingContent` of those that are spaced and the
/// `NavigationContent` of those that navigate (both require `hunt`), indexed by kind number; `None` for kinds without
/// them or past the loaded kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuntTable {
    entries: [Option<HuntContent>; MORK_MAX_ACTOR_KINDS],
    spacing: [Option<SpacingContent>; MORK_MAX_ACTOR_KINDS],
    navigation: [Option<NavigationContent>; MORK_MAX_ACTOR_KINDS],
    bash: [Option<BashContent>; MORK_MAX_ACTOR_KINDS],
}

impl HuntTable {
    /// The bashing of the kind numbered `kind`; `None` for a kind that leaves blocks alone, or an unknown one.
    pub fn bash(&self, kind: u8) -> Option<BashContent> {
        self.bash.get(usize::from(kind)).copied().flatten()
    }

    /// Whether any kind bashes.
    pub fn bashes(&self) -> bool {
        self.bash.iter().any(Option::is_some)
    }

    /// The hunt configuration of the kind numbered `kind`; `None` for a non-hunting or unknown kind.
    pub fn of(&self, kind: u8) -> Option<HuntContent> {
        self.entries.get(usize::from(kind)).copied().flatten()
    }

    /// The spacing of the kind numbered `kind`; `None` for a kind that is not spaced, or an unknown one.
    pub fn spacing(&self, kind: u8) -> Option<SpacingContent> {
        self.spacing.get(usize::from(kind)).copied().flatten()
    }

    /// Whether any kind is spaced.
    pub fn spaces(&self) -> bool {
        self.spacing.iter().any(Option::is_some)
    }

    /// The navigation of the kind numbered `kind`; `None` for a kind that steers straight at where it
    /// remembers its target, or an unknown one.
    pub fn navigation(&self, kind: u8) -> Option<NavigationContent> {
        self.navigation.get(usize::from(kind)).copied().flatten()
    }

    /// Whether any kind navigates.
    pub fn navigates(&self) -> bool {
        self.navigation.iter().any(Option::is_some)
    }
}

/// What the kinds hear and what the players' kind makes of noise: each hearing kind's `HearingContent` by kind
/// number, `None` for kinds that hear nothing or are past the loaded kinds, and the noises players make, `None`
/// where they are silent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HearingTable {
    hearing: [Option<HearingContent>; MORK_MAX_ACTOR_KINDS],
    noise: Option<NoiseContent>,
}

impl HearingTable {
    /// The hearing of the kind numbered `kind`; `None` for a kind that hears nothing, or an unknown one.
    pub fn of(&self, kind: u8) -> Option<HearingContent> {
        self.hearing.get(usize::from(kind)).copied().flatten()
    }

    /// The noises the players make; `None` where they are silent.
    pub fn noise(&self) -> Option<NoiseContent> {
        self.noise
    }
}

/// Each wandering kind's `WanderContent`, indexed by kind number; `None` for kinds without
/// `wander` or past the loaded kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WanderTable {
    entries: [Option<WanderContent>; MORK_MAX_ACTOR_KINDS],
}

impl WanderTable {
    /// The wander configuration of the kind numbered `kind`; `None` for a non-wandering or
    /// unknown kind.
    pub fn of(&self, kind: u8) -> Option<WanderContent> {
        self.entries.get(usize::from(kind)).copied().flatten()
    }
}

/// Each herding kind's `HerdContent`, indexed by kind number; `None` for kinds without `herd` or
/// past the loaded kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HerdTable {
    entries: [Option<HerdContent>; MORK_MAX_ACTOR_KINDS],
}

impl HerdTable {
    /// The herd configuration of the kind numbered `kind`; `None` for a non-herding or unknown kind.
    pub fn of(&self, kind: u8) -> Option<HerdContent> {
        self.entries.get(usize::from(kind)).copied().flatten()
    }

    /// Whether any kind takes part in herds.
    pub fn any(&self) -> bool {
        self.entries.iter().any(Option::is_some)
    }

    /// Copy of this table with every herding kind's rest bounds replaced by `[rest_min_s, rest_max_s]`,
    /// so test servers can observe travel inside a short run without altering shared content.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn with_rest(mut self, rest_min_s: f32, rest_max_s: f32) -> Self {
        for entry in self.entries.iter_mut().flatten() {
            entry.rest_min_s = rest_min_s;
            entry.rest_max_s = rest_max_s;
        }
        self
    }
}

/// Each kind's habitus by the kind's number, and which kind the players are, as plain data that a
/// server's options and a client's content block hold, and C reads. Made only from validated
/// content, so the players' kind is one of the kinds; Rust reads it through its methods.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkHabitusTable {
    /// How many kinds there are; the entries of `habitus` past them are no kind's.
    kinds: u32,
    /// The number of the kind every player is.
    player: u8,
    habitus: [MorkHabitus; MORK_MAX_ACTOR_KINDS],
}

impl MorkHabitusTable {
    /// The habitus of the kind numbered `kind`; `None` for a number no kind has.
    pub fn of(&self, kind: u8) -> Option<&MorkHabitus> {
        self.by_kind().get(usize::from(kind))
    }

    /// Each kind's habitus, by the kind's number.
    fn by_kind(&self) -> &[MorkHabitus] {
        &self.habitus[..usize::try_from(self.kinds).expect("a u32 is a usize")]
    }

    /// The number of the kind every player is.
    pub fn player_kind(&self) -> u8 {
        self.player
    }

    /// The habitus of the players' kind.
    pub fn player(&self) -> &MorkHabitus {
        &self.habitus[usize::from(self.player)]
    }

    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`); the first that cannot is named by its number,
    /// as the table holds no keys. Content is validated by key, while it has them
    /// (`ActorsContent::validate_against_tick`): this guards the options a server starts on.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.by_kind().iter().enumerate().try_for_each(|(kind, habitus)| {
            habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {kind}: {why}"))
        })
    }
}

impl ActorsContent {
    /// Each kind's model, in the order the kinds are numbered.
    pub fn models(&self) -> impl Iterator<Item = &KindModel> {
        self.kinds.values().map(|kind| &kind.model)
    }

    /// The number of the player's kind.
    pub fn player_kind(&self) -> u8 {
        self.kind_number(&self.player).expect("validation found it among the kinds")
    }

    /// The number of the one kind that has both `sight` and `hunt`. A content with none or with
    /// several has no one hunting kind to pick: the keys of the kinds that hunt are the error.
    pub fn hunting_kind(&self) -> Result<u8, Vec<&str>> {
        self.the_kind(|kind| kind.sight.is_some() && kind.hunt.is_some())
    }

    /// The number of the one kind that has `sight`, `hunt`, `navigation` and `hearing`, the scenarios' hunter; as
    /// `hunting_kind` for a content with none or several. A navigator that does not hear is a control, not a hunter
    /// the scenarios run on.
    pub fn navigating_kind(&self) -> Result<u8, Vec<&str>> {
        self.the_kind(|kind| {
            kind.sight.is_some() && kind.hunt.is_some() && kind.navigation.is_some() && kind.hearing.is_some()
        })
    }

    /// The number of the one kind that has `hunt`, `hearing` and `sight` over less than the whole circle but no
    /// `navigation`, the scenarios' hunter that walks straight; as `hunting_kind` for a content with none or several.
    pub fn straight_kind(&self) -> Result<u8, Vec<&str>> {
        self.the_kind(|kind| {
            kind.hunt.is_some()
                && kind.navigation.is_none()
                && kind.hearing.is_some()
                && kind.sight.is_some_and(|sight| sight.field_of_view_deg < 360.0)
        })
    }

    /// The number of the one kind that has `sight` over the whole circle and `hunt` but no `navigation`: the control
    /// whose every tick takes every player in range into its sight, as `hunting_kind` for a content with none or
    /// several.
    pub fn all_round_hunting_kind(&self) -> Result<u8, Vec<&str>> {
        self.the_kind(|kind| {
            kind.hunt.is_some()
                && kind.navigation.is_none()
                && kind.sight.is_some_and(|sight| sight.field_of_view_deg >= 360.0)
        })
    }

    fn the_kind(&self, is: impl Fn(&KindContent) -> bool) -> Result<u8, Vec<&str>> {
        let found: Vec<(usize, &str)> = self
            .kinds
            .iter()
            .enumerate()
            .filter(|(_, (_, kind))| is(kind))
            .map(|(at, (key, _))| (at, key.as_str()))
            .collect();
        match found[..] {
            [(at, _)] => Ok(u8::try_from(at).expect("a kind number is below MORK_MAX_ACTOR_KINDS")),
            _ => Err(found.into_iter().map(|(_, key)| key).collect()),
        }
    }

    /// The habitus of the player's kind.
    pub fn player_habitus(&self) -> MorkHabitus {
        self.kinds[&self.player].habitus
    }

    /// The player kind's bare-handed strike on standing plants, if declared.
    pub fn player_strike(&self) -> Option<StrikeContent> {
        self.kinds[&self.player].strike
    }

    /// Each kind's habitus by its number, and the player's kind.
    pub fn habitus_table(&self) -> MorkHabitusTable {
        let mut habitus = [self.player_habitus(); MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in habitus.iter_mut().zip(self.kinds.values()) {
            *slot = kind.habitus;
        }
        let kinds = u32::try_from(self.kinds.len()).expect("validation bounded the kinds");
        MorkHabitusTable { kinds, player: self.player_kind(), habitus }
    }

    /// The per-level squared sight ranges of the kind keyed `key`; `None` when the kind is unknown
    /// or has no `sight`.
    pub fn sight_ranges(&self, key: &str) -> Option<SightRanges> {
        let sight = self.kinds.get(key)?.sight?;
        Some(SightRanges::new(sight.range_m, self.seen_from_level, self.seen_range_at_threshold))
    }

    /// Each sighted kind's per-level squared sight ranges and field of view by kind number.
    pub fn sight_table(&self) -> SightTable {
        let mut entries = [None; MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in entries.iter_mut().zip(self.kinds.values()) {
            *slot = kind.sight.map(|sight| KindSight {
                ranges: SightRanges::new(sight.range_m, self.seen_from_level, self.seen_range_at_threshold),
                field_of_view_deg: sight.field_of_view_deg,
            });
        }
        SightTable { seen_from_level: self.seen_from_level, entries }
    }

    /// Each hunting kind's hunt configuration, and each spaced kind's spacing, navigating kind's navigation and
    /// bashing kind's bashing, by kind number.
    pub fn hunt_table(&self) -> HuntTable {
        let mut entries = [None; MORK_MAX_ACTOR_KINDS];
        let mut spacing = [None; MORK_MAX_ACTOR_KINDS];
        let mut navigation = [None; MORK_MAX_ACTOR_KINDS];
        let mut bash = [None; MORK_MAX_ACTOR_KINDS];
        for (number, kind) in self.kinds.values().enumerate() {
            (entries[number], spacing[number], navigation[number]) = (kind.hunt, kind.spacing, kind.navigation);
            bash[number] = kind.bash;
        }
        HuntTable { entries, spacing, navigation, bash }
    }

    /// Each hearing kind's hearing by kind number, and the noises of the players' kind.
    pub fn hearing_table(&self) -> HearingTable {
        let mut hearing = [None; MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in hearing.iter_mut().zip(self.kinds.values()) {
            *slot = kind.hearing;
        }
        HearingTable { hearing, noise: self.kinds[&self.player].noise }
    }

    /// Whether any kind navigates.
    pub fn navigates(&self) -> bool {
        self.kinds.values().any(|kind| kind.navigation.is_some())
    }

    /// Whether any kind bashes.
    pub fn bashes(&self) -> bool {
        self.kinds.values().any(|kind| kind.bash.is_some())
    }

    /// Whether any kind takes part in herds.
    pub fn herds(&self) -> bool {
        self.kinds.values().any(|kind| kind.herd.is_some())
    }

    /// Each wandering kind's wander configuration by kind number.
    pub fn wander_table(&self) -> WanderTable {
        let mut entries = [None; MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in entries.iter_mut().zip(self.kinds.values()) {
            *slot = kind.wander;
        }
        WanderTable { entries }
    }

    /// Each herding kind's herd configuration by kind number.
    pub fn herd_table(&self) -> HerdTable {
        let mut entries = [None; MORK_MAX_ACTOR_KINDS];
        for (slot, kind) in entries.iter_mut().zip(self.kinds.values()) {
            *slot = kind.herd;
        }
        HerdTable { entries }
    }
}
