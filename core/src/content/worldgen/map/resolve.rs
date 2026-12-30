use std::collections::BTreeMap;
use std::sync::Arc;

use super::MapContent;
use crate::content::BlocksContent;
use crate::movement::facets::Limit;
use crate::world::buildings::CompiledLibrary;
use crate::world::map::{
    Centre, Country, Crossroads, Layers, LoneKinds, MAX_LONE_SIDE, Map, PlaceBuildings, PlaceKind, Places, Road,
    Spacing, Start, WayCosts,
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
    fn resolve_roads(&self, blocks: &BlocksContent) -> Result<(Vec<&String>, Vec<Road>), String> {
        // The better road first: the one no other becomes, then what each becomes.
        let mut order = Vec::with_capacity(self.roads.len());
        let mut next =
            self.roads.keys().find(|&name| !self.roads.values().any(|road| road.otherwise.as_ref() == Some(name)));
        while let Some(name) = next {
            order.push(name);
            next = self.roads[name].otherwise.as_ref();
        }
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
                    surface: blocks.generated_id(surface).map_err(|why| format!("road {name}: surface names {why}"))?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok((order, roads))
    }

    fn resolve_places(&self, order: &[&String], library: &CompiledLibrary) -> Result<Option<Places>, String> {
        let Some(places) = self.places.as_ref() else {
            return Ok(None);
        };
        let road = |name: Option<&String>| name.map(|name| index(order.iter().copied(), name));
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
                        along_road: resolve_plan_weights(&owner, "buildings.along_road", &b.along_road, library)?,
                        plans: resolve_plan_weights(&owner, "buildings.plans", &b.plans, library)?,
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
        Ok(Some(Places {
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
        }))
    }

    fn resolve_lone(&self, library: &CompiledLibrary) -> Result<Option<LoneKinds>, String> {
        let Some(lone) = self.lone.as_ref() else {
            return Ok(None);
        };
        let mut plans = Vec::with_capacity(lone.len());
        for (name, kind) in lone {
            let plan_idx = library
                .plan_index(&kind.plan)
                .ok_or_else(|| format!("lone {name}: plan names {}, which is no building plan", kind.plan))?;
            // A square's list and its lone plots leave a building this much room, however it is turned.
            let [w, d] = library.max_padded_footprint(plan_idx);
            if w.max(d) > MAX_LONE_SIDE {
                return Err(format!(
                    "lone {name}: plan {} may take {w}x{d} voxels with its roof's overhang and its doors' \
                     approaches, and a building that stands alone takes at most {MAX_LONE_SIDE} a side",
                    kind.plan
                ));
            }
            plans.push(plan_idx);
        }
        Ok(Some(LoneKinds {
            density: self.lone_density.expect("validation asks for a density beside lone").into(),
            plans,
        }))
    }

    /// The countries in the order of their names, each with the layers it names, or those of `roles` where it names none.
    /// Its places stand on what it names for them, or on its own ground.
    fn resolve_countries(&self, blocks: &BlocksContent, roles: Layers) -> Result<Vec<Country>, String> {
        let layer = |name: &str, field: &str, block: Option<&String>, role| {
            block.map_or(Ok(role), |block| {
                blocks.generated_id(block).map_err(|why| format!("country {name}: {field} names {why}"))
            })
        };
        self.countries
            .iter()
            .map(|(name, country)| {
                let layers = Layers {
                    surface: layer(name, "surface", country.surface.as_ref(), roles.surface)?,
                    subsoil: layer(name, "subsoil", country.subsoil.as_ref(), roles.subsoil)?,
                };
                Ok(Country {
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
                    layers,
                    place_layers: Layers {
                        surface: layer(name, "place_surface", country.place_surface.as_ref(), layers.surface)?,
                        subsoil: layer(name, "place_subsoil", country.place_subsoil.as_ref(), layers.subsoil)?,
                    },
                })
            })
            .collect()
    }

    /// Resolves this map against `blocks` and `library`, binding road and country surfaces to block ids and
    /// building plan references (place mixes and lone kinds) to compiled plan indices.
    /// `roles` is what the ground of a country is made of that does not say.
    /// Fails with the reason when a surface names no block or a plan names no building plan.
    /// Only of content that validated.
    pub(crate) fn resolve(
        &self,
        blocks: &BlocksContent,
        library: Arc<CompiledLibrary>,
        roles: Layers,
        walk_limit: Option<Limit>,
    ) -> Result<Map, String> {
        let (order, roads) = self.resolve_roads(blocks)?;
        let places = self.resolve_places(&order, &library)?;
        let lone = self.resolve_lone(&library)?;
        let countries = self.resolve_countries(blocks, roles)?;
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
            bend_reach: way.bend_reach.into(),
            bend_length: way.bend_length.into(),
            bend: way.bend.into(),
        });
        let solid_blocks = Map::solid_bits_of(&blocks.table());
        Ok(Map {
            countries,
            blend: self.blend.into(),
            fray: self.fray.into(),
            start,
            places,
            roads,
            way,
            lone,
            buildings: library,
            solid_blocks,
            walk_limit,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::MapContent;
    use crate::content::buildings::Axis;
    use crate::world::buildings::{CompiledLibrary, CompiledStretch};

    #[test]
    fn a_lone_plan_that_may_pass_its_side_with_its_approaches_is_refused_by_name() {
        let map: MapContent = serde_json::from_value(json!({
            "countries": {"a:east": {"home": [96, 104], "base": 0, "octaves": [10, 10, 2, 0], "push": 77,
                                     "settled": 200, "sizes": {}}},
            "blend": 28,
            "fray": 6,
            "lone": {"a:shed": {"plan": "a:hut", "odds": {"a:east": 1}}},
            "lone_density": 20,
        }))
        .expect("the keys of a map");
        // A plan of `w` by `d` voxels with a door in front, and one behind where `behind`, each of which an
        // approach of 2 leads to; a stretch along `x` may widen it by 2 as often as `repeats`.
        let taken = |w: i32, d: i32, behind: bool, repeats: i32| {
            let mut library = CompiledLibrary::from_box_plans(&[("a:hut", w, d)]);
            if behind {
                let grid = &mut library.plans[0].storeys[0];
                let back = usize::try_from((d - 1) * w + w / 2).expect("a cell of the grid");
                grid[back - 1..=back].fill(2);
            }
            let stretch = CompiledStretch { axis: Axis::X, from: 1, width: 2, min_repeats: 0, max_repeats: repeats };
            library.plans[0].stretches.push(stretch);
            map.resolve_lone(&library).map(|_| ())
        };
        assert_eq!(taken(96, 94, false, 0), Ok(()));
        assert_eq!(taken(96, 92, true, 0), Ok(()));
        assert_eq!(taken(94, 92, true, 1), Ok(()));
        let cases = [
            (97, 8, false, 0, "97x10"),
            (8, 95, false, 0, "8x97"),
            (8, 96, true, 0, "8x100"),
            (96, 8, false, 1, "98x10"),
        ];
        for (w, d, behind, repeats, may) in cases {
            let why = format!(
                "lone a:shed: plan a:hut may take {may} voxels with its roof's overhang and its doors' approaches, \
                 and a building that stands alone takes at most 96 a side"
            );
            assert_eq!(taken(w, d, behind, repeats), Err(why), "{w}x{d} {behind} {repeats}");
        }
    }
}
