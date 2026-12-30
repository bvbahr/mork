//! The `map` of `worldgen.json`: the countries, places and roads a world's map is worked out from. It may
//! be left out, and then there is no map. Names are only names: nothing follows from their order.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::identity::IdentityHasher;

mod resolve;
mod validate;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MapContent {
    pub countries: BTreeMap<String, CountryContent>,
    pub blend: i32,
    /// How far each side of a border between countries of unlike ground lies in patches in the other, in the steps
    /// `blend` counts; 0 is a hard cut.
    pub fray: i32,
    /// Without it the start is like anywhere else.
    pub start: Option<StartContent>,
    /// Without places there is no levelled ground, no road and no square to wait for.
    pub places: Option<BTreeMap<String, PlaceContent>>,
    pub crossroads: Option<CrossroadsContent>,
    pub spacing: Option<PlaceSpacingContent>,
    /// Without it there are no centres that must be, and no main roads.
    pub centre: Option<CentreContent>,
    #[serde(default)]
    pub roads: BTreeMap<String, RoadContent>,
    /// Given whenever roads are.
    pub way: Option<WayContent>,
    /// The kinds of building that stand alone in the country; without them none does. Given with
    /// `lone_density`, and only beside places.
    pub lone: Option<BTreeMap<String, LoneContent>>,
    /// How many of them there are on a square kilometre.
    pub lone_density: Option<i32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LoneContent {
    /// Building plan key (`<pack>:<plan>`).
    pub plan: String,
    /// How often this kind is the one in each country, by name, against the other kinds.
    #[serde(default)]
    pub odds: BTreeMap<String, u16>,
}

/// What a road pays on its way, in voxels of road beside its length. One set for all kinds, since a
/// road's way is sought before its kind is known.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WayContent {
    /// For a stage of 32 m that climbs 5 m, and by the square of the climb for any other.
    pub steep: i32,
    /// For a stage that moves 8 m aside, times the square of the number of such lanes.
    pub across: i32,
    /// For a move that changes by a lane, times the square of the change.
    pub turn: i32,
    /// What any road pays for arriving at its far place off the straight line, by the lane and squared, or off
    /// the bend that a main road shares there.
    pub lean: i32,
    /// What a main road pays over a link between places in country nobody settles, in 256ths of its length.
    pub wild: i32,
    /// What a main road pays for each voxel of height between two places.
    pub climb: i32,
    /// The farthest off its straight line, in voxels, that a link of `bend_length` voxels is laid out in a
    /// gentle bend; a shorter or longer one by the square of its length. 0 lays no bends.
    pub bend_reach: i32,
    pub bend_length: i32,
    /// What a road pays for a stage that leaves its bend. Nothing where `bend_reach` is 0.
    pub bend: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CountryContent {
    pub home: [i32; 2],
    pub base: i32,
    pub octaves: [i32; 4],
    pub push: i32,
    pub settled: i32,
    /// The chance in 256 of each kind of place, by name; the rest is a crossroads.
    #[serde(default)]
    pub sizes: BTreeMap<String, u32>,
    /// The block of its ground's skin; without it that of the roles, whether or not `subsoil` is given.
    pub surface: Option<String>,
    /// The block under the skin; without it that of the roles, whether or not `surface` is given.
    pub subsoil: Option<String>,
    /// The same two of the ground its places stand on, each without the other too; without one that of its own ground.
    /// Only a country that names some ground of its own names these.
    pub place_surface: Option<String>,
    pub place_subsoil: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartContent {
    pub country: String,
    pub calm: i32,
    pub fade: i32,
}

/// Building mix and plot spacing for one kind of place (`worldgen.map.places.*.buildings`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlaceBuildingsContent {
    /// Even grid step between candidate plot centres, in voxels (`8..=128`).
    pub plot_step: i32,
    /// Maximum buildings placed in a place of this kind (`1..=64`).
    pub max_buildings: u16,
    /// Distance past a road tread's edge (in voxels) inside which `along_road` plans are drawn.
    #[serde(default)]
    pub main_road_reach: i32,
    /// Weighted building plans drawn along the main road, keyed by `<pack>:<plan>`.
    #[serde(default)]
    pub along_road: BTreeMap<String, u16>,
    /// Weighted building plans drawn for all other plots, keyed by `<pack>:<plan>`.
    pub plans: BTreeMap<String, u16>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlaceContent {
    pub level_radius: i32,
    pub rank: u32,
    /// The road it wants to its neighbours; where two differ the better one is built.
    pub asks: Option<String>,
    /// Building plans and shares for this kind of place; `None` places no buildings here.
    #[serde(default)]
    pub buildings: Option<PlaceBuildingsContent>,
}

/// What a square holds where no place is drawn, or where one had to give way.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CrossroadsContent {
    pub level_radius: i32,
    pub asks: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlaceSpacingContent {
    pub least: i32,
    pub more: i32,
    pub stretch: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CentreContent {
    pub place: String,
    pub joined_by: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RoadContent {
    pub half_width: i32,
    pub rise: i32,
    pub cut: i32,
    pub tunnel: i32,
    pub surface: String,
    /// The road it becomes where the land is too steep for it; without it there is no road there.
    #[serde(rename = "else")]
    pub otherwise: Option<String>,
}

/// A value that may be left out, marked as to whether it is there.
fn optional<T>(into: &mut IdentityHasher, value: Option<&T>, feed: impl FnOnce(&mut IdentityHasher, &T)) {
    into.u32(u32::from(value.is_some()));
    if let Some(value) = value {
        feed(into, value);
    }
}

/// Named entries, their count first.
fn entries<T>(into: &mut IdentityHasher, map: &BTreeMap<String, T>, feed: impl Fn(&mut IdentityHasher, &T)) {
    into.u64(map.len() as u64);
    for (name, entry) in map {
        into.text(name);
        feed(into, entry);
    }
}

fn numbers<const N: usize>(into: &mut IdentityHasher, numbers: [i32; N]) {
    for number in numbers {
        into.u32(number.cast_unsigned());
    }
}

fn name(into: &mut IdentityHasher, name: &impl AsRef<str>) {
    into.text(name.as_ref());
}

impl MapContent {
    /// Its part of `worldgen.json`'s structural identity: all of it, as a map that differs anywhere is
    /// another world.
    pub(super) fn feed(&self, into: &mut IdentityHasher) {
        let Self { countries, blend, fray, start, places, crossroads, spacing, centre, roads, way, lone, lone_density } =
            self;
        optional(into, lone.as_ref(), |into, lone| {
            entries(into, lone, |into, LoneContent { plan, odds }| {
                into.text(plan);
                entries(into, odds, |into, &odds| into.u32(odds.into()));
            });
        });
        optional(into, lone_density.as_ref(), |into, &density| numbers(into, [density]));
        optional(into, way.as_ref(), |into, &way| {
            let WayContent { steep, across, turn, lean, wild, climb, bend_reach, bend_length, bend } = way;
            numbers(into, [steep, across, turn, lean, wild, climb, bend_reach, bend_length, bend]);
        });
        entries(into, countries, |into, country| {
            let CountryContent {
                home,
                base,
                octaves,
                push,
                settled,
                sizes,
                surface,
                subsoil,
                place_surface,
                place_subsoil,
            } = country;
            numbers(into, *home);
            numbers(into, [*base, *push, *settled]);
            numbers(into, *octaves);
            entries(into, sizes, |into, &odds| into.u32(odds));
            for block in [surface, subsoil, place_surface, place_subsoil] {
                optional(into, block.as_ref(), name);
            }
        });
        numbers(into, [*blend, *fray]);
        optional(into, start.as_ref(), |into, StartContent { country, calm, fade }| {
            into.text(country);
            numbers(into, [*calm, *fade]);
        });
        optional(into, places.as_ref(), |into, places| {
            entries(into, places, |into, PlaceContent { level_radius, rank, asks, buildings }| {
                numbers(into, [*level_radius]);
                into.u32(*rank);
                optional(into, asks.as_ref(), name);
                optional(into, buildings.as_ref(), |into, b| {
                    let PlaceBuildingsContent { plot_step, max_buildings, main_road_reach, along_road, plans } = b;
                    numbers(into, [*plot_step, *main_road_reach]);
                    into.u32(u32::from(*max_buildings));
                    entries(into, along_road, |into, &w| into.u32(u32::from(w)));
                    entries(into, plans, |into, &w| into.u32(u32::from(w)));
                });
            });
        });
        optional(into, crossroads.as_ref(), |into, CrossroadsContent { level_radius, asks }| {
            numbers(into, [*level_radius]);
            optional(into, asks.as_ref(), name);
        });
        optional(into, spacing.as_ref(), |into, &PlaceSpacingContent { least, more, stretch }| {
            numbers(into, [least, more, stretch]);
        });
        optional(into, centre.as_ref(), |into, CentreContent { place, joined_by }| {
            into.text(place);
            optional(into, joined_by.as_ref(), name);
        });
        entries(into, roads, |into, road| {
            let RoadContent { half_width, rise, cut, tunnel, surface, otherwise } = road;
            numbers(into, [*half_width, *rise, *cut, *tunnel]);
            into.text(surface);
            optional(into, otherwise.as_ref(), name);
        });
    }
}
