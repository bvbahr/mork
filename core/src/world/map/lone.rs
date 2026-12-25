//! The buildings that stand alone in the country: which of a square's plots ask for one, of which kind,
//! and at which of four drawn spots it stands. They are the last thing a list gets, since they ask the
//! ground that the list's places and roads make.

use super::noise::{self, NoiseCache};
use super::{Counts, List, MAX_HALF_WIDTH, Map, NODE, Q, ROAD_REACH, SQUARE, Square};

/// A plot's side, 64 m.
pub(super) const PLOT: i64 = 128;
const PLOTS: i64 = SQUARE / PLOT;
/// The most lone buildings of a square: one a plot.
pub const MAX_LONE: usize = (PLOTS * PLOTS) as usize;
/// The most kinds of them.
pub const MAX_LONE_KINDS: usize = 16;
/// The least and the most a side of one measures, 1 m and 48 m. At 48 m its plot still has 24 places to
/// draw from along a side.
pub const MIN_LONE_SIDE: i64 = 2;
pub const MAX_LONE_SIDE: i64 = 96;
/// The most of them on a square kilometre: a plot is 4096 m², so one more would ask for more than one a plot.
pub const MAX_LONE_DENSITY: i64 = 244;
/// The chance of a plot is drawn in millionths.
const MILLION: u64 = 1_000_000;
const PLOT_SQUARE_METRES: i64 = 4096;
/// The spots drawn for a plot's building.
const SPOTS: u64 = 4;
/// How far a building keeps from its plot's edge.
pub(super) const PLOT_MARGIN: i64 = 4;
/// How far before the middle of its side the door's ground is read.
pub(super) const DOOR: i64 = 2;
/// What a building keeps between itself, taken as far as its longer side from its middle, and a road's
/// tread; and what it keeps more beside a road that has a tunnel, so that it stays off the edge over a mouth.
const CLEAR: i64 = 8;
const MOUTH_CLEAR: i64 = 16;
/// How far inside a tunnel, along the road's straight line, a building's middle lies at the least to stand
/// over it: 32 m, and for a larger building as far as it keeps off the road.
const OVER_TUNNEL: i64 = 64;
/// How far the ground at a corner or the middle may lie over the floor, and under it.
pub(super) const OVER_FLOOR: i64 = 2;
pub(super) const UNDER_FLOOR: i64 = 3;

// A road whose middle comes this near a building's is in the list, so none that is in its way is missed: the
// widest tread's half, the longest side, and both margins.
const _: () = assert!(MAX_HALF_WIDTH + MAX_LONE_SIDE + CLEAR + MOUTH_CLEAR <= ROAD_REACH);
const _: () = assert!(
    MAX_LONE_DENSITY * PLOT_SQUARE_METRES <= MILLION as i64
        && (MAX_LONE_DENSITY + 1) * PLOT_SQUARE_METRES > MILLION as i64
);
// The nodes under a spot and before its door are those of its own square.
const _: () = assert!(PLOT_MARGIN >= DOOR && PLOT % NODE == 0 && SQUARE % PLOT == 0);

/// A lone building as its square's list holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LoneBuilding {
    /// Its low corner, from the square's, in voxels.
    pub at: [u16; 2],
    /// The height of its floor, in voxels.
    pub floor: i16,
    /// Its kind, by its index in `LoneKinds::sides`.
    pub kind: u8,
    /// Its kind's sides lie the other way round.
    pub turned: bool,
    /// The side its door is on: toward lower z, higher z, lower x or higher x.
    pub door: u8,
}

const _: () = assert!(size_of::<LoneBuilding>() <= 16);

impl LoneBuilding {
    pub const NONE: Self = Self { at: [0; 2], floor: 0, kind: 0, turned: false, door: 0 };
}

/// The spot before the middle of the side `door` of a building at `at` with `sides`.
pub(super) fn before_door([x, z]: [i64; 2], [w, d]: [i64; 2], door: u8) -> [i64; 2] {
    match door {
        0 => [x + w / 2, z - DOOR],
        1 => [x + w / 2, z + d + DOOR],
        2 => [x - DOOR, z + d / 2],
        _ => [x + w + DOOR, z + d / 2],
    }
}

impl List {
    /// Gives the list the lone buildings of its square, plot by plot, row after row. Its places and roads
    /// are all in it.
    pub(super) fn add_lone_mode<const COUNT: bool>(
        &mut self,
        map: &Map,
        seed: u64,
        noise: &mut NoiseCache,
        counts: &mut Counts,
    ) {
        if map.lone.is_none() {
            return;
        }
        noise.ensure_seed(seed);
        let first: Square = self.square.map(|n| n * PLOTS);
        for plot in 0..PLOTS * PLOTS {
            let plot = [first[0] + plot % PLOTS, first[1] + plot / PLOTS];
            if let Some(building) = self.lone_of_mode::<COUNT>(map, seed, noise, plot, counts) {
                self.lone[self.lone_count] = building;
                self.lone_count += 1;
            }
        }
    }

    /// The building of `plot`, a number along x and along z in the world's plots, if it asks for one and one
    /// of its spots is fit.
    fn lone_of_mode<const COUNT: bool>(
        &self,
        map: &Map,
        seed: u64,
        noise: &mut NoiseCache,
        plot: [i64; 2],
        counts: &mut Counts,
    ) -> Option<LoneBuilding> {
        let lone = map.lone.as_ref()?;
        let drawn = noise::draw(seed, noise::LONE, plot);
        if drawn % MILLION >= (lone.density * PLOT_SQUARE_METRES) as u64 {
            return None;
        }
        if COUNT {
            counts.plots += 1;
            counts.lone_lands += 1;
        }
        let [mx, mz] = plot.map(|n| n * PLOT + PLOT / 2);
        let sums = &map.countries[map.nearest_country_with(noise, seed, mx, mz)].lone;
        let all = sums.last().copied().filter(|&all| all > 0)?;
        let pick = (drawn >> 32) % u64::from(all);
        let kind = sums.partition_point(|&sum| u64::from(sum) <= pick);
        let corner = self.square.map(|n| n * SQUARE);
        (0..SPOTS).find_map(|spot| {
            let drawn = noise::draw(seed, noise::LONE_SPOT + spot, plot);
            let turned = drawn & 1 == 1;
            let mut sides = lone.sides[kind];
            if turned {
                sides.reverse();
            }
            let along = |i: usize, drawn: u64| {
                let places = (PLOT - 2 * PLOT_MARGIN - sides[i]) as u64;
                plot[i] * PLOT - corner[i] + PLOT_MARGIN + (drawn % places) as i64
            };
            let at = [along(0, drawn >> 8), along(1, drawn >> 24)];
            let door = ((drawn >> 40) % 4) as u8;
            let middle = [0, 1].map(|i| at[i] + sides[i] / 2);
            if !self.clear_mode::<COUNT>(map, middle, sides[0].max(sides[1]), counts) {
                if COUNT {
                    counts.lone_spots_rejected += 1;
                }
                return None;
            }
            let Some(floor) = self.floor_of_mode::<COUNT>((map, seed), noise, at, sides, door, counts) else {
                if COUNT {
                    counts.lone_spots_rejected += 1;
                }
                return None;
            };
            Some(LoneBuilding {
                at: at.map(|at| at as u16),
                floor: i16::try_from(floor).expect("a height of the world"),
                kind: kind as u8,
                turned,
                door,
            })
        })
    }

    /// Whether a building whose middle is at `middle`, in voxels from the square's corner, and whose longer
    /// side is `long` is off every place's level ground and every road, and off the edge over a mouth.
    #[cfg(test)]
    pub(super) fn clear(&self, map: &Map, middle: [i64; 2], long: i64) -> bool {
        let mut counts = Counts::NONE;
        self.clear_mode::<false>(map, middle, long, &mut counts)
    }

    #[cfg(test)]
    pub(super) fn clear_plain(&self, map: &Map, middle: [i64; 2], long: i64) -> bool {
        let spot = middle.map(|at| at * Q);
        let off_places = self.places[..self.place_count].iter().all(|place| {
            let [dx, dz] = [0, 1].map(|i| spot[i] - i64::from(place.at[i]));
            let keep = (i64::from(place.level_radius) + long) * Q;
            dx * dx + dz * dz > keep * keep
        });
        off_places
            && self.roads[..self.road_count].iter().all(|road| {
                road.near(spot).is_none_or(|near| {
                    let tunnelled = if road.bored > 0 { MOUTH_CLEAR } else { 0 };
                    let keep = map.roads[usize::from(road.kind)].half_width + long + CLEAR + tunnelled;
                    road.within(road.abreast(spot)) > OVER_TUNNEL.max(keep) * Q || near.away > keep * Q
                })
            })
    }

    pub(super) fn clear_mode<const COUNT: bool>(
        &self,
        map: &Map,
        middle: [i64; 2],
        long: i64,
        counts: &mut Counts,
    ) -> bool {
        if COUNT {
            counts.lone_clear_calls += 1;
        }
        let spot = middle.map(|at| at * Q);
        let off_places = self.places[..self.place_count].iter().all(|place| {
            if COUNT {
                counts.lone_clear_places += 1;
            }
            let dx = spot[0] - i64::from(place.at[0]);
            let dz = spot[1] - i64::from(place.at[1]);
            let keep = (i64::from(place.level_radius) + long) * Q;
            dx.abs() > keep || dz.abs() > keep || dx * dx + dz * dz > keep * keep
        });
        off_places
            && self.roads[..self.road_count].iter().enumerate().all(|(idx, road)| {
                if COUNT {
                    counts.lone_clear_roads += 1;
                }
                let in_box = road.in_aabb(spot);
                let near = in_box.then(|| road.near(spot)).flatten();
                #[cfg(any(test, feature = "test-hooks"))]
                if COUNT && near.is_some() {
                    super::tunnel::record_lone_near(idx, spot);
                }
                #[cfg(not(any(test, feature = "test-hooks")))]
                let _ = idx;
                near.is_none_or(|near| {
                    let tunnelled = if road.bored > 0 { MOUTH_CLEAR } else { 0 };
                    let keep = map.roads[usize::from(road.kind)].half_width + long + CLEAR + tunnelled;
                    // Over a tunnel it is the middle itself that is far enough in, so that every mouth and the
                    // open road past it lie as far off along the link as a road beside the building would have to.
                    road.within(road.abreast(spot)) > OVER_TUNNEL.max(keep) * Q || near.away > keep * Q
                })
            })
    }

    /// The floor of a building at `at` with `sides` and its door on `door`, the ground before the door to the
    /// nearest voxel, or `None` where the ground at a corner or the middle lies too far from it.
    fn floor_of_mode<const COUNT: bool>(
        &self,
        (map, seed): (&Map, u64),
        noise: &mut NoiseCache,
        at: [i64; 2],
        sides: [i64; 2],
        door: u8,
        counts: &mut Counts,
    ) -> Option<i64> {
        if COUNT {
            counts.lone_floor_calls += 1;
        }
        let mut ground = |spot| self.ground_at_mode::<COUNT>(map, seed, noise, spot, counts);
        let floor = (ground(before_door(at, sides, door)) + Q / 2).div_euclid(Q);
        let [x, z] = at;
        let [w, d] = sides;
        [[x, z], [x + w, z], [x, z + d], [x + w, z + d], [x + w / 2, z + d / 2]]
            .into_iter()
            .all(|spot| (-UNDER_FLOOR * Q..=OVER_FLOOR * Q).contains(&(ground(spot) - floor * Q)))
            .then_some(floor)
    }

    /// The ground at `spot`, in voxels from the square's corner, on the facet that the lattice has there: a
    /// cell of nodes is cut along its diagonal from the lowest corner to the highest.
    pub(super) fn ground_at_mode<const COUNT: bool>(
        &self,
        map: &Map,
        seed: u64,
        noise: &mut NoiseCache,
        spot: [i64; 2],
        counts: &mut Counts,
    ) -> i64 {
        let [x, z] = [0, 1].map(|i| self.square[i] * SQUARE + spot[i]);
        let [f, g] = [x, z].map(|at| at.rem_euclid(NODE));
        let mut node = |dx: i64, dz: i64| {
            let (nx, nz) = (x - f + dx * NODE, z - g + dz * NODE);
            #[cfg(any(test, feature = "test-hooks"))]
            if COUNT {
                let node_spot = [(nx - self.square[0] * SQUARE) * Q, (nz - self.square[1] * SQUARE) * Q];
                for (idx, road) in self.roads[..self.road_count].iter().enumerate() {
                    if road.in_aabb(node_spot) && road.near(node_spot).is_some() {
                        super::tunnel::record_lone_near(idx, node_spot);
                    }
                }
            }
            self.foot_with(noise, map, seed, nx, nz).ground
        };
        let (a, c) = (node(0, 0), node(1, 1));
        let (b, first, second) = if f >= g { (node(1, 0), f, g) } else { (node(0, 1), g, f) };
        if COUNT {
            counts.lone_floor_points += 1;
            counts.lone_node_lands += 3;
            counts.lone_lands += 3;
            counts.nodes_shaped += 3;
        }
        a + ((b - a) * first + (c - b) * second).div_euclid(NODE)
    }
}
