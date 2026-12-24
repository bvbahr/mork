//! The height of the ground at a spot with places and roads in it, in two halves, because height enters
//! only at the end: `foot` is all that a column has in common, `depth` what one point of it adds.
//!
//! The level part of a road holds over all else, and where those of several overlap, their heights blend.
//! The banks of roads and the ground of places each give a lowest and a highest height that the land is
//! held between, and where they leave none it lies between the two. The bumps and the push come on top,
//! and fade to nothing on a road.

use super::{List, Map, NODE, Q, ROAD_REACH, SQUARE, TREAD_MARGIN};

/// How far past its level ground a place's bank rises gently and how far it is asked, in 256ths: 176 m
/// and 256 m.
const PLACE_GENTLE: i64 = 352 * Q;
const PLACE_REACH: i64 = 512 * Q;

/// What a bank gains over its last stretch, `room` long, of which `more` lies behind: it grows past any
/// height before the end, so it has met the land there whatever the land. `None` from the end on, where the
/// bank's owner does nothing.
fn steepening(more: i64, room: i64) -> Option<i64> {
    (more < room).then(|| more * more / (32 * Q) * room / (room - more))
}

/// What a column of the ground has: the height of the natural ground, in 256ths of a voxel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foot {
    pub ground: i64,
}

impl Foot {
    /// How deep the point of this column at height `y` voxels lies in the ground, in 256ths of a voxel,
    /// above 0 inside it.
    pub fn depth(self, y: i64) -> i64 {
        self.ground - y * Q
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
        if height + bank < self.roof.0 {
            self.roof = (height + bank, off);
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

impl List {
    /// The column at `x`, `z`, in voxels of the world, which lies in the list's square or on its border.
    pub fn foot(&self, map: &Map, seed: u64, x: i64, z: i64) -> Foot {
        let spot = [(x - self.square[0] * SQUARE) * Q, (z - self.square[1] * SQUARE) * Q];
        debug_assert!(spot.iter().all(|at| (0..=SQUARE * Q).contains(at)), "{x}, {z} is not of {:?}", self.square);
        let mix = map.country(seed, x, z);
        let land = Map::land_in(&mix, seed, x, z);
        let mut banks = Banks { floor: (i64::MIN, 0), roof: (i64::MAX, 0) };
        // How much of the bumps and the push is left, in 256ths.
        let mut rough = 256;
        for place in &self.places[..self.place_count] {
            let [dx, dz] = [0, 1].map(|i| spot[i] - i64::from(place.at[i]));
            let band = ((dx * dx + dz * dz).isqrt() - i64::from(place.level_radius) * Q).max(0);
            let Some(steeper) = steepening((band - PLACE_GENTLE).max(0), PLACE_REACH - PLACE_GENTLE) else {
                continue;
            };
            // Level where nothing else says so; a settled place keeps a little of its land's shape.
            let slack = if place.crossroads { 0 } else { Q * 3 / 2 };
            // The bank steepens as it goes.
            banks.hold(place.height.into(), slack + band / 4 + band * band / (256 * Q) + steeper, band);
            rough = rough.min(64 + band / 128);
        }
        // Over the roads on whose level part the spot lies: their heights, each weighed by how far inside that
        // part's edge the spot is, and the sum of those weights. At one road's edge the other's height so
        // holds, and no step is left there.
        let (mut level, mut inside) = (0, 0);
        for road in &self.roads[..self.road_count] {
            let Some(near) = road.near(spot) else {
                continue;
            };
            let kind = &map.roads[usize::from(road.kind)];
            let core = (kind.half_width + TREAD_MARGIN) * Q;
            let band = (near.away - core).max(0);
            // As far as the road may be cut or raised its bank rises 2 in 3, and beyond that it steepens
            // without bound toward `ROAD_REACH` from the middle, so that it has met any land there. From
            // there on the road does nothing.
            let gentle = kind.cut * Q * 3 / 2;
            let Some(steeper) = steepening((band - gentle).max(0), ROAD_REACH * Q - core - gentle) else {
                continue;
            };
            banks.hold(near.height, band * 2 / 3 + steeper, band);
            // The bumps come back over the length the bank may have, or bank and push together would be too
            // steep to walk.
            rough = rough.min(band * 256 / gentle);
            if band == 0 {
                // The edge itself weighs one, so that it divides.
                let weight = core - near.away + 1;
                level += near.height * weight;
                inside += weight;
            }
        }
        let mut ground = if inside > 0 { level.div_euclid(inside) } else { banks.over(land) };
        if rough > 0 {
            ground += (Map::small(&mix, seed, x, z) * rough) >> 8;
        }
        Foot { ground }
    }
}

/// The level part reaches past a cell's diagonal of nodes.
const _: () = assert!(TREAD_MARGIN * TREAD_MARGIN > 2 * NODE * NODE);
