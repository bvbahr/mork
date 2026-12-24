//! U-B3DYJFH5EUPAZBQV throwaway sketch: a world's layout from its seed, in whole numbers only.
//! Lengths along the ground are in voxels (half a metre) or, where `Q` says so, in 256ths of one; heights are in
//! 256ths of a voxel. Every shift right of a signed number rounds down, the same everywhere.

use std::cell::Cell;
use std::collections::HashMap;

pub const Q: i64 = 256;
/// A place's square, in voxels: 1024 m.
pub const SQUARE: i64 = 2048;
/// A place keeps this far from its square's edge.
pub const MARGIN: i64 = 320;
/// The squares round one that can hold what decides its roads: DESIGN.md, "The bound".
pub const REACH: i64 = 3;
/// Squares along a region's side; one town each.
pub const REGION: i64 = 4;
pub const NODE: i64 = 4;
pub const STAGE: i64 = 64;
/// Room for the longest link: 77 stages with squares of 1024 m, 153 with 2048 (feature `wide`).
pub const STAGES: usize = if cfg!(feature = "wide") { 160 } else { 80 };
/// How often a road is held against the land, in a stage.
pub const TESTS: i64 = 8;
pub const SIDE_STEP: i64 = 16;
pub const SIDES: i64 = 16;
pub const LANES: usize = 33;
pub const MOVES: usize = 5;

thread_local! {
    pub static NOISES: Cell<u64> = const { Cell::new(0) };
    pub static ROUTES: Cell<u64> = const { Cell::new(0) };
    pub static STEPS: Cell<u64> = const { Cell::new(0) };
    pub static LENS: Cell<u64> = const { Cell::new(0) };
    /// Why the last road asked for could not go through.
    pub static WHY: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}
fn count(c: &'static std::thread::LocalKey<Cell<u64>>, n: u64) {
    if cfg!(feature = "counted") {
        c.with(|v| v.set(v.get() + n));
    }
}

pub fn mix(seed: u64, salt: u64, x: i64, z: i64) -> u64 {
    let mut h = seed ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for v in [x as i32, 0, z as i32] {
        h = (h ^ u64::from(v as u32)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 31;
    }
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 29)
}

/// Value noise, 0..=255 in 256ths, so 0..=65280.
pub fn noise(seed: u64, salt: u64, x: i64, z: i64, shift: u32) -> i64 {
    count(&NOISES, 1);
    let size = 1i64 << shift;
    let (cx, cz) = (x >> shift, z >> shift);
    let ease = |t: i64| {
        // t in 0..size to 0..=65536, smoothstep.
        let t = (t << 16) >> shift;
        (t * t * (3 * 65536 - 2 * t)) >> 32
    };
    let (fx, fz) = (ease(x & (size - 1)), ease(z & (size - 1)));
    let l = |dx, dz| (mix(seed, salt, cx + dx, cz + dz) & 0xff) as i64;
    let a = l(0, 0) * (65536 - fx) + l(1, 0) * fx;
    let b = l(0, 1) * (65536 - fx) + l(1, 1) * fx;
    (a * (65536 - fz) + b * fz) >> 24
}

pub fn isqrt(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = 1i64 << ((64 - v.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + v / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// What content says of one kind of country.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub name: &'static str,
    /// Where it lies in the two slow fields, 0..=255 each.
    pub home: [i64; 2],
    /// Its middle height and how far each octave lifts and lowers it, in voxels; cells of 512, 128, 32 and 4 m.
    pub base: i64,
    pub octaves: [i64; 4],
    /// How far the noise at the nodes moves the ground, in 256ths of a voxel.
    pub push: i64,
    /// The chance in 256 that a square's place holds something, and that this is a village and not a farm.
    pub settled: u64,
    pub village: u64,
    pub colour: [u8; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct RoadKind {
    pub name: &'static str,
    /// Half of its tread, in 256ths of a voxel.
    pub half: i64,
    /// The most it rises over a stage, in 256ths of a voxel.
    pub rise: i64,
    /// The most it is cut into the land or raised above it, in 256ths of a voxel.
    pub cut: i64,
    pub speed: f64,
    pub colour: [u8; 3],
}

#[derive(Clone)]
pub struct World {
    pub seed: u64,
    pub kinds: Vec<Kind>,
    pub roads: Vec<RoadKind>,
    /// Kinds this much farther than the nearest, in 256ths of the slow fields' steps, still have a share.
    pub blend: i64,
    /// A place's square and its margin in voxels, and a region's side in squares.
    pub square: i64,
    pub margin: i64,
    pub region: i64,
    /// Whether asphalt runs from each village to its region's town too, and whether a road that is too steep for its
    /// kind becomes a lesser one.
    pub villages: bool,
    pub lesser: bool,
    /// Whether a main road goes round links that cannot be asphalt.
    pub detour: bool,
    /// No two places with something in them lie nearer than this, in voxels; 0 is the old rule. With it a region's
    /// town keeps off the region's first row and column, or two towns could.
    pub apart: i64,
    /// How much farther that is where a slow field of its own is highest, in voxels. Both together stay under a square
    /// and two margins, so only the squares beside one ask.
    pub spread: i64,
    /// How much of that field is at its ends: 4 is as the noise is.
    pub stretch: i64,
    /// The odds that a place holds something, in 256ths of its kind's.
    pub settle: i64,
    /// How much more those odds are where places may lie closest, and less where they lie farthest, in 256ths.
    pub tilt: i64,
    /// Which rule keeps tunnels off other roads: 0 none, 1 off their corridors and banks.
    pub alone: u8,
    /// The longest tunnel of each kind of road, in voxels; 0 is none.
    pub tunnel: [i64; 3],
    /// What a road with a tunnel may, as bits: 1, be bored near a crossroads with nothing in it, which has no
    /// underground of its own; 2, count its cut from the ground its places leave, not from the land they moved already;
    /// 4, lie lower than it must, so that it is under enough; 8, be cut half as deep again before a mouth.
    pub through: u8,
    /// How much more than its cut a road may be raised, in 256ths of a voxel: only to count what bridges would do.
    pub raise: i64,
}

/// The bore: its walls from the road's middle beyond half the tread, and its crown over the road; in 256ths of a voxel.
pub const BORE_SIDE: i64 = 7 * Q;
pub const BORE_CROWN: i64 = 12 * Q;
/// The land over the road at a mouth: the crown, 4 m to hold and 2 m for bumps and push.
pub const MOUTH: i64 = BORE_CROWN + 12 * Q;
/// The rock over and beside a bore from `MIDDLE` behind its mouths on, along the road.
pub const COVER: i64 = 8 * Q;
pub const MIDDLE: i64 = 8 * Q;
/// The shortest tunnel: what lies behind both mouths, and two cells of the lattice between, so that a row of nodes
/// has its rock whole whichever way the road runs.
pub const LEAST: i64 = 2 * MIDDLE + 8 * Q;
/// What a tunnel has for itself from its road's middle, for the widest road: half the tread, the room beside it, the
/// cover, and two cells that the lattice carries a neighbour's shape over.
pub const FOOT: i64 = 7 * Q + BORE_SIDE + COVER + 8 * Q;
/// How far off its corridor another road's banks may reach.
pub const BANKS: i64 = 128 * Q;
/// How far before a mouth, along the road, a cut may be half as deep again.
pub const BEFORE: i64 = 128 * Q;
/// The way from a sample to the middle of the way to the next, and the voxel it is rounded to.
const BETWEEN: i64 = 6 * Q;
pub const BORES: usize = 4;

/// What a road's tunnels have to keep off, known from the places alone: no road's way or height is in it.
#[derive(Default)]
pub struct Around {
    pub links: Vec<Link>,
    pub places: Vec<Place>,
}
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub at: [i64; 2],
    pub d: [i64; 2],
    pub len: i64,
    pub n: i64,
}
impl Link {
    pub fn of(a: &Place, b: &Place) -> Self {
        let d = sub(b.at, a.at);
        let len = isqrt(sq(d) * Q * Q);
        Self { at: a.at, d, len, n: ((len / Q + STAGE / 2) / STAGE).max(4) }
    }
    /// At least how far a point lies off everything the link's road may have for its middle, in 256ths of a voxel;
    /// 0 or less inside.
    pub fn off(&self, p: [i64; 2]) -> i64 {
        let o = sub(p, self.at);
        let along = ((o[0] * self.d[0] + o[1] * self.d[1]) * Q * Q).div_euclid(self.len);
        let across = (((o[1] * self.d[0] - o[0] * self.d[1]) * Q * Q).div_euclid(self.len)).abs();
        let long = self.len / self.n;
        // The corridor opens by two side steps a stage from both ends.
        let open = 2 * SIDE_STEP * Q;
        let slant = |s: i64| (across * long - s * open) / isqrt(long * long + open * open);
        (across - SIDES * SIDE_STEP * Q).max(-along).max(along - self.len).max(slant(along)).max(slant(self.len - along))
    }
}
/// What the search for one road's tunnels has found out and need not ask again, whatever the kind.
#[derive(Default)]
struct Known {
    /// The land over the walls of the widest bore, and whether a bore is alone there, at each test.
    walls: Vec<Option<i64>>,
    alone: Vec<Option<bool>>,
    around: Option<Around>,
    nodes: HashMap<[i64; 2], (Mixed, i64, i64)>,
    way: Vec<i64>,
}
/// How far from its middle a place's ground for later reaches, in 256ths of a voxel; a crossroads has none.
pub fn reserve(p: &Place) -> i64 {
    if p.size == EMPTY { 0 } else { (PADS[p.size as usize] + 128).min(MARGIN) * Q }
}

pub const EMPTY: u8 = 0;
pub const FARM: u8 = 1;
pub const VILLAGE: u8 = 2;
pub const TOWN: u8 = 3;
/// How far a place's level ground reaches, in voxels.
pub const PADS: [i64; 4] = [16, 48, 112, 256];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub square: [i64; 2],
    pub at: [i64; 2],
    pub height: i64,
    pub settled: i64,
    pub size: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Road {
    pub a: Place,
    pub b: Place,
    /// In voxels, and its length in 256ths.
    pub d: [i64; 2],
    pub len: i64,
    pub n: usize,
    /// The way's side offsets, in side steps, and its heights at the stages.
    pub side: [i8; STAGES],
    pub height: [i32; STAGES],
    /// Which kind of road, or none where no kind holds its limits.
    pub kind: Option<usize>,
    pub main: bool,
    pub worst_cut: i64,
    /// Where it runs in tunnels, from and to, in stages of 4096.
    pub bores: [[i32; 2]; BORES],
    pub bored: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Mixed {
    pub base: i64,
    pub octaves: [i64; 4],
    pub push: i64,
    pub nearest: usize,
    /// How settled the country is, in 256ths of 0..=255.
    pub settled: i64,
}

#[derive(Default)]
pub struct Cache {
    pub places: HashMap<[i64; 2], Place>,
    pub links: HashMap<[i64; 2], Vec<[i64; 2]>>,
    pub routes: HashMap<([i64; 2], [i64; 2]), Vec<([i64; 2], [i64; 2])>>,
    pub roads: HashMap<([i64; 2], [i64; 2]), Road>,
    pub tried: HashMap<([i64; 2], [i64; 2]), Option<usize>>,
}

fn sub(a: [i64; 2], b: [i64; 2]) -> [i64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn sq(a: [i64; 2]) -> i64 {
    a[0] * a[0] + a[1] * a[1]
}

impl World {
    /// The two slow fields at a place, in 256ths of 0..=255, and near the world's start those of its gentlest kind.
    pub fn climate(&self, x: i64, z: i64) -> [i64; 2] {
        let f = |salt| (2 * noise(self.seed, salt, x, z, 12) + noise(self.seed, salt + 1, x, z, 11)) / 3;
        let mut c = [f(100), f(102)];
        // Whole up to 512 m from the start, gone from 3072 m. Beyond the box round that nothing is squared: the
        // world's farthest voxel is 2^30 out, and its square in 256ths does not fit.
        let t = if x.abs().max(z.abs()) >= 6144 {
            65536
        } else {
            ((isqrt((x * x + z * z) * Q * Q) - 1024 * Q) * 65536 / (5120 * Q)).clamp(0, 65536)
        };
        if t < 65536 {
            let home = self.kinds[0].home;
            for i in 0..2 {
                c[i] = (home[i] * Q * (65536 - t) + c[i] * t) >> 16;
            }
        }
        c
    }

    /// The numbers of the country at a place: its kinds' shares of each.
    pub fn country(&self, x: i64, z: i64) -> Mixed {
        let c = self.climate(x, z);
        let mut away = [0i64; 16];
        let mut nearest = 0;
        for (i, k) in self.kinds.iter().enumerate() {
            away[i] = isqrt(sq([c[0] - k.home[0] * Q, c[1] - k.home[1] * Q]));
            if away[i] < away[nearest] {
                nearest = i;
            }
        }
        let mut m = Mixed { base: 0, octaves: [0; 4], push: 0, nearest, settled: 0 };
        let mut sum = 0;
        for (i, k) in self.kinds.iter().enumerate() {
            let w = (self.blend - (away[i] - away[nearest])).max(0);
            sum += w;
            m.base += w * k.base * Q;
            for o in 0..4 {
                m.octaves[o] += w * k.octaves[o] * Q;
            }
            m.push += w * k.push;
            m.settled += w * k.settled as i64 * Q;
        }
        m.base = m.base.div_euclid(sum);
        m.octaves = m.octaves.map(|v| v / sum);
        m.push /= sum;
        m.settled /= sum;
        m
    }

    /// The land's height without its small bumps and the push.
    pub fn land(&self, x: i64, z: i64) -> i64 {
        self.land_of(&self.country(x, z), x, z)
    }
    fn land_of(&self, m: &Mixed, x: i64, z: i64) -> i64 {
        let part = |i: usize, shift| (m.octaves[i] * (noise(self.seed, 110 + i as u64, x, z, shift) - 32640)) >> 15;
        m.base + part(0, 10) + part(1, 8) + part(2, 6)
    }
    fn small(&self, m: &Mixed, x: i64, z: i64) -> i64 {
        let bumps = (m.octaves[3] * (noise(self.seed, 113, x, z, 3) - 32640)) >> 15;
        let push = (m.push * ((mix(self.seed, 77, x / NODE, z / NODE) & 1023) as i64 * 2 - 1023)) / 1023;
        bumps + push
    }

    /// The gentlest of four drawn spots of a square, and what stands there.
    pub fn place(&self, cache: &mut Cache, s: [i64; 2]) -> Place {
        if let Some(p) = cache.places.get(&s) {
            return *p;
        }
        let room = (self.square - 2 * self.margin) as u64;
        let mut best: Option<(i64, [i64; 2], Mixed)> = None;
        for k in 0..4 {
            let h = mix(self.seed, 120 + k, s[0], s[1]);
            let at = [
                s[0] * self.square + self.margin + (h % room) as i64,
                s[1] * self.square + self.margin + ((h >> 32) % room) as i64,
            ];
            let c = self.country(at[0], at[1]);
            // Country few settle in counts against a spot, and so does a lean across 32 m.
            let h = |dx, dz| self.land(at[0] + dx, at[1] + dz);
            let lean = (h(32, 0) - h(-32, 0)).abs() + (h(0, 32) - h(0, -32)).abs();
            let score = 4 * lean - c.settled;
            if best.as_ref().is_none_or(|b| score < b.0) {
                best = Some((score, at, c));
            }
        }
        let (_, at, c) = best.unwrap();
        let k = &self.kinds[c.nearest];
        let h = mix(self.seed, 130, s[0], s[1]);
        let tilt = if self.tilt == 0 { 0 } else { self.tilt * (32640 - self.far(at)) / 32640 };
        let odds = k.settled as i64 * (self.settle + tilt) / 256;
        let size = if (h & 0xff) as i64 >= odds {
            EMPTY
        } else if (h >> 8) & 0xff < k.village {
            VILLAGE
        } else {
            FARM
        };
        let p = Place { square: s, at, height: self.land(at[0], at[1]), settled: c.settled, size };
        cache.places.insert(s, p);
        p
    }

    /// The region's town: the place in its most settled country.
    pub fn town(&self, cache: &mut Cache, r: [i64; 2]) -> [i64; 2] {
        let mut best = None;
        let first = i64::from(self.apart > 0);
        for z in first..self.region {
            for x in first..self.region {
                let p = self.place(cache, [r[0] * self.region + x, r[1] * self.region + z]);
                let key = (-p.settled, p.size == EMPTY, p.square);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
        }
        best.unwrap().2
    }

    /// How far off a place its next one is at the least, in voxels: a district's own, in cells of 4 km.
    fn room(&self, at: [i64; 2]) -> i64 {
        self.apart + self.spread * self.far(at) / 65280
    }
    fn far(&self, at: [i64; 2]) -> i64 {
        // Such a noise is seldom at its ends, so its middle part is stretched over the whole.
        ((noise(self.seed, 104, at[0], at[1], 13) - 32640) * self.stretch / 4 + 32640).clamp(0, 65280)
    }

    /// The links and places near enough to a link to say where it may not have a tunnel.
    pub fn around(&self, cache: &mut Cache, a: &Place, b: &Place) -> Around {
        let mut out = Around::default();
        // Its own corridor, and what a tunnel keeps off another's.
        let wide = SIDES * SIDE_STEP + (BANKS + FOOT + BETWEEN) / Q;
        let low = [0, 1].map(|i| (a.at[i].min(b.at[i]) - wide).div_euclid(self.square));
        let high = [0, 1].map(|i| (a.at[i].max(b.at[i]) + wide).div_euclid(self.square));
        for z in low[1] - REACH..=high[1] + REACH {
            for x in low[0] - REACH..=high[0] + REACH {
                let p = self.place(cache, [x, z]);
                for q in self.links(cache, [x, z]) {
                    let own = (a.square, b.square) == ([x, z], q);
                    if q < [x, z] || own {
                        continue;
                    }
                    let q = self.place(cache, q);
                    let near = (0..2).all(|i| {
                        let other = SIDES * SIDE_STEP + wide;
                        p.at[i].min(q.at[i]) - other <= a.at[i].max(b.at[i]) && p.at[i].max(q.at[i]) + other >= a.at[i].min(b.at[i])
                    });
                    if near {
                        out.links.push(Link::of(&p, &q));
                    }
                }
            }
        }
        for z in low[1] - 1..=high[1] + 1 {
            for x in low[0] - 1..=high[0] + 1 {
                out.places.push(self.named(cache, [x, z]));
            }
        }
        out
    }

    /// The place with its region's town known.
    pub fn named(&self, cache: &mut Cache, s: [i64; 2]) -> Place {
        let mut p = self.place(cache, s);
        if self.town(cache, s.map(|c| c.div_euclid(self.region))) == s {
            p.size = TOWN;
        }
        if self.apart == 0 || p.size == EMPTY || p.size == TOWN {
            return p;
        }
        // Of two that are too near each other the lesser is a crossroads, whatever becomes of the other. So no pair
        // is left, and nobody looks past the squares beside this one.
        let rank = |p: &Place| (p.size, mix(self.seed, 131, p.square[0], p.square[1]), p.square);
        for i in 0..9 {
            let o = [s[0] + i % 3 - 1, s[1] + i / 3 - 1];
            let mut q = self.place(cache, o);
            if o == s || sq(sub(q.at, p.at)) >= self.room(p.at).max(self.room(q.at)).pow(2) {
                continue;
            }
            if self.town(cache, o.map(|c| c.div_euclid(self.region))) == o {
                q.size = TOWN;
            }
            if q.size != EMPTY && rank(&q) > rank(&p) {
                p.size = EMPTY;
                break;
            }
        }
        p
    }

    /// The squares whose places are joined to this one's: none lies nearer to both ends than they to each other.
    pub fn links(&self, cache: &mut Cache, s: [i64; 2]) -> Vec<[i64; 2]> {
        if let Some(l) = cache.links.get(&s) {
            return l.clone();
        }
        let p = self.place(cache, s);
        let mut near = Vec::with_capacity(48);
        for dz in -REACH..=REACH {
            for dx in -REACH..=REACH {
                if (dx, dz) != (0, 0) {
                    let q = self.place(cache, [s[0] + dx, s[1] + dz]);
                    near.push((sq(sub(q.at, p.at)), q));
                }
            }
        }
        near.sort_by_key(|(d, q)| (*d, q.square));
        let mut out = Vec::new();
        for (i, (d, q)) in near.iter().enumerate() {
            let taken = near[..i].iter().any(|(e, r)| {
                count(&LENS, 1);
                e < d && sq(sub(r.at, q.at)) < *d
            });
            if !taken {
                out.push(q.square);
            }
        }
        cache.links.insert(s, out.clone());
        out
    }

    /// The links the main road between the towns of a region and of its neighbour to the east or south runs over:
    /// the cheapest way inside the two regions and one square round them.
    pub fn main_way(&self, cache: &mut Cache, r: [i64; 2], to: [i64; 2]) -> Vec<([i64; 2], [i64; 2])> {
        let (from, goal) = (self.town(cache, r), self.town(cache, to));
        let low = [r[0] * self.region - 1, r[1] * self.region - 1];
        let high = [(to[0] + 1) * self.region, (to[1] + 1) * self.region];
        self.way(cache, from, goal, low, high)
    }

    /// The cheapest way over the links between two places inside a window of squares; empty where the window has none.
    fn way(&self, cache: &mut Cache, from: [i64; 2], goal: [i64; 2], low: [i64; 2], high: [i64; 2]) -> Vec<([i64; 2], [i64; 2])> {
        if let Some(w) = cache.routes.get(&(from, goal)) {
            return w.clone();
        }
        let wide = high[0] - low[0] + 1;
        let slot = |s: [i64; 2]| ((s[1] - low[1]) * wide + s[0] - low[0]) as usize;
        let size = (wide * (high[1] - low[1] + 1)) as usize;
        let mut cost = vec![i64::MAX; size];
        let mut back = vec![usize::MAX; size];
        let mut done = vec![false; size];
        cost[slot(from)] = 0;
        let square = |i: usize| [low[0] + i as i64 % wide, low[1] + i as i64 / wide];
        loop {
            let Some(i) = (0..size).filter(|&i| !done[i] && cost[i] < i64::MAX).min_by_key(|&i| (cost[i], i)) else {
                break;
            };
            done[i] = true;
            if square(i) == goal {
                break;
            }
            let p = self.place(cache, square(i));
            for q in self.links(cache, square(i)) {
                if q[0] < low[0] || q[1] < low[1] || q[0] > high[0] || q[1] > high[1] {
                    continue;
                }
                let q = self.place(cache, q);
                let wild = (510 * Q - p.settled - q.settled) / 128;
                let rise = (p.height - q.height).abs() / Q;
                let mut step = isqrt(sq(sub(p.at, q.at))) * (256 + wild) / 256 + 8 * rise;
                if self.detour {
                    // Looked for as a main road, before it is known to be one.
                    let (a, b) = if p.square < q.square { (p, q) } else { (q, p) };
                    let kind = match cache.tried.get(&(a.square, b.square)) {
                        Some(k) => *k,
                        None => {
                            let k = self.route(a, b, true, 0, 0, &mut Around::default).kind;
                            cache.tried.insert((a.square, b.square), k);
                            k
                        }
                    };
                    step *= [1, 3, 5, 40][kind.unwrap_or(3)];
                }
                let j = slot(q.square);
                if !done[j] && cost[i] + step < cost[j] {
                    cost[j] = cost[i] + step;
                    back[j] = i;
                }
            }
        }
        let mut way = Vec::new();
        let mut i = slot(goal);
        while back[i] != usize::MAX {
            let (a, b) = (square(back[i]), square(i));
            way.push((a.min(b), a.max(b)));
            i = back[i];
        }
        cache.routes.insert((from, goal), way.clone());
        way
    }

    /// Whether a main road runs over the link.
    pub fn is_main(&self, cache: &mut Cache, a: [i64; 2], b: [i64; 2]) -> bool {
        let link = (a.min(b), a.max(b));
        let r = a.map(|c| c.div_euclid(self.region));
        for dz in if self.villages { -1..=1 } else { 0..=-1 } {
            for dx in -1..=1 {
                let at = [r[0] + dx, r[1] + dz];
                let (low, high) = (at.map(|c| c * self.region - 1), at.map(|c| (c + 1) * self.region));
                if [a, b].iter().any(|s| (0..2).any(|i| s[i] < low[i] || s[i] > high[i])) {
                    continue;
                }
                let town = self.town(cache, at);
                for i in 0..self.region * self.region {
                    let s = [at[0] * self.region + i % self.region, at[1] * self.region + i / self.region];
                    if s != town && self.place(cache, s).size == VILLAGE && self.way(cache, s, town, low, high).contains(&link) {
                        return true;
                    }
                }
            }
        }
        for dz in -2..=1 {
            for dx in -2..=1 {
                for d in [[1, 0], [0, 1]] {
                    let from = [r[0] + dx, r[1] + dz];
                    let to = [from[0] + d[0], from[1] + d[1]];
                    // Only a way whose window holds both ends can run over the link.
                    let held = |s: [i64; 2]| {
                        (0..2).all(|i| s[i] >= from[i] * self.region - 1 && s[i] <= (to[i] + 1) * self.region)
                    };
                    if held(a) && held(b) && self.main_way(cache, from, to).contains(&link) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// How a road leaves its place, in side steps over its first stage: the two main roads that run most nearly
    /// straight through a place share the bend between them.
    fn leans(&self, cache: &mut Cache, at: [i64; 2], toward: [i64; 2]) -> i64 {
        let p = self.place(cache, at).at;
        let mut mains = Vec::new();
        for q in self.links(cache, at) {
            if self.is_main(cache, at, q) {
                mains.push((q, sub(self.place(cache, q).at, p)));
            }
        }
        let mut best: Option<(i64, usize, usize)> = None;
        for i in 0..mains.len() {
            for j in 0..i {
                let (u, v) = (mains[i].1, mains[j].1);
                let along = (u[0] * v[0] + u[1] * v[1]) * 4096 / (isqrt(sq(u)) * isqrt(sq(v)));
                if best.is_none_or(|b| along < b.0) {
                    best = Some((along, i, j));
                }
            }
        }
        let Some((_, i, j)) = best else { return 0 };
        let (u, v) = match toward {
            t if t == mains[i].0 => (mains[i].1, mains[j].1),
            t if t == mains[j].0 => (mains[j].1, mains[i].1),
            _ => return 0,
        };
        // Onward from the other road, turned by half of the bend: the half's tangent is cross / (1 + dot).
        let w = [-v[0], -v[1]];
        let cross = u[0] * w[1] - u[1] * w[0];
        let whole = isqrt(sq(u)) * isqrt(sq(w)) + u[0] * w[0] + u[1] * w[1];
        // Four side steps a stage are a tangent of one.
        ((8 * cross + whole).div_euclid(2 * whole.max(1))).clamp(-2, 2)
    }

    pub fn road(&self, cache: &mut Cache, one: [i64; 2], two: [i64; 2]) -> Road {
        let (one, two) = (one.min(two), one.max(two));
        if let Some(r) = cache.roads.get(&(one, two)) {
            return r.clone();
        }
        let main = self.is_main(cache, one, two);
        let (a, b) = (self.named(cache, one), self.named(cache, two));
        let first = if main { self.leans(cache, one, two) } else { 0 };
        // At the far end the road is met from the other side, which turns the sign once and the way once more.
        let last = if main { self.leans(cache, two, one) } else { 0 };
        let r = self.route(a, b, main, first, last, &mut || self.around(cache, &a, &b));
        cache.roads.insert((one, two), r.clone());
        r
    }

    fn route(&self, a: Place, b: Place, main: bool, first: i64, last: i64, around: &mut dyn FnMut() -> Around) -> Road {
        count(&ROUTES, 1);
        WHY.with(|w| w.borrow_mut().clear());
        let d = sub(b.at, a.at);
        let len = isqrt(sq(d) * Q * Q);
        let n = ((len / Q + STAGE / 2) / STAGE).max(4) as usize;
        let spot = |i: i64, k: i64| {
            let (n, off) = (n as i64, k * SIDE_STEP * Q);
            [a.at[0] + (d[0] * i).div_euclid(n) - (d[1] * off).div_euclid(len), a.at[1] + (d[1] * i).div_euclid(n) + (d[0] * off).div_euclid(len)]
        };
        let most = |i: i64| (2 * i.min(n as i64 - i)).min(SIDES);
        let mut land = [[0i64; LANES]; STAGES];
        for i in 0..=n as i64 {
            for k in -most(i)..=most(i) {
                let s = spot(i, k);
                land[i as usize][(k + SIDES) as usize] = self.land(s[0], s[1]);
            }
        }
        // The cheapest way by stages; what it has come by is its lane and its last move, so its bend is known.
        const FAR: i64 = i64::MAX / 4;
        let mut cost = [[FAR; MOVES]; LANES];
        let mut from = vec![[[0i8; MOVES]; LANES]; n + 1];
        cost[SIDES as usize][(first + 2) as usize] = 0;
        for i in 0..n as i64 {
            let mut next = [[FAR; MOVES]; LANES];
            for k in -most(i)..=most(i) {
                for m in -2..=2i64 {
                    let c = cost[(k + SIDES) as usize][(m + 2) as usize];
                    if c == FAR {
                        continue;
                    }
                    for turn in -1..=1 {
                        let to = m + turn;
                        // The first move is the lean itself.
                        if to.abs() > 2 || (i == 0 && turn != 0) || (k + to).abs() > most(i + 1) {
                            continue;
                        }
                        count(&STEPS, 1);
                        let rise = land[(i + 1) as usize][(k + to + SIDES) as usize] - land[i as usize][(k + SIDES) as usize];
                        // Steepness counts by its square: a tenth of a stage is dear, a hundredth is nothing.
                        let step = c + 64 + 6 * to * to + 24 * turn * turn + rise * rise / (Q * 160);
                        let slot = &mut next[(k + to + SIDES) as usize][(to + 2) as usize];
                        if step < *slot {
                            *slot = step;
                            from[(i + 1) as usize][(k + to + SIDES) as usize][(to + 2) as usize] = m as i8;
                        }
                    }
                }
            }
            cost = next;
        }
        let mut side = [0i8; STAGES];
        // The lean at the far end, seen along the road: it leaves the other way, so a lean of +1 there is a last
        // move of +1 here (back along the road the sides are turned over, and so is the way).
        let want = last;
        let mut m = (-2..=2i64)
            .min_by_key(|&m| cost[SIDES as usize][(m + 2) as usize].saturating_add(400 * (m - want).pow(2)))
            .unwrap();
        let mut k = 0i64;
        for i in (1..=n).rev() {
            side[i] = k as i8;
            let before = i64::from(from[i][(k + SIDES) as usize][(m + 2) as usize]);
            k -= m;
            m = before;
        }
        let mut road = Road { a, b, d, len, n, side, height: [0; STAGES], kind: None, main, worst_cut: 0, bores: [[0; 2]; BORES], bored: 0 };
        // From the finest kind asked for down to the first that holds its limits.
        let wanted = if main { 0 } else { usize::from(a.size.max(b.size) < VILLAGE) + 1 };
        let last = if self.lesser { self.roads.len() } else { wanted + 1 };
        // The land under the road's own line and both edges of the widest tread, off its two places' level ground.
        let mut under = Vec::with_capacity(n * TESTS as usize + 1);
        let whole = (n as i64) << 12;
        let half = self.roads[0].half;
        let free = |on: i64| on >= PADS[a.size as usize] * Q && len - on >= PADS[b.size as usize] * Q;
        let beside = |on: i64, off: i64| {
            let x = a.at[0] + (d[0] * on - d[1] * off).div_euclid(len);
            let z = a.at[1] + (d[1] * on + d[0] * off).div_euclid(len);
            self.land(x, z)
        };
        for j in 0..=n as i64 * TESTS {
            let t = j * 4096 / TESTS;
            let on = t * len / whole;
            if !free(on) {
                continue;
            }
            let (off, _) = road.offset(t);
            let high = [-half, 0, half].map(|w| beside(on, off + w));
            under.push((t, high[0].min(high[1]).min(high[2]), high[0].max(high[1]).max(high[2])));
        }
        // The land over the walls of the widest bore, asked for once whatever the kind.
        let mut known = Known { walls: vec![None; under.len()], alone: vec![None; under.len()], ..Known::default() };
        for kind in wanted..last {
            let r = &self.roads[kind];
            road.bored = 0;
            road.bores = [[0; 2]; BORES];
            if profile(&mut road, &land, r, None) {
                road.worst_cut = under
                    .iter()
                    .map(|&(t, low, high)| {
                        let h = road.height_at(t);
                        (high - h).max(h - low)
                    })
                    .max()
                    .unwrap_or(0);
                if road.worst_cut <= r.cut {
                    road.kind = Some(kind);
                    break;
                }
            }
            // Through, before it becomes a lesser road: lower, so that it is raised no more than three quarters of its
            // limit, and in the ground wherever that is deeper than a cut may be. Where that will not do, lower still.
            let lower = [r.cut * 3 / 4, r.cut * 3 / 8, 0, -r.cut * 3 / 8];
            let tries = if self.tunnel[kind] == 0 { 0 } else if self.through & 4 != 0 { lower.len() } else { 1 };
            road.kind = Some(kind);
            if lower[..tries].iter().any(|f| profile(&mut road, &land, r, Some(*f)) && self.bore(&mut road, self.tunnel[kind], &under, &mut known, &beside, around)) {
                break;
            }
            road.kind = None;
        }
        road
    }

    /// Finds the road's tunnels for the heights it has. False where it would need one that may not be.
    fn bore(&self, road: &mut Road, most: i64, under: &[(i64, i64, i64)], known: &mut Known, beside: &impl Fn(i64, i64) -> i64, around: &mut dyn FnMut() -> Around) -> bool {
        let kind = &self.roads[road.kind.unwrap()];
        let whole = (road.n as i64) << 12;
        let len = road.len;
        let wall = kind.half + BORE_SIDE;
        road.bored = 0;
        road.bores = [[0; 2]; BORES];
        road.worst_cut = 0;
        if known.around.is_none() {
            known.around = Some(around());
        }
        let Known { walls, alone, around, nodes, way } = known;
        let around = around.as_ref().unwrap();
        if way.is_empty() {
            *way = road.lengths();
        }
        let way = &*way;
        let long = |from: i64, to: i64| way[(to * TESTS / 4096) as usize] - way[(from * TESTS / 4096) as usize];
        // The run of tests at hand that all lie deep enough for a bore: first, last, and the first and last of them
        // that have to be in one.
        let mut run: Option<[i64; 4]> = None;
        let say = |s: String| WHY.with(|w| w.borrow_mut().push(s));
        let mut close = |run: Option<[i64; 4]>, road: &mut Road| {
            let Some([low, high, first, last]) = run else { return true };
            if first < 0 {
                return true;
            }
            let step = 4096 / TESTS;
            // From what has to be in it outward on both sides, as far as the run goes and the length lets it.
            let grown = |most: i64| {
                let (mut from, mut to) = (first, last);
                loop {
                    let before = (from, to);
                    if from > low && long(from - step, to) <= most { from -= step; }
                    if to < high && long(from, to + step) <= most { to += step; }
                    if (from, to) == before { return (from, to); }
                }
            };
            // Mouths are best where the cut before them is shallow, so first as long as it may be; and where that does
            // not hold, as short as it may be.
            let least = {
                let (mut from, mut to) = (first, last);
                while long(from, to) < LEAST && (from > low || to < high) {
                    if from > low { from -= step; }
                    if to < high { to += step; }
                }
                (from, to)
            };
            let slot = usize::from(road.bored);
            // All of a road's tunnels together are no longer than one may be: that bounds the work of trying them.
            let most = if self.through & 32 != 0 { most - road.bores[..slot].iter().map(|b| long(i64::from(b[0]), i64::from(b[1]))).sum::<i64>() / Q } else { most };
            if long(first, last) > most * Q || slot == BORES {
                say(format!("{}: too long, {} m, or one too many", kind.name, long(first, last) / 512));
                return false;
            }
            road.bored += 1;
            let mut thin = 0;
            for (from, to) in [grown(most * Q), least] {
                if long(from, to) < LEAST || long(from, to) > most * Q {
                    continue;
                }
                road.bores[slot] = [from as i32, to as i32];
                thin = self.thin(road, around, nodes, [from, to]);
                if thin == 0 {
                    return true;
                }
            }
            say(format!("{}: {} m are no tunnel, or its rock too thin at {thin} nodes", kind.name, long(low, high) / 512));
            false
        };
        // What a place's bank leaves between, at a point so far from it.
        let (one, two) = (road.a, road.b);
        let bank = |p: &Place, from: i64, wide: i64| {
            let band = (from - PADS[p.size as usize] * Q + wide).max(0);
            band / 4 + band * band / (256 * Q)
        };
        // Whether a tunnel's middle may be there: no other road and no place's ground for later within its footprint.
        let free = |on: i64, off: i64| {
            let at = [one.at[0] + (two.at[0] - one.at[0]) * on / len - (two.at[1] - one.at[1]) * off / len, one.at[1] + (two.at[1] - one.at[1]) * on / len + (two.at[0] - one.at[0]) * off / len];
            (self.alone == 0 || around.links.iter().all(|l| l.off(at) >= BANKS + FOOT + BETWEEN))
                && around.places.iter().all(|p| p.size == EMPTY || isqrt(sq(sub(p.at, at)) * Q * Q) >= reserve(p) + FOOT + BETWEEN)
        };
        let off_place = |p: &Place| if p.size == EMPTY && self.through & 1 != 0 { 32 * Q } else { (PADS[p.size as usize] + 128) * Q };
        let mut before = false;
        let widest = self.roads[0].half + BORE_SIDE;
        for (at, &(t, low, high)) in under.iter().enumerate() {
            let h = road.height_at(t);
            if h - low > kind.cut + self.raise {
                say(format!("{}: {} m over the land, {} m from its place", kind.name, (h - low) / 512, (t * len / whole).min(len - t * len / whole) / 512));
                return false;
            }
            let must = high - h > kind.cut;
            let on = t * len / whole;
            let off = road.offset(t).0;
            let clear = on >= off_place(&one) && len - on >= off_place(&two);
            // What is over the bore's walls too, and what the two places' own banks may leave of it.
            let mut over = low.min(one.height + bank(&one, on, -wall)).min(two.height + bank(&two, len - on, -wall));
            let clear = clear && (over - h < MOUTH || *alone[at].get_or_insert_with(|| free(on, off)));
            if clear && over - h >= MOUTH {
                over = over.min(*walls[at].get_or_insert_with(|| beside(on, off - widest).min(beside(on, off + widest))));
            }
            let deep = clear && over - h >= MOUTH;
            if must && !deep && self.through & 8 != 0 && high - h <= kind.cut * 3 / 2 {
                // Only before a mouth, so the ground on one side of it has to be deep enough for one: seen to below.
                if let Some(r) = &mut run {
                    if r[2] < 0 {
                        r[2] = r[1];
                    }
                    r[3] = r[1];
                }
                before = true;
            } else if must && !deep {
                say(format!("{}: {} m deep but no bore: off its places {clear}, over it {} m, {} m from its place", kind.name, (high - h) / 512, (over - h) / 512, on.min(len - on) / 512));
                return false;
            }
            if deep {
                let r = run.get_or_insert([t, t, -1, -1]);
                r[1] = t;
                if must || std::mem::take(&mut before) {
                    if r[2] < 0 {
                        r[2] = t;
                    }
                    r[3] = t;
                }
            } else if !close(run.take(), road) {
                return false;
            }
        }
        if !close(run.take(), road) {
            return false;
        }
        road.worst_cut = under.iter().filter(|u| road.within(u.0) < 0).map(|&(t, low, high)| {
            let h = road.height_at(t);
            (high - h).max(h - low)
        }).max().unwrap_or(0);
        // Deeper only within 64 m of a mouth, by the road's own length.
        let fits = under.iter().all(|&(t, _, high)| {
            let mouth = || road.bores[..usize::from(road.bored)].iter().flatten().map(|m| long(t, i64::from(*m)).abs()).min().unwrap_or(i64::MAX);
            road.within(t) >= 0 || high - road.height_at(t) <= kind.cut || self.through & 8 != 0 && mouth() <= BEFORE
        });
        if !fits {
            say(format!("{}: {} m deep and no mouth within 64 m", kind.name, road.worst_cut / 512));
        }
        fits && (road.bored > 0 || self.raise > 0)
    }

    /// How many nodes over and beside the last bore, from `MIDDLE` behind its mouths on, have less than the cover over
    /// its crown in the ground as it will be. Nothing but the road and places shapes it there, since the bore is alone.
    /// Ground this high up to the cover's width past the walls leaves no thinner rock anywhere between the nodes.
    fn thin(&self, road: &Road, around: &Around, nodes: &mut HashMap<[i64; 2], (Mixed, i64, i64)>, [from, to]: [i64; 2]) -> usize {
        let kind = &self.roads[road.kind.unwrap()];
        let whole = (road.n as i64) << 12;
        // A node counts whose facet may lie over the bore or its cover: a facet's diagonal, 5.7 voxels, more each way.
        let wide = kind.half + BORE_SIDE + COVER + 6 * Q;
        let mut out = 0;
        let mut seen = std::collections::HashSet::new();
        for t in (from..=to).step_by((4096 / TESTS) as usize) {
            let (on, off) = (t * road.len / whole, road.offset(t).0);
            let at = [road.a.at[0] + (road.d[0] * on - road.d[1] * off).div_euclid(road.len), road.a.at[1] + (road.d[1] * on + road.d[0] * off).div_euclid(road.len)];
            let reach = wide / Q + 5;
            for k in (at[1] - reach).div_euclid(NODE)..=(at[1] + reach).div_euclid(NODE) {
                for i in (at[0] - reach).div_euclid(NODE)..=(at[0] + reach).div_euclid(NODE) {
                    let (x, z) = (i * NODE, k * NODE);
                    if !seen.insert([i, k]) {
                        continue;
                    }
                    let Some(near) = road.near([x, z]) else { continue };
                    // By the axis, which is up to an eighth shorter than the road, and a facet's diagonal nearer.
                    if near.away > wide || near.within < Q {
                        continue;
                    }
                    let (m, land, small) = *nodes.entry([i, k]).or_insert_with(|| {
                        let m = self.country(x, z);
                        (m, self.land_of(&m, x, z), self.small(&m, x, z))
                    });
                    let s = [x, z].map(|c| c.div_euclid(self.square));
                    let places: Vec<Place> = around.places.iter().filter(|p| (0..2).all(|i| (p.square[i] - s[i]).abs() <= 1)).copied().collect();
                    let g = self.shape(&m, land, || small, &places, std::slice::from_ref(road), x, z);
                    out += usize::from(g.height < near.height + BORE_CROWN + COVER);
                }
            }
        }
        out
    }

    /// Every road that may shape the ground of the square, the least kinds first, so that the best has the last word.
    pub fn roads_near(&self, cache: &mut Cache, s: [i64; 2]) -> Vec<Road> {
        let mut out: Vec<Road> = Vec::new();
        for dz in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let p = [s[0] + dx, s[1] + dz];
                for q in self.links(cache, p) {
                    if q < p {
                        continue;
                    }
                    let (u, v) = (self.place(cache, p).at, self.place(cache, q).at);
                    // The box round its rhombus, and as far as its banks reach.
                    let reach = SIDES * SIDE_STEP + 128;
                    let (low, high) = (s.map(|c| c * self.square), s.map(|c| (c + 1) * self.square));
                    if (0..2).all(|i| u[i].min(v[i]) - reach <= high[i] && u[i].max(v[i]) + reach >= low[i]) {
                        let r = self.road(cache, p, q);
                        if r.kind.is_some() {
                            out.push(r);
                        }
                    }
                }
            }
        }
        out.sort_by_key(|r| (std::cmp::Reverse(r.kind), r.a.square, r.b.square));
        out
    }

    pub fn places_near(&self, cache: &mut Cache, s: [i64; 2]) -> Vec<Place> {
        (0..9).map(|i| self.named(cache,[s[0] + i % 3 - 1, s[1] + i / 3 - 1])).collect()
    }

    /// The ground's height at a node, what covers it, and its kind of country.
    pub fn ground(&self, places: &[Place], roads: &[Road], x: i64, z: i64) -> Ground {
        let m = self.country(x, z);
        self.shape(&m, self.land_of(&m, x, z), || self.small(&m, x, z), places, roads, x, z)
    }

    /// `ground`, of land whose noises are at hand.
    fn shape(&self, m: &Mixed, land: i64, small: impl Fn() -> i64, places: &[Place], roads: &[Road], x: i64, z: i64) -> Ground {
        let mut h = land;
        // How much of the bumps and the push is left, in 256ths.
        let mut rough = 256;
        let mut cover = None;
        let mut on = None;
        // The highest floor and the lowest roof the banks leave, each with how far off its own level ground is, and
        // the level ground of the best road here.
        let mut floor = (i64::MIN, 0);
        let mut roof = (i64::MAX, 0);
        let mut tread = None;
        let mut bound = |low: i64, high: i64, band: i64| {
            if low > floor.0 {
                floor = (low, band);
            }
            if high < roof.0 {
                roof = (high, band);
            }
        };
        for p in places {
            let pad = PADS[p.size as usize];
            let away = isqrt(sq(sub([x, z], p.at)) * Q * Q);
            let band = (away - pad * Q).max(0);
            if band > 512 * Q {
                continue;
            }
            // Level where nothing else says so; a settled place keeps a little of its land's shape.
            let slack = if p.size == EMPTY { 0 } else { Q * 3 / 2 };
            // The bank steepens as it goes, so that it has met any land before it is asked no more.
            let bank = slack + band / 4 + band * band / (256 * Q);
            bound(p.height - bank, p.height + bank, band);
            rough = rough.min(64 + band / 128);
            if band == 0 && p.size != EMPTY {
                cover = Some(p.size);
            }
        }
        for r in roads {
            let Some(at) = r.near([x, z]) else { continue };
            let kind = &self.roads[r.kind.unwrap()];
            // Level across the tread and a cell's diagonal beyond it, so that no facet of the tread has a node off it.
            let core = kind.half + 6 * Q;
            let band = (at.away - core).max(0);
            // 2 in 3 as far as this road may be cut or raised, and steeper only beyond that.
            let more = (band - kind.cut * 3 / 2).max(0);
            let bank = band * 2 / 3 + more * more / (32 * Q);
            if at.within >= 0 {
                // Over a tunnel the land is its own. Close behind a mouth it still gives way to the cut before it, as
                // far as the bore's cover lets it.
                bound(i64::MIN, at.height + bank.max(BORE_CROWN + COVER + 2 * Q) + at.within * 2 / 3, band);
                rough = rough.min((band + at.within) * 256 / (kind.cut * 3 / 2));
                continue;
            }
            bound(at.height - bank, at.height + bank, band);
            // The bumps come back over the length the bank may have, or bank and push together would be too steep to walk.
            rough = rough.min(band * 256 / (kind.cut * 3 / 2));
            // The roads come least kind first, so the best has the last word.
            if band == 0 {
                tread = Some(at.height);
            }
            if at.away <= kind.half {
                on = Some((r.kind.unwrap(), at));
            }
        }
        h = match tread {
            Some(level) => level,
            None if floor.0 <= roof.0 => h.clamp(floor.0, roof.0),
            // No height suits both banks: between them, nearer to the one whose level ground is nearer.
            None => {
                let whole = (floor.1 + roof.1).max(1);
                (floor.0 * roof.1 + roof.0 * floor.1).div_euclid(whole)
            }
        };
        if rough > 0 {
            h += (small() * rough.min(256)) >> 8;
        }
        Ground { height: h, cover, on, kind: m.nearest }
    }

    /// How deep a node lies in the ground, in 256ths of a voxel, above 0 inside it: the land's height, and the bores.
    pub fn depth(&self, ground: i64, roads: &[Road], v: [i64; 3]) -> i64 {
        let mut f = ground - v[1] * Q;
        for r in roads.iter().filter(|r| r.bored > 0) {
            let Some(at) = r.near([v[0], v[2]]) else { continue };
            if at.within < 0 {
                continue;
            }
            let kind = &self.roads[r.kind.unwrap()];
            let up = v[1] * Q - at.height;
            f = f.min((-up).max(WALL * (at.away - kind.half - BORE_SIDE)).max(up - BORE_CROWN));
        }
        f
    }
}
/// How many times faster the field falls toward a bore's wall than toward its floor. The floor's surface in a facet of
/// the tread is made by nodes as far as 5.66 voxels past the tread, and up to a cell and the road's rise over it
/// above the floor. Four times (7 - 5.66) is more than that, so there the floor has the say and not the wall.
const WALL: i64 = 4;

#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub height: i64,
    pub cover: Option<u8>,
    pub on: Option<(usize, Near)>,
    pub kind: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    /// From the road's middle, in 256ths of a voxel.
    pub away: i64,
    pub height: i64,
    /// Along the road's axis from its first place, in 256ths of a voxel.
    pub along: i64,
    /// `Road::within` there.
    pub within: i64,
}

/// The road's heights: the middle of the lowest line above the land and the highest below it that keep the kind's
/// rise, held to its two places. False where the places' heights lie too far apart for its length.
/// With `fill` it is raised no more than that and lies as deep as it must.
fn profile(road: &mut Road, land: &[[i64; LANES]; STAGES], kind: &RoadKind, fill: Option<i64>) -> bool {
    let n = road.n;
    // A stage is only about `STAGE` long, so its rise is by its own length.
    let rise = kind.rise * road.len / (n as i64 * STAGE * Q);
    let (a, b) = (road.a.height, road.b.height);
    // It stays level until it has left each place's ground: a point of the line at `t` stages feels the heights up to
    // `t + 3/2`.
    let lead = |p: &Place| (2 * PADS[p.size as usize] * Q * n as i64 + 3 * road.len).div_euclid(2 * road.len);
    let (first, last) = (lead(&road.a), lead(&road.b));
    if (a - b).abs() > rise * (n as i64 - first - last).max(0) {
        WHY.with(|w| w.borrow_mut().push(format!("{}: places {} m apart in height over {} m, it may climb {}", kind.name, (a - b).abs() / 512, road.len / 512, rise * (n as i64 - first - last).max(0) / 512)));
        return false;
    }
    let own: [i64; STAGES] = std::array::from_fn(|i| if i <= n { land[i][(i64::from(road.side[i]) + SIDES) as usize] } else { 0 });
    let (mut up, mut down) = (own, own);
    for i in 1..=n {
        up[i] = up[i].max(up[i - 1] - rise);
        down[i] = down[i].min(down[i - 1] + rise);
    }
    for i in (0..n).rev() {
        up[i] = up[i].max(up[i + 1] - rise);
        down[i] = down[i].min(down[i + 1] + rise);
    }
    for i in 0..=n {
        let (from, to) = ((i as i64 - first).max(0) * rise, (n as i64 - last - i as i64).max(0) * rise);
        let middle = (up[i] + down[i]) >> 1;
        let h = fill.map_or(middle, |f| middle.min(down[i] + f)).clamp((a - from).max(b - to), (a + from).min(b + to));
        road.height[i] = h as i32;
    }
    true
}

/// The value and the slope, both in 256ths, of the even quadratic spline over `c` at `t` stages in 4096ths.
fn spline(c: impl Fn(i64) -> i64, n: i64, t: i64) -> (i64, i64) {
    let at = |i: i64| {
        if i < 0 {
            2 * c(0) - c(1)
        } else if i > n {
            2 * c(n) - c(n - 1)
        } else {
            c(i)
        }
    };
    let i = (t + 2048) >> 12;
    let f = t + 2048 - (i << 12);
    let (p, q, r) = (at(i - 1), at(i), at(i + 1));
    let g = 4096 - f;
    let value = (p * g * g + q * (4096 * 4096 + 2 * f * g) + r * f * f) >> 25;
    let slope = ((q - p) * g + (r - q) * f) >> 12;
    (value, slope)
}

impl Road {
    fn offset(&self, t: i64) -> (i64, i64) {
        spline(|i| i64::from(self.side[i as usize]) * SIDE_STEP * Q, self.n as i64, t)
    }
    /// The length of the road's own line from its first place to each test, in 256ths of a voxel.
    pub fn lengths(&self) -> Vec<i64> {
        let tests = self.n as i64 * TESTS;
        let (mut out, mut sum, mut before) = (vec![0], 0, self.offset(0).0);
        for j in 1..=tests {
            let off = self.offset(j * 4096 / TESTS).0;
            sum += isqrt((self.len / tests).pow(2) + (off - before).pow(2));
            before = off;
            out.push(sum);
        }
        out
    }
    /// How far inside a tunnel the road is at `t`, by its axis from the nearer mouth in 256ths of a voxel; below 0
    /// where it is in none.
    pub fn within(&self, t: i64) -> i64 {
        let whole = (self.n as i64) << 12;
        self.bores[..usize::from(self.bored)]
            .iter()
            .map(|b| ((t - i64::from(b[0])).min(i64::from(b[1]) - t) * self.len).div_euclid(whole))
            .max()
            .unwrap_or(i64::MIN)
    }
    pub fn height_at(&self, t: i64) -> i64 {
        spline(|i| i64::from(self.height[i as usize]), self.n as i64, t).0
    }

    /// Where a point lies beside the road, if it may be near enough to be shaped by it.
    pub fn near(&self, p: [i64; 2]) -> Option<Near> {
        let o = sub(p, self.a.at);
        let far = (SIDES * SIDE_STEP + 128) * Q;
        // Along the axis and across it, in 256ths of a voxel.
        let along = ((o[0] * self.d[0] + o[1] * self.d[1]) * Q * Q).div_euclid(self.len);
        let across = ((o[1] * self.d[0] - o[0] * self.d[1]) * Q * Q).div_euclid(self.len);
        if across.abs() > far || along < -128 * Q || along > self.len + 128 * Q {
            return None;
        }
        let whole = (self.n as i64) << 12;
        let stage = |along: i64| (along * whole).div_euclid(self.len).clamp(0, whole);
        // A stage's length, in 256ths.
        let long = self.len / self.n as i64;
        let (off, lean) = self.offset(stage(along));
        // Two steps toward the foot of the point on the road's own line.
        let mut foot = along + ((across - off) * lean * long).div_euclid(long * long + lean * lean);
        let (off, lean) = self.offset(stage(foot));
        foot += ((along - foot) * long * long + (across - off) * lean * long).div_euclid(long * long + lean * lean);
        let t = stage(foot);
        let (off, _) = self.offset(t);
        let on = t * self.len / whole;
        let away = isqrt(sq([along - on, across - off]));
        Some(Near { away, height: self.height_at(t), along: on, within: self.within(t) })
    }

    /// The spot of the road's middle at `t`, in voxels.
    pub fn middle(&self, t: i64) -> [f64; 2] {
        let whole = (self.n as i64) << 12;
        let (off, _) = self.offset(t);
        let (s, l) = (t as f64 / whole as f64, self.len as f64);
        [
            self.a.at[0] as f64 + self.d[0] as f64 * s - self.d[1] as f64 * off as f64 / l,
            self.a.at[1] as f64 + self.d[1] as f64 * s + self.d[0] as f64 * off as f64 / l,
        ]
    }
}

pub fn deadvox(seed: u64) -> World {
    let kind = |name, home, base, octaves, push, settled, village, colour| Kind { name, home, base, octaves, push, settled, village, colour };
    World {
        seed,
        blend: 28 * Q,
        square: SQUARE,
        margin: MARGIN,
        region: REGION,
        villages: false,
        lesser: true,
        detour: false,
        apart: 0,
        spread: 0,
        stretch: 12,
        settle: 256,
        tilt: 0,
        alone: 1,
        tunnel: [0; 3],
        through: 9,
        raise: 0,
        kinds: vec![
            kind("farmland", [96, 104], 0, [10, 10, 2, 0], 77, 200, 90, [172, 184, 104]),
            kind("wooded hills", [154, 104], 24, [26, 30, 7, 1], 115, 120, 50, [92, 132, 72]),
            kind("gullies", [84, 200], -4, [8, 14, 20, 3], 190, 50, 20, [196, 156, 108]),
            kind("crags", [152, 192], 32, [26, 34, 16, 3], 230, 60, 20, [136, 124, 112]),
            kind("mountains", [212, 128], 190, [150, 96, 24, 3], 230, 20, 0, [188, 188, 196]),
        ],
        roads: vec![
            // 7 m of asphalt at 9 %, 5 m of gravel at 14 %, 4 m of dirt at 22 %.
            RoadKind { name: "asphalt", half: 7 * Q, rise: 64 * Q * 9 / 100, cut: 32 * Q, speed: 20.0, colour: [40, 40, 44] },
            RoadKind { name: "gravel", half: 5 * Q, rise: 64 * Q * 14 / 100, cut: 32 * Q, speed: 15.0, colour: [120, 112, 100] },
            RoadKind { name: "dirt", half: 4 * Q, rise: 64 * Q * 22 / 100, cut: 32 * Q, speed: 10.0, colour: [122, 82, 48] },
        ],
    }
}
