//! U-B3DYJFH5EUPAZBQV throwaway: the round after the owner's answers. The span, tunnels in the depth field, lone buildings.
use crate::layout::*;
use crate::{Land, median, quantile, roads_of, save};
use std::collections::HashMap;

fn metres(a: [i64; 2], b: [i64; 2]) -> f64 {
    ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / 2.0
}

/// 20 to 22: how far it is from a place to the next, over 32 by 32 squares of each seed.
pub fn span(options: &str, seeds: &[String]) {
    let half = 16;
    let (mut all, mut towns_apart, mut count, mut farthest) = (vec![], f64::MAX, [0usize; 4], 0i64);
    let mut empty = 0;
    let share = |v: &[f64], low: f64, high: f64| 100.0 * v.iter().filter(|d| (low..high).contains(*d)).count() as f64 / v.len() as f64;
    for seed in seeds {
        let world = crate::second::world(seed.parse().unwrap(), options);
        let mut cache = Cache::default();
        let mut places = vec![];
        for z in -half - 4..half + 4 {
            for x in -half - 4..half + 4 {
                let p = world.named(&mut cache, [x, z]);
                if p.size != EMPTY {
                    places.push(p);
                } else if x >= -half && x < half && z >= -half && z < half {
                    empty += 1;
                }
            }
        }
        let mut next = vec![];
        for p in places.iter().filter(|p| p.square.iter().all(|c| (-half..half).contains(c))) {
            count[p.size as usize] += 1;
            next.push(places.iter().filter(|q| q.square != p.square).map(|q| metres(p.at, q.at)).fold(f64::MAX, f64::min));
            if p.size == TOWN {
                towns_apart = places.iter().filter(|q| q.size == TOWN && q.square != p.square).map(|q| metres(p.at, q.at)).fold(towns_apart, f64::min);
            }
        }
        for z in -half..half {
            for x in -half..half {
                let p = world.place(&mut cache, [x, z]);
                for q in world.links(&mut cache, [x, z]) {
                    farthest = farthest.max(metres(p.at, world.place(&mut cache, q).at) as i64);
                }
            }
        }
        println!("seed {seed}: {} places; 450 to 1350 m off the next {:.1} %; p10 {:.0} median {:.0} p90 {:.0} m", next.len(), share(&next, 450.0, 1350.0),
            quantile(&mut next.clone(), 0.1), median(&mut next.clone()), quantile(&mut next.clone(), 0.9));
        all.extend(next);
    }
    println!("20 all {}: inside {:.1} %, under 450 {:.1} %, over 1350 {:.1} %, over 1800 {:.1} %; nearest {:.0} m", all.len(), share(&all, 450.0, 1350.0), share(&all, 0.0, 450.0),
        share(&all, 1350.0, 1e9), share(&all, 1800.0, 1e9), quantile(&mut all.clone(), 0.0));
    println!("21 thirds: {:.1} {:.1} {:.1} %; p10 {:.0} p25 {:.0} median {:.0} p75 {:.0} p90 {:.0} m", share(&all, 450.0, 750.0), share(&all, 750.0, 1050.0), share(&all, 1050.0, 1350.0),
        quantile(&mut all.clone(), 0.1), quantile(&mut all.clone(), 0.25), median(&mut all.clone()), quantile(&mut all.clone(), 0.75), quantile(&mut all, 0.9));
    println!("   farms {} villages {} towns {}, crossroads {empty}; towns apart at least {towns_apart:.0} m; longest link {farthest} m", count[1], count[2], count[3]);
}

/// The depth field between its nodes, in metres: linear in the six tetrahedra of a cell, split along one diagonal.
struct Rock<'a> {
    l: &'a mut Land,
    nodes: HashMap<[i64; 3], f64>,
}
impl Rock<'_> {
    fn node(&mut self, n: [i64; 3]) -> f64 {
        if let Some(f) = self.nodes.get(&n) {
            return *f;
        }
        let v = n.map(|c| c * NODE);
        let ground = self.l.node(n[0], n[2]).height;
        self.l.fresh(v[0], v[2]);
        let s = [v[0].div_euclid(self.l.world.square), v[2].div_euclid(self.l.world.square)];
        let f = self.l.world.depth(ground, &self.l.near[&s].1, v) as f64 / 512.0;
        self.nodes.insert(n, f);
        f
    }
    fn at(&mut self, p: [f64; 3]) -> f64 {
        let low = p.map(|c| (c / 2.0).floor());
        let part: [f64; 3] = std::array::from_fn(|i| p[i] / 2.0 - low[i]);
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| part[b].total_cmp(&part[a]));
        let mut n = low.map(|c| c as i64);
        let mut value = self.node(n);
        let mut before = value;
        for axis in order {
            n[axis] += 1;
            let now = self.node(n);
            value += part[axis] * (now - before);
            before = now;
        }
        value
    }
    /// The height at which the ground ends going up, between two heights the first of which is in it.
    fn floor(&mut self, x: f64, z: f64, low: f64, high: f64) -> f64 {
        let (mut low, mut high) = (low, high);
        for _ in 0..30 {
            let mid = (low + high) / 2.0;
            if self.at([x, mid, z]) > 0.0 { low = mid } else { high = mid }
        }
        low
    }
    /// How much ground lies unbroken on a way from a point in a bore, from so far on, which is where it leaves the room the
    /// bore is meant to have; looked at for 40 m. Beside it, for a way that starts in air there: how far on the first ground
    /// is, and how much lies unbroken from it.
    fn thick(&mut self, p: [f64; 3], d: [f64; 3], from: f64) -> (f64, f64, f64) {
        let at = |s: f64| std::array::from_fn(|i| p[i] + d[i] * s);
        let mut gap = 0.0;
        while gap < 8.0 && self.at(at(from + gap)) <= 0.0 {
            gap += 0.005;
        }
        let (mut on, mut last) = (0.0, 0.0);
        while on < 40.0 && self.at(at(from + gap + on)) > 0.0 {
            last = on;
            on += 0.05;
        }
        (if gap > 0.0 { 0.0 } else { last }, gap, last)
    }
}

/// A road's own length, worked out apart from the rules' whole numbers: metres from its first place, by parts of its axis.
pub struct Way(Vec<f64>);
impl Way {
    pub fn of(r: &Road) -> Self {
        let (whole, count) = ((r.n as i64) << 12, r.n as i64 * 64);
        let mut sum = 0.0;
        let mut out = vec![0.0];
        for i in 0..count {
            let (p, q) = (r.middle(whole * i / count), r.middle(whole * (i + 1) / count));
            sum += (q[0] - p[0]).hypot(q[1] - p[1]) / 2.0;
            out.push(sum);
        }
        Self(out)
    }
    pub fn at(&self, part: f64) -> f64 {
        let x = part.clamp(0.0, 1.0) * (self.0.len() - 1) as f64;
        let i = (x as usize).min(self.0.len() - 2);
        self.0[i] + (self.0[i + 1] - self.0[i]) * (x - i as f64)
    }
    fn mouths(&self, r: &Road) -> Vec<[f64; 2]> {
        let whole = f64::from((r.n as i32) << 12);
        r.bores[..usize::from(r.bored)].iter().map(|b| b.map(|t| self.at(f64::from(t) / whole))).collect()
    }
    /// From a place on the road to the nearest mouth, in metres; without one, far.
    pub fn to_mouth(&self, r: &Road, part: f64) -> f64 {
        let s = self.at(part);
        self.mouths(r).iter().flatten().map(|m| (m - s).abs()).fold(f64::MAX, f64::min)
    }
    /// How far inside a tunnel, below 0 before one.
    fn within(&self, r: &Road, part: f64) -> f64 {
        let s = self.at(part);
        self.mouths(r).iter().map(|m| (s - m[0]).min(m[1] - s)).fold(f64::MIN, f64::max)
    }
}

/// From a point to the corridor of a link, in metres: the true distance to its outline, or 0 in it. Worked out apart from
/// `Link::off`, which the rule uses.
fn to_corridor(p: [f64; 2], a: &Place, b: &Place, n: usize) -> f64 {
    let (a, b) = (a.at.map(|c| c as f64 / 2.0), b.at.map(|c| c as f64 / 2.0));
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let d = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    let (o, stage) = ([p[0] - a[0], p[1] - a[1]], long / n as f64);
    let (s, side) = (o[0] * d[0] + o[1] * d[1], (o[1] * d[0] - o[0] * d[1]).abs());
    let open = (n as f64 / 2.0).min(8.0);
    let line = [[0.0, 0.0], [stage * open, 16.0 * open], [long - stage * open, 16.0 * open], [long, 0.0]];
    let mut out = f64::MAX;
    let mut inside = s > 0.0 && s < long;
    for w in line.windows(2) {
        let (u, v) = (w[0], w[1]);
        let e = [v[0] - u[0], v[1] - u[1]];
        let ee = e[0] * e[0] + e[1] * e[1];
        if ee < 1e-9 { continue; }
        let t = (((s - u[0]) * e[0] + (side - u[1]) * e[1]) / ee).clamp(0.0, 1.0);
        out = out.min((s - u[0] - e[0] * t).hypot(side - u[1] - e[1] * t));
        if s >= u[0] && s <= v[0] && side > u[1] + e[1] * (s - u[0]) / e[0].max(1e-9) { inside = false; }
    }
    if inside { 0.0 } else { out }
}

/// The road's middle and its way at each metre or so: the stage, the spot in metres, the way.
fn stations(r: &Road) -> Vec<(i64, [f64; 2], [f64; 2])> {
    let (whole, count) = ((r.n as i64) << 12, r.len / 512);
    (0..count).map(|i| {
        let (t, u) = (whole * i / count, whole * (i + 1) / count);
        let (p, q) = (r.middle(t).map(|c| c / 2.0), r.middle(u).map(|c| c / 2.0));
        let long = (q[0] - p[0]).hypot(q[1] - p[1]);
        (t, p, [(q[0] - p[0]) / long, (q[1] - p[1]) / long])
    }).collect()
}

/// 25 to 27 and 30.
pub fn checks(world: World, half: i64) {
    let mut l = Land::of(world.clone());
    let roads = roads_of(&world, &mut l.cache, half);
    // Beyond the window too, or a tunnel at its edge would be held against too little.
    let every = roads_of(&world, &mut l.cache, half + 3);
    let taken: Vec<Road> = roads.into_iter().filter(|r| r.kind.is_some()).collect();
    // 30b: each tunnel against every link there is, whatever became of it, every place and every other tunnel; and its
    // road again from nothing.
    let line = |r: &Road| -> Vec<[f64; 2]> { stations(r).into_iter().filter(|s| r.within(s.0) >= 0).map(|s| s.1).collect() };
    let tunnels: Vec<(&Road, Vec<[f64; 2]>)> = every.iter().filter(|r| r.kind.is_some() && r.bored > 0).map(|r| (r, line(r))).collect();
    let ends = |r: &Road| (r.a.square, r.b.square);
    let (mut to_link, mut to_place, mut to_tunnel) = (f64::MAX, f64::MAX, f64::MAX);
    let (mut again, mut asked, mut bends, mut shared, mut close_mouths, mut nearest_mouths) = (0, 0, 0.0f64, 0, 0, f64::MAX);
    for r in taken.iter().filter(|r| r.bored > 0) {
        asked += 1;
        again += u32::from(world.road(&mut Cache::default(), r.b.square, r.a.square) != *r);
        let points = line(r);
        for q in every.iter().filter(|q| ends(q) != ends(r)) {
            if points.iter().step_by(64).chain(points.last()).all(|p| to_corridor(*p, &q.a, &q.b, q.n) > 250.0) { continue; }
            let near = points.iter().map(|p| to_corridor(*p, &q.a, &q.b, q.n)).fold(f64::MAX, f64::min);
            to_link = to_link.min(near);
            shared += u32::from(near < 250.0 && [q.a.square, q.b.square].iter().any(|s| *s == r.a.square || *s == r.b.square));
        }
        for (q, others) in tunnels.iter().filter(|(q, _)| ends(q) != ends(r)) {
            if (0..2).any(|i| q.a.at[i].min(q.b.at[i]) - 1000 > r.a.at[i].max(r.b.at[i]) || q.a.at[i].max(q.b.at[i]) + 1000 < r.a.at[i].min(r.b.at[i])) { continue; }
            to_tunnel = points.iter().flat_map(|p| others.iter().map(move |q| (p[0] - q[0]).hypot(p[1] - q[1]))).fold(to_tunnel, f64::min);
        }
        for q in every.iter().flat_map(|q| [&q.a, &q.b]).filter(|q| q.size != EMPTY) {
            let at = q.at.map(|c| c as f64 / 2.0);
            to_place = points.iter().map(|p| (p[0] - at[0]).hypot(p[1] - at[1])).fold(f64::MAX, f64::min).min(to_place + reserve(q) as f64 / 512.0) - reserve(q) as f64 / 512.0;
        }
        let way = Way::of(r);
        for w in way.mouths(r).windows(2) {
            close_mouths += u32::from(w[1][0] - w[0][1] < 32.0);
            nearest_mouths = nearest_mouths.min(w[1][0] - w[0][1]);
        }
        for w in stations(r).windows(9).filter(|w| r.within(w[4].0) >= 0) {
            let turn = (w[0].2[0] * w[8].2[1] - w[0].2[1] * w[8].2[0]).abs().asin() / 8.0;
            bends = bends.max(turn);
        }
    }
    println!("30b seed {}: from a tunnel's middle at least {to_link:.1} m to another link's corridor (79 wanted), {to_place:.1} m to a place's reserve (15), {to_tunnel:.1} m to another road's tunnel (30); other when asked again {again} of {asked}", world.seed);
    println!("   met in it: {shared} tunnels and links of one place under 250 m apart, {close_mouths} tunnels under 32 m behind another of their road, the nearest {nearest_mouths:.1} m, the tightest bend {:.0} m", 1.0 / bends);
    // 27c and 29b.
    let long: Vec<f64> = taken.iter().flat_map(|r| Way::of(r).mouths(r)).map(|m| m[1] - m[0]).collect();
    let total: Vec<f64> = taken.iter().filter(|r| r.bored > 0).map(|r| Way::of(r).mouths(r).iter().map(|m| m[1] - m[0]).sum()).collect();
    println!("29 tunnels {} in {} roads, {:.1} km; long p10 {:.0} median {:.0} p90 {:.0}, least {:.1} most {:.1} m; {} under 30 m; on one road at most {} of them, {:.0} m", long.len(), total.len(), long.iter().sum::<f64>() / 1000.0,
        quantile(&mut long.clone(), 0.1), median(&mut long.clone()), quantile(&mut long.clone(), 0.9), quantile(&mut long.clone(), 0.0), quantile(&mut long.clone(), 1.0), long.iter().filter(|l| **l < 30.0).count(),
        taken.iter().map(|r| r.bored).max().unwrap_or(0), total.iter().copied().fold(0.0, f64::max));
    // 30: how near a road comes to a place that is not its own, and a tunnel to any.
    let (mut other, mut own) = (f64::MAX, f64::MAX);
    let mut inside = 0;
    for r in &taken {
        for (t, p, _) in stations(r) {
            let s = p.map(|c| (c as i64 * 2).div_euclid(world.square));
            for q in world.places_near(&mut l.cache, s) {
                let far = (q.at[0] as f64 / 2.0 - p[0]).hypot(q.at[1] as f64 / 2.0 - p[1]);
                if q.square != r.a.square && q.square != r.b.square {
                    other = other.min(far);
                }
                // A crossroads with nothing in it has no underground.
                if r.within(t) >= 0 && q.size != EMPTY {
                    let reserve = (PADS[q.size as usize] as f64 / 2.0 + 64.0).min(160.0);
                    own = own.min(far - reserve);
                    inside += u32::from(far < reserve);
                }
            }
        }
    }
    println!("30 seed {}: a road's middle comes within {other:.0} m of a place not its own; metres of tunnel in a place's underground {inside}, the least left {own:.0} m", world.seed);
    let (mut bores, mut metres_in, mut points, mut shut, mut shut_by) = (0, 0, 0u64, 0u64, 0u64);
    let (mut floors, mut across_bad, mut along_bad, mut worst_across, mut worst_over) = (0u64, 0u64, 0u64, 0.0f64, f64::MIN);
    let (mut held, mut thin, mut thinnest) = (0u64, 0u64, f64::MAX);
    // Of the roof's rays and the walls': how many start in air, and the widest gap.
    let (mut airy, mut widest, mut least_after) = ([0u64; 2], [0.0f64; 2], f64::MAX);
    let mut rock = Rock { l: &mut l, nodes: HashMap::new() };
    for r in taken.iter().filter(|r| r.bored > 0) {
        bores += usize::from(r.bored);
        rock.nodes.clear();
        let kind = &world.roads[r.kind.unwrap()];
        let tread = kind.half as f64 / 512.0;
        let limit = kind.rise as f64 / (STAGE * Q) as f64 * 1.06 + 0.005;
        let way = Way::of(r);
        for (t, p, d) in stations(r) {
            let within = way.within(r, t as f64 / f64::from((r.n as i32) << 12));
            if within < -20.0 {
                continue;
            }
            let h = r.height_at(t) as f64 / 512.0;
            let spot = |a: f64, o: f64| [p[0] + d[0] * a - d[1] * o, p[1] + d[1] * a + d[0] * o];
            // 25.
            let steps = (tread * 4.0) as i64;
            for i in -steps..=steps {
                let q = spot(0.0, i as f64 / 4.0 * 2.0 / 2.0);
                for up in [0.3, 1.0, 1.7, 2.4, 3.1, 3.8, 4.5] {
                    points += 1;
                    let is = rock.at([q[0], h + up, q[1]]) > 0.0;
                    shut += u64::from(is);
                    shut_by += u64::from(is && within.abs() < 4.0);
                }
            }
            if within < 0.0 {
                continue;
            }
            metres_in += 1;
            // 26.
            for i in -steps..=steps {
                let o = i as f64 / 4.0;
                let mut on = |a: f64, o: f64| { let q = spot(a, o); rock.floor(q[0], q[1], h - 2.0, h + 2.0) };
                let along = ((on(0.1, o) - on(-0.1, o)) / 0.2).abs();
                let across = ((on(0.0, o + 0.1) - on(0.0, o - 0.1)) / 0.2).abs();
                floors += 1;
                across_bad += u64::from(across > 0.06);
                along_bad += u64::from(along > limit);
                worst_across = worst_across.max(across);
                worst_over = worst_over.max(along - limit);
                if along > limit {
                    println!("   {} at {p:.0?}, {o} m off the middle, {within:.1} m in: {:.2} %, the middle's own {:.2} %", kind.name, 100.0 * along,
                        100.0 * ((on(2.0, 0.0) - on(-2.0, 0.0)) / 4.0).abs());
                }
            }
            // 27: up through the roof, and out through both walls.
            if within < 4.0 {
                continue;
            }
            let wall = (kind.half + BORE_SIDE) as f64 / 512.0;
            let mut look = |off: f64, from: [f64; 3], way: [f64; 3]| {
                let up = (BORE_CROWN as f64 / 512.0 + h - from[1]) / way[1].max(1e-9);
                let side = (wall - off) / way[0].hypot(way[2]).max(1e-9);
                let (thick, gap, after) = rock.thick(from, way, up.min(side));
                held += 1;
                // 27d.
                if gap > 0.0 {
                    let of = usize::from(up > side);
                    airy[of] += 1;
                    widest[of] = widest[of].max(gap);
                }
                least_after = least_after.min(after);
                if after < 4.0 {
                    // What the ray meets, every 0.1 m.
                    println!("   {}", (0..240).map(|i| if rock.at(std::array::from_fn(|c| from[c] + way[c] * f64::from(i) / 10.0)) > 0.0 { '#' } else { '.' }).collect::<String>());
                    println!("   thin: {} at {from:.0?} towards {way:.1?}, {within:.1} m in, {gap:.3} m of air, then {after:.1} m; places {:?} {:?}", kind.name, r.a, r.b);
                }
                thin += u64::from(thick < 4.0);
                thinnest = thinnest.min(thick);
            };
            for i in -4..=4 {
                let q = spot(0.0, f64::from(i) / 4.0 * (wall - 1.0));
                look(0.0, [q[0], h + 2.0, q[1]], [0.0, 1.0, 0.0]);
            }
            for side in [-1.0, 1.0] {
                for up in [0.5, 2.0, 4.0, 5.5] {
                    look(0.0, [p[0], h + up, p[1]], [-d[1] * side, 0.0, d[0] * side]);
                }
                // Through the corner between.
                look(0.0, [p[0], h + 3.0, p[1]], [-d[1] * side * 0.92, 0.39, d[0] * side * 0.92]);
                look(0.0, [p[0], h + 3.0, p[1]], [-d[1] * side * 0.71, 0.71, d[0] * side * 0.71]);
            }
        }
    }
    println!("25 seed {}: {bores} tunnels, {metres_in} m; {shut} of {points} points in the way, {shut_by} of them within 4 m of a mouth", world.seed);
    println!("26 floor: over 6 % across {across_bad} of {floors}, the worst {:.1} %; too steep along {along_bad}, the worst by {:.2} %", 100.0 * worst_across, 100.0 * worst_over);
    println!("27d seed {}: from the outline under 4 m {thin} of {held}, the least {thinnest:.2} m; in air there: roof {} by up to {:.3} m, walls {} by up to {:.3} m; from the first rock on the least {least_after:.2} m",
        world.seed, airy[0], widest[0], airy[1], widest[1]);
}

pub struct Lone {
    pub at: [i64; 4],
    pub kind: usize,
    pub floor: i64,
    /// The spot a metre before the door, in metres.
    pub door: [f64; 2],
}
/// What content would say: a name, its sides in voxels, and its odds in the five kinds of country.
pub const LONE: [(&str, [i64; 2], [u64; 5]); 4] = [
    ("shed", [6, 8], [3, 3, 2, 1, 1]),
    ("cattle shack", [10, 16], [5, 1, 0, 0, 0]),
    ("hay store", [12, 20], [3, 0, 0, 0, 0]),
    ("hut", [10, 12], [1, 5, 4, 4, 4]),
];
/// Of a hundred plots of 64 m, those that ask for one.
const ASK: u64 = 8;

pub fn lone(l: &mut Land, low: [i64; 2], high: [i64; 2]) -> Vec<Lone> {
    let (seed, square) = (l.world.seed, l.world.square);
    let mut out = vec![];
    for pz in low[1].div_euclid(128)..=high[1].div_euclid(128) {
        for px in low[0].div_euclid(128)..=high[0].div_euclid(128) {
            let h = mix(seed, 820, px, pz);
            if h % 100 >= ASK {
                continue;
            }
            let odds = LONE.map(|k| k.2[l.world.country(px * 128 + 64, pz * 128 + 64).nearest]);
            let mut draw = (h >> 8) % odds.iter().sum::<u64>();
            let kind = odds.iter().position(|&o| if draw < o { true } else { draw -= o; false }).unwrap();
            // The first of four spots that is fit for it.
            for k in 0..4 {
                let h = mix(seed, 821 + k, px, pz);
                let [mut w, mut d] = LONE[kind].1;
                if h & 1 == 1 {
                    (w, d) = (d, w);
                }
                let x = px * 128 + 4 + ((h >> 8) % (120 - w) as u64) as i64;
                let z = pz * 128 + 4 + ((h >> 24) % (120 - d) as u64) as i64;
                let (mid, round) = ([x + w / 2, z + d / 2], (w.max(d) + 8) * Q);
                l.fresh(mid[0], mid[1]);
                let (places, roads) = l.near[&mid.map(|c| c.div_euclid(square))].clone();
                let clear = places.iter().all(|p| p.size == EMPTY || metres(p.at, mid) * 2.0 > (PADS[p.size as usize] + w.max(d)) as f64)
                    && roads.iter().all(|r| r.near(mid).is_none_or(|n| {
                        let kind = &l.world.roads[r.kind.unwrap()];
                        // Over a tunnel one may stand, but not on the edge above its mouth.
                        n.within > 64 * Q || n.away > kind.half + round + if r.bored > 0 { 16 * Q } else { 0 }
                    }));
                if !clear {
                    continue;
                }
                // The door's side is one of the short ones or long ones as drawn; its floor is the ground before it.
                let side = (h >> 40) % 4;
                let door = match side {
                    0 => [x + w / 2, z - 2],
                    1 => [x + w / 2, z + d + 2],
                    2 => [x - 2, z + d / 2],
                    _ => [x + w + 2, z + d / 2],
                }.map(|c| c as f64 / 2.0);
                let floor = (l.at(door[0], door[1]) * 2.0).round() as i64;
                let corners = [[x, z], [x + w, z], [x, z + d], [x + w, z + d], mid].map(|c| (l.at(c[0] as f64 / 2.0, c[1] as f64 / 2.0) * 2.0).round() as i64);
                // No more than a metre sunk in, and no more than its foundation, 1.5 m, over the ground.
                if corners.iter().any(|c| c - floor > 2 || floor - c > 3) {
                    continue;
                }
                out.push(Lone { at: [x, z, x + w, z + d], kind, floor, door });
                break;
            }
        }
    }
    out
}

/// 31 to 33, over 8 km a side.
pub fn lone_checks(world: World) {
    let mut l = Land::of(world);
    let side = 8192;
    let all = lone(&mut l, [-side; 2], [side - 1; 2]);
    let mut by = [0; 4];
    let (mut step, mut wrong) = (0.0f64, 0);
    for b in &all {
        by[b.kind] += 1;
        step = step.max((l.at(b.door[0], b.door[1]) - b.floor as f64 / 2.0).abs());
        for x in (b.at[0]..=b.at[2]).step_by(2) {
            for z in (b.at[1]..=b.at[3]).step_by(2) {
                let g = l.fresh(x, z);
                let s = [x, z].map(|c| c.div_euclid(l.world.square));
                let mouth = l.near[&s].1.iter().filter(|r| r.bored > 0).any(|r| {
                    r.near([x, z]).is_some_and(|n| n.within.abs() < 16 * Q && n.away < l.world.roads[r.kind.unwrap()].half + 16 * Q)
                });
                wrong += u32::from(g.on.is_some() || g.cover.is_some() || mouth);
            }
        }
    }
    // The land outside places, by samples.
    let mut kinds = [[0.0f64; 2]; 5];
    let (mut free, n) = (0, 40000);
    for i in 0..n {
        let h = mix(3, 860, i, 0);
        let g = l.fresh((h % 16384) as i64 - side, ((h >> 32) % 16384) as i64 - side);
        free += i64::from(g.cover.is_none());
        kinds[g.kind][0] += 1.0;
    }
    for b in &all {
        kinds[l.world.country(b.at[0], b.at[1]).nearest][1] += 1.0;
    }
    let area = 8.192f64.powi(2);
    let near: Vec<String> = kinds.iter().zip(&l.world.kinds).map(|(k, c)| format!("{} {:.1}", c.name, k[1] / (k[0] / n as f64 * area))).collect();
    println!("31 seed {}: {} lone buildings, {:.1} on a square km outside places ({}); kinds {by:?}", l.world.seed, all.len(), all.len() as f64 / (area * free as f64 / n as f64), near.join(", "));
    println!("32 the ground before the door off the floor by {step:.2} m at most; 33 voxels on a road, a place or by a mouth {wrong}");
}

/// Why the main roads that break off do, link by link.
pub fn why(world: World, regions: i64) {
    let mut cache = Cache::default();
    let p = crate::second::pairs(&world, &mut cache, regions);
    println!("24 seed {}: of {} main roads {} asphalt all along, {} some road, {} broken", world.seed, p[0], p[2], p[3], p[4]);
    for z in -regions..regions {
        for x in -regions..regions {
            for to in [[x + 1, z], [x, z + 1]] {
                for w in world.main_way(&mut cache, [x, z], to) {
                    if world.road(&mut cache, w.0, w.1).kind.is_none() {
                        cache.roads.remove(&w);
                        world.road(&mut cache, w.0, w.1);
                        let (p, q) = (world.named(&mut cache, w.0), world.named(&mut cache, w.1));
                        println!("seed {} {x},{z} to {to:?}: link {w:?} sizes {} {}", world.seed, p.size, q.size);
                        WHY.with(|w| for l in w.borrow().iter() { println!("    {l}") });
                    }
                }
            }
        }
    }
}

/// Every tunnel, the main roads' first: which road, how long, and where its mouths are.
fn all_tunnels(l: &mut Land, half: i64) -> Vec<(Road, usize)> {
    let world = l.world.clone();
    let mut out = vec![];
    for r in roads_of(&world, &mut l.cache, half) {
        for b in 0..usize::from(r.bored) {
            if r.kind.is_some() { out.push((r.clone(), b)); }
        }
    }
    out.sort_by_key(|(r, b)| (!r.main, r.a.square, r.b.square, *b));
    out
}
pub fn list(world: World, half: i64) {
    let mut l = Land::of(world);
    for (i, (r, b)) in all_tunnels(&mut l, half).iter().enumerate() {
        let b = r.bores[*b];
        let ends = b.map(|t| r.middle(i64::from(t)).map(|c| (c / 2.0).round()));
        println!("{i}: main {} {}, {:.0} m, mouths {:?}, places {:?} {:?}", r.main, l.world.roads[r.kind.unwrap()].name,
            f64::from(b[1] - b[0]) * r.len as f64 / f64::from((r.n as i32) << 12) / 512.0, ends, r.a.at.map(|c| c / 2), r.b.at.map(|c| c / 2));
    }
}

const ROCK: [f64; 3] = [118.0, 108.0, 98.0];
const SKY: [f64; 3] = [176.0, 196.0, 214.0];

/// What one sees from a place in metres, so high over the road or the ground, by marching through the depth field.
pub fn eye(world: World, from: [f64; 2], up: f64, turn: f64, tilt: f64, far: f64, path: &str) {
    let mut l = Land::of(world);
    let (wide, tall) = (960usize, 540usize);
    // On a road in a tunnel the feet are on its floor.
    let c = from.map(|c| (c * 2.0) as i64);
    l.fresh(c[0], c[1]);
    let s = c.map(|c| c.div_euclid(l.world.square));
    let floor = l.near[&s].1.iter().filter_map(|r| r.near(c)).find(|n| n.within >= 0 && n.away < 10 * Q).map(|n| n.height as f64 / 512.0);
    let base = floor.unwrap_or_else(|| l.at(from[0], from[1])) + up;
    let mut rock = Rock { l: &mut l, nodes: HashMap::new() };
    let (turn, tilt) = (turn.to_radians(), tilt.to_radians());
    let ahead = [turn.cos() * tilt.cos(), tilt.sin(), turn.sin() * tilt.cos()];
    let right = [-turn.sin(), 0.0, turn.cos()];
    let above = [-turn.cos() * tilt.sin(), tilt.cos(), -turn.sin() * tilt.sin()];
    let mut out = vec![[0u8; 3]; wide * tall];
    for j in 0..tall {
        for i in 0..wide {
            let u = ((i as f64 + 0.5) / wide as f64 - 0.5) * 1.5;
            let v = (0.5 - (j as f64 + 0.5) / tall as f64) * 1.5 * tall as f64 / wide as f64;
            let d: [f64; 3] = std::array::from_fn(|k| ahead[k] + right[k] * u + above[k] * v);
            let long = d.iter().map(|c| c * c).sum::<f64>().sqrt();
            let d = d.map(|c| c / long);
            let at = |s: f64| [from[0] + d[0] * s, base + d[1] * s, from[1] + d[2] * s];
            let mut s = 0.3;
            let mut hit = false;
            while s < far {
                let f = rock.at(at(s));
                if f > 0.0 {
                    hit = true;
                    break;
                }
                s += (-f * 0.35).clamp(0.05, 3.0);
            }
            let mut c = SKY;
            if hit {
                let (mut low, mut high) = ((s - 3.0).max(0.0), s);
                // Back to the surface just passed.
                let mut back = s;
                while back > low && rock.at(at(back)) > 0.0 { back -= 0.05; }
                low = low.max(back);
                for _ in 0..12 {
                    let mid = (low + high) / 2.0;
                    if rock.at(at(mid)) > 0.0 { high = mid } else { low = mid }
                }
                s = low;
                let p = at(high + 0.01);
                let e = 0.02;
                let g: [f64; 3] = std::array::from_fn(|k| { let mut q = p; q[k] += e; let a = rock.at(q); q[k] -= 2.0 * e; (rock.at(q) - a) / (2.0 * e) });
                let size = g.iter().map(|c| c * c).sum::<f64>().sqrt().max(1e-9);
                let n = g.map(|c| c / size);
                let q = [(p[0] * 2.0).floor() as i64, (p[2] * 2.0).floor() as i64];
                let ground = rock.l.fresh(q[0], q[1]);
                let top = rock.l.at(p[0], p[2]);
                let square = rock.l.world.square;
                let near = rock.l.near[&q.map(|c| c.div_euclid(square))].1.iter().filter(|r| r.bored > 0).filter_map(|r| r.near(q).map(|n| (r.kind.unwrap(), n))).find(|n| n.1.within >= 0 && n.1.away < 12 * Q);
                let buried = top - p[1] > 0.6;
                c = rock.l.world.kinds[ground.kind].colour.map(f64::from);
                if let Some((k, _)) = ground.on { c = rock.l.world.roads[k].colour.map(f64::from); }
                if n[1] < 0.55 && ground.on.is_none() { c = ROCK; }
                let mut light = (0.45 + 0.75 * (n[0] * 0.45 + n[1] * 0.8 + n[2] * 0.35)).clamp(0.22, 1.3);
                if buried {
                    c = ROCK;
                    if let Some((k, n1)) = near {
                        if n1.away <= rock.l.world.roads[k].half && n[1] > 0.8 { c = rock.l.world.roads[k].colour.map(f64::from); }
                        // Daylight reaches in from the mouth; past it, what a lamp in the hand gives.
                        let day = (1.0 - n1.within as f64 / 512.0 / 30.0).clamp(0.0, 1.0);
                        light *= day.max(0.75 * (1.0 - s / 45.0).clamp(0.0, 1.0)).max(0.05);
                    }
                }
                let fog = if buried { 0.0 } else { ((s / far - 0.6) / 0.4).clamp(0.0, 1.0) };
                c = std::array::from_fn(|k| c[k] * light * (1.0 - fog) + SKY[k] * fog);
            }
            out[j * wide + i] = c.map(|v| v.min(255.0) as u8);
        }
    }
    save(path, wide, &out);
}

/// A cut through a tunnel along its road's middle, 80 m out on both sides, 4 pixels a metre and level: what is ground,
/// what is open, and the road.
pub fn along(world: World, which: usize, path: &str) {
    let mut l = Land::of(world);
    let (r, b) = all_tunnels(&mut l, 8)[which].clone();
    let b = r.bores[b].map(i64::from);
    let whole = (r.n as i64) << 12;
    let per_metre = whole as f64 / (r.len as f64 / 512.0);
    let kind = l.world.roads[r.kind.unwrap()].colour;
    let mut rock = Rock { l: &mut l, nodes: HashMap::new() };
    let (from, to) = (b[0] as f64 / per_metre - 80.0, b[1] as f64 / per_metre + 80.0);
    let wide = ((to - from) * 4.0) as usize;
    let line: Vec<_> = (0..wide).map(|i| {
        let t = (((from + i as f64 / 4.0) * per_metre) as i64).clamp(0, whole);
        let p = r.middle(t).map(|c| c / 2.0);
        (p, r.height_at(t) as f64 / 512.0, rock.l.at(p[0], p[1]))
    }).collect();
    let low = line.iter().map(|c| c.1).fold(f64::MAX, f64::min) - 12.0;
    let high = line.iter().map(|c| c.2).fold(f64::MIN, f64::max) + 10.0;
    let tall = ((high - low) * 4.0) as usize;
    let mut out = vec![[0u8; 3]; wide * tall];
    for (i, (p, h, _)) in line.iter().enumerate() {
        for j in 0..tall {
            let y = high - j as f64 / 4.0;
            let solid = rock.at([p[0], y, p[1]]) > 0.0;
            out[j * wide + i] = if solid && (y - h).abs() < 0.5 { kind } else if solid { [150, 134, 112] } else if y < line[i].2 - 0.3 { [70, 66, 78] } else { [206, 220, 232] };
        }
    }
    println!("{wide} by {tall}, {:.0} m of tunnel, lowest {low:.0} m", (b[1] - b[0]) as f64 / per_metre);
    save(path, wide, &out);
}
