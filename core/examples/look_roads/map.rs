//! The map's roads as the trial of the map walk has them, and the ground along one: the field at the nodes of the
//! 2 m lattice, from `List::foot`, baked as the surface where it is nought.
//!
//! The client of the map walk draws that field's blocks and moves their corners toward the facets on its own
//! (client/src/look_facets.c); this is the field itself, which the generator is to make.

use std::collections::{HashMap, HashSet};

use mork_core::look_map;
use mork_core::world::map::{Foot, Q, SQUARE, Square};

use crate::bake;
use crate::ground::{Ground, Triangle, VOXEL};

/// The map walk's own seed and two that it was not looked at on.
pub const SEEDS: [u64; 3] = [1_618_033_988_749, 1, 2];
/// How many squares each way from the start's the roads are taken from.
const REACH: i64 = 4;
/// How far from a road's middle its ground is baked, in metres: the tread, the banks and 16 m beside them.
const CORRIDOR: f64 = 48.0;
/// How far past each end of the driven stretch the road is baked, in metres.
const RUN_OUT: f64 = 40.0;

#[derive(Clone, Copy)]
pub struct Point {
    /// x, z and the road's height, in metres.
    pub at: [f64; 2],
    pub height: f64,
    pub tunnel: bool,
}

#[derive(Clone)]
pub struct Road {
    pub seed: u64,
    pub kind: usize,
    pub ends: [Square; 2],
    /// The road's whole line between its places' middles, a point about every metre.
    pub line: Vec<Point>,
    /// The points from where it has left the first place's level ground to where it reaches the other's.
    pub from: usize,
    pub to: usize,
}

impl Road {
    pub fn name(&self) -> String {
        let [[a, b], [c, d]] = self.ends;
        format!("{} {a},{b}/{c},{d}", self.seed)
    }

    /// The driven stretch.
    pub fn stretch(&self) -> &[Point] {
        &self.line[self.from..=self.to]
    }

    pub fn tunnel(&self) -> bool {
        self.stretch().iter().any(|p| p.tunnel)
    }

    /// The baked stretch: the driven one and its run-outs.
    fn baked(&self) -> &[Point] {
        let run = RUN_OUT as usize;
        &self.line[self.from.saturating_sub(run)..(self.to + run).min(self.line.len())]
    }
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Every road of a seed whose two places lie in the squares read, in the order of its ends.
pub fn roads(seed: u64) -> Vec<Road> {
    let mut places: HashMap<Square, ([f64; 2], f64)> = HashMap::new();
    let mut routes = Vec::new();
    for z in -REACH..=REACH {
        for x in -REACH..=REACH {
            let built = look_map::square(seed, [x, z]);
            if let Some(place) = built.list.own_place() {
                let at = place.at.map(|c| c as f64 * VOXEL);
                places.insert([x, z], (at, place.level_radius as f64 * VOXEL));
            }
            routes.extend(built.list.routes());
        }
    }
    routes.sort_by_key(|r| r.ends);
    routes.dedup_by_key(|r| r.ends);
    let metres = |v: i64| v as f64 / Q as f64 * VOXEL;
    routes
        .iter()
        .filter_map(|route| {
            let line: Vec<Point> = route
                .points
                .iter()
                .map(|&(at, height, tunnel)| Point { at: at.map(metres), height: metres(height), tunnel })
                .collect();
            let [a, b] = [*places.get(&route.ends[0])?, *places.get(&route.ends[1])?];
            let [a, b] = if apart(a.0, line[0].at) <= apart(b.0, line[0].at) { [a, b] } else { [b, a] };
            let from = line.iter().position(|p| apart(p.at, a.0) > a.1)?;
            let to = from + line[from..].iter().position(|p| apart(p.at, b.0) <= b.1)?;
            (to > from + 20).then_some(Road { seed, kind: route.kind, ends: route.ends, line, from, to })
        })
        .collect()
}

/// A line's points by their place, to ask which is nearest to a spot.
pub struct Line<'a> {
    pub points: &'a [Point],
    /// The length up to each point.
    pub along: Vec<f64>,
    near: HashMap<(i32, i32), Vec<usize>>,
}

const BUCKET: f64 = 8.0;

#[derive(Clone, Copy)]
pub struct Near {
    pub away: f64,
    pub along: f64,
    pub height: f64,
    pub tunnel: bool,
}

impl<'a> Line<'a> {
    pub fn new(points: &'a [Point]) -> Self {
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + apart(pair[0].at, pair[1].at));
        }
        let mut near: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, p) in points.iter().enumerate().take(points.len() - 1) {
            near.entry(bucket(p.at)).or_default().push(i);
        }
        Self { points, along, near }
    }

    /// The nearest of the line within `reach` metres of a spot.
    pub fn nearest(&self, x: f64, z: f64, reach: f64) -> Option<Near> {
        let own = bucket([x, z]);
        let rings = (reach / BUCKET).ceil() as i32 + 1;
        let mut best: Option<Near> = None;
        for bx in own.0 - rings..=own.0 + rings {
            for bz in own.1 - rings..=own.1 + rings {
                for &i in self.near.get(&(bx, bz)).into_iter().flatten() {
                    let (a, b) = (self.points[i], self.points[i + 1]);
                    let way = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
                    let long = (way[0] * way[0] + way[1] * way[1]).max(1e-12);
                    let t = (((x - a.at[0]) * way[0] + (z - a.at[1]) * way[1]) / long).clamp(0.0, 1.0);
                    let away = (x - a.at[0] - way[0] * t).hypot(z - a.at[1] - way[1] * t);
                    if away <= reach && best.is_none_or(|n| away < n.away) {
                        best = Some(Near {
                            away,
                            along: self.along[i] + long.sqrt() * t,
                            height: a.height + (b.height - a.height) * t,
                            tunnel: a.tunnel || b.tunnel,
                        });
                    }
                }
            }
        }
        best
    }
}

fn bucket(at: [f64; 2]) -> (i32, i32) {
    ((at[0] / BUCKET).floor() as i32, (at[1] / BUCKET).floor() as i32)
}

/// The nodes' columns asked of the map so far, by node along x and z.
pub struct Feet {
    seed: u64,
    known: HashMap<(i32, i32), Foot>,
}

impl Feet {
    pub fn new(seed: u64) -> Self {
        Self { seed, known: HashMap::new() }
    }

    pub fn at(&mut self, i: i32, k: i32) -> Foot {
        let seed = self.seed;
        *self.known.entry((i, k)).or_insert_with(|| {
            let (x, z) = (i64::from(i * 4), i64::from(k * 4));
            let built = look_map::square(seed, [x.div_euclid(SQUARE), z.div_euclid(SQUARE)]);
            built.list.foot(look_map::map().expect("the map is installed"), seed, x, z)
        })
    }
}

/// The triangles of the cells within `reach` metres of the line, one node of `raised` lifted by so many voxels.
pub fn triangles(seed: u64, line: &Line, reach: f64, raised: Option<([i32; 2], i64)>) -> Vec<Triangle> {
    let cell = f64::from(4) * VOXEL;
    let mut cells: HashSet<(i32, i32)> = HashSet::new();
    let span = (reach / cell).ceil() as i32;
    for p in line.points {
        let own = [p.at[0], p.at[1]].map(|c| (c / cell).floor() as i32);
        for i in own[0] - span..=own[0] + span {
            for k in own[1] - span..=own[1] + span {
                let middle = [i, k].map(|c| (f64::from(c) + 0.5) * cell);
                if apart(middle, p.at) <= reach {
                    cells.insert((i, k));
                }
            }
        }
    }
    let mut cells: Vec<(i32, i32)> = cells.into_iter().collect();
    cells.sort_unstable();
    let mut feet = Feet::new(seed);
    let mut out = Vec::new();
    for (i, k) in cells {
        let four = [(i, k), (i + 1, k), (i, k + 1), (i + 1, k + 1)].map(|(a, b)| {
            let mut foot = feet.at(a, b);
            if let Some((_, voxels)) = raised.filter(|r| r.0 == [a, b]) {
                foot.ground += voxels * Q;
            }
            (a, b, foot)
        });
        let voxel = |v: i64| v.div_euclid(Q) as i32;
        let mut low = four.iter().map(|f| voxel(f.2.ground)).min().unwrap_or(0);
        let mut high = four.iter().map(|f| voxel(f.2.ground)).max().unwrap_or(0);
        let middle = [i, k].map(|c| (f64::from(c) + 0.5) * cell);
        // A bore lies under the ground its column tells of.
        if let Some(near) = line.nearest(middle[0], middle[1], 24.0)
            && line.points.iter().any(|p| p.tunnel && apart(p.at, middle) < 32.0)
        {
            let road = (near.height / VOXEL) as i32;
            (low, high) = (low.min(road - 12), high.max(road + 20));
        }
        let depth = |n: [i32; 3]| {
            let foot = four.iter().find(|f| f.0 == n[0] && f.1 == n[2]).expect("a corner of the cell").2;
            foot.depth(i64::from(n[1] * 4))
        };
        for j in low.div_euclid(4) - 1..=high.div_euclid(4) + 1 {
            bake::cell([i, j, k], &depth, &mut out);
        }
    }
    out
}

/// The ground along a road's baked stretch.
pub fn ground(road: &Road, raised: Option<([i32; 2], i64)>) -> Ground {
    Ground::new(triangles(road.seed, &Line::new(road.baked()), CORRIDOR, raised))
}
