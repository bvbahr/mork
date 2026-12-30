//! What the ground of a column is made of: the layers its nearest country names, for its places where it is one's and
//! for the open land elsewhere. Where the next country of other ground is hardly farther, either may have the column,
//! in patches. A border is drawn by the column, and most chunks lie nowhere near one, so [`List::layers_about`]
//! answers for many columns at once where it can prove that each would answer the same.

use super::noise::{self, Uncached};
use super::{Country, Layers, List, MARGIN, MAX_COUNTRIES, MAX_LEVEL_RADIUS, Map, Q};

/// The most a slow field changes over a step along both axes at once, rounded up: it is a third of two parts of a noise
/// in cells of 4096 voxels and one in cells of 2048, which change by at most twice their range, 65280, over a cell
/// gone through so ([`noise::ragged_change`]), `65280 * 2 * (2 / 4096 + 1 / 2048) / 3 = 42.5`.
const FIELD_SLOPE: i64 = 43;
/// The most that rounding adds between two columns: a noise loses under 1 to each axis' ease and 1 to its own
/// division, so two differ by 6 more than unrounded ones, as does their mean, which rounds once itself.
const FIELD_ROUNDING: i64 = 7;

/// How far past a place's level ground its own layers go, in voxels, and how much farther or less far by the edge's
/// lobes: 2 to 10 m. Every building of a place stands on its level ground.
const PLACE_PAST: i64 = 12;
const PLACE_LOBES: i64 = 8;

/// What is known of the layers of many columns at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// All of them have these.
    One(Layers),
    /// The edge of a place goes through them: those of the place have the one, the others the other.
    Edge { place: Layers, land: Layers },
    /// Each has to be asked.
    Unknown,
}

impl Country {
    const fn layers_of(&self, in_place: bool) -> Layers {
        if in_place { self.place_layers } else { self.layers }
    }
}

impl List {
    /// What the ground of column `(x, z)` of this square, or of one a voxel past it, is made of, however steep it is
    /// there: what its country names ([`Map::layers_at`]), for its places or for the rest of it. The one place that
    /// chooses it, for whoever makes a chunk, a coarse one, or a voxel of either.
    pub fn layers(&self, map: &Map, seed: u64, x: i64, z: i64) -> Layers {
        map.layers_at(seed, [x, z], self.in_place(seed, [x, z]))
    }

    /// What is known at once of every column from `reach` before `middle` to `reach` after it on both axes.
    pub fn layers_about(&self, map: &Map, seed: u64, middle: [i64; 2], reach: i64) -> About {
        let of = |in_place| map.layers_about(seed, middle, reach, in_place);
        match self.in_place_about(middle, reach) {
            Some(in_place) => of(in_place).map_or(About::Unknown, About::One),
            None => match (of(true), of(false)) {
                (Some(place), Some(land)) if place == land => About::One(land),
                (Some(place), Some(land)) => About::Edge { place, land },
                _ => About::Unknown,
            },
        }
    }

    /// The same of some of the columns that `about` is of, where it leaves something open.
    pub fn layers_within(&self, map: &Map, seed: u64, about: About, middle: [i64; 2], reach: i64) -> About {
        match about {
            About::One(_) => about,
            About::Edge { place, land } => self
                .in_place_about(middle, reach)
                .map_or(about, |in_place| About::One(if in_place { place } else { land })),
            About::Unknown => self.layers_about(map, seed, middle, reach),
        }
    }

    /// What `about` says of one of its columns, for less than [`Self::layers`] asks, if it does.
    pub fn layers_by(&self, seed: u64, about: About, at: [i64; 2]) -> Option<Layers> {
        match about {
            About::One(layers) => Some(layers),
            About::Edge { place, land } => Some(if self.in_place(seed, at) { place } else { land }),
            About::Unknown => None,
        }
    }

    /// The middle of the square's own place and how far its level ground goes, in voxels. Where roads only cross, the
    /// ground is the country's.
    fn place_middle(&self) -> Option<([i64; 2], i64)> {
        self.own_place().filter(|place| !place.crossroads).map(|place| (place.at, place.level_radius))
    }

    /// Whether a column has the layers of the square's place. No other square's place is asked: the layers of each end
    /// inside its square ([`most_edge`]).
    fn in_place(&self, seed: u64, at: [i64; 2]) -> bool {
        let Some((middle, level)) = self.place_middle() else { return false };
        let away = (0..2).map(|axis| (at[axis] - middle[axis]).pow(2)).sum::<i64>();
        if away <= least_edge(level).pow(2) {
            return true;
        }
        if away > most_edge(level).pow(2) {
            return false;
        }
        let edge = (level + PLACE_PAST) * Q
            + PLACE_LOBES * Q * noise::ragged(seed, noise::PLACE_EDGE, at[0], at[1]) / noise::MIDDLE;
        away * Q * Q <= edge.pow(2)
    }

    /// [`Self::in_place`] for every column at most `reach` from `middle` on both axes, if it is surely one answer.
    fn in_place_about(&self, middle: [i64; 2], reach: i64) -> Option<bool> {
        let Some((place, level)) = self.place_middle() else { return Some(false) };
        let off = [0, 1].map(|axis| (middle[axis] - place[axis]).abs());
        let farthest = off.map(|off| (off + reach).pow(2)).iter().sum::<i64>();
        let nearest = off.map(|off| (off - reach).max(0).pow(2)).iter().sum::<i64>();
        if farthest <= least_edge(level).pow(2) {
            Some(true)
        } else {
            (nearest > most_edge(level).pow(2)).then_some(false)
        }
    }
}

/// The least and the most a place's layers go from its middle in any direction. A place keeps [`MARGIN`] from its
/// square's edge, so within less than that its ground is off the square's outermost column, which the square beside is
/// asked for too, for the owner of a sliver.
const fn least_edge(level: i64) -> i64 {
    within_square(level + PLACE_PAST - PLACE_LOBES)
}

const fn most_edge(level: i64) -> i64 {
    within_square(level + PLACE_PAST + PLACE_LOBES)
}

const fn within_square(edge: i64) -> i64 {
    if edge < MARGIN { edge } else { MARGIN - 1 }
}

const _: () = assert!(most_edge(MAX_LEVEL_RADIUS) < MARGIN, "a place's ground is off its square's outermost column");

impl Map {
    /// The layers of a column of a place, or of the open land: those of its nearest country, or, where the nearest of
    /// other ground is less than `fray` farther, those of the one that [`Self::lean`] leaves nearer. So a border goes
    /// in and out, with patches of each ground in the other, and one of alike ground stays none.
    fn layers_at(&self, seed: u64, at: [i64; 2], in_place: bool) -> Layers {
        let (away, nearest) = self.nearest_and_away(&mut Uncached, seed, at[0], at[1]);
        let layers = self.countries[nearest].layers_of(in_place);
        let Some(other) = self.nearest_of_other(&away, layers, in_place) else { return layers };
        let farther = away[other] - away[nearest];
        if farther < self.fray * Q && farther + self.lean(seed, at, [nearest, other], in_place) < 0 {
            self.countries[other].layers_of(in_place)
        } else {
            layers
        }
    }

    /// The nearest country whose layers are not these, by how far away each is.
    fn nearest_of_other(&self, away: &[i64; MAX_COUNTRIES], layers: Layers, in_place: bool) -> Option<usize> {
        (0..self.countries.len())
            .filter(|&of| self.countries[of].layers_of(in_place) != layers)
            .min_by_key(|&of| away[of])
    }

    /// How much farther the second of two countries counts as at a column than it is: `fray` at most, and less than
    /// nothing where the column leans to it. The other way round it is the same but for its sign, whichever countries
    /// of the two grounds are asked for, so both sides of a border draw one line.
    fn lean(&self, seed: u64, at: [i64; 2], between: [usize; 2], in_place: bool) -> i64 {
        let [first, second] = between.map(|of| {
            let layers = self.countries[of].layers_of(in_place);
            self.countries.iter().position(|country| country.layers_of(in_place) == layers)
        });
        let lean = self.fray * Q * noise::ragged(seed, noise::PATCHES, at[0], at[1]) / noise::MIDDLE;
        if first < second { lean } else { -lean }
    }

    /// The layers of every column from `reach` before `middle` to `reach` after it on both axes, if all of them are of a
    /// place or none is, where one answer holds for all, and `None` where that is not sure.
    ///
    /// It is judged at the middle alone. Each field differs at a column by at most [`Self::field_change`] from there,
    /// the distance to a country's home by √2 of that, and how much farther one home is than another by twice as much
    /// again, and the 2 that rounding the two distances down takes: that is `doubt`. So a country that lies farther
    /// than the nearest by more than `doubt` and `fray` has none of the columns. Only countries with other layers than
    /// the nearest's have to lie so far: a border of two that share theirs is none here.
    ///
    /// Where just one other ground lies nearer than that, a column goes to the one that is nearer with [`Self::lean`]
    /// counted in, which changes little over a few columns.
    fn layers_about(&self, seed: u64, middle: [i64; 2], reach: i64, in_place: bool) -> Option<Layers> {
        let first = self.countries[0].layers_of(in_place);
        if self.countries.iter().all(|country| country.layers_of(in_place) == first) {
            return Some(first);
        }
        let (away, nearest) = self.nearest_and_away(&mut Uncached, seed, middle[0], middle[1]);
        let layers = self.countries[nearest].layers_of(in_place);
        let other = self.nearest_of_other(&away, layers, in_place)?;
        let others = self.countries[other].layers_of(in_place);
        let farther = away[other] - away[nearest];
        let (change, fray) = (self.field_change(middle, reach), self.fray * Q);
        let doubt = noise::isqrt(8 * change * change) + 1 + 2;
        if farther >= doubt + fray {
            return Some(layers);
        }
        // Rounding takes under 1 of each of the two leans.
        let unsure = doubt + fray * noise::ragged_change(reach) / noise::MIDDLE + 2;
        let third = self.countries.iter().zip(away).any(|(country, off)| {
            ![layers, others].contains(&country.layers_of(in_place)) && off < away[nearest] + doubt + fray
        });
        if third || farther + fray < unsure {
            return None;
        }
        let ahead = farther + self.lean(seed, middle, [nearest, other], in_place);
        (ahead.abs() >= unsure).then_some(if ahead > 0 { layers } else { others })
    }

    /// The most either field differs between `middle` and a column at most `reach` from it on both axes. Near the
    /// world's start the pull to the start's country adds to it: a field lies at most 65280 from that country's, and
    /// the pull lets go of it evenly with the way out, from none to all of it between `calm` and `fade`.
    fn field_change(&self, middle: [i64; 2], reach: i64) -> i64 {
        let own = reach * FIELD_SLOPE + FIELD_ROUNDING;
        let Some(start) = self.start.filter(|start| middle[0].abs().max(middle[1].abs()) < start.fade + reach) else {
            return own;
        };
        // The way between the two, under 3/2 reach, in 256ths and with what rounding the distance takes.
        let way = 3 * reach * Q / 2 + 1;
        // The pull's own division rounds down, and so does the shift that lays it on the field.
        let fade = (start.fade - start.calm) * Q;
        own + (way * 65536 + fade - 1) / fade + 1 + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::base_shared;
    use crate::world::map::{Builder, SQUARE, Start};

    /// Content's map, and ones whose start pulls harder and on a border.
    fn maps() -> Vec<Map> {
        let map = base_shared().map().expect("base content has a map");
        let pulled = |country, calm, fade| Map { start: Some(Start { country, calm, fade }), ..map.clone() };
        vec![pulled(0, 100, 2_000), pulled(3, 0, 300), pulled(1, 5_000, 40_000), map_of_three_grounds(), map]
    }

    fn open_land(map: &Map, seed: u64, x: i64, z: i64) -> Layers {
        map.layers_at(seed, [x, z], false)
    }

    /// Content's map with a third ground: that of its mountains, which else share the crags'.
    fn map_of_three_grounds() -> Map {
        let mut map = base_shared().map().expect("base content has a map");
        let rock = map.countries.iter_mut().rfind(|country| country.layers != country.place_layers).expect("rock");
        rock.layers = Layers { surface: 203, subsoil: 204 };
        map
    }

    /// The short way is never wrong: where it gives one answer for a chunk or a cell, each column of it gives the
    /// same. Judged along lines over the borders, where it is nearest to being wrong.
    #[test]
    fn one_answer_for_many_columns_is_the_answer_of_each() {
        let (mut one, mut none, mut near) = (0, 0, 0);
        for (map, seed) in maps().iter().flat_map(|map| [5, 42, 77_777].map(|seed| (map, seed))) {
            for reach in [8, 2, 1] {
                for (line, along) in (0..24).flat_map(|line| (-240..240).map(move |along| (line, along))) {
                    let [along, across] = [along * 2 * reach + 7, (line - 12) * if line % 2 == 0 { 97 } else { 1_511 }];
                    let middle = if line % 4 < 2 { [along, across] } else { [across, along] };
                    let Some(layers) = map.layers_about(seed, middle, reach, false) else {
                        none += 1;
                        continue;
                    };
                    one += 1;
                    // All of its columns are asked where the ground is another not far off, which is where it matters.
                    let another = [[-20, 0], [20, 0], [0, -20], [0, 20]].into_iter().any(|out| {
                        let [x, z] = [0, 1].map(|axis| middle[axis] + out[axis] * reach);
                        open_land(map, seed, x, z) != layers
                    });
                    if !another {
                        continue;
                    }
                    near += 1;
                    for [dx, dz] in (-reach..=reach).flat_map(|dz| (-reach..=reach).map(move |dx| [dx, dz])) {
                        let [x, z] = [middle[0] + dx, middle[1] + dz];
                        assert_eq!(
                            open_land(map, seed, x, z),
                            layers,
                            "[{x}, {z}] about {middle:?} by {reach}, seed {seed}"
                        );
                    }
                }
            }
        }
        assert!(
            one > 10_000 && none > 1_000 && near > 1_000,
            "{one} with one answer, {near} near a border, {none} without"
        );
    }

    /// What the answer rests on: no field changes by more than is reckoned, and by not so much less that the
    /// reckoning would hold of anything.
    #[test]
    fn a_field_changes_no_more_than_is_reckoned() {
        for map in maps() {
            let mut most = 0;
            for i in 0..60_000_i64 {
                let drawn = noise::draw(9, 77, [i, -i]);
                let middle = [drawn as i32, (drawn >> 32) as i32].map(|n| i64::from(n) >> 16);
                let reach = [1, 2, 8][i as usize % 3];
                let from = map.climate(5, middle[0], middle[1]);
                let reckoned = map.field_change(middle, reach);
                for [x, z] in [[-1, -1], [-1, 1], [1, -1], [1, 1]].map(|way| [0, 1].map(|n| middle[n] + way[n] * reach))
                {
                    let to = map.climate(5, x, z);
                    let changed = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
                    assert!(changed <= reckoned, "{changed} of {reckoned} from {middle:?} to [{x}, {z}]");
                    most = most.max(100 * changed / reckoned);
                }
            }
            assert!(most > 25, "at most {most} % of what is reckoned");
        }
    }

    /// A map whose countries are all of the same has one answer everywhere, and a border of two that share their
    /// layers is none.
    #[test]
    fn only_a_border_of_unlike_ground_is_asked_column_by_column() {
        let mut map = base_shared().map().expect("base content has a map");
        let border = (0..100_000)
            .map(|i| [i * 8, 40])
            .find(|&at| map.layers_about(5, at, 8, false).is_none())
            .expect("a border of unlike ground on the way out");
        let [grass, rock] = [0, 1].map(|of| {
            let layers = |country: &crate::world::map::Country| country.layers;
            let first = layers(&map.countries[map.nearest_country(5, border[0], border[1])]);
            map.countries
                .iter()
                .map(layers)
                .find(|&layers| (layers == first) == (of == 0))
                .expect("two kinds of ground")
        });
        assert_ne!(grass, rock);
        map.countries.iter_mut().for_each(|country| country.layers = rock);
        assert_eq!(map.layers_about(5, border, 8, false), Some(rock));
    }

    /// The squares round the start whose places stand on other ground than the land round them, with their lists: each
    /// place's kind, once for every seed.
    fn places_of_other_ground(map: &Map) -> Vec<(u64, List)> {
        let (mut builder, mut found) = (Box::new(Builder::new()), Vec::<(u64, List)>::new());
        for seed in [5, 42] {
            let mut kinds = Vec::new();
            let all = map.places.as_ref().expect("a map with places").kinds.len();
            for square in (-9..9).flat_map(|z| (-9..9).map(move |x| [x, z])) {
                if kinds.len() == all {
                    break;
                }
                let mut list = List::new();
                builder.build(map, seed, square, &mut list);
                let place = list.own_place().expect("a map with places");
                let country = &map.countries[map.nearest_country(seed, place.at[0], place.at[1])];
                if country.layers != country.place_layers && !place.crossroads && !kinds.contains(&place.kind) {
                    kinds.push(place.kind);
                    found.push((seed, list));
                }
            }
        }
        found
    }

    /// Content's map, its rock's places on a ground that no country has, so that nothing but the country's own word
    /// can have put it there, and of every kind.
    fn map_of_places() -> Map {
        let mut map = base_shared().map().expect("base content has a map");
        for country in map.countries.iter_mut().filter(|country| country.layers != country.place_layers) {
            country.place_layers = Layers { surface: 201, subsoil: 202 };
            country.odds.fill(80);
        }
        map
    }

    /// Holds the ground a list tells of a column against the countries themselves: it is of one less than `fray` farther
    /// than the nearest, and the nearest's own where none so near has another. It is what that country names for its
    /// places, or for the rest of it, and never the one for the other. Whether it is another's than the nearest's.
    fn ground_of_one_near(map: &Map, seed: u64, at: [i64; 2], in_place: bool, here: Layers) -> bool {
        let (off, nearest) = farther(map, seed, at);
        let named = |country: &Country| if in_place { country.place_layers } else { country.layers };
        let own = named(&map.countries[nearest]);
        let near = map.countries.iter().zip(off).filter(|&(_, off)| off < map.fray * Q);
        let mut near = near.map(|(country, _)| named(country));
        assert!(here == own || near.any(|ground| ground == here), "{at:?} has {here:?}, and no country near does");
        here != own
    }

    /// A border goes through a place as it does through the land outside it: between what the two countries name for
    /// their places, in patches of each in the other. No country's bare ground shows inside.
    #[test]
    fn a_border_through_a_place_lies_in_patches_of_what_places_stand_on() {
        let mut map = map_of_places();
        for (of, country) in (0..).zip(&mut map.countries) {
            country.place_layers = Layers { surface: 201 + of, subsoil: 211 + of };
            country.odds.fill(80);
        }
        let (mut builder, mut places, mut others) = (Box::new(Builder::new()), 0, 0);
        // Of 48 by 48 squares, in steps that share no factor with their number, so that they lie all over.
        for square in (0..48 * 48).map(|i| i * 1_237 % (48 * 48)).map(|i| [i % 48 - 24, i / 48 - 24]) {
            if places == 30 {
                break;
            }
            // A square's middle tells, for less than its list asks, whether a border may go through its place.
            let (off, nearest) = farther(&map, SEED, square.map(|n| n * SQUARE + SQUARE / 2));
            if (0..map.countries.len()).all(|of| of == nearest || off[of] > 8 * map.fray * Q) {
                continue;
            }
            let mut list = List::new();
            builder.build(&map, SEED, square, &mut list);
            let Some((middle, level)) = list.place_middle() else { continue };
            let mut in_this = 0;
            for step in (-40..=40).flat_map(|z| (-40..=40).map(move |x| [x, z])) {
                let at = [0, 1].map(|axis| middle[axis] + step[axis] * (level + 4) / 40);
                let away = (0..2).map(|axis| (at[axis] - middle[axis]).pow(2)).sum::<i64>();
                if away < (level + 4).pow(2) {
                    let here = list.layers(&map, SEED, at[0], at[1]);
                    in_this += usize::from(ground_of_one_near(&map, SEED, at, true, here));
                }
            }
            places += usize::from(in_this > 0);
            others += in_this;
        }
        assert!(places == 30 && others > 500, "{others} columns of {places} places have the farther country's ground");
    }

    /// A place stands on what its country names for places, all of its level ground and a little more, with a ragged
    /// edge, and the land round it is the country's.
    #[test]
    fn a_place_stands_on_the_ground_its_country_names_for_places() {
        let map = map_of_places();
        let places = places_of_other_ground(&map);
        assert!(places.len() > 4, "{} places on rock", places.len());
        for (seed, list) in &places {
            let (middle, level) = list.place_middle().expect("a place");
            let mut edges = Vec::new();
            for ray in 0..64 {
                let way = [(ray * 3 % 64) - 32, if ray % 2 == 0 { 32 } else { -32 }];
                let way = if ray % 4 < 2 { way } else { [way[1], way[0]] };
                let (mut edge, mut last) = (0, None);
                for step in 0..12 * (level + 30) {
                    let at = [0, 1].map(|axis| middle[axis] + way[axis] * step / 256);
                    // A step is an eighth of a voxel: most land in the column just asked.
                    if last.replace(at) == Some(at) {
                        continue;
                    }
                    let away = noise::isqrt((0..2).map(|axis| (at[axis] - middle[axis]).pow(2)).sum());
                    let here = list.layers(&map, *seed, at[0], at[1]);
                    if away < level + 4 {
                        ground_of_one_near(&map, *seed, at, true, here);
                    } else if away > level + 20 {
                        ground_of_one_near(&map, *seed, at, false, here);
                    }
                    if here.surface == 201 {
                        edge = edge.max(away - level);
                    }
                }
                edges.push(edge);
            }
            let (least, most) = (edges.iter().min().expect("rays"), edges.iter().max().expect("rays"));
            assert!(most - least >= 6, "the edge of {middle:?} lies {least} to {most} past its level ground");
        }
    }

    /// The same for many columns at once, over the whole of a place and past its edge.
    #[test]
    fn one_answer_at_a_place_is_the_answer_of_each_column() {
        let map = map_of_places();
        for (seed, list) in &places_of_other_ground(&map) {
            let (middle, level) = list.place_middle().expect("a place");
            for reach in [8, 2, 1] {
                let (mut place, mut land, mut edge) = (0, 0, 0);
                let out = (level + 60) / (2 * reach);
                for step in (-out..=out).flat_map(|z| (-out..=out).map(move |x| [x, z])) {
                    let at = [0, 1].map(|axis| middle[axis] + 5 + step[axis] * 2 * reach);
                    // Every box that can meet the ragged edge, 4 to 20 past the level ground, and one in seven of
                    // the rest: deep in the place and far out on the land the answers are all alike.
                    let away = noise::isqrt((0..2).map(|axis| (at[axis] - middle[axis]).pow(2)).sum());
                    if (away - level - 12).abs() > 24 + 2 * reach && (step[0] + 3 * step[1]).rem_euclid(7) != 0 {
                        continue;
                    }
                    let about = list.layers_about(&map, *seed, at, reach);
                    match about {
                        About::One(layers) if layers.surface == 201 => place += 1,
                        About::One(_) => land += 1,
                        About::Edge { .. } => edge += 1,
                        About::Unknown => continue,
                    }
                    for [dx, dz] in (-reach..=reach).flat_map(|dz| (-reach..=reach).map(move |dx| [dx, dz])) {
                        let [x, z] = [at[0] + dx, at[1] + dz];
                        let layers = Some(list.layers(&map, *seed, x, z));
                        assert_eq!(list.layers_by(*seed, about, [x, z]), layers, "[{x}, {z}] about {at:?} by {reach}");
                        let half = reach / 2;
                        let part = [0, 1].map(|axis| at[axis] + [dx, dz][axis].signum() * half);
                        if [x, z].iter().zip(part).all(|(n, part)| (n - part).abs() <= half) {
                            let part = list.layers_within(&map, *seed, about, part, half);
                            assert_eq!(list.layers_by(*seed, part, [x, z]), layers, "[{x}, {z}] in a part of {at:?}");
                        }
                    }
                }
                assert!(place > 8 && land > 8 && edge > 8, "{place} of the place, {land} not, {edge} on its edge");
            }
        }
    }

    /// However large a place is and however near its square's edge, its ground ends before the square's outermost
    /// column. So the list of the square beside, which knows nothing of the place and is asked for a sliver's owner one
    /// voxel past its own, says the same of every column along the edge.
    #[test]
    fn two_squares_tell_the_same_of_the_columns_along_their_edge() {
        let mut map = map_of_places();
        map.countries.iter_mut().for_each(|country| country.place_layers = Layers { surface: 201, subsoil: 202 });
        let (seed, mut list) = places_of_other_ground(&map).pop().expect("a place on rock");
        let corner = list.square.map(|n| n * SQUARE);
        let mut builder = Box::new(Builder::new());
        let beside = [[-1, 0], [1, 0], [0, -1], [0, 1]].map(|way| {
            let mut beside = List::new();
            builder.build(&map, seed, [0, 1].map(|axis| list.square[axis] + way[axis]), &mut beside);
            (way, beside)
        });
        for corner_of in [[0, 0], [1, 0], [0, 1], [1, 1]] {
            let at = corner_of.map(|high| if high == 0 { MARGIN } else { SQUARE - MARGIN - 1 });
            list.places[4].at = at.map(|n| i32::try_from(n * Q).expect("in the square"));
            list.places[4].level_radius = u16::try_from(MAX_LEVEL_RADIUS).expect("small");
            let of_place = |x: i64, z: i64| list.in_place(seed, [corner[0] + x, corner[1] + z]);
            for (way, beside) in &beside {
                // The outermost column of this square and the first of the one beside it, all along the edge.
                for (along, out) in (0..SQUARE).flat_map(|along| [(along, 0), (along, 1)]) {
                    let [x, z] = [0, 1].map(|axis| match way[axis] {
                        0 => corner[axis] + along,
                        1 => corner[axis] + SQUARE - 1 + out,
                        _ => corner[axis] - out,
                    });
                    let told = [&list, beside].map(|list| list.layers(&map, seed, x, z));
                    assert_eq!(told[0], told[1], "[{x}, {z}], the place at {at:?} and the square {way:?} of it");
                }
            }
            let near = |high: i64| if high == 0 { 1 } else { SQUARE - 2 };
            let sides = [[at[0], near(corner_of[1])], [near(corner_of[0]), at[1]]];
            assert!(
                sides.into_iter().all(|[x, z]| of_place(x, z)),
                "a place at {at:?} reaches all but its square's edge"
            );
        }
    }

    /// How much farther than the nearest country each is at a column, and which is the nearest.
    fn farther(map: &Map, seed: u64, at: [i64; 2]) -> ([i64; MAX_COUNTRIES], usize) {
        let (away, nearest) = map.nearest_and_away(&mut Uncached, seed, at[0], at[1]);
        (away.map(|off| off - away[nearest]), nearest)
    }

    const SEED: u64 = 1_618_033_988_749;

    /// Columns, one in each of some windows a border goes through, where all of `grounds` lie less than half a `fray`
    /// farther than the nearest country.
    fn borders(map: &Map, grounds: &[Layers], windows: usize) -> Vec<[i64; 2]> {
        let near = |at: &[i64; 2]| {
            let (off, _) = farther(map, SEED, *at);
            let of =
                |ground| map.countries.iter().zip(off).any(|(it, off)| it.layers == ground && 2 * off < map.fray * Q);
            grounds.iter().all(|&ground| of(ground))
        };
        let grid = (-400..400).flat_map(|z| (-400..400).map(move |x| [x * 64, z * 64]));
        let mut found = Vec::<[i64; 2]>::new();
        for at in grid.filter(near) {
            if found.iter().all(|other| (0..2).any(|axis| (at[axis] - other[axis]).abs() > 1_500)) {
                found.push(at);
            }
        }
        assert!(found.len() >= windows, "{} windows on borders of {grounds:?}", found.len());
        let every = found.len() / windows;
        found.into_iter().step_by(every).take(windows).collect()
    }

    /// Each ground of a map once, in the order of its countries.
    fn grounds(map: &Map) -> Vec<Layers> {
        let mut grounds = Vec::new();
        for country in &map.countries {
            if !grounds.contains(&country.layers) {
                grounds.push(country.layers);
            }
        }
        grounds
    }

    /// The columns joined to the one at `first` in a square `edge` columns long that `told` tells of, marked in `seen`:
    /// how many they are, and whether none lies at the square's edges.
    fn piece(told: &mut impl FnMut(usize) -> Layers, seen: &mut [bool], edge: usize, first: usize) -> (usize, bool) {
        let (mut todo, mut size, mut whole) = (vec![first], 0, true);
        let of = told(first);
        seen[first] = true;
        while let Some(i) = todo.pop() {
            size += 1;
            let [x, z] = [i % edge, i / edge];
            whole &= x > 0 && z > 0 && x < edge - 1 && z < edge - 1;
            let beside = [(x > 0, i.wrapping_sub(1)), (x < edge - 1, i + 1)];
            let beyond = [(z > 0, i.wrapping_sub(edge)), (z < edge - 1, i + edge)];
            for (_, next) in beside.into_iter().chain(beyond).filter(|&(within, _)| within) {
                if !seen[next] && told(next) == of {
                    seen[next] = true;
                    todo.push(next);
                }
            }
        }
        (size, whole)
    }

    /// The pieces that lie whole in a window 256 m wide of what `of` tells of its columns: what each is of, and how many
    /// columns it has. They are looked for two voxels apart, and each one found is gone over by every column, so that a
    /// neck one column wide joins it to the land.
    fn whole_pieces(of: impl Fn([i64; 2]) -> Layers, middle: [i64; 2]) -> Vec<(Layers, usize)> {
        const SIDE: usize = 512;
        let of = |i: usize| of([0, 1].map(|axis| middle[axis] + [i % SIDE, i / SIDE][axis] as i64 - SIDE as i64 / 2));
        let every_other = |i: usize| 2 * (i / (SIDE / 2) * SIDE + i % (SIDE / 2));
        let told: Vec<Layers> = (0..SIDE * SIDE / 4).map(|i| of(every_other(i))).collect();
        let (mut seen, mut all_seen) = (vec![false; told.len()], vec![false; SIDE * SIDE]);
        let (mut all_told, mut pieces) = (vec![None; SIDE * SIDE], Vec::new());
        for first in 0..told.len() {
            if seen[first] || !piece(&mut |i| told[i], &mut seen, SIDE / 2, first).1 || all_seen[every_other(first)] {
                continue;
            }
            let mut every = |i: usize| *all_told[i].get_or_insert_with(|| of(i));
            let (size, whole) = piece(&mut every, &mut all_seen, SIDE, every_other(first));
            if whole {
                pieces.push((told[first], size));
            }
        }
        pieces
    }

    /// What reaches the window's edge is no piece of its own, however it winds: a ring round an island, land that comes
    /// in from one side alone, and land that hangs on it by a neck one column wide.
    #[test]
    fn land_that_goes_on_past_the_window_is_no_island() {
        let [land, other] = [1, 2].map(|surface| Layers { surface, subsoil: surface });
        // From the top edge down between -20 and 20, a square of the other in it, and one by itself at 100. One at -100
        // has a neck to the top edge.
        let of = |[x, z]: [i64; 2]| {
            let within = |middle: [i64; 2], half: i64| (x - middle[0]).abs() < half && (z - middle[1]).abs() < half;
            let comes_in = x.abs() < 20 && z < 60;
            let hangs = within([-100, -100], 8) || (x == -101 && z < -100);
            if (comes_in && !within([0, 0], 8)) || within([100, 100], 8) || hangs { land } else { other }
        };
        assert_eq!(whole_pieces(of, [0, 0]), [(other, 15 * 15), (land, 15 * 15)]);
    }

    /// A border goes in and out, with patches of each ground in the other. No column has the ground of a country that
    /// is `fray` farther than its nearest, and with no `fray` each has its nearest country's.
    #[test]
    fn a_border_lies_in_patches_no_farther_out_than_its_fray() {
        for map in [base_shared().map().expect("base content has a map"), map_of_three_grounds()] {
            let hard = Map { fray: 0, ..map.clone() };
            let grounds = grounds(&map);
            for (n, &one) in grounds.iter().enumerate() {
                for &two in &grounds[..n] {
                    let (mut swapped, mut islands) = ([0; 2], [0; 2]);
                    for middle in borders(&map, &[one, two], 6) {
                        let whole = |map: &Map| whole_pieces(|at| map.layers_at(SEED, at, false), middle);
                        let old = whole(&hard);
                        for (of, size) in whole(&map) {
                            // Over 4 m2, and not one that the land's own border has.
                            if size > 16 && !old.contains(&(of, size)) {
                                islands[usize::from(of == two)] += usize::from([one, two].contains(&of));
                            }
                        }
                        for step in (-90..90).flat_map(|z| (-90..90).map(move |x| [x, z])) {
                            let at = [0, 1].map(|axis| middle[axis] + step[axis] * 3);
                            let (off, nearest) = farther(&map, SEED, at);
                            let (own, here) = (map.countries[nearest].layers, map.layers_at(SEED, at, false));
                            assert_eq!(hard.layers_at(SEED, at, false), own, "{at:?} with a hard cut");
                            if here != own {
                                let least = map.countries.iter().zip(off).filter(|(it, _)| it.layers == here);
                                let least = least.map(|(_, off)| off).min().expect("a country's ground");
                                assert!(least < map.fray * Q, "{at:?} has the ground of a country {least} farther");
                                swapped[usize::from(here == two)] += usize::from([one, two].contains(&here));
                            }
                        }
                    }
                    let seen = format!("{swapped:?} columns and {islands:?} islands of {one:?} and {two:?}");
                    assert!(swapped.iter().all(|&n| n > 500) && islands.iter().all(|&n| n > 2), "{seen}");
                }
            }
        }
    }

    /// Where three countries meet, two of them of one ground or none, the short way still says what each column does.
    /// Among those of one ground no country's line shows.
    #[test]
    fn one_answer_where_three_countries_meet_is_the_answer_of_each_column() {
        let shared = base_shared().map().expect("base content has a map");
        for map in [shared.clone(), map_of_three_grounds()] {
            let three = grounds(&map).len() == 3;
            let meet = |at: &[i64; 2]| {
                let (off, _) = farther(&map, SEED, *at);
                let near = map.countries.iter().zip(off).filter(|(_, off)| 2 * off < map.fray * Q);
                let mut of: Vec<_> = near.map(|(country, _)| country.layers).collect();
                let countries = of.len();
                of.sort_unstable_by_key(|layers| layers.surface);
                of.dedup();
                countries == 3 && of.len() == if three { 3 } else { 2 }
            };
            let grid = (-800..800).flat_map(|z| (-800..800).map(move |x| [x * 32, z * 32]));
            let spots: Vec<_> = grid.filter(meet).step_by(3).take(4).collect();
            assert!(!spots.is_empty(), "three countries that meet, of {} grounds", grounds(&map).len());
            // About half of the answers there are for all columns at once, of 2,500 asked. Where the three meet there is
            // none, but round it there are some at every reach.
            let least = if three { [20, 250, 300] } else { [100, 800, 1_000] };
            for (reach, least) in [8, 2, 1].into_iter().zip(least) {
                let (mut one, mut none, mut swapped) = (0, 0, 0);
                for (spot, step) in
                    spots.iter().flat_map(|spot| (-12..=12).flat_map(move |z| (-12..=12).map(move |x| (spot, [x, z]))))
                {
                    let middle = [0, 1].map(|axis| spot[axis] + step[axis] * 11);
                    let Some(layers) = map.layers_about(SEED, middle, reach, false) else {
                        none += 1;
                        continue;
                    };
                    one += 1;
                    let (_, nearest) = farther(&map, SEED, middle);
                    swapped += usize::from(map.countries[nearest].layers != layers);
                    for [dx, dz] in (-reach..=reach).flat_map(|dz| (-reach..=reach).map(move |dx| [dx, dz])) {
                        let at = [middle[0] + dx, middle[1] + dz];
                        assert_eq!(map.layers_at(SEED, at, false), layers, "{at:?} about {middle:?} by {reach}");
                    }
                }
                let seen =
                    format!("by {reach}, {one} with one answer, {swapped} of the farther ground, {none} without");
                assert!(none > 0 && one > least, "{seen}");
                // Over 17 columns, and close to a third ground, the farther ground is seldom or never sure.
                assert!(reach == 8 || three || swapped > 50, "{seen}");
            }
        }
    }

    /// One line parts two grounds, whichever countries of each lie nearest: reckoned here from how far the nearest of
    /// each ground is and from the noise, with the two grounds by turns in the order of the countries. Where two of one
    /// ground change places as the nearest, nothing shows, and what ties is the nearest's, the first of them.
    #[test]
    fn one_line_parts_two_grounds_whichever_countries_have_them() {
        let mut map = base_shared().map().expect("base content has a map");
        let grounds = [201, 202].map(|surface| Layers { surface, subsoil: surface });
        for (country, layers) in map.countries.iter_mut().zip(grounds.into_iter().cycle()) {
            country.layers = layers;
        }
        // Countries that have a ground, and those of them that are the nearest and the second nearest of it.
        let of = |ground: usize| (0..map.countries.len()).filter(move |of| of % 2 == ground);
        let meet = |at: &[i64; 2]| {
            let (off, _) = farther(&map, SEED, *at);
            let near = |ground: usize| of(ground).filter(|&of| 2 * off[of] < map.fray * Q).count();
            near(0) + near(1) > 2 && near(0) > 0 && near(1) > 0
        };
        let grid = (-800..800).flat_map(|z| (-800..800).map(move |x| [x * 32, z * 32]));
        let mut spots = Vec::<[i64; 2]>::new();
        for at in grid.filter(meet) {
            if spots.iter().all(|other| (0..2).any(|axis| (at[axis] - other[axis]).abs() > 200)) {
                spots.push(at);
            }
        }
        let (mut swapped, mut tied, mut on_the_line) = ([[0; 2]; 2], 0, 0);
        // Every tenth spot, which is some fifty all over the map.
        for (spot, step) in spots
            .iter()
            .step_by(10)
            .flat_map(|spot| (-90..=90).flat_map(move |z| (-90..=90).map(move |x| (spot, [x, z]))))
        {
            let at = [0, 1].map(|axis| spot[axis] + step[axis]);
            let (off, nearest) = farther(&map, SEED, at);
            let [first, second] = [0, 1].map(|ground| of(ground).map(|of| off[of]).min().expect("a country of each"));
            let lean = map.fray * Q * noise::ragged(SEED, noise::PATCHES, at[0], at[1]) / noise::MIDDLE;
            let line = second - first + lean;
            let ground = if line == 0 { nearest % 2 } else { usize::from(line < 0) };
            assert_eq!(map.layers_at(SEED, at, false), grounds[ground], "{at:?}, {nearest} the nearest, {line} off");
            // With the other ground's nearest country before the nearest in the order, and after it.
            let other = of(1 - nearest % 2).min_by_key(|&of| off[of]).expect("a country of each");
            swapped[nearest % 2][usize::from(other > nearest)] += usize::from(ground != nearest % 2);
            tied += usize::from(of(nearest % 2).any(|of| of != nearest && off[of] == 0));
            on_the_line += usize::from(line == 0);
        }
        let seen = format!("{swapped:?} swapped, {tied} between two of one ground, {on_the_line} on the line");
        assert!(swapped.as_flattened().iter().all(|&n| n > 100) && tied > 10 && on_the_line > 10, "{seen}");
    }
}
