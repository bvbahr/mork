//! Which roads are driven, settled by rule before any drive: for each kind, over the three seeds' roads together,
//! 12 by the dice, the 3 with the steepest facet on the tread, the 3 with the tightest bend and, for a kind that has
//! them, 3 with a tunnel by the dice.

use std::fmt::Write as _;

use mork_core::look_map;

use crate::course::dice;
use crate::ground::VOXEL;
use crate::map::{self, Line, Road};

const DICE: u64 = 2026;

/// Half a kind's tread, in metres.
pub fn half_tread(kind: usize) -> f64 {
    look_map::map().expect("the map is installed").roads[kind].half_width as f64 * VOXEL
}

/// The steepest of the baked facets that lie on the tread of the driven stretch, in percent.
pub fn steepest(road: &Road) -> f64 {
    let half = half_tread(road.kind);
    let line = Line::new(road.stretch());
    map::triangles(road.seed, &line, half + 2.0, None)
        .iter()
        .filter_map(|t| {
            let middle: [f64; 3] = std::array::from_fn(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0);
            let near = line.nearest(middle[0], middle[2], half)?;
            // The land over a tunnel is no tread.
            if (middle[1] - near.height).abs() > 2.0 {
                return None;
            }
            let (u, v) = ([0, 1, 2].map(|i| t[1][i] - t[0][i]), [0, 1, 2].map(|i| t[2][i] - t[0][i]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let area = n.iter().map(|c| c * c).sum::<f64>().sqrt();
            (area > 1e-6 && n[1] > 0.3 * area).then(|| 100.0 * n[0].hypot(n[2]) / n[1])
        })
        .fold(0.0, f64::max)
}

/// The radius of the tightest bend of the driven stretch, each by three points 8 m apart along it.
pub fn tightest(road: &Road) -> (f64, f64) {
    let points = road.stretch();
    let line = Line::new(points);
    let long = line.along[line.along.len() - 1];
    let at = |s: f64| {
        let i = line.along.partition_point(|&a| a < s).clamp(1, points.len() - 1);
        let t = (s - line.along[i - 1]) / (line.along[i] - line.along[i - 1]).max(1e-9);
        [0, 1].map(|k| points[i - 1].at[k] + (points[i].at[k] - points[i - 1].at[k]) * t)
    };
    let mut best = (f64::MAX, 0.0);
    let mut s = 8.0;
    while s < long - 8.0 {
        let [a, b, c] = [at(s - 8.0), at(s), at(s + 8.0)];
        let side = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
        let twice = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
        let radius = side(a, b) * side(b, c) * side(a, c) / (2.0 * twice.max(1e-9));
        if radius < best.0 {
            best = (radius, s);
        }
        s += 1.0;
    }
    best
}

fn tunnelled(road: &Road) -> f64 {
    road.stretch()
        .windows(2)
        .filter(|w| w[1].tunnel)
        .map(|w| (w[1].at[0] - w[0].at[0]).hypot(w[1].at[1] - w[0].at[1]))
        .sum()
}

fn length(road: &Road) -> f64 {
    let line = Line::new(road.stretch());
    line.along[line.along.len() - 1]
}

/// `count` of `from` by the dice, none twice.
fn drawn(mut from: Vec<usize>, count: usize, dice: &mut impl FnMut() -> f64) -> Vec<usize> {
    let mut out = Vec::new();
    while out.len() < count && !from.is_empty() {
        out.push(from.swap_remove((dice() * from.len() as f64) as usize));
    }
    out
}

/// The table of the chosen roads, one a line.
pub fn choose() -> String {
    let all: Vec<Road> = map::SEEDS.iter().flat_map(|&seed| map::roads(seed)).collect();
    let mut out = String::from(
        "# Written by `look_roads <content> choose`, before any drive. kind, seed, the squares of its two places, why it \
         was taken, driven length m, steepest facet on the tread %, tightest bend m, tunnel m\n",
    );
    for (kind, name) in crate::slopes::KINDS.iter().map(|k| k.0).enumerate() {
        let pool: Vec<usize> = (0..all.len()).filter(|&i| all[i].kind == kind).collect();
        let steep: Vec<f64> = pool.iter().map(|&i| steepest(&all[i])).collect();
        let bend: Vec<f64> = pool.iter().map(|&i| tightest(&all[i]).0).collect();
        let by = |values: &[f64], sign: f64| -> Vec<usize> {
            let mut order: Vec<usize> = (0..pool.len()).collect();
            order.sort_by(|&a, &b| (sign * values[a]).total_cmp(&(sign * values[b])).then(a.cmp(&b)));
            order.into_iter().take(3).collect()
        };
        let mut dice = dice(DICE + kind as u64);
        let mut taken: Vec<(usize, Vec<&str>)> = Vec::new();
        let mut take = |places: Vec<usize>, why: &'static str| {
            for p in places {
                match taken.iter_mut().find(|t| t.0 == p) {
                    Some(t) => t.1.push(why),
                    None => taken.push((p, vec![why])),
                }
            }
        };
        take(drawn((0..pool.len()).collect(), 12, &mut dice), "dice");
        take(by(&steep, -1.0), "steepest");
        take(by(&bend, 1.0), "bend");
        let bored: Vec<usize> = (0..pool.len()).filter(|&p| all[pool[p]].tunnel()).collect();
        let tunnels = bored.len();
        take(drawn(bored, 3, &mut dice), "tunnel");
        writeln!(
            out,
            "# {name}: {} roads in the pool, {tunnels} with a tunnel; the steepest facet of the pool {:.2} %, the \
             tightest bend {:.0} m",
            pool.len(),
            steep.iter().copied().fold(0.0, f64::max),
            bend.iter().copied().fold(f64::MAX, f64::min)
        )
        .unwrap();
        for (p, why) in taken {
            let road = &all[pool[p]];
            let [[a, b], [c, d]] = road.ends;
            writeln!(
                out,
                "{name}\t{}\t{a}\t{b}\t{c}\t{d}\t{}\t{:.0}\t{:.2}\t{:.0}\t{:.0}",
                road.seed,
                why.join("+"),
                length(road),
                steep[p],
                bend[p],
                tunnelled(road)
            )
            .unwrap();
        }
    }
    out
}

/// The roads of a table of `choose`, in its order.
pub fn chosen(table: &str) -> Vec<Road> {
    let all: Vec<Road> = map::SEEDS.iter().flat_map(|&seed| map::roads(seed)).collect();
    table
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|line| {
            let words: Vec<&str> = line.split('\t').collect();
            let number = |i: usize| words[i].parse::<i64>().expect("a square");
            let seed: u64 = words[1].parse().expect("a seed");
            let ends = [[number(2), number(3)], [number(4), number(5)]];
            all.iter().find(|r| r.seed == seed && r.ends == ends).expect("the map has the road").clone()
        })
        .collect()
}
