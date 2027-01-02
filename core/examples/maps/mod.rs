//! The maps that the oracles of the ground ask, for the port to Blood: the one that the content folder
//! `MORK_ORACLE_CONTENT` asks for, and any number of others that content may ask for, drawn over all that
//! `content::worldgen::map` takes. And how a map is written, which `core.world.map.Numbers` reads.
//!
//! None has buildings, whose port is a later piece. They are taken out before a square is made, and change nothing of
//! the rest.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "what is drawn lies within its bounds"
)]
#![allow(dead_code, reason = "no oracle uses all of it")]

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::{env, fs};

use mork_core::content::SharedContent;
use mork_core::world::buildings::CompiledLibrary;
use mork_core::world::coords::{MAX_Y, MIN_Y};
use mork_core::world::map::{
    BEND_LENGTHS, Centre, Country, Crossroads, Layers, MAX_BEND_REACH, MAX_BLEND, MAX_COUNTRIES, MAX_CUT, MAX_FADE,
    MAX_FRAY, MAX_HALF_WIDTH, MAX_LEVEL_RADIUS, MAX_PLACE_KINDS, MAX_ROADS, MAX_SPACING, MAX_STRETCH, MAX_TUNNEL_RISE,
    MAX_WAY_COST, Map, PlaceKind, Places, Road, SQUARE, Spacing, Square, Start, WayCosts,
};

pub const SEEDS: [u64; 8] = [1, 5, 42, 77_777, 0x6d6f_726b, 0xdead_beef_cafe, u64::MAX, 1 << 63];

/// The map, the rock under it, and how deep its subsoil goes.
#[derive(Clone)]
pub struct Ground {
    pub map: Map,
    pub rock: u16,
    pub subsoil_depth: i32,
}

/// The ground that the content asks for.
pub fn of_content() -> Result<Ground, Box<dyn Error>> {
    let folder = env::var("MORK_ORACLE_CONTENT").map_err(|_| "MORK_ORACLE_CONTENT names no compiled content")?;
    let content = SharedContent::load(Path::new(&folder))?;
    let mut map = content.map().ok_or("the content has no map")?;
    map.buildings = Arc::new(CompiledLibrary::default());
    map.lone = None;
    let worldgen = content.worldgen();
    Ok(Ground { map, rock: worldgen.rock, subsoil_depth: worldgen.shape.subsoil_depth })
}

pub fn write(file: &str, numbers: impl IntoIterator<Item = i64>) -> Result<(), Box<dyn Error>> {
    Ok(fs::write(file, numbers.into_iter().flat_map(i64::to_le_bytes).collect::<Vec<_>>())?)
}

/// Numbers drawn one after the other, always the same.
pub struct Draw(u64);

impl Draw {
    pub const fn new() -> Self {
        Self(0x6d6f_726b)
    }

    /// From `least` to `most`.
    pub const fn within(&mut self, least: i64, most: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        least + ((self.0 >> 16) % (most - least + 1) as u64) as i64
    }

    /// Once in `n` times.
    const fn once_in(&mut self, n: i64) -> bool {
        self.within(1, n) == 1
    }

    /// From `least` to `most`, and half the time no more than `often`.
    const fn often_within(&mut self, least: i64, often: i64, most: i64) -> i64 {
        let most = if self.once_in(2) { often } else { most };
        self.within(least, most)
    }

    /// One of `n` things, or none as often as each of them.
    fn maybe_of(&mut self, n: usize) -> Option<usize> {
        usize::try_from(self.within(-1, n as i64 - 1)).ok()
    }

    /// A cost of any size: as often under 2 as between any power of two and the next.
    fn cost(&mut self) -> i64 {
        let most = 1 << self.within(0, i64::from(MAX_WAY_COST.ilog2()));
        self.within(0, most)
    }

    /// A seed, and a square round the start, anywhere, or at one of the world's four ends, by turns.
    pub fn square(&mut self, turn: usize) -> (u64, Square) {
        let last = (1 << 30) / SQUARE;
        let square = match turn / SEEDS.len() % 3 {
            0 => [self.within(-12, 12), self.within(-12, 12)],
            1 => [self.within(-2_000, 2_000), self.within(-2_000, 2_000)],
            _ => {
                let along = self.within(-last, last);
                // Of the last square the world has only the first row of chunks (`MAX_CHUNK_XZ`), which is little to see.
                let out = if self.once_in(2) { -last } else { last - i64::from(!self.once_in(4)) };
                if turn.is_multiple_of(2) { [along, out] } else { [out, along] }
            }
        };
        (SEEDS[turn % SEEDS.len()], square)
    }

    fn layers(&mut self) -> Layers {
        Layers { surface: self.within(1, 30) as u16, subsoil: self.within(1, 30) as u16 }
    }

    fn country(&mut self, kinds: usize, homes: &mut Vec<[i64; 2]>) -> Country {
        let home = loop {
            let home = [self.within(0, 255), self.within(0, 255)];
            if !homes.contains(&home) {
                break home;
            }
        };
        homes.push(home);
        // Half are as gentle as where people live, and all together stay in the world's heights.
        let gentle = self.once_in(2);
        let octaves = if gentle { [40, 20, 6, 1] } else { [300, 160, 60, 6] }.map(|most| self.within(0, most));
        let base = self.within(-450, 450);
        let push = self.within(0, 10 * 256);
        assert!(base.abs() + octaves.iter().sum::<i64>() + 6 + 10 < i64::from(MAX_Y.min(-MIN_Y)));
        let mut left = 256;
        let mut odds: Vec<u16> = vec![0; kinds];
        for odds in &mut odds {
            *odds = self.within(0, left) as u16;
            left -= i64::from(*odds);
        }
        let layers = self.layers();
        let place_layers = if self.once_in(2) { layers } else { self.layers() };
        let settled = self.within(0, 255);
        Country { home, base, octaves, push, settled, odds, lone: Vec::new(), layers, place_layers }
    }

    fn road(&mut self) -> Road {
        let tunnel = if self.once_in(3) { 0 } else { self.within(36, 500) };
        Road {
            half_width: self.within(4, MAX_HALF_WIDTH),
            rise: self.within(1, if tunnel == 0 { 100 } else { MAX_TUNNEL_RISE }),
            cut: self.within(1, MAX_CUT),
            tunnel,
            surface: self.within(1, 30) as u16,
        }
    }

    fn places(&mut self, kinds: usize, roads: usize) -> Places {
        let kinds: Vec<PlaceKind> = (0..kinds)
            .map(|_| PlaceKind {
                level_radius: self.within(0, MAX_LEVEL_RADIUS),
                rank: self.within(0, 3) as u32,
                asks: self.maybe_of(roads),
                buildings: None,
            })
            .collect();
        let least = self.within(0, MAX_SPACING);
        let centre = Centre { kind: self.within(0, kinds.len() as i64 - 1) as usize, joined_by: self.maybe_of(roads) };
        Places {
            kinds,
            crossroads: Crossroads { level_radius: self.within(0, MAX_LEVEL_RADIUS), asks: self.maybe_of(roads) },
            spacing: Spacing { least, more: self.within(0, MAX_SPACING - least), stretch: self.within(0, MAX_STRETCH) },
            centre: if self.once_in(4) { None } else { Some(centre) },
        }
    }

    /// Any ground that content may ask for: now and then with nothing but countries, no start, no centres or no roads.
    pub fn ground(&mut self) -> Ground {
        let kinds = if self.once_in(10) { 0 } else { self.within(1, MAX_PLACE_KINDS as i64) as usize };
        let roads = if kinds == 0 || self.once_in(10) { 0 } else { self.within(1, MAX_ROADS as i64) as usize };
        let mut homes = Vec::new();
        let countries: Vec<_> =
            (0..self.within(1, MAX_COUNTRIES as i64)).map(|_| self.country(kinds, &mut homes)).collect();
        let calm = self.often_within(0, 20_000, MAX_FADE - 1);
        let start = Start {
            country: self.within(0, countries.len() as i64 - 1) as usize,
            calm,
            fade: self.within(calm + 1, MAX_FADE),
        };
        let places = (kinds > 0).then(|| self.places(kinds, roads));
        let way = WayCosts {
            steep: self.cost(),
            across: self.cost(),
            turn: self.cost(),
            lean: self.cost(),
            wild: self.cost(),
            climb: self.cost(),
            bend_reach: self.within(0, MAX_BEND_REACH),
            bend_length: self.within(BEND_LENGTHS[0], BEND_LENGTHS[1]),
            bend: self.cost(),
        };
        let map = Map {
            countries,
            blend: self.often_within(1, 64, MAX_BLEND),
            fray: self.often_within(0, 16, MAX_FRAY),
            start: if self.once_in(4) { None } else { Some(start) },
            places,
            roads: (0..roads).map(|_| self.road()).collect(),
            way: (roads > 0).then_some(way),
            lone: None,
            buildings: Arc::new(CompiledLibrary::default()),
            solid_blocks: [0; 4],
            walk_limit: None,
        };
        Ground { map, rock: self.within(1, 30) as u16, subsoil_depth: self.within(1, 16) as i32 }
    }
}

/// A number, or -1 for none.
pub fn maybe(n: Option<usize>) -> i64 {
    n.map_or(-1, |n| n as i64)
}

pub fn both(layers: Layers) -> [i64; 2] {
    [layers.surface, layers.subsoil].map(i64::from)
}

impl Ground {
    /// As `core.world.map.Numbers` reads it. What a map may go without has its numbers as zeros.
    pub fn numbers(&self) -> Vec<i64> {
        let map = &self.map;
        let mut out = vec![self.rock.into(), self.subsoil_depth.into()];
        out.extend([map.blend, map.fray, map.countries.len() as i64]);
        for country in &map.countries {
            out.extend(country.home);
            out.push(country.base);
            out.extend(country.octaves);
            out.extend([country.push, country.settled, country.odds.len() as i64]);
            out.extend(country.odds.iter().map(|&odds| i64::from(odds)));
            out.extend(both(country.layers));
            out.extend(both(country.place_layers));
        }
        out.push(maybe(map.start.map(|start| start.country)));
        out.extend(map.start.map_or([0; 2], |start| [start.calm, start.fade]));
        out.push(map.places.as_ref().map_or(0, |places| places.kinds.len() as i64));
        if let Some(places) = &map.places {
            for kind in &places.kinds {
                out.extend([kind.level_radius, kind.rank.into(), maybe(kind.asks)]);
            }
            out.extend([places.crossroads.level_radius, maybe(places.crossroads.asks)]);
            out.extend([places.spacing.least, places.spacing.more, places.spacing.stretch]);
            out.push(maybe(places.centre.map(|centre| centre.kind)));
            out.push(maybe(places.centre.and_then(|centre| centre.joined_by)));
        }
        out.push(map.roads.len() as i64);
        for road in &map.roads {
            out.extend([road.half_width, road.rise, road.cut, road.tunnel, road.surface.into()]);
        }
        out.extend(map.way.map_or([0; 9], |way| {
            let WayCosts { steep, across, turn, lean, wild, climb, bend_reach, bend_length, bend } = way;
            [steep, across, turn, lean, wild, climb, bend_reach, bend_length, bend]
        }));
        out
    }
}
