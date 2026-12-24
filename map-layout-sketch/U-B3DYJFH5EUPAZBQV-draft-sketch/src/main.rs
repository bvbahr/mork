//! U-B3DYJFH5EUPAZBQV throwaway sketch: checks of the layout, and maps of it. `cargo run --release -- <what> <seed> ...`
mod layout;
mod second;
mod third;
mod queue;
use layout::*;
use std::collections::{HashMap, HashSet};
use std::io::Write;

/// The ground's nodes, asked for a square at a time.
struct Land {
    world: World,
    cache: Cache,
    near: HashMap<[i64; 2], (Vec<Place>, Vec<Road>)>,
    nodes: HashMap<[i64; 2], Ground>,
    /// The land alone, without places and roads.
    bare: bool,
    /// The land with its places and no roads.
    unpaved: bool,
}
impl Land {
    fn new(seed: u64) -> Self {
        Self::of(deadvox(seed))
    }
    fn of(world: World) -> Self {
        Self { world, cache: Cache::default(), near: HashMap::new(), nodes: HashMap::new(), bare: false, unpaved: false }
    }
    fn node(&mut self, i: i64, k: i64) -> Ground {
        if let Some(g) = self.nodes.get(&[i, k]) {
            return *g;
        }
        let g = self.fresh(i * NODE, k * NODE);
        self.nodes.insert([i, k], g);
        g
    }
    fn fresh(&mut self, x: i64, z: i64) -> Ground {
        let s = [x.div_euclid(self.world.square), z.div_euclid(self.world.square)];
        if !self.near.contains_key(&s) {
            let p = self.world.places_near(&mut self.cache, s);
            let r = self.world.roads_near(&mut self.cache, s);
            self.near.insert(s, (p, r));
        }
        let (p, r) = &self.near[&s];
        let p: &[Place] = if self.bare { &[] } else { p };
        let r: &[Road] = if self.bare || self.unpaved { &[] } else { r };
        self.world.ground(p, r, x, z)
    }
    /// The final field at a node, in 256ths of a voxel.
    fn depth(&mut self, v: [i64; 3]) -> i64 {
        let ground = self.node(v[0] / NODE, v[2] / NODE).height;
        let s = [v[0].div_euclid(self.world.square), v[2].div_euclid(self.world.square)];
        self.fresh(v[0], v[2]);
        self.world.depth(ground, &self.near[&s].1, v)
    }
    /// The road's surface over a node, in voxels: where it runs in a tunnel, where the field itself turns to air.
    fn floor(&mut self, r: &Road, i: i64, k: i64) -> f64 {
        let (x, z) = (i * NODE, k * NODE);
        match r.near([x, z]) {
            Some(n) if r.bored > 0 && n.within >= 0 => {
                let mut y = (n.height.div_euclid(NODE * Q) - 1) * NODE;
                let mut under = self.depth([x, y, z]);
                loop {
                    let over = self.depth([x, y + NODE, z]);
                    if over <= 0 || y * Q > n.height + 40 * Q {
                        return y as f64 + NODE as f64 * under as f64 / (under - over).max(1) as f64;
                    }
                    (y, under) = (y + NODE, over);
                }
            }
            _ => self.node(i, k).height as f64 / Q as f64,
        }
    }
    /// As `at`, along a road: in its tunnels the floor.
    fn on(&mut self, r: &Road, x: f64, z: f64) -> f64 {
        facet(x, z, |i, k| self.floor(r, i, k) / 2.0)
    }
    /// The facets' height at a point in metres, in metres.
    fn at(&mut self, x: f64, z: f64) -> f64 {
        facet(x, z, |i, k| self.node(i, k).height as f64 / 512.0)
    }
}

fn facet(x: f64, z: f64, mut node: impl FnMut(i64, i64) -> f64) -> f64 {
    let (u, v) = (x / 2.0, z / 2.0);
    let (i, k) = (u.floor(), v.floor());
    let (f, g) = (u - i, v - k);
    let (i, k) = (i as i64, k as i64);
    let (a, c) = (node(i, k), node(i + 1, k + 1));
    if f >= g {
        let b = node(i + 1, k);
        a + (b - a) * f + (c - b) * g
    } else {
        let b = node(i, k + 1);
        a + (b - a) * g + (c - b) * f
    }
}

/// The seat's shake in g RMS of a sprung mass on four wheels along a line, from `at(s)` its place in metres.
fn ride(line: impl Fn(f64) -> [f64; 2], long: f64, speed: f64, mut ground: impl FnMut(f64, f64) -> f64) -> f64 {
    let (w, zeta) = (2.0 * std::f64::consts::PI * 1.4, 0.35);
    let dt = 1.0 / 240.0;
    let mut under = |s: f64| {
        let (p, q) = (line(s - 0.1), line(s + 0.1));
        let d = [(q[0] - p[0]) / 0.2, (q[1] - p[1]) / 0.2];
        let l = d[0].hypot(d[1]).max(1e-6);
        let (d, o) = ([d[0] / l, d[1] / l], line(s));
        let mut sum = 0.0;
        for along in [-1.4, 1.4] {
            for across in [-0.8, 0.8] {
                // The tyre bridges what lies within some 0.4 m.
                for part in [-0.2, 0.0, 0.2] {
                    sum += ground(o[0] + d[0] * (along + part) - d[1] * across, o[1] + d[1] * (along + part) + d[0] * across);
                }
            }
        }
        sum / 12.0
    };
    let mut y = under(0.0);
    let (mut v, mut before, mut sum, mut n) = (0.0, y, 0.0, 0.0);
    let mut s = 0.0;
    while s < long {
        let g = under(s);
        let gv = (g - before) / dt;
        before = g;
        let force = (w * w * (g - y) + 2.0 * zeta * w * (gv - v) + 9.81).max(0.0);
        let a = force - 9.81;
        v += a * dt;
        y += v * dt;
        if s > speed * 0.5 {
            sum += a * a;
            n += 1.0;
        }
        s += speed * dt;
    }
    (sum / n as f64).sqrt() / 9.81
}

fn median(v: &mut Vec<f64>) -> f64 {
    quantile(v, 0.5)
}
fn quantile(v: &mut Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q) as usize]
}

fn roads_of(world: &World, cache: &mut Cache, half: i64) -> Vec<Road> {
    let mut out = Vec::new();
    for z in -half..half {
        for x in -half..half {
            for q in world.links(cache, [x, z]) {
                if q > [x, z] {
                    out.push(world.road(cache, [x, z], q));
                }
            }
        }
    }
    out
}

fn checks(world: World, half: i64) {
    let seed = world.seed;
    println!("== seed {seed}, {} by {} squares ({} km a side)", 2 * half, 2 * half, half as f64 * 2.048);
    let mut cache = Cache::default();
    let roads = roads_of(&world, &mut cache, half);
    // 1. Agreement: each road and the ground round its middle again, from an empty cache, in the other order.
    let mut other = 0;
    for r in roads.iter().rev().step_by(7) {
        let again = world.road(&mut Cache::default(), r.b.square, r.a.square);
        other += usize::from(again != *r);
    }
    let mut ground_other = 0;
    let mut asked = 0;
    let mut l = Land::of(world.clone());
    for i in 0..400i64 {
        let h = mix(seed, 999, i, 0);
        let (x, z) = ((h % 8000) as i64 * NODE - 16000, ((h >> 32) % 8000) as i64 * NODE - 16000);
        // As its own square sees it, and as each neighbour square's list of roads and places would shape it.
        let own = l.fresh(x, z).height;
        if i % 20 == 0 {
            let mut fresh = Land::of(world.clone());
            ground_other += usize::from(fresh.fresh(x, z).height != own);
            asked += 1;
        }
    }
    // Over a square's border: the same node from the lists of the squares on both its sides.
    let mut border = 0;
    let mut border_asked = 0;
    for i in 0..600i64 {
        let h = mix(seed, 998, i, 0);
        let sx = (h % (2 * half as u64)) as i64 - half;
        let (x, z) = (sx * SQUARE, ((h >> 32) % 8000) as i64 * NODE - 16000);
        let own = l.fresh(x, z);
        l.fresh(x - NODE, z);
        let s = [sx - 1, z.div_euclid(SQUARE)];
        let (p, r) = &l.near[&s];
        border += usize::from(l.world.ground(p, r, x, z).height != own.height);
        border_asked += 1;
    }
    println!("1 agreement: roads other {other} of {}, nodes other {ground_other} of {asked}, border nodes other {border} of {border_asked}", roads.len().div_ceil(7));
    // 2. Joined, before and after refusals, over places inside the window.
    for refused in [false, true] {
        let mut group: HashMap<[i64; 2], [i64; 2]> = HashMap::new();
        fn root(g: &HashMap<[i64; 2], [i64; 2]>, mut s: [i64; 2]) -> [i64; 2] {
            while let Some(&t) = g.get(&s) {
                if t == s { break; }
                s = t;
            }
            s
        }
        for r in &roads {
            if refused && r.kind.is_none() { continue; }
            let (a, b) = (root(&group, r.a.square), root(&group, r.b.square));
            if a != b { group.insert(a, b); }
        }
        let inner = half - 2;
        let mut sizes: HashMap<[i64; 2], [usize; 2]> = HashMap::new();
        for z in -inner..inner {
            for x in -inner..inner {
                let settled = world.named(&mut cache, [x, z]).size != EMPTY;
                let e = sizes.entry(root(&group, [x, z])).or_default();
                e[0] += 1;
                e[1] += usize::from(settled);
            }
        }
        let most = sizes.values().max().unwrap();
        let settled: usize = sizes.values().map(|v| v[1]).sum();
        println!("2 joined{}: {} nets, off the largest {} of {} places, {} of {} settled", if refused { " after refusals" } else { "" },
            sizes.len(), (4 * inner * inner) as usize - most[0], 4 * inner * inner, settled - most[1], settled);
    }
    // 3. The rhombi, at the angle whose tangent is a half.
    let shape = |r: &Road| {
        let (a, b) = (r.a.at.map(|c| c as f64), r.b.at.map(|c| c as f64));
        // Two side steps a stage out from each end, up to the most lanes.
        let d = [(b[0] - a[0]) / r.n as f64, (b[1] - a[1]) / r.n as f64];
        let l = d[0].hypot(d[1]);
        let out = (r.n as f64 / 2.0).min((SIDES / 2) as f64);
        let e = 2.0 * SIDE_STEP as f64 * out / l;
        let at = |p: [f64; 2], along: f64, side: f64| [p[0] + d[0] * along - d[1] * side, p[1] + d[1] * along + d[0] * side];
        vec![a, at(a, out, -e), at(b, -out, -e), b, at(b, -out, e), at(a, out, e)]
    };
    let apart = |p: &Vec<[f64; 2]>, q: &Vec<[f64; 2]>| {
        [p, q].iter().any(|s| (0..6).any(|i| {
            let (u, v) = (s[i], s[(i + 1) % 6]);
            if (u[0] - v[0]).hypot(u[1] - v[1]) < 1.0 { return false; }
            let n = [v[1] - u[1], u[0] - v[0]];
            let side = |t: &Vec<[f64; 2]>| {
                let v: Vec<f64> = t.iter().map(|c| (c[0] - u[0]) * n[0] + (c[1] - u[1]) * n[1]).collect();
                (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max))
            };
            let ((a, b), (c, d)) = (side(p), side(q));
            b <= c + 1e-6 || d <= a + 1e-6
        }))
    };
    let (mut over, mut met, mut narrow, mut closest) = (0, 0, f64::MAX, f64::MAX);
    for (i, r) in roads.iter().enumerate() {
        for q in &roads[..i] {
            let ends = [r.a.square, r.b.square];
            let share = ends.contains(&q.a.square) || ends.contains(&q.b.square);
            if share {
                let at = if ends.contains(&q.a.square) { q.a } else { q.b };
                let dir = |t: &Road| { let e = if t.a == at { t.b } else { t.a }; [(e.at[0] - at.at[0]) as f64, (e.at[1] - at.at[1]) as f64] };
                let (u, v) = (dir(r), dir(q));
                narrow = narrow.min(((u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1]))).acos().to_degrees());
                met += 1;
            }
            if !apart(&shape(r), &shape(q)) {
                over += 1;
                // Whether the ways themselves cross, or come within 24 m of each other away from their places.
                let line = |t: &Road| (2..t.n as i64 * 4 - 2).map(|i| t.middle(i << 10)).collect::<Vec<_>>();
                let (p, q) = (line(r), line(q));
                let gap = p.iter().flat_map(|u| q.iter().map(move |v| (u[0] - v[0]).hypot(u[1] - v[1]) / 2.0)).fold(f64::MAX, f64::min);
                closest = closest.min(gap);
            }
        }
    }
    println!("3 corridors: {over} pairs overlap (their roads' middles come within {closest:.0e} m) of {} roads; {met} pairs share a place, the narrowest angle {narrow:.1} deg", roads.len());
    // Kinds, lengths, cuts, degree.
    let area = ((2 * half) as f64 * 1.024).powi(2);
    for (i, k) in world.roads.iter().enumerate() {
        let of: Vec<&Road> = roads.iter().filter(|r| r.kind == Some(i)).collect();
        let long: f64 = of.iter().map(|r| r.len as f64 / 512.0).sum();
        let mut cuts: Vec<f64> = of.iter().map(|r| r.worst_cut as f64 / 512.0).collect();
        println!("  {}: {} roads, {:.0} km, {:.2} km a square km, worst cut or fill median {:.1} p90 {:.1} m", k.name, of.len(), long / 1000.0, long / 1000.0 / area, median(&mut cuts), quantile(&mut cuts, 0.9));
    }
    let none = roads.iter().filter(|r| r.kind.is_none()).count();
    let (mains, short) = (roads.iter().filter(|r| r.main).count(), roads.iter().filter(|r| r.main && r.kind != Some(0)).count());
    let longest = roads.iter().map(|r| r.len / 512).max().unwrap();
    println!("  refused {none} of {}; main {mains}, of them not asphalt {short}; longest link {longest} m of at most 2443", roads.len());
    let mut degree = [0usize; 8];
    for z in -half..half { for x in -half..half { degree[world.links(&mut cache, [x, z]).len()] += 1; } }
    println!("  places by how many links: {degree:?}");
    // 4, 5, 8. Along each road's middle on the facets.
    let mut rides: Vec<Vec<f64>> = vec![vec![]; 3];
    let mut fast: Vec<Vec<f64>> = vec![vec![]; 3];
    let (mut steep, mut parts, mut worst_over) = (0, 0, 0.0f64);
    let (mut fall, mut falls, mut cross) = (0, 0, vec![]);
    let mut turns: Vec<f64> = vec![];
    let inner: Vec<&Road> = roads.iter().filter(|r| r.kind.is_some()).collect();
    for r in inner {
        let kind = &world.roads[r.kind.unwrap()];
        let whole = (r.n as i64) << 12;
        // The line by its true length, at every half metre or so.
        let count = (r.len / 256) as usize;
        let mut line = vec![(0.0, r.middle(0).map(|c| c / 2.0), 0i64)];
        for i in 1..=count {
            let t = whole * i as i64 / count as i64;
            let p = r.middle(t).map(|c| c / 2.0);
            let (s, q, _) = *line.last().unwrap();
            line.push((s + (p[0] - q[0]).hypot(p[1] - q[1]), p, t));
        }
        let long = line.last().unwrap().0;
        let at = |s: f64| {
            let s = s.clamp(0.0, long);
            let i = line.partition_point(|l| l.0 <= s).clamp(1, line.len() - 1);
            let (u, v) = (&line[i - 1], &line[i]);
            let f = (s - u.0) / (v.0 - u.0).max(1e-9);
            [u.1[0] + (v.1[0] - u.1[0]) * f, u.1[1] + (v.1[1] - u.1[1]) * f]
        };
        let limit = kind.rise as f64 / (STAGE * Q) as f64;
        let mut s = 0.0;
        while s + 8.0 < long {
            let (p, q) = (at(s), at(s + 8.0));
            let grade = (l.on(r, q[0], q[1]) - l.on(r, p[0], p[1])).abs() / 8.0;
            parts += 1;
            if grade > limit + 0.005 {
                steep += 1;
                worst_over = worst_over.max(grade - limit);
            }
            // Across the tread, away from the ends by 48 m.
            if s > 48.0 && s < long - 48.0 {
                let d = [(q[0] - p[0]) / 8.0, (q[1] - p[1]) / 8.0];
                let h = kind.half as f64 / 512.0;
                let lean = (l.on(r, p[0] - d[1] * h, p[1] + d[0] * h) - l.on(r, p[0] + d[1] * h, p[1] - d[0] * h)).abs() / (2.0 * h);
                cross.push(lean);
                falls += 1;
                fall += usize::from(lean > 0.06);
            }
            s += 4.0;
        }
        rides[r.kind.unwrap()].push(ride(at, long, kind.speed, |x, z| l.on(r, x, z)));
        fast[r.kind.unwrap()].push(ride(at, long, kind.speed * 1.25, |x, z| l.on(r, x, z)));
        for w in 1..line.len() - 1 {
            if w % 16 == 0 && w + 16 < line.len() {
                let (a, b, c) = (line[w - 16].1, line[w].1, line[w + 16].1);
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
                let k = (u[0] * v[1] - u[1] * v[0]).abs() / (u[0].hypot(u[1]) * v[0].hypot(v[1])) / u[0].hypot(u[1]);
                turns.push(k);
            }
        }
    }
    println!("4 slope: {steep} of {parts} stretches of 8 m over their road's limit, the worst by {:.1} %", 100.0 * worst_over);
    println!("8 cross-fall: over 6 % at {fall} of {falls}; median {:.1} %, p99 {:.1} %", 100.0 * median(&mut cross), 100.0 * quantile(&mut cross, 0.99));
    println!("  tightest bend {:.0} m, p99 {:.0} m", 1.0 / quantile(&mut turns, 1.0), 1.0 / quantile(&mut turns, 0.99));
    for (i, k) in world.roads.iter().enumerate() {
        println!("5 ride: {} at {} m/s median {:.2} p90 {:.2} worst {:.2} g; a quarter faster {:.2} {:.2} {:.2}", k.name, k.speed,
            median(&mut rides[i].clone()), quantile(&mut rides[i].clone(), 0.9), quantile(&mut rides[i].clone(), 1.0),
            median(&mut fast[i].clone()), quantile(&mut fast[i].clone(), 0.9), quantile(&mut fast[i].clone(), 1.0));
    }
    // The bend of a main road through each place it passes.
    let mut mains: HashMap<[i64; 2], Vec<&Road>> = HashMap::new();
    for r in roads.iter().filter(|r| r.main && r.kind == Some(0)) {
        mains.entry(r.a.square).or_default().push(r);
        mains.entry(r.b.square).or_default().push(r);
    }
    let mut kinks = vec![];
    for (s, rs) in &mains {
        if rs.len() != 2 || s.iter().any(|c| c.abs() >= half - 1) { continue; }
        let out = |r: &Road| {
            let whole = (r.n as i64) << 12;
            let (p, q) = if r.a.square == *s { (r.middle(0), r.middle(400)) } else { (r.middle(whole), r.middle(whole - 400)) };
            [q[0] - p[0], q[1] - p[1]]
        };
        let (u, v) = (out(rs[0]), out(rs[1]));
        kinks.push(180.0 - ((u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1]))).acos().to_degrees());
    }
    println!("  a main road's bend left in a place it passes: median {:.0}, p90 {:.0}, worst {:.0} deg, over {} places", median(&mut kinks.clone()), quantile(&mut kinks.clone(), 0.9), quantile(&mut kinks.clone(), 1.0), kinks.len());
    // 6. Every rise between neighbouring nodes along 60 lines of 8 km, as shaped and as the bare land has it.
    let (mut shaped, mut bare) = ((0.0f64, [0, 0]), 0.0f64);
    for i in 0..60i64 {
        let h = mix(seed, 996, i, 0);
        let (x, z) = ((h % 6000) as i64 * NODE - 12000, ((h >> 32) % 6000) as i64 * NODE - 12000);
        let mut old: Option<(i64, i64)> = None;
        for k in 0..4096 {
            let at = if i % 2 == 0 { [x + k * NODE, z] } else { [x, z + k * NODE] };
            let now = l.fresh(at[0], at[1]).height;
            let raw = l.world.ground(&[], &[], at[0], at[1]).height;
            if let Some((a, b)) = old {
                let rise = (now - a).abs() as f64 / 1024.0;
                if rise > shaped.0 { shaped = (rise, at); }
                bare = bare.max((raw - b).abs() as f64 / 1024.0);
            }
            old = Some((now, raw));
        }
    }
    println!("6 seams: steepest rise between nodes {:.2} at {:?} m; of the bare land {bare:.2}", shaped.0, shaped.1.map(|c| c / 2));
    // 6, 7. Rises between neighbouring nodes, and leans, by the kind of country and round settled places.
    let mut kinds = vec![vec![]; world.kinds.len()];
    let mut settled = vec![];
    let (mut on_border, mut else_where) = (vec![0.0f64; world.kinds.len()], vec![0.0f64; world.kinds.len()]);
    for i in 0..60000i64 {
        let h = mix(seed, 997, i, 0);
        let span = (2 * half * SQUARE / NODE) as u64;
        let (mut x, z) = ((h % span) as i64 - half * SQUARE / NODE, ((h >> 32) % span) as i64 - half * SQUARE / NODE);
        let border = i % 3 == 0;
        if border { x = x.div_euclid(SQUARE / NODE) * (SQUARE / NODE); }
        let g = l.fresh((x - 1) * NODE, z * NODE);
        let g2 = l.fresh(x * NODE, z * NODE);
        let rise = (g2.height - g.height).abs() as f64 / 1024.0;
        let worst = if border { &mut on_border } else { &mut else_where };
        worst[g.kind] = worst[g.kind].max(rise);
        if border { continue; }
        // The lean across 8 m, without the push.
        let w = |dx: i64, dz: i64| l.world.land((x + dx) * NODE, (z + dz) * NODE) as f64 / 512.0;
        let lean = ((w(2, 0) - w(-2, 0)) / 8.0).hypot((w(0, 2) - w(0, -2)) / 8.0).atan().to_degrees();
        kinds[g.kind].push(lean);
        let s = [(x * NODE).div_euclid(SQUARE), (z * NODE).div_euclid(SQUARE)];
        if l.near[&s].0.iter().any(|p| p.size >= VILLAGE && ((p.at[0] - x * NODE) as f64).hypot((p.at[1] - z * NODE) as f64) < 1000.0) {
            settled.push(lean);
        }
    }
    let all: usize = kinds.iter().map(Vec::len).sum();
    for (i, k) in world.kinds.iter().enumerate() {
        println!("7 {}: {:.0} % of the land, lean median {:.0} p90 {:.0} deg; 6 steepest rise between nodes on squares' borders {:.2}, elsewhere {:.2}", k.name,
            100.0 * kinds[i].len() as f64 / all as f64, median(&mut kinds[i].clone()), quantile(&mut kinds[i].clone(), 0.9), on_border[i], else_where[i]);
    }
    println!("7 within 500 m of a village or town: lean median {:.1} p90 {:.1} deg", median(&mut settled.clone()), quantile(&mut settled, 0.9));
}

/// The sprung model against the car's measured figures on the trial's fields: 40 m lines over ground leaning up to 12 deg.
fn calibrate() {
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    let seed = 5u64;
    let noise = |salt: u64, x: f64, z: f64, shift: u32| {
        let size = f64::from(1 << shift);
        let (cx, cz) = ((x / size).floor(), (z / size).floor());
        let (fx, fz) = (smooth(x / size - cx), smooth(z / size - cz));
        let l = |dx, dz| (mix(seed, salt, cx as i64 + dx, cz as i64 + dz) & 0xff) as f64;
        (l(0, 0) * (1.0 - fx) + l(1, 0) * fx) * (1.0 - fz) + (l(0, 1) * (1.0 - fx) + l(1, 1) * fx) * fz
    };
    let land = |x: f64, z: f64| {
        let part = |salt, shift| noise(salt, x, z, shift) - 128.0;
        (part(4, 8) - 22.0).max(0.0) * 1.5 + part(1, 7) / 4.0 + part(2, 5) / 7.0
    };
    for (name, push, bumps) in [("now", 0.9, 1.0 / 3.0), ("half", 0.45, 1.0 / 6.0), ("calm", 0.3, 0.0)] {
        let mut out = vec![vec![]; 3];
        let mut i = 0;
        while out[0].len() < 71 {
            i += 1;
            let h = mix(1, 5, i, 0);
            let (x, z) = ((h % 4000) as f64, ((h >> 16) % 4000) as f64);
            let turn = (h >> 40) as f64;
            let d = [turn.cos(), turn.sin()];
            let gentle = (0..=10).all(|k| {
                let p = [2.0 * (x + d[0] * 4.0 * f64::from(k)), 2.0 * (z + d[1] * 4.0 * f64::from(k))];
                let g = [land(p[0] + 4.0, p[1]) - land(p[0] - 4.0, p[1]), land(p[0], p[1] + 4.0) - land(p[0], p[1] - 4.0)];
                g[0].hypot(g[1]) / 8.0 < 0.25
            });
            if !gentle { continue; }
            for (v, speed) in [5.0, 10.0, 15.0].into_iter().enumerate() {
                out[v].push(ride(|s| [x + d[0] * s, z + d[1] * s], 40.0, speed, |x, z| facet(x, z, |i, k| {
                    let (p, q) = ((i * 4) as f64, (k * 4) as f64);
                    let small = (noise(3, p, q, 3) - 128.0) / 20.0 * bumps;
                    (land(p, q) + small + push * ((mix(seed, 77, i, k) & 1023) as f64 / 511.5 - 1.0)) / 2.0
                })));
            }
        }
        println!("model on {name}: {:.2} {:.2} {:.2} g at 5, 10, 15 m/s", median(&mut out[0]), median(&mut out[1]), median(&mut out[2]));
    }
    println!("the car, measured: now 1.05 1.86 2.43, half 0.54 1.28 2.03, calm 0.24 0.48 1.09");
}

/// The country itself, driven off the road: for each kind, 40 m lines whose middle lies in it.
fn off_road(seed: u64) {
    let mut l = Land::new(seed);
    l.bare = true;
    let mut out = vec![vec![vec![]; 3]; l.world.kinds.len()];
    for i in 0..4000i64 {
        let h = mix(seed, 55, i, 0);
        let (x, z) = ((h % 12000) as f64 - 6000.0, ((h >> 20) % 12000) as f64 - 6000.0);
        let turn = (h >> 40) as f64;
        let d = [turn.cos(), turn.sin()];
        let k = l.fresh((x as i64) * 2 / NODE * NODE, (z as i64) * 2 / NODE * NODE).kind;
        if out[k][0].len() >= 80 { continue; }
        for (v, speed) in [5.0, 10.0, 15.0].into_iter().enumerate() {
            let r = ride(|s| [x + d[0] * (s - 20.0), z + d[1] * (s - 20.0)], 40.0, speed, |x, z| l.at(x, z));
            out[k][v].push(r);
        }
    }
    for (i, k) in l.world.kinds.iter().enumerate() {
        println!("off the road in {}: {:.2} {:.2} {:.2} g at 5, 10, 15 m/s", k.name, median(&mut out[i][0]), median(&mut out[i][1]), median(&mut out[i][2]));
    }
}

fn save(path: &str, wide: usize, pixels: &[[u8; 3]]) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    write!(f, "P6\n{wide} {}\n255\n", pixels.len() / wide).unwrap();
    pixels.iter().for_each(|p| f.write_all(p).unwrap());
}

const SIZES: [[u8; 3]; 4] = [[90, 90, 90], [226, 178, 80], [226, 120, 60], [206, 48, 48]];

/// A map round a middle, both in metres, `per` metres a pixel.
fn map(seed: u64, middle: [i64; 2], per: i64, wide: usize, path: &str) {
    let mut l = Land::new(seed);
    let half = wide as i64 / 2;
    // A pixel's side in voxels, whole nodes.
    let step = (per * 2).max(NODE);
    let at = |i: i64, m: i64| (m * 2 + (i - half) * step).div_euclid(NODE) * NODE;
    let mut height = vec![0f64; (wide + 1) * (wide + 1)];
    let mut ground = Vec::with_capacity(height.len());
    for j in 0..=wide as i64 {
        for i in 0..=wide as i64 {
            let g = l.fresh(at(i, middle[0]), at(j, middle[1]));
            height[(j as usize) * (wide + 1) + i as usize] = g.height as f64 / 512.0;
            ground.push(g);
        }
    }
    let mut out = vec![[0u8; 3]; wide * wide];
    for j in 0..wide {
        for i in 0..wide {
            let s = j * (wide + 1) + i;
            let run = step as f64 / 2.0;
            let (gx, gz) = ((height[s + 1] - height[s]) / run, (height[s + wide + 1] - height[s]) / run);
            let light = ((1.0 + gx * 0.9 + gz * 0.9) / (1.0 + gx * gx + gz * gz).sqrt()).clamp(0.25, 1.5);
            let g = &ground[s];
            let mut c = l.world.kinds[g.kind].colour;
            if let Some(p) = g.cover { c = SIZES[p as usize]; }
            if let Some((r, _)) = g.on { c = l.world.roads[r].colour; }
            out[j * wide + i] = c.map(|v| (f64::from(v) * light).min(255.0) as u8);
        }
    }
    // Far off a road is thinner than a pixel: it is drawn as a line.
    if step > 8 {
        let span = half * step / SQUARE + 3;
        let mid = [middle[0] * 2 / SQUARE, middle[1] * 2 / SQUARE];
        let mut seen = HashSet::new();
        for z in -span..=span {
            for x in -span..=span {
                let s = [mid[0] + x, mid[1] + z];
                let mut dot = |p: [f64; 2], big: i64, c: [u8; 3]| {
                    let (u, v) = (((p[0] - middle[0] as f64 * 2.0) / step as f64).round() as i64 + half, ((p[1] - middle[1] as f64 * 2.0) / step as f64).round() as i64 + half);
                    for a in 0..big { for b in 0..big {
                        let (u, v) = (u + a - big / 2, v + b - big / 2);
                        if u >= 0 && v >= 0 && u < wide as i64 && v < wide as i64 { out[v as usize * wide + u as usize] = c; }
                    } }
                };
                for q in l.world.links(&mut l.cache, s) {
                    if !seen.insert((s.min(q), s.max(q))) { continue; }
                    let r = l.world.road(&mut l.cache, s, q);
                    let c = match r.kind { Some(k) => l.world.roads[k].colour, None => continue };
                    for t in 0..=(r.n * 16) as i64 {
                        dot(r.middle(t * 256), if r.kind == Some(0) { 3 } else { 2 }, c);
                    }
                }
                let p = l.world.named(&mut l.cache, s);
                if p.size != EMPTY { dot(p.at.map(|c| c as f64), [0, 4, 7, 12][p.size as usize], SIZES[p.size as usize]); }
            }
        }
    }
    save(path, wide, &out);
}

/// What one sees standing at a place in metres, 1.7 m up, looking along `turn` degrees, as far as `far` metres.
fn eye(seed: u64, from: [f64; 2], turn: f64, far: f64, path: &str) {
    let mut l = Land::new(seed);
    let (wide, tall) = (960usize, 540usize);
    let y0 = l.at(from[0], from[1]) + 1.7;
    let mut out = vec![[0u8; 3]; wide * tall];
    let turn = turn.to_radians();
    for i in 0..wide {
        let a = turn + (((i as f64 + 0.5) / wide as f64 - 0.5) * 1.5).atan();
        let shrink = (a - turn).cos();
        let mut row = tall as i64 - 1;
        let mut s = 0.6;
        while s < far && row >= 0 {
            let p = [from[0] + a.cos() * s, from[1] + a.sin() * s];
            let h = l.at(p[0], p[1]);
            let up = (y0 - h) / (s * shrink) / 1.5 * wide as f64 + tall as f64 * 0.45;
            while (row as f64) > up && row >= 0 {
                let e = 0.05;
                let n = [(l.at(p[0] + e, p[1]) - h) / e, (l.at(p[0], p[1] + e) - h) / e];
                let light = ((1.0 + n[0] * 0.8 + n[1] * 0.5) / (1.0 + n[0] * n[0] + n[1] * n[1]).sqrt()).clamp(0.3, 1.4);
                let g = l.fresh((p[0] * 2.0 / 4.0).round() as i64 * 4, (p[1] * 2.0 / 4.0).round() as i64 * 4);
                let mut c = l.world.kinds[g.kind].colour;
                // A road's edge is asked at the point itself, as a voxel's material would be.
                let q = [(p[0] * 2.0).floor() as i64, (p[1] * 2.0).floor() as i64];
                if let Some((r, _)) = l.fresh(q[0], q[1]).on { c = l.world.roads[r].colour; }
                let fog = ((s / far - 0.6) / 0.4).clamp(0.0, 1.0);
                out[row as usize * wide + i] = [0, 1, 2].map(|k| (f64::from(c[k]) * light * (1.0 - fog) + [176.0, 196.0, 214.0][k] * fog).min(255.0) as u8);
                row -= 1;
            }
            s += (s * 0.004).max(0.03);
        }
        for r in 0..=row.max(-1) { if r >= 0 { out[r as usize * wide + i] = [176, 196, 214]; } }
    }
    save(path, wide, &out);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<i64>().unwrap();
    match a[1].as_str() {
        "checks" => checks(second::world(n(2) as u64, &a[4]), n(3)),
        "checks2" => second::checks(second::world(n(2) as u64, &a[4]), n(3)),
        "far" => second::far(n(2) as u64, &a[3]),
        "find" => second::find(n(2) as u64),
        "sizes" => second::sizes(n(2) as u64),
        "section" => second::section(second::world(n(2) as u64, &a[3]), [n(4), n(5)], n(6)),
        "option" => second::option(second::world(n(2) as u64, &a[3]), n(4)),
        // map2 <seed> <options> <x> <z> <metres a pixel> <pixels> <scatter> <steep> <path>
        "map2" => second::map(second::world(n(2) as u64, &a[3]), [n(4), n(5)], a[6].parse().unwrap(), n(7) as usize, n(8), n(9) != 0, &a[10]),
        // span <options> <seeds>...
        "span" => third::span(&a[2], &a[3..]),
        "why" => third::why(second::world(n(2) as u64, &a[3]), 2),
        "bores" => third::checks(second::world(n(2) as u64, &a[3]), n(4)),
        "lone" => third::lone_checks(second::world(n(2) as u64, &a[3])),
        "tunnels" => third::list(second::world(n(2) as u64, &a[3]), n(4)),
        // eye3 <seed> <options> <x> <z> <height over the ground> <turn> <tilt> <far> <path>
        "eye3" => third::eye(second::world(n(2) as u64, &a[3]), [a[4].parse().unwrap(), a[5].parse().unwrap()], a[6].parse().unwrap(), a[7].parse().unwrap(), a[8].parse().unwrap(), a[9].parse().unwrap(), &a[10]),
        // along <seed> <options> <which of `tunnels`> <path>
        "along" => third::along(second::world(n(2) as u64, &a[3]), n(4) as usize, &a[5]),
        "queue" => queue::checks(),
        "calibrate" => calibrate(),
        "off" => off_road(n(2) as u64),
        "map" => map(n(2) as u64, [n(3), n(4)], n(5), n(6) as usize, &a[7]),
        "eye" => eye(n(2) as u64, [n(3) as f64, n(4) as f64], n(5) as f64, n(6) as f64, &a[7]),
        "many" => {
            // The most of everything over many squares, each seed's cache kept.
            let (mut roads, mut long, mut deg, mut squares, mut links) = (0, 0, 0, 0u64, 0u64);
            for seed in 100..100 + n(2) {
                let (w, mut c) = (deadvox(seed as u64), Cache::default());
                let h = n(3);
                for z in -h..h { for x in -h..h {
                    // Off the start, where the country is pulled gentle.
                    let s = [x + 40 * seed, z];
                    let l = w.links(&mut c, s);
                    deg = deg.max(l.len());
                    let p = w.place(&mut c, s);
                    for q in l { let q = w.place(&mut c, q); long = long.max((((q.at[0]-p.at[0]) as f64).hypot((q.at[1]-p.at[1]) as f64) / 2.0) as i64); links += 1; }
                    roads = roads.max(w.roads_near(&mut c, s).len());
                    squares += 1;
                } }
            }
            println!("over {squares} squares and {} links: most roads shaping a square {roads}, most links of a place {deg}, longest {long} m", links / 2);
        }
        "walls" => {
            // Where the land without push or bumps leans most over 8 m, near the start and far from it.
            for seed in 5..5 + n(2) as u64 {
                let w = deadvox(seed);
                let mut bins = vec![(0u64, 0u64, 0.0f64, [0i64; 2]); 5];
                for z in -500..500i64 { for x in -500..500i64 {
                    let (x, z) = (x * 24, z * 24);
                    let g = [w.land(x + 8, z) - w.land(x - 8, z), w.land(x, z + 8) - w.land(x, z - 8)];
                    let lean = (g[0] as f64).hypot(g[1] as f64) / 4096.0;
                    let far = (x as f64).hypot(z as f64) / 2.0;
                    let b = &mut bins[((far / 512.0) as usize).min(4)];
                    b.0 += 1;
                    b.1 += u64::from(lean > 1.0);
                    if lean > b.2 { b.2 = lean; b.3 = [x / 2, z / 2]; }
                } }
                print!("seed {seed}:");
                for (i, b) in bins.iter().enumerate() { print!(" [{} m on: over 45 deg {:.2} %, most {:.2} at {:?}]", i * 512, 100.0 * b.1 as f64 / b.0 as f64, b.2, b.3); }
                println!();
            }
        }
        "terraces" => {
            // How far a node of the bare land lies off the line between its neighbours, in the gentlest kind: the
            // ground bends at most some hundredths of a voxel a node there, so more is a step of the arithmetic.
            for seed in 5..9u64 {
                let w = deadvox(seed);
                let mut off = [vec![], vec![]];
                for i in 0..200000i64 {
                    let h = mix(seed, 31, i, 0);
                    let (x, z) = ((h % 5000) as i64 * 4 - 10000, ((h >> 32) % 5000) as i64 * 4 - 10000);
                    if w.country(x, z).nearest != 0 { continue; }
                    let far = (x as f64).hypot(z as f64) / 2.0;
                    let d = (w.land(x + 4, z) - 2 * w.land(x, z) + w.land(x - 4, z)).abs() as f64 / 512.0;
                    off[usize::from(far > 3072.0)].push(d);
                }
                println!("seed {seed}: voxels off the line, p50 p99 most: near the start {:.3} {:.3} {:.3}, far {:.3} {:.3} {:.3}",
                    quantile(&mut off[0].clone(), 0.5), quantile(&mut off[0].clone(), 0.99), quantile(&mut off[0], 1.0),
                    quantile(&mut off[1].clone(), 0.5), quantile(&mut off[1].clone(), 0.99), quantile(&mut off[1], 1.0));
            }
        }
        "hash" => {
            // For comparing builds: one number over many nodes of the ground.
            let mut l = Land::new(n(2) as u64);
            let mut h = 0u64;
            for i in 0..200000i64 {
                let r = mix(3, 9, i, 0);
                let g = l.fresh((r % 6000) as i64 * 4 - 12000, ((r >> 32) % 6000) as i64 * 4 - 12000);
                h = h.rotate_left(5) ^ (g.height as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            }
            println!("{h:016x}");
        }
        other => panic!("{other}?"),
    }
}
