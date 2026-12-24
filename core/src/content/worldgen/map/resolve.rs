use std::collections::BTreeMap;

use super::MapContent;
use crate::content::BlocksContent;
use crate::world::map::{
    Centre, Country, Crossroads, LoneKinds, Map, PlaceKind, Places, Road, Spacing, Start, WayCosts,
};

/// The position of `name` among `names`, which validation found it in.
fn index<'a>(mut names: impl Iterator<Item = &'a String>, name: &str) -> usize {
    names.position(|other| other == name).expect("validation found every name the map gives")
}

impl MapContent {
    /// The map as the generator takes it, its surfaces as block ids of `blocks`. Fails with the reason
    /// when a surface names no block. Only of content that validated.
    pub(in crate::content) fn resolve(&self, blocks: &BlocksContent) -> Result<Map, String> {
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
            .collect::<Result<Vec<_>, String>>()?
            .into_iter()
            .collect();
        let places = self.places.as_ref().map(|places| {
            let kind = |name: &str| index(places.keys(), name);
            let crossroads = self.crossroads.as_ref().expect("validation asks for crossroads beside places");
            let spacing = self.spacing.expect("validation asks for spacing beside places");
            Places {
                kinds: places
                    .values()
                    .map(|place| PlaceKind {
                        level_radius: place.level_radius.into(),
                        rank: place.rank,
                        asks: road(place.asks.as_ref()),
                    })
                    .collect(),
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
            }
        });
        let lone = self.lone.as_ref().map(|lone| LoneKinds {
            density: self.lone_density.expect("validation asks for a density beside lone").into(),
            sides: lone.values().map(|kind| kind.sides.map(i64::from)).collect(),
        });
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
        Ok(Map { countries, blend: self.blend.into(), start, places, roads, way, lone })
    }
}
