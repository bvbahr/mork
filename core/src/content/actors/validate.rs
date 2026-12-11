use super::{ActorsContent, HuntContent, KindContent, KindModel, MAX_SIGHT_METRES, MORK_MAX_ACTOR_KINDS, SightContent};
use crate::content::{AssetsContent, Content, SharedFile, validate_entry_key, validate_file_name, within};
use crate::world::light::MAX_LIGHT;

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
        Ok(())
    }

    #[allow(clippy::float_arithmetic, clippy::cast_precision_loss)] // tick_hz <= MAX_TICK_HZ (1000) is exact in f32
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        if self.give_up_s * (tick_hz as f32) < 1.0 {
            return Err(format!("hunt.give_up_s {} is below one tick at {tick_hz} Hz", self.give_up_s));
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
        }
        Ok(())
    }
}

impl ActorsContent {
    /// Fails with the reason when a kind's actors cannot be held to the chunks around them at
    /// `tick_hz` (`MorkHabitus::validate_against_tick`), or when a kind's hunt gives up in less
    /// than one tick; the first that cannot is named by its key.
    pub fn validate_against_tick(&self, tick_hz: u32) -> Result<(), String> {
        self.kinds.iter().try_for_each(|(key, kind)| {
            kind.habitus.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            if let Some(hunt) = &kind.hunt {
                hunt.validate_against_tick(tick_hz).map_err(|why| format!("actor kind {key}: {why}"))?;
            }
            Ok(())
        })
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
        if player.sight.is_some() || player.hunt.is_some() {
            return Err(format!("player kind {} may have neither sight nor hunt", self.player));
        }
        Ok(())
    }
}
