//! The costliest squares a search found: what the reference machine is timed on and the tests hold under
//! the caps, and the maps they are of (task/map-squares).

use super::{
    Centre, Country, Crossroads, LoneKinds, MAX_LONE_DENSITY, MAX_LONE_SIDE, Map, PlaceKind, Places, Road, Spacing,
    Start, WayCosts,
};

/// The countries the maps here are made of: five as a game has them, then three more, each the fifth's land
/// at a home of its own, so that a map may have as many as load.
const COUNTRIES: [Land; 8] = [
    ([96, 104], 0, [10, 10, 2, 0], 77, 200, [166, 90, 0]),
    ([154, 104], 24, [26, 30, 7, 1], 115, 120, [145, 35, 0]),
    ([84, 200], -4, [8, 14, 20, 3], 190, 50, [69, 6, 0]),
    ([152, 192], 32, [26, 34, 16, 3], 230, 60, [83, 7, 0]),
    ([212, 128], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([40, 40], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([220, 40], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
    ([40, 220], 190, [150, 96, 24, 3], 230, 20, [30, 0, 0]),
];
/// A country's home, base, octaves, push, how settled it is and its odds of the kinds of place.
type Land = ([i64; 2], i64, [i64; 4], i64, i64, [u16; 3]);

/// What a map here differs by from the plain one: three kinds of place in five countries, the last kind each
/// region's centre, roads of three kinds with tunnels, and a lone building of the largest size wanted on
/// every plot that content can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Content {
    /// Which of the countries it has.
    pub countries: &'static [usize],
    /// Every octave of every country, in percent.
    pub relief: i64,
    pub blend: i64,
    /// Every road's cut, rise, tunnel and half width, where one is given for all.
    pub cut: Option<i64>,
    pub rise: Option<i64>,
    pub tunnel: Option<i64>,
    pub half_width: Option<i64>,
    pub spacing: [i64; 2],
    pub way: WayCosts,
}

impl Content {
    pub const PLAIN: Self = Self {
        countries: &[0, 1, 2, 3, 4],
        relief: 100,
        blend: 28,
        cut: None,
        rise: None,
        tunnel: None,
        half_width: None,
        spacing: [900, 1000],
        way: WayCosts { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 },
    };

    pub fn map(&self) -> Map {
        let mut map = plain();
        map.countries = self
            .countries
            .iter()
            .map(|&i| {
                let mut country = country(COUNTRIES[i]);
                country.octaves = country.octaves.map(|octave| octave * self.relief / 100);
                country.lone = vec![1];
                country
            })
            .collect();
        map.blend = self.blend;
        for road in &mut map.roads {
            road.cut = self.cut.unwrap_or(road.cut);
            road.rise = self.rise.unwrap_or(road.rise);
            road.tunnel = self.tunnel.unwrap_or(road.tunnel);
            road.half_width = self.half_width.unwrap_or(road.half_width);
        }
        let places = map.places.as_mut().expect("the plain map has places");
        [places.spacing.least, places.spacing.more] = self.spacing;
        map.way = Some(self.way);
        // A start names a country, which a map need not have.
        map.start = map.start.filter(|start| start.country < map.countries.len());
        map.lone = Some(LoneKinds { density: MAX_LONE_DENSITY, sides: vec![[MAX_LONE_SIDE; 2]] });
        map
    }
}

fn country((home, base, octaves, push, settled, odds): Land) -> Country {
    Country { home, base, octaves, push, settled, odds: odds.to_vec(), lone: Vec::new() }
}

/// The plain map, without lone buildings.
pub(super) fn plain() -> Map {
    let kind = |level_radius, rank, asks| PlaceKind { level_radius, rank, asks: Some(asks) };
    let road = |half_width, rise, surface| Road { half_width, rise, cut: 32, tunnel: 500, surface };
    Map {
        countries: COUNTRIES[..5].iter().copied().map(country).collect(),
        blend: Content::PLAIN.blend,
        start: Some(Start { country: 0, calm: 1024, fade: 6144 }),
        places: Some(Places {
            kinds: vec![kind(48, 1, 2), kind(112, 2, 1), kind(256, 3, 1)],
            crossroads: Crossroads { level_radius: 16, asks: Some(2) },
            spacing: Spacing { least: 900, more: 1000, stretch: 12 },
            centre: Some(Centre { kind: 2, joined_by: Some(0) }),
        }),
        roads: vec![road(7, 9, 1), road(5, 14, 1), road(4, 22, 2)],
        way: Some(Content::PLAIN.way),
        lone: None,
    }
}
