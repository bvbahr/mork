//! The natural ground at a spot with places, roads and tunnels in it, in two halves, because height enters
//! only at the end: `foot` is all that a column has in common, `depth` what one point of it adds.
//!
//! The level part of a road holds over all else, and where those of several overlap, their heights blend.
//! The banks of roads and the ground of places each give a lowest and a highest height that the land is
//! held between, and where they leave none it lies between the two. The bumps and the push come on top,
//! and fade to nothing on a road. A road over its tunnel shapes no ground, but close behind a mouth the
//! cut before it still gives way, and the bore is cut out of the depth itself.

use super::list::ListPlace;
use super::noise::{self, Source, Uncached};
use super::road::{LinkRoad, Near};
use super::tunnel::COVER;
use super::{BORE_CROWN, BORE_SIDE, List, Map, NODE, Q, ROAD_REACH, SQUARE, TREAD_MARGIN};

/// How far past its level ground a place's bank rises gently and how far it is asked, in 256ths: 176 m
/// and 256 m.
const PLACE_GENTLE: i64 = 352 * Q;
const PLACE_REACH: i64 = 512 * Q;

/// How many times faster the field falls toward a bore's wall than toward its floor, so that over the
/// floor's facets the floor has the say and not the wall (`MAX_TUNNEL_RISE`).
pub const WALL: i64 = 4;

/// The most bores one column can have. Its tunnels' middles lie within `ROAD_REACH` of it, and each 158
/// voxels or more from the other's road, so seen from the column no two are within 77 degrees.
const BORES_HERE: usize = 4;

/// What a bank gains over its last stretch, `room` long, of which `more` lies behind: it grows past any
/// height before the end, so it has met the land there whatever the land. `None` from the end on, where the
/// bank's owner does nothing.
fn steepening(more: i64, room: i64) -> Option<i64> {
    (more < room).then(|| more * more / (32 * Q) * room / (room - more))
}

/// What a column has of one bore: its floor's height, and the wall's value, which no height changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Bore {
    floor: i32,
    wall: i32,
}

/// What a column of the ground has: the height of the natural ground, in 256ths of a voxel, and the bores
/// through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foot {
    pub ground: i64,
    bores: [Bore; BORES_HERE],
    bored: u8,
}

impl Foot {
    /// Synthetic unbored column at `ground` (in `Q`ths of a voxel), for unit tests.
    #[cfg(test)]
    pub(crate) const fn unbored(ground: i64) -> Self {
        Self { ground, bores: [Bore { floor: 0, wall: 0 }; BORES_HERE], bored: 0 }
    }

    /// Whether any tunnel bore passes through this column.
    pub const fn has_bores(self) -> bool {
        self.bored != 0
    }

    /// How deep the point of this column at height `y` voxels lies in the ground, in 256ths of a voxel,
    /// above 0 inside it.
    pub fn depth(self, y: i64) -> i64 {
        let y = y * Q;
        self.bores[..usize::from(self.bored)].iter().fold(self.ground - y, |depth, bore| {
            let up = y - i64::from(bore.floor);
            depth.min((-up).max(bore.wall.into()).max(up - BORE_CROWN * Q))
        })
    }
}

/// What the banks leave of the heights at one spot.
struct Banks {
    /// The highest floor and the lowest roof, each with how far off its own level ground the spot is.
    floor: (i64, i64),
    roof: (i64, i64),
}

impl Banks {
    fn hold(&mut self, height: i64, bank: i64, off: i64) {
        if height - bank > self.floor.0 {
            self.floor = (height - bank, off);
        }
        self.cap(height + bank, off);
    }

    fn cap(&mut self, roof: i64, off: i64) {
        if roof < self.roof.0 {
            self.roof = (roof, off);
        }
    }

    /// The land held between them, and where no height suits both, the height between them that lies nearer
    /// to the one whose level ground is nearer.
    fn over(&self, land: i64) -> i64 {
        let (floor, roof) = (self.floor, self.roof);
        if floor.0 <= roof.0 {
            land.clamp(floor.0, roof.0)
        } else {
            (floor.0 * roof.1 + roof.0 * floor.1).div_euclid((floor.1 + roof.1).max(1))
        }
    }
}

/// Plain reference `foot` kept for bit-exact equivalence tests.
#[cfg(test)]
pub(super) fn foot_plain<'a>(
    map: &Map,
    seed: u64,
    [x, z]: [i64; 2],
    spot: [i64; 2],
    places: impl Iterator<Item = &'a ListPlace>,
    roads: &[LinkRoad],
) -> Foot {
    let mix = map.country_plain(seed, x, z);
    let land = map.land_plain(seed, x, z);
    let mut banks = Banks { floor: (i64::MIN, 0), roof: (i64::MAX, 0) };
    let (mut through, mut count) = ([Bore::default(); BORES_HERE], 0);
    let mut rough = 256;
    for place in places {
        let [dx, dz] = [0, 1].map(|i| spot[i] - i64::from(place.at[i]));
        let band = ((dx * dx + dz * dz).isqrt() - i64::from(place.level_radius) * Q).max(0);
        let Some(steeper) = steepening((band - PLACE_GENTLE).max(0), PLACE_REACH - PLACE_GENTLE) else {
            continue;
        };
        let slack = if place.crossroads { 0 } else { Q * 3 / 2 };
        banks.hold(place.height.into(), slack + band / 4 + band * band / (256 * Q) + steeper, band);
        rough = rough.min(64 + band / 128);
    }
    let (mut level, mut inside) = (0, 0);
    for road in roads {
        let Some(near) = road.near(spot) else {
            continue;
        };
        let kind = &map.roads[usize::from(road.kind)];
        let core = (kind.half_width + TREAD_MARGIN) * Q;
        let band = (near.away - core).max(0);
        let gentle = kind.cut * Q * 3 / 2;
        let Some(steeper) = steepening((band - gentle).max(0), ROAD_REACH * Q - core - gentle) else {
            continue;
        };
        let lift = band * 2 / 3 + steeper;
        let within = road.within(near.stage);
        if within >= 0 {
            through[count] = Bore {
                floor: near.height as i32,
                wall: (WALL * (near.away - (kind.half_width + BORE_SIDE) * Q)) as i32,
            };
            count += 1;
            let cover = (BORE_CROWN + COVER + 2) * Q;
            banks.cap(near.height + lift.max(cover) + within * 2 / 3, band);
            rough = rough.min((band + within) * 256 / gentle);
            continue;
        }
        banks.hold(near.height, lift, band);
        rough = rough.min(band * 256 / gentle);
        if band == 0 {
            let weight = core - near.away + 1;
            level += near.height * weight;
            inside += weight;
        }
    }
    let ground = if inside > 0 { level.div_euclid(inside) } else { banks.over(land) }
        + ((Map::small_plain(&mix, seed, x, z) * rough) >> 8);
    Foot { ground, bores: through, bored: count as u8 }
}

/// Which way [`Shaping::apply_road`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shaped {
    /// The spot is farther than the road's banks reach, and the road did nothing.
    Out,
    /// The road is in a tunnel there.
    Bore,
    Bank,
}

struct Shaping {
    banks: Banks,
    through: [Bore; BORES_HERE],
    count: usize,
    rough: i64,
    level: i64,
    inside: i64,
}

impl Shaping {
    #[inline]
    fn from_places<'a>(spot: [i64; 2], places: impl Iterator<Item = &'a ListPlace>) -> Self {
        let mut out = Self {
            banks: Banks { floor: (i64::MIN, 0), roof: (i64::MAX, 0) },
            through: [Bore::default(); BORES_HERE],
            count: 0,
            rough: 256,
            level: 0,
            inside: 0,
        };
        for place in places {
            let dx = spot[0] - i64::from(place.at[0]);
            let dz = spot[1] - i64::from(place.at[1]);
            let radius = i64::from(place.level_radius) * Q;
            let limit = radius + PLACE_REACH;
            if dx.abs() >= limit || dz.abs() >= limit {
                continue;
            }
            let d2 = dx * dx + dz * dz;
            if d2 >= limit * limit {
                continue;
            }
            let band = (noise::isqrt_small(d2) - radius).max(0);
            let Some(steeper) = steepening((band - PLACE_GENTLE).max(0), PLACE_REACH - PLACE_GENTLE) else {
                continue;
            };
            // Level where nothing else says so; a settled place keeps a little of its land's shape.
            let slack = if place.crossroads { 0 } else { Q * 3 / 2 };
            // The bank steepens as it goes.
            out.banks.hold(place.height.into(), slack + band / 4 + band * band / (256 * Q) + steeper, band);
            out.rough = out.rough.min(64 + band / 128);
        }
        out
    }

    #[inline]
    fn apply_road(&mut self, map: &Map, road: &LinkRoad, near: Near) -> Shaped {
        let kind = &map.roads[usize::from(road.kind)];
        let core = (kind.half_width + TREAD_MARGIN) * Q;
        let band = (near.away - core).max(0);
        // As far as the road may be cut or raised its bank rises 2 in 3, and beyond that it steepens
        // without bound toward `ROAD_REACH` from the middle, so that it has met any land there. From
        // there on the road does nothing, its bore neither.
        let gentle = kind.cut * Q * 3 / 2;
        let Some(steeper) = steepening((band - gentle).max(0), ROAD_REACH * Q - core - gentle) else {
            return Shaped::Out;
        };
        let lift = band * 2 / 3 + steeper;
        let within = road.within(near.stage);
        if within >= 0 {
            self.through[self.count] = Bore {
                floor: near.height as i32,
                wall: (WALL * (near.away - (kind.half_width + BORE_SIDE) * Q)) as i32,
            };
            self.count += 1;
            // Over the tunnel the land is its own. Close behind a mouth it still gives way to the cut
            // before it, as far as the tunnel's cover allows.
            let cover = (BORE_CROWN + COVER + 2) * Q;
            self.banks.cap(near.height + lift.max(cover) + within * 2 / 3, band);
            self.rough = self.rough.min((band + within) * 256 / gentle);
            return Shaped::Bore;
        }
        self.banks.hold(near.height, lift, band);
        // The bumps come back over the length the bank may have, or bank and push together would be too
        // steep to walk.
        self.rough = self.rough.min(band * 256 / gentle);
        if band == 0 {
            // The edge itself weighs one, so that it divides.
            let weight = core - near.away + 1;
            self.level += near.height * weight;
            self.inside += weight;
        }
        Shaped::Bank
    }

    #[inline]
    fn finish(self, src: &mut impl Source, map: &Map, seed: u64, [x, z]: [i64; 2]) -> Foot {
        let ground = if self.rough > 0 {
            let mix = map.foot_mix_with(src, seed, x, z);
            let base = if self.inside > 0 {
                self.level.div_euclid(self.inside)
            } else {
                let [o0, o1, o2, _] = mix.octaves;
                self.banks.over(Map::land_from_parts(src, mix.base, [o0, o1, o2], seed, x, z))
            };
            base + ((Map::small_with(src, mix.octaves[3], mix.push, seed, x, z) * self.rough) >> 8)
        } else if self.inside > 0 {
            self.level.div_euclid(self.inside)
        } else {
            self.banks.over(map.land_with(src, seed, x, z))
        };
        Foot { ground, bores: self.through, bored: self.count as u8 }
    }
}

/// Same as `foot`, reading noise through `src` and deferring country/land work until `inside` and
/// `rough` are known so road treads skip `country`/`land` and `rough == 0` skips bumps/push.
pub(super) fn foot_with<'a>(
    src: &mut impl Source,
    map: &Map,
    seed: u64,
    world: [i64; 2],
    spot: [i64; 2],
    places: impl Iterator<Item = &'a ListPlace>,
    roads: impl IntoIterator<Item = &'a LinkRoad>,
) -> Foot {
    let mut shaping = Shaping::from_places(spot, places);
    for road in roads {
        if road.in_aabb(spot)
            && let Some(near) = road.near(spot)
        {
            shaping.apply_road(map, road, near);
        }
    }
    shaping.finish(src, map, seed, world)
}

/// Same as `foot_with` for a single road whose `near` was already found by `tunnel::strip_mode`.
pub(super) fn foot_with_near<'a>(
    src: &mut impl Source,
    (map, seed): (&Map, u64),
    world: [i64; 2],
    spot: [i64; 2],
    places: impl Iterator<Item = &'a ListPlace>,
    road: &LinkRoad,
    near: Near,
) -> Foot {
    debug_assert_eq!(road.near(spot), Some(near));
    let mut shaping = Shaping::from_places(spot, places);
    shaping.apply_road(map, road, near);
    shaping.finish(src, map, seed, world)
}

/// What follows a look by a lone building at a road that finds its nearest point, both ways it goes: the road
/// shapes the ground there, and whether the spot lies over its tunnel is asked. For the worst batch, which
/// prices every look as if both followed it. Gives `within` at the spot, and how far the shaping went.
#[cfg(any(test, feature = "test-hooks"))]
pub(super) fn follow_look(map: &Map, road: &LinkRoad, near: Near, spot: [i64; 2]) -> (i64, Shaped) {
    let mut shaping = Shaping::from_places(spot, std::iter::empty());
    let shaped = shaping.apply_road(map, road, near);
    std::hint::black_box(&shaping);
    (road.within(road.abreast(spot)), shaped)
}

impl List {
    /// The column at `x`, `z`, in voxels of the world, which lies in the list's square or on its border.
    pub fn foot(&self, map: &Map, seed: u64, x: i64, z: i64) -> Foot {
        self.foot_with(&mut Uncached, map, seed, x, z)
    }

    pub(super) fn foot_with(&self, src: &mut impl Source, map: &Map, seed: u64, x: i64, z: i64) -> Foot {
        let spot = [(x - self.square[0] * SQUARE) * Q, (z - self.square[1] * SQUARE) * Q];
        debug_assert!(spot.iter().all(|at| (0..=SQUARE * Q).contains(at)), "{x}, {z} is not of {:?}", self.square);
        let places = self.places[..self.place_count].iter();
        foot_with(src, map, seed, [x, z], spot, places, &self.roads[..self.road_count])
    }
}

/// The level part reaches past a cell's diagonal of nodes.
const _: () = assert!(TREAD_MARGIN * TREAD_MARGIN > 2 * NODE * NODE);

#[cfg(test)]
mod tests {
    use super::super::costliest::CASES;
    use super::super::lone::MAX_LONE_SIDE;
    use super::super::noise::NoiseCache;
    use super::super::{Builder, SIDE_LANES};
    use super::*;
    use crate::world::map::LANE_UNITS;

    fn check_place_cull_edges(map: &Map, seed: u64, corner: [i64; 2]) {
        for crossroads in [false, true] {
            let place = ListPlace {
                at: [1024 * Q as i32, -512 * Q as i32],
                height: 40 * Q as i32,
                level_radius: 96,
                crossroads,
                kind: if crossroads { u8::MAX } else { 0 },
            };
            let limit = i64::from(place.level_radius) * Q + PLACE_REACH;
            let mut offsets = vec![
                [0, 0],
                [limit - 1, 0],
                [limit, 0],
                [limit + 1, 0],
                [-limit + 1, 0],
                [-limit, 0],
                [0, limit - 1],
                [0, -limit],
                [limit, limit],
            ];
            for dx in [limit / 3, limit / 2, limit * 7 / 10, limit - 1] {
                let dz = (limit * limit - dx * dx).isqrt();
                for sgn_x in [-1, 1] {
                    for sgn_z in [-1, 1] {
                        for d in [dz - 1, dz, dz + 1] {
                            offsets.push([sgn_x * dx, sgn_z * d]);
                        }
                    }
                }
            }
            for [dx, dz] in offsets {
                let spot = [i64::from(place.at[0]) + dx, i64::from(place.at[1]) + dz];
                let world = [corner[0] + spot[0].div_euclid(Q), corner[1] + spot[1].div_euclid(Q)];
                let want = foot_plain(map, seed, world, spot, std::iter::once(&place), &[]);
                assert_eq!(foot_with(&mut Uncached, map, seed, world, spot, std::iter::once(&place), &[]), want);
            }
        }
    }

    #[test]
    fn aabb_and_place_cull_match_plain() {
        let case = &CASES[2];
        let map = case.content.map();
        let (mut builder, mut list) = (Builder::new(), List::new());
        builder.build(&map, case.seed, case.square, &mut list);
        let corner = case.square.map(|n| n * SQUARE);
        let places = &list.places[..list.place_count];
        let roads = &list.roads[..list.road_count];

        check_place_cull_edges(&map, case.seed, corner);

        let mut test_roads = roads.to_vec();
        let mut extreme = LinkRoad {
            start: [200 * Q as i32, -300 * Q as i32],
            axis: [-1100, 970],
            len: ((1100 * 1100 + 970 * 970) * Q * Q).isqrt() as i32,
            stages: 23,
            ..LinkRoad::NONE
        }
        .with_line();
        for s in 1..23 {
            let most = ((2 * s.min(23 - s) as i64).min(SIDE_LANES) * LANE_UNITS) as i16;
            extreme.side[s] = if s < 12 { most } else { -most };
        }
        extreme.finish_aabb();
        test_roads.push(extreme);

        for road in &test_roads {
            let [x0, x1, z0, z1] = road.aabb.map(|v| i64::from(v) * Q);
            for step in 0..=40_i64 {
                let x = x0 - 64 * Q + (x1 - x0 + 128 * Q) * step / 40;
                let z = z0 - 64 * Q + (z1 - z0 + 128 * Q) * step / 40;
                for spot in [[x0 - 1, z], [x1 + 1, z], [x, z0 - 1], [x, z1 + 1]] {
                    assert!(!road.in_aabb(spot));
                    assert!(
                        road.near(spot).is_none_or(|n| n.away > ROAD_REACH * Q),
                        "road shaped outside aabb at {spot:?}, aabb={:?}",
                        road.aabb
                    );
                }
            }
            for i in 0..200_i64 {
                let h = noise::draw(911, i as u64, [i64::from(road.aabb[0]), i64::from(road.aabb[2])]);
                let sx = x0 - 512 * Q + (h as i64).rem_euclid(x1 - x0 + 1024 * Q);
                let sz = z0 - 512 * Q + ((h >> 32) as i64).rem_euclid(z1 - z0 + 1024 * Q);
                if !road.in_aabb([sx, sz]) {
                    assert!(road.near([sx, sz]).is_none_or(|n| n.away > ROAD_REACH * Q));
                }
            }
        }

        let mut cache = NoiseCache::new();
        cache.reset_seed(case.seed);
        for gx in (0..=SQUARE).step_by(32) {
            for gz in (0..=SQUARE).step_by(32) {
                let world = [corner[0] + gx, corner[1] + gz];
                let spot = [gx * Q, gz * Q];
                assert_eq!(
                    foot_with(&mut cache, &map, case.seed, world, spot, places.iter(), roads),
                    foot_plain(&map, case.seed, world, spot, places.iter(), roads)
                );
                for long in [2, 32, MAX_LONE_SIDE] {
                    let mut dummy = super::super::Counts::NONE;
                    assert_eq!(
                        list.clear_mode::<false>(&map, [gx, gz], long, &mut dummy),
                        list.clear_plain(&map, [gx, gz], long)
                    );
                }
            }
        }
        for road in roads {
            for vx in [
                i64::from(road.aabb[0]) - 1,
                i64::from(road.aabb[0]),
                i64::from(road.aabb[1]),
                i64::from(road.aabb[1]) + 1,
            ] {
                for vz in [
                    i64::from(road.aabb[2]) - 1,
                    i64::from(road.aabb[2]),
                    i64::from(road.aabb[3]),
                    i64::from(road.aabb[3]) + 1,
                ] {
                    let world = [corner[0] + vx, corner[1] + vz];
                    let spot = [vx * Q, vz * Q];
                    assert_eq!(
                        foot_with(&mut cache, &map, case.seed, world, spot, places.iter(), roads),
                        foot_plain(&map, case.seed, world, spot, places.iter(), roads)
                    );
                    let mut dummy = super::super::Counts::NONE;
                    assert_eq!(
                        list.clear_mode::<false>(&map, [vx, vz], MAX_LONE_SIDE, &mut dummy),
                        list.clear_plain(&map, [vx, vz], MAX_LONE_SIDE)
                    );
                }
            }
        }
    }
}
