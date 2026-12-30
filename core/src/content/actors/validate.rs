use super::{
    ActorsContent, BashContent, HearingContent, HerdContent, HuntContent, KindContent, KindModel, MAX_BASH_INTERVAL_S,
    MAX_DOOR_AGAIN_M, MAX_DOOR_REACH_M, MAX_DROP_LIMIT_M, MAX_EDGE_COST, MAX_HERD_REST_S, MAX_HERD_ROAM_RADIUS_M,
    MAX_SEPARATION_CANDIDATES, MAX_SEPARATION_M, MAX_SEPARATION_WEIGHT, MAX_SIGHT_METRES, MAX_SQUEEZE_CELLS,
    MAX_WANDER_PAUSE_S, MAX_WANDER_RADIUS_M, MIN_DOOR_AGAIN_M, MIN_HERD_PACE_M_PER_S, MIN_SEPARATION_M,
    MORK_MAX_ACTOR_KINDS, NavigationContent, NoiseContent, SightContent, SpacingContent, StrikeContent,
    WANDER_ARRIVAL_M, WanderContent,
};
use crate::actors::table::MORK_MAX_WINDUP_SECONDS;
use crate::content::{
    AssetsContent, Content, MAX_TOUGHNESS, MorkHabitus, SharedFile, between, validate_entry_key, validate_file_name,
    within,
};
use crate::movement::{duration_ticks, step_seconds};
use crate::world::light::MAX_LIGHT;
use crate::world::slope::reach::{RampCap, run_allowed};

impl std::fmt::Display for KindModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.asset_pack, self.name)
    }
}

impl TryFrom<String> for KindModel {
    type Error = String;

    fn try_from(model: String) -> Result<Self, String> {
        let (asset_pack, name) =
            model.split_once('/').ok_or_else(|| format!("model {model:?} is not <asset pack>/<name>"))?;
        validate_file_name("model asset pack", asset_pack)?;
        validate_file_name("model", name)?;
        Ok(Self { asset_pack: asset_pack.to_owned(), name: name.to_owned() })
    }
}

impl SightContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.range_m > 0.0 && self.range_m <= MAX_SIGHT_METRES) {
            return Err(format!("range_m {} is outside (0, {MAX_SIGHT_METRES}]", self.range_m));
        }
        if !(self.field_of_view_deg > 0.0 && self.field_of_view_deg <= 360.0) {
            return Err(format!("field_of_view_deg {} is outside (0, 360]", self.field_of_view_deg));
        }
        Ok(())
    }
}

impl HuntContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.give_up_s.is_finite() && self.give_up_s > 0.0) {
            return Err(format!("give_up_s {} is not positive", self.give_up_s));
        }
        positive("arrive_m", self.arrive_m)?;
        positive("stuck_s", self.stuck_s)?;
        if self.stuck_s >= self.give_up_s {
            return Err(format!("stuck_s {} is not under give_up_s {}", self.stuck_s, self.give_up_s));
        }
        positive("stuck_m", self.stuck_m)
    }

    /// Fails for an `arrive_m` past `habitus.reach` (a hunter cannot count as at a remembered place farther off
    /// than its own reach, keeping `at_under_or_over` inside `near_under_or_over`), or a `stuck_m` the kind cannot
    /// walk in `stuck_s` (every hunter would then be stuck).
    pub fn validate_against_habitus(&self, habitus: &MorkHabitus) -> Result<(), String> {
        if self.arrive_m > habitus.reach {
            return Err(format!("arrive_m {} is past habitus.reach {}", self.arrive_m, habitus.reach));
        }
        let walked = habitus.walk_speed * self.stuck_s;
        if self.stuck_m >= walked {
            return Err(format!(
                "stuck_m {} is not under the {walked} m the kind walks in stuck_s {}",
                self.stuck_m, self.stuck_s
            ));
        }
        Ok(())
    }

    /// Fails when a hunt timer is shorter than one tick at `tick_hz`, or when `arrive_m` is under what the kind
    /// walks in a tick: `steer_towards` stops within `arrive_m` and walks at full pace outside it, so requiring a
    /// whole tick's walk leaves room to spare for position rounding and keeps a hunter from stepping across the
    /// place and back for ever.
    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)] // tick_hz <= MAX_TICK_HZ (1000) is exact in f32
    pub fn validate_against_tick(&self, habitus: &MorkHabitus, tick_hz: u32) -> Result<(), String> {
        for (name, seconds) in [("give_up_s", self.give_up_s), ("stuck_s", self.stuck_s)] {
            if seconds * (tick_hz as f32) < 1.0 {
                return Err(format!("hunt.{name} {seconds} is below one tick at {tick_hz} Hz"));
            }
        }
        let step = habitus.walk_speed * step_seconds(tick_hz);
        if self.arrive_m < step {
            return Err(format!(
                "hunt.arrive_m {} is under the {step} m the kind walks in a tick at {tick_hz} Hz",
                self.arrive_m
            ));
        }
        Ok(())
    }
}

impl SpacingContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.separation_m.is_finite() && (MIN_SEPARATION_M..=MAX_SEPARATION_M).contains(&self.separation_m)) {
            return Err(format!(
                "separation_m {} is outside [{MIN_SEPARATION_M}, {MAX_SEPARATION_M}]",
                self.separation_m
            ));
        }
        if !(self.separation_weight.is_finite() && (0.0..=MAX_SEPARATION_WEIGHT).contains(&self.separation_weight)) {
            return Err(format!(
                "separation_weight {} is outside [0, {MAX_SEPARATION_WEIGHT}]",
                self.separation_weight
            ));
        }
        between("separation_candidates", self.separation_candidates, 1, MAX_SEPARATION_CANDIDATES)?;
        if !(self.door_reach_m.is_finite() && (0.0..=MAX_DOOR_REACH_M).contains(&self.door_reach_m)) {
            return Err(format!("door_reach_m {} is outside [0, {MAX_DOOR_REACH_M}]", self.door_reach_m));
        }
        if !(self.door_again_m.is_finite() && (MIN_DOOR_AGAIN_M..=MAX_DOOR_AGAIN_M).contains(&self.door_again_m)) {
            return Err(format!(
                "door_again_m {} is outside [{MIN_DOOR_AGAIN_M}, {MAX_DOOR_AGAIN_M}]",
                self.door_again_m
            ));
        }
        Ok(())
    }
}

impl NavigationContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.drop_limit_m.is_finite() && (0.0..=MAX_DROP_LIMIT_M).contains(&self.drop_limit_m)) {
            return Err(format!("drop_limit_m {} is outside [0, {MAX_DROP_LIMIT_M}]", self.drop_limit_m));
        }
        between("walk_cost", self.walk_cost, 1, MAX_EDGE_COST)?;
        between("diagonal_cost", self.diagonal_cost, 1, MAX_EDGE_COST)?;
        between("rise_cost", self.rise_cost, 0, MAX_EDGE_COST)?;
        between("drop_cost", self.drop_cost, 0, MAX_EDGE_COST)?;
        between("squeeze_cells", self.squeeze_cells, 0, MAX_SQUEEZE_CELLS)
    }
}

/// Fails unless `value` is positive and finite.
fn positive(name: &str, value: f32) -> Result<(), String> {
    if value.is_finite() && value > 0.0 { Ok(()) } else { Err(format!("{name} {value} is not positive")) }
}

impl HearingContent {
    pub fn validate(&self) -> Result<(), String> {
        positive("range_scale", self.range_scale)
    }
}

impl NoiseContent {
    pub fn validate(&self) -> Result<(), String> {
        positive("step_min_speed_m_per_s", self.step_min_speed_m_per_s)?;
        positive("step_radius_m", self.step_radius_m)?;
        positive("land_radius_m", self.land_radius_m)?;
        positive("build_radius_m", self.build_radius_m)
    }
}

impl WanderContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.pace_m_per_s.is_finite() && self.pace_m_per_s > 0.0) {
            return Err(format!("pace_m_per_s {} is not positive", self.pace_m_per_s));
        }
        if !(self.pause_min_s > 0.0 && self.pause_min_s <= MAX_WANDER_PAUSE_S) {
            return Err(format!("pause_min_s {} is outside (0, {MAX_WANDER_PAUSE_S}]", self.pause_min_s));
        }
        between("pause_max_s", self.pause_max_s, self.pause_min_s, MAX_WANDER_PAUSE_S)?;
        if !(self.radius_m > WANDER_ARRIVAL_M && self.radius_m <= MAX_WANDER_RADIUS_M) {
            return Err(format!("radius_m {} is outside ({WANDER_ARRIVAL_M}, {MAX_WANDER_RADIUS_M}]", self.radius_m));
        }
        Ok(())
    }

    pub fn validate_against_habitus(&self, habitus: &MorkHabitus) -> Result<(), String> {
        if self.pace_m_per_s > habitus.walk_speed {
            return Err(format!(
                "pace_m_per_s {} is past habitus.walk_speed {}",
                self.pace_m_per_s, habitus.walk_speed
            ));
        }
        let brake = self.brake_distance_m(habitus);
        if self.radius_m - brake <= WANDER_ARRIVAL_M {
            return Err(format!(
                "radius_m {} leaves {} after braking, at or below arrival tolerance {WANDER_ARRIVAL_M}",
                self.radius_m,
                self.radius_m - brake
            ));
        }
        Ok(())
    }

    #[allow(
        clippy::float_arithmetic,
        clippy::cast_precision_loss,
        reason = "tick_hz <= MAX_TICK_HZ (1000) is exact in f32"
    )]
    pub fn validate_against_tick(&self, habitus: &MorkHabitus, tick_hz: u32) -> Result<(), String> {
        if self.pause_min_s * (tick_hz as f32) < 1.0 {
            return Err(format!("wander.pause_min_s {} is below one tick at {tick_hz} Hz", self.pause_min_s));
        }
        let braking_ticks = self.braking_ticks(habitus, tick_hz);
        if duration_ticks(self.pause_min_s, tick_hz) < braking_ticks {
            return Err(format!(
                "wander.pause_min_s {} is shorter than the {braking_ticks} ticks a mob needs at {tick_hz} Hz to come to rest from habitus.walk_speed {}",
                self.pause_min_s, habitus.walk_speed
            ));
        }
        let goal_radius = self.goal_radius_m(habitus, tick_hz);
        if goal_radius <= WANDER_ARRIVAL_M {
            return Err(format!(
                "wander.radius_m {} leaves goal_radius_m {goal_radius} at or below arrival tolerance {WANDER_ARRIVAL_M} at {tick_hz} Hz",
                self.radius_m
            ));
        }
        Ok(())
    }
}

impl HerdContent {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.pace_m_per_s.is_finite() && self.pace_m_per_s >= MIN_HERD_PACE_M_PER_S) {
            return Err(format!("pace_m_per_s {} is below {MIN_HERD_PACE_M_PER_S}", self.pace_m_per_s));
        }
        if !(self.rest_min_s > 0.0 && self.rest_min_s <= MAX_HERD_REST_S) {
            return Err(format!("rest_min_s {} is outside (0, {MAX_HERD_REST_S}]", self.rest_min_s));
        }
        between("rest_max_s", self.rest_max_s, self.rest_min_s, MAX_HERD_REST_S)?;
        if !(self.roam_radius_m > 0.0 && self.roam_radius_m <= MAX_HERD_ROAM_RADIUS_M) {
            return Err(format!("roam_radius_m {} is outside (0, {MAX_HERD_ROAM_RADIUS_M}]", self.roam_radius_m));
        }
        Ok(())
    }

    pub fn validate_against_habitus(&self, habitus: &MorkHabitus) -> Result<(), String> {
        if self.pace_m_per_s > habitus.walk_speed {
            return Err(format!(
                "pace_m_per_s {} is past habitus.walk_speed {}",
                self.pace_m_per_s, habitus.walk_speed
            ));
        }
        Ok(())
    }

    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)] // tick_hz <= MAX_TICK_HZ (1000) is exact in f32
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        if self.rest_min_s * (tick_hz as f32) < 1.0 {
            return Err(format!("herd.rest_min_s {} is below one tick at {tick_hz} Hz", self.rest_min_s));
        }
        Ok(())
    }
}

impl BashContent {
    pub fn validate(&self) -> Result<(), String> {
        within("strength", self.strength, MAX_TOUGHNESS)?;
        if !(self.interval_s > 0.0 && self.interval_s <= MAX_BASH_INTERVAL_S) {
            return Err(format!("interval_s {} is outside (0, {MAX_BASH_INTERVAL_S}]", self.interval_s));
        }
        // A longer wind-up than the interval would hold the next swing back past it, and than the client's longest
        // could not be shown.
        let longest = self.interval_s.min(MORK_MAX_WINDUP_SECONDS);
        if !(self.windup_s > 0.0 && self.windup_s <= longest) {
            return Err(format!(
                "windup_s {} is outside (0, {longest}], the interval_s and {MORK_MAX_WINDUP_SECONDS} s bounding it",
                self.windup_s
            ));
        }
        Ok(())
    }

    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)] // tick_hz <= MAX_TICK_HZ (1000) is exact in f32
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        if self.interval_s * (tick_hz as f32) < 1.0 {
            return Err(format!("bash.interval_s {} is below one tick at {tick_hz} Hz", self.interval_s));
        }
        Ok(())
    }
}

impl StrikeContent {
    pub fn validate(&self) -> Result<(), String> {
        within("strength", self.strength, MAX_TOUGHNESS)?;
        if !(self.interval_s > 0.0 && self.interval_s <= MAX_BASH_INTERVAL_S) {
            return Err(format!("interval_s {} is outside (0, {MAX_BASH_INTERVAL_S}]", self.interval_s));
        }
        if !(self.after_break_s >= 0.0 && self.after_break_s <= MAX_BASH_INTERVAL_S) {
            return Err(format!("after_break_s {} is outside [0, {MAX_BASH_INTERVAL_S}]", self.after_break_s));
        }
        Ok(())
    }

    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)] // tick_hz <= MAX_TICK_HZ (1000) is exact in f32
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        if self.interval_s * (tick_hz as f32) < 1.0 {
            return Err(format!("strike.interval_s {} is below one tick at {tick_hz} Hz", self.interval_s));
        }
        Ok(())
    }
}

impl KindContent {
    pub fn validate(&self) -> Result<(), String> {
        self.habitus.validate()?;
        if self.hunt.is_some() && self.sight.is_none() {
            return Err("hunt requires sight".to_owned());
        }
        if let Some(sight) = &self.sight {
            sight.validate().map_err(|why| format!("sight.{why}"))?;
        }
        if let Some(hunt) = &self.hunt {
            hunt.validate().map_err(|why| format!("hunt.{why}"))?;
            hunt.validate_against_habitus(&self.habitus).map_err(|why| format!("hunt.{why}"))?;
        }
        if let Some(spacing) = &self.spacing {
            if self.hunt.is_none() {
                return Err("spacing requires hunt".to_owned());
            }
            spacing.validate().map_err(|why| format!("spacing.{why}"))?;
        }
        if let Some(navigation) = &self.navigation {
            if self.hunt.is_none() {
                return Err("navigation requires hunt".to_owned());
            }
            navigation.validate().map_err(|why| format!("navigation.{why}"))?;
        }
        if let Some(hearing) = &self.hearing {
            if self.hunt.is_none() {
                return Err("hearing requires hunt".to_owned());
            }
            hearing.validate().map_err(|why| format!("hearing.{why}"))?;
        }
        if let Some(bash) = &self.bash {
            if self.hunt.is_none() {
                return Err("bash requires hunt".to_owned());
            }
            bash.validate().map_err(|why| format!("bash.{why}"))?;
        }
        if let Some(noise) = &self.noise {
            noise.validate().map_err(|why| format!("noise.{why}"))?;
        }
        if let Some(strike) = &self.strike {
            strike.validate().map_err(|why| format!("strike.{why}"))?;
        }
        if let Some(wander) = &self.wander {
            wander.validate().map_err(|why| format!("wander.{why}"))?;
            wander.validate_against_habitus(&self.habitus).map_err(|why| format!("wander.{why}"))?;
        }
        if let Some(herd) = &self.herd {
            if self.wander.is_none() {
                return Err("herd requires wander".to_owned());
            }
            herd.validate().map_err(|why| format!("herd.{why}"))?;
            herd.validate_against_habitus(&self.habitus).map_err(|why| format!("herd.{why}"))?;
        }
        Ok(())
    }
}

impl ActorsContent {
    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`), when a kind's hunt gives up or declares
    /// itself stuck in less than one tick or its `arrive_m` is under a tick's walk, or
    /// when a kind's wander pauses in less than one tick or leaves no goal room past
    /// `WANDER_ARRIVAL_M`; the first that cannot is named by its key.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            kind.habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            if let Some(hunt) = &kind.hunt {
                hunt.validate_against_tick(&kind.habitus, tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            if let Some(wander) = &kind.wander {
                wander
                    .validate_against_tick(&kind.habitus, tick_hz)
                    .map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            if let Some(bash) = &kind.bash {
                bash.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            if let Some(strike) = &kind.strike {
                strike.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            if let Some(herd) = &kind.herd {
                herd.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            Ok(())
        })
    }

    /// The longest a ramp may run with these kinds on a server ticking at `tick_hz`
    /// (`world::slope::reach`).
    pub fn ramp_cap(&self, tick_hz: u32) -> RampCap<'_> {
        self.kinds
            .iter()
            .map(|(key, kind)| {
                let (cells, consumer) = run_allowed(&kind.habitus, tick_hz);
                RampCap { cells, kind: key, consumer }
            })
            .min_by_key(|cap| cap.cells)
            .expect("validation found the player's kind among the kinds")
    }

    /// Fails with the reason when a kind's sight reaches beyond the server's `sim_reach.horizontal_m`;
    /// the first such kind is named by its key.
    #[allow(clippy::cast_precision_loss)] // horizontal_m <= WORLD_HEIGHT_METRES (1024) is exact in f32
    pub fn validate_against_sim_reach(&self, horizontal_m: u32) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            if let Some(sight) = &kind.sight
                && sight.range_m > horizontal_m as f32
            {
                return Err(format!(
                    "actor kind {key}: sight.range_m {} is past sim_reach.horizontal_m {horizontal_m}",
                    sight.range_m
                ));
            }
            Ok(())
        })
    }

    /// Fails with the reason when a kind is drawn as a model of an asset pack `assets` do not list,
    /// which no client has unpacked; the first such kind is named by its key.
    pub fn validate_against_assets(&self, assets: &AssetsContent) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            let KindModel { asset_pack, .. } = &kind.model;
            if assets.asset_packs.contains_key(asset_pack) {
                Ok(())
            } else {
                Err(format!(
                    "actor kind {key}: model {} is in asset pack {asset_pack}, which the assets do not list",
                    kind.model
                ))
            }
        })
    }
}

impl Content for ActorsContent {
    const FILE: &'static str = "actors.json";
    type Kind = SharedFile;

    fn validate(&self) -> Result<(), String> {
        within("kinds", self.kinds.len(), MORK_MAX_ACTOR_KINDS)?;
        within("seen_from_level", self.seen_from_level, MAX_LIGHT)?;
        if !(self.seen_range_at_threshold > 0.0 && self.seen_range_at_threshold <= 1.0) {
            return Err(format!("seen_range_at_threshold {} is outside (0, 1]", self.seen_range_at_threshold));
        }
        for (key, kind) in &self.kinds {
            validate_entry_key("actor kind", key)?;
            kind.validate().map_err(|why| format!("actor kind {key}: {why}"))?;
        }
        let Some(player) = self.kinds.get(&self.player) else {
            return Err(format!("player {:?} is not one of the kinds", self.player));
        };
        if player.sight.is_some() || player.hunt.is_some() || player.wander.is_some() {
            return Err(format!("player kind {} may have none of sight, hunt or wander", self.player));
        }
        // No one but the player is a source of noises, so a `noise` anywhere else would be read by nothing.
        if let Some((key, _)) = self.kinds.iter().find(|(key, kind)| **key != self.player && kind.noise.is_some()) {
            return Err(format!("actor kind {key}: noise is the player kind's alone, as no other kind makes noises"));
        }
        // Only the player uses `strike` (`Build::StrikePlant`); hunters use `bash`.
        if let Some((key, _)) = self.kinds.iter().find(|(key, kind)| **key != self.player && kind.strike.is_some()) {
            return Err(format!("actor kind {key}: strike is the player kind's alone, as other kinds use bash"));
        }
        Ok(())
    }
}
