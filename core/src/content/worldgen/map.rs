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
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StartContent {
    pub country: String,
    pub calm: i32,
    pub fade: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlaceContent {
    pub level_radius: i32,
    pub rank: u32,
    /// The road it wants to its neighbours; where two differ the better one is built.
    pub asks: Option<String>,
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
        let Self { countries, blend, start, places, crossroads, spacing, centre, roads } = self;
        entries(into, countries, |into, country| {
            let CountryContent { home, base, octaves, push, settled, sizes } = country;
            numbers(into, *home);
            numbers(into, [*base, *push, *settled]);
            numbers(into, *octaves);
            entries(into, sizes, |into, &odds| into.u32(odds));
        });
        numbers(into, [*blend]);
        optional(into, start.as_ref(), |into, StartContent { country, calm, fade }| {
            into.text(country);
            numbers(into, [*calm, *fade]);
        });
        optional(into, places.as_ref(), |into, places| {
            entries(into, places, |into, PlaceContent { level_radius, rank, asks }| {
                numbers(into, [*level_radius]);
                into.u32(*rank);
                optional(into, asks.as_ref(), name);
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
