//! The `plants` of `worldgen.json`: generic plant kinds and per-country growth densities and
//! weighted kind lists. Optional; active only when `worldgen.faceted` is enabled.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::MapContent;
use crate::content::{MAX_TOUGHNESS, Toughness, between, validate_entry_key, within};
use crate::identity::IdentityHasher;
use crate::world::plants::{
    CountryPlants, Grow, LARGE_PLANT_RADIUS_MM, MAX_PLANT_HEIGHT_MM, MAX_PLANT_KINDS, PlantKind, PlantRules,
    PlantShape, SMALL_PLANT_RADIUS_MM, WeightTable,
};

const WEIGHT_SUM: u32 = 256;
const MAX_CHANCE: i32 = 256;
const MIN_TREELINE_VOXEL: i32 = -4096;
const MAX_TREELINE_VOXEL: i32 = 4096;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlantsContent {
    pub kinds: BTreeMap<String, PlantKindContent>,
    pub countries: BTreeMap<String, CountryPlantsContent>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlantKindContent {
    pub shape: PlantShape,
    /// Solid body radius in millimetres.
    pub radius_mm: i32,
    /// Solid body height above the ground spot in millimetres.
    pub height_mm: i32,
    /// Trees have bare-trunk non-walkable tops; rocks have walkable flat tops.
    pub tree: bool,
    /// Tunable breaking threshold and durability (free to retune after worlds exist).
    pub toughness: Toughness,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TreelineContent {
    pub from: i32,
    pub to: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WeightedPlantContent {
    pub kind: String,
    pub weight: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CountryPlantsContent {
    pub edge: i32,
    pub thick: i32,
    pub lone: i32,
    pub rock: i32,
    pub steep: i32,
    pub dead: i32,
    #[serde(default)]
    pub treeline: Option<TreelineContent>,
    #[serde(default)]
    pub small_trees: Vec<WeightedPlantContent>,
    #[serde(default)]
    pub large_trees: Vec<WeightedPlantContent>,
    #[serde(default)]
    pub dead_tree: Option<String>,
    #[serde(default)]
    pub small_rocks: Vec<WeightedPlantContent>,
    #[serde(default)]
    pub large_rocks: Vec<WeightedPlantContent>,
}

impl PlantsContent {
    pub(super) fn validate(&self, map: &MapContent) -> Result<(), String> {
        within("kinds", self.kinds.len(), MAX_PLANT_KINDS)?;
        for (name, kind) in &self.kinds {
            validate_entry_key("plant kind", name)?;
            between(&format!("kinds.{name}.radius_mm"), kind.radius_mm, 1, LARGE_PLANT_RADIUS_MM)?;
            between(&format!("kinds.{name}.height_mm"), kind.height_mm, 1, MAX_PLANT_HEIGHT_MM)?;
            between(&format!("kinds.{name}.toughness.threshold"), kind.toughness.threshold, 0, MAX_TOUGHNESS)?;
            within(&format!("kinds.{name}.toughness.durability"), kind.toughness.durability, MAX_TOUGHNESS)?;
        }

        for country in map.countries.keys() {
            if !self.countries.contains_key(country) {
                return Err(format!("countries misses map country {country}"));
            }
        }
        let any_trees = self.countries.values().any(|entry| entry.thick > 0 || entry.lone > 0);
        for (country, entry) in &self.countries {
            validate_entry_key("plant country", country)?;
            if !map.countries.contains_key(country) {
                return Err(format!("countries.{country} names no map country"));
            }
            for (field, value) in [
                ("edge", entry.edge),
                ("thick", entry.thick),
                ("lone", entry.lone),
                ("rock", entry.rock),
                ("steep", entry.steep),
                ("dead", entry.dead),
            ] {
                between(&format!("countries.{country}.{field}"), value, 0, MAX_CHANCE)?;
            }
            if entry.rock + entry.steep > MAX_CHANCE {
                return Err(format!(
                    "countries.{country}.rock + steep ({}) exceeds {MAX_CHANCE}",
                    entry.rock + entry.steep
                ));
            }
            if let Some(line) = entry.treeline {
                between(
                    &format!("countries.{country}.treeline.from"),
                    line.from,
                    MIN_TREELINE_VOXEL,
                    MAX_TREELINE_VOXEL,
                )?;
                between(&format!("countries.{country}.treeline.to"), line.to, MIN_TREELINE_VOXEL, MAX_TREELINE_VOXEL)?;
                if line.from >= line.to {
                    return Err(format!(
                        "countries.{country}.treeline.from ({}) must be below to ({})",
                        line.from, line.to
                    ));
                }
            }
            // Wood cover blends across neighbouring countries via `Map::shares`, so any country
            // can still produce a tree near a wooded neighbour if any country has trees.
            let has_live_trees = any_trees && entry.dead < MAX_CHANCE;
            let has_dead_trees = any_trees && entry.dead > 0;
            let has_rocks = entry.rock > 0 || entry.steep > 0;

            self.validate_list(
                country,
                "small_trees",
                &entry.small_trees,
                has_live_trees,
                true,
                SMALL_PLANT_RADIUS_MM,
            )?;
            self.validate_list(
                country,
                "large_trees",
                &entry.large_trees,
                has_live_trees,
                true,
                LARGE_PLANT_RADIUS_MM,
            )?;
            if let Some(dead_name) = &entry.dead_tree {
                validate_entry_key(&format!("countries.{country}.dead_tree"), dead_name)?;
                let Some(kind) = self.kinds.get(dead_name) else {
                    return Err(format!("countries.{country}.dead_tree names {dead_name}, which is no plant kind"));
                };
                if !kind.tree {
                    return Err(format!("countries.{country}.dead_tree names {dead_name}, which is not a tree"));
                }
                if kind.radius_mm > SMALL_PLANT_RADIUS_MM {
                    return Err(format!(
                        "countries.{country}.dead_tree names {dead_name} whose radius_mm {} exceeds {SMALL_PLANT_RADIUS_MM}",
                        kind.radius_mm
                    ));
                }
            } else if has_dead_trees {
                return Err(format!("countries.{country}.dead_tree is required when dead chance > 0"));
            }
            self.validate_list(country, "small_rocks", &entry.small_rocks, has_rocks, false, SMALL_PLANT_RADIUS_MM)?;
            self.validate_list(country, "large_rocks", &entry.large_rocks, has_rocks, false, LARGE_PLANT_RADIUS_MM)?;
        }
        Ok(())
    }

    fn validate_list(
        &self,
        country: &str,
        field: &str,
        list: &[WeightedPlantContent],
        required: bool,
        expect_tree: bool,
        max_radius_mm: i32,
    ) -> Result<(), String> {
        if list.is_empty() {
            if required {
                return Err(format!("countries.{country}.{field} must not be empty when its chance is positive"));
            }
            return Ok(());
        }
        if list.len() > MAX_PLANT_KINDS {
            return Err(format!("countries.{country}.{field} has {} entries, past {MAX_PLANT_KINDS}", list.len()));
        }
        let mut sum: u32 = 0;
        for (i, item) in list.iter().enumerate() {
            validate_entry_key(&format!("countries.{country}.{field}[{i}].kind"), &item.kind)?;
            let Some(kind) = self.kinds.get(&item.kind) else {
                return Err(format!("countries.{country}.{field}[{i}] names {}, which is no plant kind", item.kind));
            };
            if kind.tree != expect_tree {
                let role = if expect_tree { "tree" } else { "rock" };
                return Err(format!("countries.{country}.{field}[{i}] names {}, which is not a {role}", item.kind));
            }
            if kind.radius_mm > max_radius_mm {
                return Err(format!(
                    "countries.{country}.{field}[{i}] names {} whose radius_mm {} exceeds {max_radius_mm}",
                    item.kind, kind.radius_mm
                ));
            }
            if item.weight == 0 {
                return Err(format!("countries.{country}.{field}[{i}].weight must be positive"));
            }
            sum = sum.saturating_add(u32::from(item.weight));
        }
        if sum != WEIGHT_SUM {
            return Err(format!("countries.{country}.{field} weights sum to {sum}, expected {WEIGHT_SUM}"));
        }
        Ok(())
    }

    /// Structural part of `plants` (`DESIGN.md` §8): kinds' names, shapes, solid bodies, tree flag,
    /// and every country's growth numbers and weighted lists. Excludes tunable toughness.
    pub(super) fn feed_structural(&self, into: &mut IdentityHasher) {
        into.u64(self.kinds.len() as u64);
        for (name, kind) in &self.kinds {
            into.text(name);
            into.text(kind.shape.as_str());
            into.u32(kind.radius_mm.cast_unsigned());
            into.u32(kind.height_mm.cast_unsigned());
            into.u32(u32::from(kind.tree));
        }
        into.u64(self.countries.len() as u64);
        for (name, country) in &self.countries {
            into.text(name);
            for number in [country.edge, country.thick, country.lone, country.rock, country.steep, country.dead] {
                into.u32(number.cast_unsigned());
            }
            into.u32(u32::from(country.treeline.is_some()));
            if let Some(line) = country.treeline {
                into.u32(line.from.cast_unsigned());
                into.u32(line.to.cast_unsigned());
            }
            let feed_list = |into: &mut IdentityHasher, list: &[WeightedPlantContent]| {
                into.u64(list.len() as u64);
                for item in list {
                    into.text(&item.kind);
                    into.u32(u32::from(item.weight));
                }
            };
            feed_list(into, &country.small_trees);
            feed_list(into, &country.large_trees);
            into.u32(u32::from(country.dead_tree.is_some()));
            if let Some(dead) = &country.dead_tree {
                into.text(dead);
            }
            feed_list(into, &country.small_rocks);
            feed_list(into, &country.large_rocks);
        }
    }

    /// Tunable part of `plants`: each kind's breaking threshold and durability.
    pub(super) fn feed_tunable(&self, into: &mut IdentityHasher) {
        into.u64(self.kinds.len() as u64);
        for (name, kind) in &self.kinds {
            into.text(name);
            into.u32(kind.toughness.threshold);
            into.u32(kind.toughness.durability);
        }
    }

    /// Resolves names to dense indices in sorted-key order (matching `Map::countries`).
    pub(crate) fn resolve(&self, map: &MapContent) -> PlantRules {
        let mut kind_ids: BTreeMap<&str, u8> = BTreeMap::new();
        let mut kinds = Vec::with_capacity(self.kinds.len());
        for (name, kind) in &self.kinds {
            let id = u8::try_from(kinds.len()).expect("validated <= MAX_PLANT_KINDS");
            kind_ids.insert(name.as_str(), id);
            kinds.push(PlantKind {
                shape: kind.shape,
                radius_mm: kind.radius_mm,
                height_mm: kind.height_mm,
                tree: kind.tree,
                toughness: kind.toughness,
            });
        }
        let build_table = |list: &[WeightedPlantContent]| -> WeightTable {
            if list.is_empty() {
                return WeightTable::EMPTY;
            }
            let mut acc = 0i64;
            let mut pairs = Vec::with_capacity(list.len());
            for item in list {
                acc += i64::from(item.weight);
                pairs.push((acc, kind_ids[item.kind.as_str()]));
            }
            WeightTable::from_cumulative(&pairs)
        };
        let mut countries = Vec::with_capacity(map.countries.len());
        for name in map.countries.keys() {
            let entry = &self.countries[name];
            let dead = entry.dead_tree.as_deref().map_or(0, |k| kind_ids[k]);
            countries.push(CountryPlants {
                grow: Grow {
                    edge: i64::from(entry.edge),
                    thick: i64::from(entry.thick),
                    lone: i64::from(entry.lone),
                    rock: i64::from(entry.rock),
                    steep: i64::from(entry.steep),
                    dead: i64::from(entry.dead),
                    treeline: entry.treeline.map(|line| [i64::from(line.from), i64::from(line.to)]),
                },
                trees: [build_table(&entry.small_trees), build_table(&entry.large_trees)],
                dead,
                rocks: [build_table(&entry.small_rocks), build_table(&entry.large_rocks)],
            });
        }
        PlantRules { kinds, countries }
    }
}
