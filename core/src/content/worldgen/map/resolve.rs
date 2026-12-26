use std::collections::BTreeMap;
use std::sync::Arc;

use super::MapContent;
use crate::content::BlocksContent;
use crate::world::buildings::CompiledLibrary;
use crate::world::map::{
    Centre, Country, Crossroads, LoneKinds, Map, PlaceBuildings, PlaceKind, Places, PlayerWalkBits, Road, Spacing,
    Start, WayCosts,
};

/// The position of `name` among `names`, which validation found it in.
fn index<'a>(mut names: impl Iterator<Item = &'a String>, name: &str) -> usize {
    names.position(|other| other == name).expect("validation found every name the map gives")
}

fn resolve_plan_weights(
    owner: &str,
    field: &str,
    weights: &BTreeMap<String, u16>,
    library: &CompiledLibrary,
) -> Result<Vec<(usize, u32)>, String> {
    weights
        .iter()
        .map(|(plan, &weight)| {
            let plan_idx = library
                .plan_index(plan)
                .ok_or_else(|| format!("{owner}: {field} names {plan}, which is no building plan"))?;
            Ok((plan_idx, u32::from(weight)))
        })
        .collect()
}

impl MapContent {
    /// The map as the generator takes it: surfaces as block ids of `blocks`, building plans as
    /// indices of `library`. Fails with the reason when a surface names no block or a plan names
    /// no building plan. Only of content that validated.
    pub(crate) fn resolve(
        &self,
        blocks: &BlocksContent,
        library: Arc<CompiledLibrary>,
        player_body: Option<PlayerWalkBits>,
    ) -> Result<Map, String> {
        // The better road first: the one no other becomes, then what each becomes.
        let mut order = Vec::with_capacity(self.roads.len());
        let mut next =
            self.roads.keys().find(|&name| !self.roads.values().any(|road| road.otherwise.as_ref() == Some(name)));
        while let Some(name) = next {
            order.push(name);
            next = self.roads[name].otherwise.as_ref();
        }
        let road = |name: Option<&String>| name.map(|name| index(order.iter().copied(), name));
        let roads = order
            .iter()
            .map(|&name| {
                let content = &self.roads[name];
                let surface = &content.surface;
                Ok(Road {
                    half_width: content.half_width.into(),
                    rise: content.rise.into(),
                    cut: content.cut.into(),
                    tunnel: content.tunnel.into(),
                    surface: blocks
                        .id(surface)
                        .ok_or_else(|| format!("road {name}: surface names {surface}, which is no block"))?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let places = match self.places.as_ref() {
            None => None,
            Some(places) => {
                let kind = |name: &str| index(places.keys(), name);
                let crossroads = self.crossroads.as_ref().expect("validation asks for crossroads beside places");
                let spacing = self.spacing.expect("validation asks for spacing beside places");
                let mut kinds = Vec::with_capacity(places.len());
                for (name, place) in places {
                    let buildings = match &place.buildings {
                        None => None,
                        Some(b) => {
                            let owner = format!("place {name}");
                            Some(PlaceBuildings {
                                plot_step: i64::from(b.plot_step),
                                max_buildings: usize::from(b.max_buildings),
                                main_road_reach: i64::from(b.main_road_reach),
                                along_road: resolve_plan_weights(
                                    &owner,
                                    "buildings.along_road",
                                    &b.along_road,
                                    &library,
                                )?,
                                plans: resolve_plan_weights(&owner, "buildings.plans", &b.plans, &library)?,
                            })
                        }
                    };
                    kinds.push(PlaceKind {
                        level_radius: place.level_radius.into(),
                        rank: place.rank,
                        asks: road(place.asks.as_ref()),
                        buildings,
                    });
                }
                Some(Places {
                    kinds,
                    crossroads: Crossroads {
                        level_radius: crossroads.level_radius.into(),
                        asks: road(crossroads.asks.as_ref()),
                    },
                    spacing: Spacing {
                        least: spacing.least.into(),
                        more: spacing.more.into(),
                        stretch: spacing.stretch.into(),
                    },
                    centre: self
                        .centre
                        .as_ref()
                        .map(|centre| Centre { kind: kind(&centre.place), joined_by: road(centre.joined_by.as_ref()) }),
                })
            }
        };
        let lone = match self.lone.as_ref() {
            None => None,
            Some(lone) => {
                let mut plans = Vec::with_capacity(lone.len());
                for (name, kind) in lone {
                    let plan_idx = library
                        .plan_index(&kind.plan)
                        .ok_or_else(|| format!("lone {name}: plan names {}, which is no building plan", kind.plan))?;
                    plans.push(plan_idx);
                }
                Some(LoneKinds {
                    density: self.lone_density.expect("validation asks for a density beside lone").into(),
                    plans,
                })
            }
        };
        let countries = self
            .countries
            .iter()
            .map(|(name, country)| Country {
                home: country.home.map(i64::from),
                base: country.base.into(),
                octaves: country.octaves.map(i64::from),
                push: country.push.into(),
                settled: country.settled.into(),
                odds: self
                    .places
                    .iter()
                    .flat_map(|places| places.keys())
                    .map(|place| {
                        u16::try_from(country.sizes.get(place).copied().unwrap_or(0)).expect("odds are of 256")
                    })
                    .collect(),
                lone: self
                    .lone
                    .iter()
                    .flat_map(BTreeMap::values)
                    .scan(0, |sum, kind| {
                        *sum += u32::from(kind.odds.get(name).copied().unwrap_or(0));
                        Some(*sum)
                    })
                    .collect(),
            })
            .collect();
        let start = self.start.as_ref().map(|start| Start {
            country: index(self.countries.keys(), &start.country),
            calm: start.calm.into(),
            fade: start.fade.into(),
        });
        let way = self.way.map(|way| WayCosts {
            steep: way.steep.into(),
            across: way.across.into(),
            turn: way.turn.into(),
            lean: way.lean.into(),
            wild: way.wild.into(),
            climb: way.climb.into(),
        });
        let solid_blocks = Map::solid_bits_of(&blocks.table());
        Ok(Map {
            countries,
            blend: self.blend.into(),
            start,
            places,
            roads,
            way,
            lone,
            buildings: library,
            solid_blocks,
            player_body,
        })
    }
}
