//! U-B3DYJFH5EUPAZBQV throwaway: the second round's checks (10 to 18 of the disproof file), and the sheet's maps.
use crate::layout::*;
use crate::{Land, SIZES, facet, median, quantile, roads_of, save};
use std::collections::{HashMap, HashSet};

/// The slope of the facet under a point in metres, as rise over run along x and z.
fn slope(l: &mut Land, x: f64, z: f64) -> [f64; 2] {
    let (i, k) = ((x / 2.0).floor() as i64, (z / 2.0).floor() as i64);
    let upper = x / 2.0 - i as f64 >= z / 2.0 - k as f64;
    slope_of(l, i, k, upper)
}
fn slope_of(l: &mut Land, i: i64, k: i64, upper: bool) -> [f64; 2] {
    slope_by(i, k, upper, |i, k| l.node(i, k).height as f64 / 1024.0)
}
fn slope_by(i: i64, k: i64, upper: bool, mut h: impl FnMut(i64, i64) -> f64) -> [f64; 2] {
    let (a, c) = (h(i, k), h(i + 1, k + 1));
    if upper {
        let b = h(i + 1, k);
        [b - a, c - b]
    } else {
        let b = h(i, k + 1);
        [c - b, b - a]
    }
}
const STEEP: f64 = 1.191_753_6; // the tangent of 50 degrees

/// Whether a walk straight from one point to another, in metres, comes to a facet it cannot walk up.
fn blocked(l: &mut Land, from: [f64; 2], to: [f64; 2]) -> bool {
    let d = [to[0] - from[0], to[1] - from[1]];
    let long = d[0].hypot(d[1]);
    let d = [d[0] / long, d[1] / long];
    let mut s = 0.0;
    while s < long {
        let g = slope(l, from[0] + d[0] * s, from[1] + d[1] * s);
        if g[0].hypot(g[1]) > STEEP && g[0] * d[0] + g[1] * d[1] > 0.0 {
            return true;
        }
        s += 0.5;
    }
    false
}

fn lists(l: &mut Land, s: [i64; 2]) -> (Vec<Place>, Vec<Road>) {
    let square = l.world.square;
    l.fresh(s[0] * square + 4, s[1] * square + 4);
    l.near[&s].clone()
}

/// Metres.
fn away(a: [i64; 2], b: [i64; 2]) -> f64 {
    ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / 2.0
}

/// Town pairs asked for: no way in the window, all asphalt, all some road, broken by a link with none.
pub fn pairs(world: &World, cache: &mut Cache, regions: i64) -> [usize; 5] {
    let mut out = [0; 5];
    for z in -regions..regions {
        for x in -regions..regions {
            for to in [[x + 1, z], [x, z + 1]] {
                out[0] += 1;
                let way = world.main_way(cache, [x, z], to);
                if way.is_empty() {
                    out[1] += 1;
                    continue;
                }
                let kinds: Vec<_> = way.iter().map(|w| world.road(cache, w.0, w.1).kind).collect();
                let slot = if kinds.iter().all(|k| *k == Some(0)) { 2 } else if kinds.iter().all(Option::is_some) { 3 } else { 4 };
                out[slot] += 1;
            }
        }
    }
    out
}

/// Of the town pairs asked for: those one can drive between at all, by any roads whose places lie in the area given,
/// and the median of how much longer that drive is than the straight line.
/// Then how many of them have a main road that breaks off, and how many of those one can still drive between.
pub fn drives(world: &World, cache: &mut Cache, half: i64, regions: i64) -> (usize, usize, f64, [usize; 2]) {
    let mut out: HashMap<[i64; 2], Vec<([i64; 2], f64)>> = HashMap::new();
    for r in roads_of(world, cache, half).iter().filter(|r| r.kind.is_some()) {
        let whole = (r.n as i64) << 12;
        let long: f64 = (0..32).map(|i| {
            let (p, q) = (r.middle(whole * i / 32), r.middle(whole * (i + 1) / 32));
            (p[0] - q[0]).hypot(p[1] - q[1]) / 2.0
        }).sum();
        out.entry(r.a.square).or_default().push((r.b.square, long));
        out.entry(r.b.square).or_default().push((r.a.square, long));
    }
    let mut broken = [0; 2];
    let (mut asked, mut longer) = (0, vec![]);
    for z in -regions..regions {
        for x in -regions..regions {
            for to in [[x + 1, z], [x, z + 1]] {
                asked += 1;
                let (a, b) = (world.town(cache, [x, z]), world.town(cache, to));
                let mut far: HashMap<[i64; 2], f64> = HashMap::from([(a, 0.0)]);
                let mut open = vec![a];
                while let Some(s) = open.pop() {
                    for (q, long) in out.get(&s).into_iter().flatten() {
                        let d = far[&s] + long;
                        if far.get(q).is_none_or(|f| d < *f - 0.01) {
                            far.insert(*q, d);
                            open.push(*q);
                        }
                    }
                }
                let way = world.main_way(cache, [x, z], to);
                if way.is_empty() || way.iter().any(|w| world.road(cache, w.0, w.1).kind.is_none()) {
                    broken[0] += 1;
                    broken[1] += usize::from(far.contains_key(&b));
                }
                if let Some(d) = far.get(&b) {
                    longer.push(d / away(world.place(cache, a).at, world.place(cache, b).at));
                }
            }
        }
    }
    (longer.len(), asked, median(&mut longer), broken)
}

/// How far apart places with something in them are: to the nearest other one, and from anywhere to the nearest.
pub fn distances(l: &mut Land, half: i64) {
    let mut all = vec![];
    for z in -half - 3..half + 3 {
        for x in -half - 3..half + 3 {
            let p = l.world.named(&mut l.cache, [x, z]);
            if p.size != EMPTY {
                all.push(p);
            }
        }
    }
    let inside = |p: &Place| p.square.iter().all(|c| (-half..half).contains(c));
    let mut next: Vec<f64> = all.iter().filter(|p| inside(p))
        .map(|p| all.iter().filter(|q| q.square != p.square).map(|q| away(p.at, q.at)).fold(f64::MAX, f64::min)).collect();
    let mut any = vec![];
    let span = (2 * half * l.world.square) as u64;
    for i in 0..4000 {
        let h = mix(l.world.seed, 700, i, 0);
        let at = [(h % span) as i64 - span as i64 / 2, ((h >> 32) % span) as i64 - span as i64 / 2];
        any.push(all.iter().map(|q| away(at, q.at)).fold(f64::MAX, f64::min));
    }
    let area = (span as f64 / 2000.0).powi(2);
    println!("Q1 places with something: {:.2} a square km; to the next one median {:.0} p90 {:.0} m; from anywhere median {:.0} p90 {:.0} m",
        next.len() as f64 / area, median(&mut next.clone()), quantile(&mut next, 0.9), median(&mut any.clone()), quantile(&mut any, 0.9));
}

pub fn checks(world: World, half: i64) {
    let seed = world.seed;
    println!("== second round, seed {seed}, {} by {} squares", 2 * half, 2 * half);
    let mut l = Land::of(world);
    let square = l.world.square;
    let world = l.world.clone();
    let roads = roads_of(&world, &mut l.cache, half);
    let taken: Vec<&Road> = roads.iter().filter(|r| r.kind.is_some()).collect();

    // 11 to 14: every facet whose corners all lie within a facet's diagonal of a tread, of every accepted road. A
    // facet that the tread touches is one of these.
    let (mut facets, mut over, mut lean, mut merged, mut merged_bad) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut over_plain = 0u64;
    let (mut pad_nodes, mut pad_deepest) = (0u64, 0i64);
    let (mut worst_grade, mut worst_lean, mut steep_tread) = (0.0f64, 0.0f64, 0u64);
    let mut lean_at = [0.0f64; 3];
    let (mut nodes, mut deep, mut too_deep, mut deepest) = (0u64, 0u64, 0u64, 0i64);
    let (mut cut_tread, mut two, mut two_apart, mut apart) = (0u64, 0u64, 0u64, 0.0f64);
    let mut apart_from = 0.0f64;
    let (mut bank, mut bank_steep, mut bank_bare) = (0u64, 0u64, 0u64);
    let (mut in_bore, mut across_mouth, mut bent, mut filled, mut farthest) = (0u64, 0u64, 0u64, 0i64, 0.0f64);
    let mut bare = Land::of(world.clone());
    bare.unpaved = true;
    for r in &taken {
        let kind = &world.roads[r.kind.unwrap()];
        let plain = kind.rise as f64 / (STAGE * Q) as f64;
        let limit = plain * 1.06 + 0.005;
        let whole = (r.n as i64) << 12;
        let count = r.len / 512;
        let way = crate::third::Way::of(r);
        let to_mouth = |part: f64| way.to_mouth(r, part);
        let mut seen_nodes = HashSet::new();
        let half_tread = kind.half as f64 / 512.0;
        let station = |i: i64| {
            let (p, q) = (r.middle(whole * i / count).map(|c| c / 2.0), r.middle(whole * (i + 1) / count).map(|c| c / 2.0));
            let long = (q[0] - p[0]).hypot(q[1] - p[1]);
            (p, [(q[0] - p[0]) / long, (q[1] - p[1]) / long])
        };
        // Every cell near the road's middle, with the metre of the road that is nearest to each of its two facets.
        let mut cells: std::collections::BTreeMap<(i64, i64, bool), (f64, i64)> = std::collections::BTreeMap::new();
        for i in 0..count {
            let (p, _) = station(i);
            // Half the tread, the diagonal of a facet on both sides, and the metre between stations.
            let wide = half_tread + 2.0 * 2.83 + 1.0;
            let (low, high) = (p.map(|c| ((c - wide) / 2.0).floor() as i64), p.map(|c| ((c + wide) / 2.0).ceil() as i64));
            for ck in low[1]..=high[1] {
                for ci in low[0]..=high[0] {
                    for upper in [false, true] {
                        let (u, v) = if upper { (4.0 / 3.0, 2.0 / 3.0) } else { (2.0 / 3.0, 4.0 / 3.0) };
                        let off = (ci as f64 * 2.0 + u - p[0]).hypot(ck as f64 * 2.0 + v - p[1]);
                        let e = cells.entry((ci, ck, upper)).or_insert((f64::MAX, 0));
                        if off < e.0 {
                            *e = (off, i);
                        }
                    }
                }
            }
        }
        for ((ci, ck, upper), (_, i)) in cells {
            let all = [[ci, ck], [ci + 1, ck + 1], if upper { [ci + 1, ck] } else { [ci, ck + 1] }];
            // 2.83 m are 5.66 voxels.
            let near = all.map(|c| r.near(c.map(|v| v * NODE)).filter(|n| n.away <= kind.half + 566 * Q / 100));
            if near.iter().all(Option::is_some) {
                // In a tunnel the floor is the bore's and not the ground's, so it is asked of the field; and the field
                // has to be straight up and down at each corner, as far as this facet's own cells go, or the surface
                // between is not the plane through them.
                let within = near.map(|n| n.unwrap().within >= 0);
                let inside = within.iter().filter(|w| **w).count();
                let floors = all.map(|c| l.floor(r, c[0], c[1]));
                if inside > 0 {
                    in_bore += 1;
                    across_mouth += u64::from(inside < 3);
                    let (low, high) = (floors.iter().copied().fold(f64::MAX, f64::min), floors.iter().copied().fold(f64::MIN, f64::max));
                    let levels = (low / NODE as f64).floor() as i64..=(high / NODE as f64).ceil() as i64;
                    let straight = all.iter().zip(floors).all(|(c, floor)| levels.clone().all(|y| {
                        let f = l.depth([c[0] * NODE, y * NODE, c[1] * NODE]);
                        (f as f64 / Q as f64 - (floor - (y * NODE) as f64)).abs() < 0.01
                    }));
                    bent += u64::from(!straight);
                }
                let (_, d) = station(i);
                let at = [ci as f64 * 2.0, ck as f64 * 2.0];
                let s = [(ci * NODE).div_euclid(square), (ck * NODE).div_euclid(square)];
                l.node(ci, ck);
                l.fresh(ci * NODE, ck * NODE);
                let list = l.near[&s].clone();
                // Whether another road's level ground reaches this facet.
                let mut shared = false;
                for c in all {
                    let c = c.map(|v| v * NODE);
                    let mut level: Vec<(usize, i64, bool)> = vec![];
                    for o in &list.1 {
                        if let Some(n) = o.near(c).filter(|n| n.within < 0) {
                            let k = &world.roads[o.kind.unwrap()];
                            if n.away <= k.half + 6 * Q {
                                level.push((o.kind.unwrap(), n.height, n.away <= k.half));
                            }
                        }
                    }
                    shared |= level.len() > 1;
                    if seen_nodes.insert(c) {
                        let g = l.fresh(c[0], c[1]);
                        if let Some(best) = level.iter().filter(|v| v.2).min_by_key(|v| v.0) {
                            // On some tread: no less than the best road here may say how high it is.
                            let better = level.iter().filter(|v| v.0 <= best.0).any(|v| v.1 == g.height);
                            cut_tread += u64::from(!better);
                        }
                        if level.len() > 1 {
                            two += 1;
                            let (a, b) = (level.iter().map(|v| v.1).min().unwrap(), level.iter().map(|v| v.1).max().unwrap());
                            let gap = (b - a) as f64 / 512.0;
                            two_apart += u64::from(gap > 0.25);
                            if gap > apart {
                                apart = gap;
                                apart_from = away(c, r.a.at).min(away(c, r.b.at));
                            }
                        }
                        let up = g.height - bare.fresh(c[0], c[1]).height;
                        let cut = up.abs();
                        if g.on.is_some() && list.0.iter().any(|p| away(p.at, c) <= PADS[p.size as usize] as f64 / 2.0) {
                            pad_nodes += 1;
                            pad_deepest = pad_deepest.max(cut);
                        } else if g.on.is_some() {
                            nodes += 1;
                            // Half as deep again within 64 m of a tunnel's mouth by the road's own length, and half a
                            // cell's diagonal. It is this road that lies there, or a better one where two merge.
                            let on = g.on.unwrap();
                            let own = r.near(c).filter(|n| n.height == g.height);
                            let far = own.map_or(f64::MAX, |n| to_mouth(n.along as f64 / r.len as f64));
                            let limit = world.roads[on.0].cut;
                            let most = if up < 0 && far <= 65.5 { limit * 3 / 2 } else { limit };
                            deep += u64::from(cut > most);
                            too_deep += u64::from(cut as f64 > most as f64 + 5.4 * Q as f64);
                            if up > 0 { filled = filled.max(up) } else { deepest = deepest.max(cut) }
                            if cut as f64 > limit as f64 + 5.4 * Q as f64 { farthest = farthest.max(far); }
                        }
                    }
                }
                let g = slope_by(ci, ck, upper, |i, k| floors[all.iter().position(|c| *c == [i, k]).unwrap()] / 4.0);
                let (along, across) = ((g[0] * d[0] + g[1] * d[1]).abs(), (g[0] * d[1] - g[1] * d[0]).abs());
                steep_tread += u64::from(g[0].hypot(g[1]) > STEEP);
                let bad = along > limit || across > 0.06;
                if shared {
                    merged += 1;
                    merged_bad += u64::from(bad);
                    continue;
                }
                facets += 1;
                over += u64::from(along > limit);
                over_plain += u64::from(along > plain);
                lean += u64::from(across > 0.06);
                worst_grade = worst_grade.max(along - plain);
                if across > worst_lean {
                    worst_lean = across;
                    lean_at = [at[0], at[1], i as f64 / count as f64];
                }
            }
        }
        for i in 0..count {
            // 18: the banks beside it, as built and as the land lies with its places alone.
            let (p, d) = station(i);
            if i % 4 == 0 && r.within(whole * i / count) < 0 {
                for side in [-1.0, 1.0] {
                    for out in [4.0, 8.0, 12.0, 16.0, 20.0, 24.0] {
                        let off = side * (half_tread + out);
                        let at = [p[0] - d[1] * off, p[1] + d[0] * off];
                        let (g, b) = (slope(&mut l, at[0], at[1]), slope(&mut bare, at[0], at[1]));
                        bank += 1;
                        bank_steep += u64::from(g[0].hypot(g[1]) > STEEP);
                        bank_bare += u64::from(b[0].hypot(b[1]) > STEEP);
                    }
                }
            }
        }
    }
    println!("11 grade: {over_plain} of {facets} facets of {} accepted roads over their limit, the worst by {:.2} %; {over} over what is allowed on top", taken.len(), 100.0 * worst_grade.max(0.0));
    println!("12 cross-fall: {lean} of {facets} facets over 6 %, the worst {:.2} % at {:.1?}; facets two roads share: {merged}, bad {merged_bad}", 100.0 * worst_lean, lean_at);
    println!("26 floor facets: {in_bore} with a corner in a tunnel, {across_mouth} of them across a mouth, all in 11, 12 and 18; {bent} not straight in the field");
    println!("13 earthworks: {too_deep} of {nodes} tread nodes over their road's cut and 2.7 m, {deep} over its cut, the deepest {:.1} m, the highest fill {:.1} m; over 18.7 m at most {farthest:.1} m from a mouth; on places' ground {pad_nodes}, the deepest {:.1} m", deepest as f64 / 512.0, filled as f64 / 512.0, pad_deepest as f64 / 512.0);
    println!("14 treads: {cut_tread} nodes on a tread cut by something lesser; {two} nodes on two roads' level ground, {two_apart} over 0.25 m apart, the worst {apart:.2} m, {apart_from:.0} m from the place");
    println!("18 on treads {steep_tread} facets over 50 deg; within 24 m of a tread {bank_steep} of {bank} over 50 deg, {bank_bare} without roads");

    // 15: a road or place left out where it is about to be asked no more.
    let (mut out, mut asked, mut most) = (0, 0, 0i64);
    for (j, r) in taken.iter().enumerate() {
        for k in 0..12i64 {
            let h = mix(seed, 720, j as i64, k);
            let far = (SIDES * SIDE_STEP + 126) as f64;
            let (along, across) = match k % 4 {
                0 => ((h % 1000) as f64 / 1000.0 * r.len as f64 / 256.0, far),
                1 => ((h % 1000) as f64 / 1000.0 * r.len as f64 / 256.0, -far),
                2 => (-126.0, (h % 200) as f64 - 100.0),
                _ => (r.len as f64 / 256.0 + 126.0, (h % 200) as f64 - 100.0),
            };
            let long = r.len as f64 / 256.0;
            let d = [r.d[0] as f64 / long, r.d[1] as f64 / long];
            let x = ((r.a.at[0] as f64 + d[0] * along - d[1] * across) as i64).div_euclid(NODE) * NODE;
            let z = ((r.a.at[1] as f64 + d[1] * along + d[0] * across) as i64).div_euclid(NODE) * NODE;
            if r.near([x, z]).is_none() {
                continue;
            }
            let with = l.fresh(x, z).height;
            let s = [x.div_euclid(square), z.div_euclid(square)];
            let (p, q) = l.near[&s].clone();
            let q: Vec<Road> = q.into_iter().filter(|o| (o.a.square, o.b.square) != (r.a.square, r.b.square)).collect();
            let without = world.ground(&p, &q, x, z).height;
            asked += 1;
            out += u64::from(with != without);
            most = most.max((with - without).abs());
        }
    }
    let (mut pout, mut pasked, mut pmost) = (0, 0, 0i64);
    for z in -half..half {
        for x in -half..half {
            let p = world.named(&mut l.cache, [x, z]);
            for k in 0..8 {
                let a = f64::from(k) * std::f64::consts::FRAC_PI_4 + 0.2;
                let far = (PADS[p.size as usize] + 508) as f64;
                let c = [p.at[0] + (a.cos() * far) as i64, p.at[1] + (a.sin() * far) as i64].map(|c| c.div_euclid(NODE) * NODE);
                let with = l.fresh(c[0], c[1]).height;
                let (ps, rs) = l.near[&[c[0].div_euclid(square), c[1].div_euclid(square)]].clone();
                let ps: Vec<Place> = ps.into_iter().filter(|o| o.square != p.square).collect();
                let without = world.ground(&ps, &rs, c[0], c[1]).height;
                pasked += 1;
                pout += u64::from(with != without);
                pmost = pmost.max((with - without).abs());
            }
        }
    }
    println!("15 cut-off: roads {out} of {asked} nodes other, by {:.2} m at most; places {pout} of {pasked}, by {:.2} m", most as f64 / 512.0, pmost as f64 / 512.0);

    // 16: borders both ways, and corners.
    for (name, k) in [("x borders", 0), ("z borders", 1), ("corners", 2)] {
        let (mut other, mut asked) = (0, 0);
        for i in 0..3000i64 {
            let h = mix(seed, 730 + k, i, 0);
            let s = [(h % (2 * half as u64)) as i64 - half, ((h >> 16) % (2 * half as u64)) as i64 - half];
            let along = ((h >> 32) % (square / NODE) as u64) as i64 * NODE;
            let (at, sides): ([i64; 2], Vec<[i64; 2]>) = match k {
                0 => ([s[0] * square, s[1] * square + along], vec![s, [s[0] - 1, s[1]]]),
                1 => ([s[0] * square + along, s[1] * square], vec![s, [s[0], s[1] - 1]]),
                _ => ([s[0] * square, s[1] * square], vec![s, [s[0] - 1, s[1]], [s[0], s[1] - 1], [s[0] - 1, s[1] - 1]]),
            };
            let mut all = vec![];
            for s in sides {
                let (p, r) = lists(&mut l, s);
                let g = world.ground(&p, &r, at[0], at[1]);
                // The depth field under the node too, at eight heights from 28 m under the ground up.
                let deep: [i64; 8] = std::array::from_fn(|y| world.depth(g.height, &r, [at[0], (g.height.div_euclid(4 * Q) - 14 + 2 * y as i64) * 4, at[1]]));
                all.push((g.height, g.on.map(|o| (o.0, o.1.height)), g.cover, g.kind, deep));
            }
            asked += 1;
            other += u64::from(all.iter().any(|g| *g != all[0]));
        }
        println!("16 {name}: {other} of {asked} nodes other");
    }

    let p = pairs(&world, &mut l.cache, half / world.region);
    println!("17 town pairs: {} asked for, {} with no way in the window, {} asphalt all along, {} some road all along, {} broken", p[0], p[1], p[2], p[3], p[4]);

    let v = drives(&world, &mut l.cache, half + 5, half / world.region);
    println!("17 the same pairs one can drive between by some road: {} of {}, the way {:.2} times the straight line at the median; of {} without a whole main road {}", v.0, v.1, v.2, v.3[0], v.3[1]);

    // 18: ways in, pads and their earthworks, by size.
    for (name, least) in [("towns", TOWN), ("villages", VILLAGE), ("farms", VILLAGE - 1)] {
        let (mut places, mut shut, mut ways, mut ways_shut, mut pad_steep, mut pad_facets) = (0, 0, 0, 0, 0u64, 0u64);
        let mut cuts = vec![];
        for z in -half..half {
            for x in -half..half {
                let p = world.named(&mut l.cache, [x, z]);
                if p.size != least {
                    continue;
                }
                places += 1;
                let at = p.at.map(|c| c as f64 / 2.0);
                let pad = PADS[p.size as usize] as f64 / 2.0;
                let mut bad = 0;
                for k in 0..16 {
                    let a = f64::from(k) * std::f64::consts::PI / 8.0;
                    let from = [at[0] + a.cos() * (pad + 150.0), at[1] + a.sin() * (pad + 150.0)];
                    bad += i32::from(blocked(&mut l, from, at));
                }
                ways += 16;
                ways_shut += bad;
                shut += i32::from(bad > 8);
                let mut cut = 0i64;
                let reach = PADS[p.size as usize] / NODE;
                let (i0, k0) = (p.at[0].div_euclid(NODE), p.at[1].div_euclid(NODE));
                let on = |i: i64, k: i64| away([(i0 + i) * NODE, (k0 + k) * NODE], p.at) <= pad;
                for k in -reach - 2..=reach + 2 {
                    for i in -reach - 2..=reach + 2 {
                        for upper in [false, true] {
                            let third = if upper { on(i + 1, k) } else { on(i, k + 1) };
                            if on(i, k) || on(i + 1, k + 1) || third {
                                let g = slope_of(&mut l, i0 + i, k0 + k, upper);
                                pad_facets += 1;
                                pad_steep += u64::from(g[0].hypot(g[1]) > STEEP);
                            }
                        }
                        if !on(i, k) {
                            continue;
                        }
                        let c = [(i0 + i) * NODE, (k0 + k) * NODE];
                        cut = cut.max((l.node(i0 + i, k0 + k).height - world.land(c[0], c[1])).abs());
                    }
                }
                cuts.push(cut as f64 / 512.0);
            }
        }
        println!("18 {name}: {shut} of {places} shut on more than half of 16 straight ways in, {ways_shut} of {ways} ways shut; {pad_steep} of {pad_facets} pad facets over 50 deg; pad's deepest cut or fill median {:.1} p90 {:.1} most {:.1} m",
            median(&mut cuts.clone()), quantile(&mut cuts.clone(), 0.9), quantile(&mut cuts, 1.0));
    }
    // 18: the country itself: steep facets, and straight walks of 100 m.
    let mut by = vec![[0u64; 4]; world.kinds.len() + 1];
    for i in 0..60000i64 {
        let h = mix(seed, 740, i, 0);
        let span = (2 * half * square / NODE) as u64;
        let (x, z) = ((h % span) as i64 - span as i64 / 2, ((h >> 32) % span) as i64 - span as i64 / 2);
        let kind = l.node(x, z).kind;
        let g = slope_of(&mut l, x, z, h >> 63 == 0);
        let steep = u64::from(g[0].hypot(g[1]) > STEEP);
        by[kind][0] += 1;
        by[kind][1] += steep;
        // Where two kinds meet: another kind within 32 m.
        if [[8, 0], [-8, 0], [0, 8], [0, -8]].iter().any(|d| world.country((x + 2 * d[0]) * NODE, (z + 2 * d[1]) * NODE).nearest != kind) {
            by[world.kinds.len()][0] += 1;
            by[world.kinds.len()][1] += steep;
        }
        if i % 10 == 0 {
            let a = (h >> 20) as f64;
            let from = [x as f64 * 2.0, z as f64 * 2.0];
            by[kind][2] += 1;
            by[kind][3] += u64::from(blocked(&mut l, from, [from[0] + 100.0 * a.cos(), from[1] + 100.0 * a.sin()]));
        }
    }
    for (i, b) in by.iter().enumerate() {
        let name = world.kinds.get(i).map_or("within 32 m of another kind", |k| k.name);
        println!("18 {name}: facets over 50 deg {:.2} %; straight walks of 100 m stopped {} of {}", 100.0 * b[1] as f64 / b[0] as f64, b[3], b[2]);
    }
    distances(&mut l, half);
}

/// 10: one number over nodes near far corners of the world, in all four sign pairs.
pub fn far(seed: u64, options: &str) {
    let world = world(seed, options);
    let edge = 1i64 << 30;
    let mut tunnels = 0;
    let mut all = 0u64;
    for c in [1024, 6140, 6148, 1 << 20, 16_777_216, 1 << 27, edge - 4096, edge] {
        for sign in [[1, 1], [1, -1], [-1, 1], [-1, -1], [1, 0], [0, -1]] {
            let mut l = Land::of(world.clone());
            let mut h = 0u64;
            for i in 0..1500 {
                let r = mix(3, 11, i, 0);
                let at = [c * sign[0] - (r % 1024) as i64 * 4 * sign[0], c * sign[1] - ((r >> 32) % 1024) as i64 * 4 * sign[1]];
                let g = l.fresh(at[0], at[1]);
                h = h.rotate_left(5) ^ (g.height as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ g.on.map_or(0, |o| o.0 as u64 + 1);
            }
            // The depth in every tunnel of those squares, across the bore and from under its floor to over its crown.
            let mut squares: Vec<[i64; 2]> = l.near.keys().copied().collect();
            squares.sort_unstable();
            for s in squares {
                let roads: Vec<Road> = l.near[&s].1.iter().filter(|r| r.bored > 0).cloned().collect();
                for r in &roads {
                    tunnels += 1;
                    let mid = r.middle(i64::from(r.bores[0][0] + r.bores[0][1]) / 2).map(|c| c as i64 & !3);
                    for i in 0..1000i64 {
                        let v = [mid[0] + (i % 10 - 5) * 4, (r.height_at(i64::from(r.bores[0][0])) / Q & !3) + (i / 100 - 3) * 4, mid[1] + (i / 10 % 10 - 5) * 4];
                        let ground = l.fresh(v[0], v[2]).height;
                        h = h.rotate_left(5) ^ (l.world.depth(ground, &roads, v) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    }
                }
            }
            all = all.rotate_left(7) ^ h;
        }
        println!("seed {seed}, up to {c} voxels out, {tunnels} tunnels: {all:016x}");
    }
}

/// The least way between two places in voxels, how much farther it is at most, and the odds.
const SPAN: [i64; 3] = [900, 1000, 384];

/// A world by its options' names: `sq512`, `sq2048`, `rough10`, `rough50`, `stop` (a road too steep for its kind
/// ends), `villages` (asphalt to them too).
pub fn world(seed: u64, options: &str) -> World {
    let mut w = deadvox(seed);
    for o in options.split(',') {
        match o {
            "sq512" => (w.square, w.margin, w.region) = (1024, 240, 8),
            "sq2048" => {
                assert!(STAGES >= 160, "build with --features wide");
                (w.square, w.margin, w.region) = (4096, 640, 2);
            }
            // The rough kinds' homes farther from the middle of the two fields, or nearer to it.
            "rough10" => for (k, h) in [(2, [80, 236]), (3, [172, 232]), (4, [240, 128])] { w.kinds[k].home = h; },
            "rough50" => for (k, h) in [(1, [140, 100]), (2, [88, 164]), (3, [146, 156]), (4, [184, 124])] { w.kinds[k].home = h; },
            "detour" => w.detour = true,
            // Every road may be as steep as dirt, and be cut twice as deep.
            "hard" => for r in &mut w.roads { (r.rise, r.cut) = (64 * Q * 22 / 100, 32 * Q); },
            "cut8" => for r in &mut w.roads { r.cut = 16 * Q; },
            "cut24" => for r in &mut w.roads { r.cut = 48 * Q; },
            "stop" => w.lesser = false,
            // The rough kinds' small and middle relief at a third.
            "soft" => for k in &mut w.kinds[2..] {
                for o in &mut k.octaves[1..] { *o /= 3; }
                k.push /= 3;
            },
            // The rules after the owner's answers: the span, and tunnels of 250 m at most.
            "new" => (w.apart, w.spread, w.settle, w.tunnel) = (SPAN[0], SPAN[1], SPAN[2], [500; 3]),
            "span" => (w.apart, w.spread, w.settle) = (SPAN[0], SPAN[1], SPAN[2]),
            o if o.contains('=') => {
                let (name, v) = o.split_once('=').unwrap();
                let v: i64 = v.parse().unwrap();
                match name {
                    "apart" => w.apart = v,
                    "spread" => w.spread = v,
                    "settle" => w.settle = v,
                    "stretch" => w.stretch = v,
                    "through" => w.through = v as u8,
                    "tilt" => w.tilt = v,
                    "alone" => w.alone = v as u8,
                    // In metres, and voxels of it.
                    "tunnels" => w.tunnel = [2 * v; 3],
                    "raise" => w.raise = 2 * v * Q,
                    _ => panic!("{o}?"),
                }
            }
            "tun250" => w.tunnel = [500, 500, 0],
            "tun500" => w.tunnel = [1000, 1000, 0],
            "tun1000" => w.tunnel = [2000, 2000, 0],
            "tun500a" => w.tunnel = [1000, 0, 0],
            "tun500all" => w.tunnel = [1000; 3],
            "villages" => w.villages = true,
            "" | "plain" => {}
            other => panic!("{other}?"),
        }
    }
    w
}

/// Buildings as squares: `scatter` in a hundred of the 64 m plots, off roads and places, and some in every place.
pub fn buildings(l: &mut Land, low: [i64; 2], high: [i64; 2], scatter: u64) -> Vec<[i64; 4]> {
    let (seed, square) = (l.world.seed, l.world.square);
    let mut out: Vec<[i64; 4]> = vec![];
    let clear = |l: &mut Land, b: [i64; 4], pads: bool| {
        let mid = [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
        let s = mid.map(|c| c.div_euclid(square));
        let (p, r) = lists(l, s);
        let half = (((b[2] - b[0]) as f64).hypot((b[3] - b[1]) as f64) / 2.0) as i64;
        r.iter().all(|r| r.near(mid).is_none_or(|n| n.away > l.world.roads[r.kind.unwrap()].half + (half + 6) * Q))
            && (!pads || p.iter().all(|p| p.size == EMPTY || away(p.at, mid) * 2.0 > PADS[p.size as usize] as f64))
    };
    for pz in low[1].div_euclid(128)..=high[1].div_euclid(128) {
        for px in low[0].div_euclid(128)..=high[0].div_euclid(128) {
            let h = mix(seed, 800, px, pz);
            if h % 100 >= scatter {
                continue;
            }
            let (w, d) = (12 + ((h >> 8) % 28) as i64, 12 + ((h >> 16) % 28) as i64);
            let x = px * 128 + 8 + ((h >> 36) % (112 - w) as u64) as i64;
            let z = pz * 128 + 8 + ((h >> 46) % (112 - d) as u64) as i64;
            let b = [x, z, x + w, z + d];
            if clear(l, b, true) {
                out.push(b);
            }
        }
    }
    for sz in low[1].div_euclid(square)..=high[1].div_euclid(square) {
        for sx in low[0].div_euclid(square)..=high[0].div_euclid(square) {
            let p = l.world.named(&mut l.cache, [sx, sz]);
            let (want, reach) = ([0, 2, 8, 40][p.size as usize], PADS[p.size as usize] - 14);
            let first = out.len();
            for i in 0..want * 12 {
                if out.len() - first >= want {
                    break;
                }
                let h = mix(seed, 810 + i as u64, sx, sz);
                let (w, d) = (14 + ((h >> 8) % 20) as i64, 14 + ((h >> 16) % 20) as i64);
                let (x, z) = (p.at[0] - reach + ((h >> 24) % (2 * reach) as u64) as i64, p.at[1] - reach + ((h >> 40) % (2 * reach) as u64) as i64);
                let b = [x, z, x + w, z + d];
                let inside = away([x + w / 2, z + d / 2], p.at) * 2.0 < reach as f64;
                let free = out[first..].iter().all(|o| b[0] > o[2] + 6 || b[2] + 6 < o[0] || b[1] > o[3] + 6 || b[3] + 6 < o[1]);
                if inside && free && clear(l, b, false) {
                    out.push(b);
                }
            }
        }
    }
    out
}

/// A map round a middle, both in metres, `per` metres a pixel, drawn at that scale. `scatter` as in `buildings`, or
/// none drawn below 0; `steep` marks ground over 50 degrees.
pub fn map(world: World, middle: [i64; 2], per: f64, wide: usize, scatter: i64, steep: bool, path: &str) {
    let mut l = Land::of(world);
    let side = per * wide as f64;
    let from = middle.map(|m| m as f64 - side / 2.0);
    let mut out = vec![[0u8; 3]; wide * wide];
    // The run light is taken over: a facet's, or a pixel's where that is longer.
    let run = per.max(2.0);
    for j in 0..wide {
        for i in 0..wide {
            let p = [from[0] + (i as f64 + 0.5) * per, from[1] + (j as f64 + 0.5) * per];
            let h = l.at(p[0], p[1]);
            let (gx, gz) = if per < 2.0 {
                let g = slope(&mut l, p[0], p[1]);
                (g[0], g[1])
            } else {
                ((l.at(p[0] + run, p[1]) - h) / run, (l.at(p[0], p[1] + run) - h) / run)
            };
            let light = ((1.0 + gx * 0.9 + gz * 0.9) / (1.0 + gx * gx + gz * gz).sqrt()).clamp(0.25, 1.5);
            let g = l.fresh((p[0] * 2.0).floor() as i64, (p[1] * 2.0).floor() as i64);
            let mut c = l.world.kinds[g.kind].colour;
            if steep && slope(&mut l, p[0], p[1]).iter().fold(0.0, |a: f64, b| a.hypot(*b)) > STEEP {
                c = [230, 40, 200];
            }
            if let Some(s) = g.cover {
                let s = SIZES[s as usize];
                c = [0, 1, 2].map(|k| ((u16::from(c[k]) * 3 + u16::from(s[k])) / 4) as u8);
            }
            if per <= 2.0 && let Some((r, _)) = g.on {
                c = l.world.roads[r].colour;
            }
            out[j * wide + i] = c.map(|v| (f64::from(v) * light).min(255.0) as u8);
        }
    }
    let put = |out: &mut Vec<[u8; 3]>, p: [f64; 2], big: i64, c: [u8; 3]| {
        let u = ((p[0] - from[0]) / per).floor() as i64;
        let v = ((p[1] - from[1]) / per).floor() as i64;
        for b in 0..big {
            for a in 0..big {
                let (u, v) = (u + a - big / 2, v + b - big / 2);
                if u >= 0 && v >= 0 && u < wide as i64 && v < wide as i64 {
                    out[v as usize * wide + u as usize] = c;
                }
            }
        }
    };
    let square = l.world.square;
    let low = from.map(|c| (c * 2.0) as i64);
    let high = from.map(|c| ((c + side) * 2.0) as i64);
    if scatter >= 0 {
        // 101 and up: the new rules' lone buildings.
        let mut all = buildings(&mut l, low, high, if scatter > 100 { 0 } else { scatter as u64 });
        if scatter > 100 {
            all.extend(crate::third::lone(&mut l, low, high).iter().map(|b| b.at));
        }
        for b in all {
            // No smaller than two pixels, so that it is seen.
            let grow = ((per * 4.0 - (b[2] - b[0]).min(b[3] - b[1]) as f64) / 2.0).max(0.0);
            let e = [b[0] as f64 - grow, b[1] as f64 - grow, b[2] as f64 + grow, b[3] as f64 + grow].map(|c| c / 2.0);
            let (mut z, step) = (e[1], per / 2.0);
            while z < e[3] {
                let mut x = e[0];
                while x < e[2] {
                    put(&mut out, [x, z], 1, [58, 44, 60]);
                    x += step;
                }
                z += step;
            }
        }
    }
    // Far off a road is thinner than a pixel, so it is drawn as a line.
    if per > 2.0 {
        let around = |f: i64| [low[0].div_euclid(square) - f, low[1].div_euclid(square) - f, high[0].div_euclid(square) + f, high[1].div_euclid(square) + f];
        let w = around(3);
        let mut roads = vec![];
        for z in w[1]..=w[3] {
            for x in w[0]..=w[2] {
                for q in l.world.links(&mut l.cache, [x, z]) {
                    if q > [x, z] {
                        roads.push(l.world.road(&mut l.cache, [x, z], q));
                    }
                }
            }
        }
        roads.sort_by_key(|r| std::cmp::Reverse(r.kind));
        for r in roads {
            let Some(k) = r.kind else { continue };
            for t in 0..=(r.n * 32) as i64 {
                let c = if r.within(t * 128) >= 0 { [250, 250, 250] } else { l.world.roads[k].colour };
                put(&mut out, r.middle(t * 128).map(|c| c / 2.0), if k == 0 { 3 } else { 2 }, c);
            }
        }
        if per > 6.0 {
            for z in w[1]..=w[3] {
                for x in w[0]..=w[2] {
                    let p = l.world.named(&mut l.cache, [x, z]);
                    if p.size != EMPTY {
                        put(&mut out, p.at.map(|c| c as f64 / 2.0), [0, 5, 8, 13][p.size as usize], SIZES[p.size as usize]);
                    }
                }
            }
        }
    }
    save(path, wide, &out);
}

/// Spots worth a picture: towns by how steep it is round them, town pairs the options differ on, and the middle of
/// each kind of country.
pub fn find(seed: u64) {
    let (plain, deep, round) = (world(seed, "plain"), world(seed, "cut8"), world(seed, "detour"));
    let mut c = [Cache::default(), Cache::default(), Cache::default()];
    let state = |w: &World, c: &mut Cache, r, to| {
        let k: Vec<_> = w.main_way(c, r, to).iter().map(|l| w.road(c, l.0, l.1).kind).collect();
        if k.iter().all(|k| *k == Some(0)) { "asphalt" } else if k.iter().all(Option::is_some) { "road" } else { "broken" }
    };
    for z in -2..2 {
        for x in -2..2 {
            let s = plain.town(&mut c[0], [x, z]);
            let p = plain.named(&mut c[0], s);
            println!("town at {:?} m in {}, settled {}", p.at.map(|c| c / 2), plain.kinds[plain.country(p.at[0], p.at[1]).nearest].name, p.settled);
            for to in [[x + 1, z], [x, z + 1]] {
                let t = plain.town(&mut c[0], to);
                let q = plain.place(&mut c[0], t);
                println!("  to {:?} m: plain {}, cut8 {}, detour {}", q.at.map(|c| c / 2),
                    state(&plain, &mut c[0], [x, z], to), state(&deep, &mut c[1], [x, z], to), state(&round, &mut c[2], [x, z], to));
            }
        }
    }
    for k in 0..plain.kinds.len() {
        let mut best = (0, [0i64; 2]);
        for z in -30..30i64 {
            for x in -30..30i64 {
                let at = [x * 500, z * 500];
                let all = (-3..=3).flat_map(|b| (-3..=3).map(move |a| [a, b])).filter(|d| plain.country(at[0] + d[0] * 160, at[1] + d[1] * 160).nearest == k).count();
                if all > best.0 {
                    best = (all, at.map(|c| c / 2));
                }
            }
        }
        println!("{}: round {:?} m, {} of 49 samples over 480 m", plain.kinds[k].name, best.1, best.0);
    }
}

/// How long a straight line stays in one kind, by which is nearest, and how long the passages are where kinds mix.
pub fn sizes(seeds: u64) {
    let names = deadvox(5).kinds.len();
    let mut runs = vec![vec![]; names + 1];
    for seed in 5..5 + seeds {
        let w = deadvox(seed);
        for line in 0..40i64 {
            let (mut kind, mut from, mut mixed) = (usize::MAX, 0, None);
            for i in -2000..2000i64 {
                // 8 m a step, along x or z, off the start.
                let (a, b) = (i * 16, 8000 + line * 1024);
                let (x, z) = if line % 2 == 0 { (a, b) } else { (b, a) };
                let m = w.country(x, z);
                if m.nearest != kind {
                    if from != 0 { runs[kind].push((i - from) as f64 * 8.0); }
                    from = if kind == usize::MAX { 0 } else { i };
                    kind = m.nearest;
                }
                let k = &w.kinds[m.nearest];
                let pure = m.base == k.base * Q && m.settled == k.settled as i64 * Q;
                match (pure, mixed) {
                    (false, None) => mixed = Some((i, m.nearest)),
                    // A passage, if it leads from one kind to another.
                    (true, Some((s, k))) => { if k != m.nearest { runs[names].push((i - s) as f64 * 8.0); } mixed = None; }
                    _ => {}
                }
            }
        }
    }
    for (i, r) in runs.iter_mut().enumerate() {
        println!("{}: {} runs, p10 {:.0} median {:.0} p90 {:.0} m", if i < names { deadvox(5).kinds[i].name } else { "passages" }, r.len(),
            quantile(&mut r.clone(), 0.1), median(&mut r.clone()), quantile(r, 0.9));
    }
}

/// The ground's height in metres along a line east, a number each metre.
pub fn section(world: World, from: [i64; 2], long: i64) {
    let mut l = Land::of(world);
    for i in 0..long {
        println!("{:.2}", height(&mut l, (from[0] + i) as f64, from[1] as f64));
    }
}

/// What an option comes to over `half` squares of 1024 m each way, on one seed.
pub fn option(world: World, half: i64) {
    let half = half * SQUARE / world.square;
    let mut l = Land::of(world.clone());
    let roads = roads_of(&world, &mut l.cache, half);
    let area = ((2 * half * world.square) as f64 / 2000.0).powi(2);
    print!("km a square km:");
    for (i, k) in world.roads.iter().enumerate() {
        print!(" {} {:.2}", k.name, roads.iter().filter(|r| r.kind == Some(i)).map(|r| r.len as f64 / 512.0).sum::<f64>() / 1000.0 / area);
    }
    println!("; links refused {} of {}", roads.iter().filter(|r| r.kind.is_none()).count(), roads.len());
    let mut on_asphalt = HashSet::new();
    for r in roads.iter().filter(|r| r.kind == Some(0)) {
        on_asphalt.insert(r.a.square);
        on_asphalt.insert(r.b.square);
    }
    for (name, size) in [("villages", VILLAGE), ("towns", TOWN)] {
        let (mut all, mut on) = (0, 0);
        for z in -half..half {
            for x in -half..half {
                if world.named(&mut l.cache, [x, z]).size == size {
                    all += 1;
                    on += usize::from(on_asphalt.contains(&[x, z]));
                }
            }
        }
        print!("{name} on asphalt {on} of {all}; ");
    }
    println!();
    // Places with something in them that no road reaches at all.
    let mut reached = HashMap::new();
    for r in roads.iter().filter(|r| r.kind.is_some()) {
        for p in [r.a.square, r.b.square] {
            *reached.entry(p).or_insert(0) += 1;
        }
    }
    let (mut something, mut alone) = (0, 0);
    for z in 1 - half..half - 1 {
        for x in 1 - half..half - 1 {
            if world.named(&mut l.cache, [x, z]).size != EMPTY {
                something += 1;
                alone += usize::from(!reached.contains_key(&[x, z]));
            }
        }
    }
    let p = pairs(&world, &mut l.cache, half / world.region);
    println!("places with something and no road at all {alone} of {something}; town pairs {} asked, {} no way, {} asphalt, {} some road, {} broken", p[0], p[1], p[2], p[3], p[4]);
    let v = drives(&world, &mut l.cache, half + 5 * SQUARE / world.square, half / world.region);
    let mut long: Vec<f64> = vec![];
    let mut most = 0;
    for r in roads.iter().filter(|r| r.kind.is_some()) {
        most = most.max(r.bored);
        for b in &r.bores[..usize::from(r.bored)] {
            long.push(f64::from(b[1] - b[0]) * r.len as f64 / f64::from((r.n as i32) << 12) / 512.0);
        }
    }
    let by: Vec<_> = (0..3).map(|k| roads.iter().filter(|r| r.kind == Some(k) && r.bored > 0).count()).collect();
    println!("tunnels {} in roads {by:?} by kind, {most} at most in one; long: median {:.0} p90 {:.0} most {:.0} m", long.len(), median(&mut long.clone()), quantile(&mut long.clone(), 0.9), quantile(&mut long, 1.0));
    println!("the same pairs with some drive between them {} of {}; of {} without a whole main road {}", v.0, v.1, v.3[0], v.3[1]);
    print!("straight walks of 100 m stopped:");
    let mut by = vec![[0u32; 2]; world.kinds.len()];
    for i in 0..8000i64 {
        let h = mix(world.seed, 740, i, 0);
        let span = (half * world.square) as u64;
        let from = [(h % span) as f64 - span as f64 / 2.0, ((h >> 32) % span) as f64 - span as f64 / 2.0];
        let kind = l.world.country((from[0] * 2.0) as i64, (from[1] * 2.0) as i64).nearest;
        let a = (h >> 20) as f64;
        by[kind][0] += 1;
        by[kind][1] += u32::from(blocked(&mut l, from, [from[0] + 100.0 * a.cos(), from[1] + 100.0 * a.sin()]));
    }
    for (k, b) in world.kinds.iter().zip(&by) {
        print!(" {} {} of {}", k.name, b[1], b[0]);
    }
    println!();
    let mut shares = vec![0; world.kinds.len()];
    for i in 0..20000 {
        let h = mix(world.seed, 750, i, 0);
        let span = (2 * half * world.square) as u64;
        shares[world.country((h % span) as i64 - span as i64 / 2, ((h >> 32) % span) as i64 - span as i64 / 2).nearest] += 1;
    }
    println!("shares {shares:?} of 20000, the last three {:.1} %", shares[2..].iter().sum::<i32>() as f64 / 200.0);
    // From anywhere to the nearest building's wall, with lone ones on 8 and on 50 of 100 plots, over 4 km each way.
    if world.square == SQUARE {
        for scatter in [8, 50] {
            let all = buildings(&mut l, [-4096; 2], [4096; 2], scatter);
            let mut far: Vec<f64> = (0..4000).map(|i| {
                let h = mix(world.seed, 760, i, 0);
                let at = [(h % 6144) as i64 - 3072, ((h >> 32) % 6144) as i64 - 3072];
                all.iter().map(|b| {
                    let off = |c: i64, low: i64, high: i64| (low - c).max(c - high).max(0) as f64 / 2.0;
                    off(at[0], b[0], b[2]).hypot(off(at[1], b[1], b[3]))
                }).fold(f64::MAX, f64::min)
            }).collect();
            println!("lone buildings on {scatter} of 100 plots: from anywhere to a building median {:.0} p90 {:.0} m", median(&mut far.clone()), quantile(&mut far, 0.9));
        }
    }
    let mut cold: Vec<f64> = (0..40).map(|i| {
        let s = [40 + 7 * i, 30 - 5 * i];
        let from = std::time::Instant::now();
        std::hint::black_box(world.roads_near(&mut Cache::default(), s).len());
        from.elapsed().as_secs_f64() * 1000.0
    }).collect();
    println!("a square with nothing known: median {:.2}, most {:.2} ms, on a loaded host", median(&mut cold.clone()), quantile(&mut cold, 1.0));
    distances(&mut l, half);
}

/// How high the facets lie at a point; kept here so that the first round's tool and this one read one surface.
#[allow(dead_code)]
pub fn height(l: &mut Land, x: f64, z: f64) -> f64 {
    facet(x, z, |i, k| l.node(i, k).height as f64 / 512.0)
}
