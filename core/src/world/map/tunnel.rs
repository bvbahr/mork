//! Where a road goes through a hill. A tunnel is a stretch of its road, with the same line and heights, so
//! it is found by deciding which of the road's tests are bored.
//!
//! What a tunnel keeps off, other links' corridors and places' reserves, follows from the places alone:
//! no road's way or height is in it, so every square finds the same without its neighbours' roads.

#[cfg(any(test, feature = "test-hooks"))]
use std::cell::RefCell;

use super::list::ListPlace;
use super::noise::{self, Recip};
use super::road::{LinkRoad, Near};
use super::route::{HELD, Line, UNHELD};
use super::{
    BORE_CROWN, BORE_SIDE, Counts, LANE, MARGIN, MAX_BORES, MAX_HALF_WIDTH, NODE, Place, Q, Rect, Road, SIDE_LANES,
    SQUARE, STATIONS, Square, Survey, TESTS,
};

/// The rock over the crown from a mouth's middle on, and beside the bore, in voxels.
pub(super) const COVER: i64 = 8;
/// The land a test needs over the road to be bored: the crown, the cover and 2 m for bumps and push.
pub(super) const MOUTH: i64 = BORE_CROWN + COVER + 4;
/// The shortest tunnel, in voxels: 7 m behind each mouth, and a whole cell of the room between them.
pub(super) const LEAST: i64 = 36;
/// The most tunnel one link may try, in voxels, over all kinds and both tries of each bore.
pub(super) const TRIED: i64 = 1000;
/// How far from a mouth, along the road, a cut may be half as deep again, in voxels.
pub(super) const BEFORE: i64 = 128;
/// What a tunnel has to itself from its road's middle, in voxels: the widest half tread, the room beside
/// it, the cover, and two cells that the lattice carries a neighbour's shape over.
pub(super) const FOOTPRINT: i64 = MAX_HALF_WIDTH + BORE_SIDE + COVER + 8;
/// How far off its corridor another road's banks may reach.
const BANKS: i64 = 128;
/// What a test keeps beyond that: more than lies between it and the next, with the rounding.
const BETWEEN: i64 = 6;
/// How far a tunnel's test keeps off another link's corridor.
pub(super) const CLEAR: i64 = BANKS + FOOTPRINT + BETWEEN;
/// How far past its tread's edge the cover asks for the whole layer of rock, and how far it asks at all.
const LAYER_REACH: i64 = BORE_SIDE + 12;
const STRIP_REACH: i64 = BORE_SIDE + COVER + 6;

/// The most squares whose places' reserves one link's tunnels keep off.
const PLACES: usize = 7 * 6;
/// The most links between the squares whose links they keep off, 9 by 8: the links make a plane graph
/// without triangles, which has at most twice as many as its places, less four.
pub(super) const NEAR: usize = 2 * 9 * 8 - 4;
/// 64-bit words per per-stage near-link bitmask (`192 >= NEAR = 140`, claiming no cap below `NEAR`).
const STAGE_WORDS: usize = 3;
const _: () = assert!(NEAR <= STAGE_WORDS * 64 && STATIONS - 1 <= 64);

/// Another link near a tunnel, by its straight line: its first place from the square's corner and the way
/// to its second, in voxels, with its own precomputed divisors for fast corridor checks.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct NearLink {
    pub at: [i32; 2],
    pub axis: [i16; 2],
    /// The length of that, in 256ths, and of one of its stages.
    len: i32,
    stage: i32,
    /// `isqrt(stage^2 + (2 * LANE * Q)^2)`, precomputed once per near link.
    slant_div: i32,
    /// Precomputed Barrett multiplier `u64::MAX / len as u64`.
    inv_len: u64,
}

impl NearLink {
    const NONE: Self = Self { at: [0; 2], axis: [0; 2], len: 0, stage: 0, slant_div: 1, inv_len: 0 };

    pub(super) fn of(line: &Line, corner: [i64; 2]) -> Self {
        let narrow = |n: i64| i32::try_from(n).expect("a link near a square's roads lies near it");
        let narrow_axis = |n: i64| i16::try_from(n).expect("a link's axis fits i16");
        let long = line.len / line.stages as i64;
        let open = 2 * LANE * Q;
        let slant_div = noise::isqrt(long * long + open * open);
        Self {
            at: [0, 1].map(|i| narrow(line.start[i] - corner[i])),
            axis: line.axis.map(narrow_axis),
            len: narrow(line.len),
            stage: narrow(long),
            slant_div: narrow(slant_div),
            inv_len: Recip::new(line.len as u64).mult(),
        }
    }

    /// Plain reference implementation of `off`, kept for tests.
    #[cfg(test)]
    pub(super) fn off_plain(&self, point: [i64; 2]) -> i64 {
        let from = [0, 1].map(|i| point[i] - i64::from(self.at[i]) * Q);
        let [x, z] = self.axis.map(i64::from);
        let (len, long) = (i64::from(self.len), i64::from(self.stage));
        let along = ((from[0] * x + from[1] * z) * Q).div_euclid(len);
        let across = ((from[1] * x - from[0] * z) * Q).div_euclid(len).abs();
        // The corridor opens by two lanes a stage from both ends.
        let open = 2 * LANE * Q;
        let slant = |s: i64| (across * long - s * open) / (long * long + open * open).isqrt();
        (across - SIDE_LANES * LANE * Q).max(-along).max(along - len).max(slant(along)).max(slant(len - along))
    }

    /// At least how far a point, in 256ths from the square's corner, lies off everything the link's road may
    /// have for its middle; 0 or less inside.
    #[cfg(test)]
    pub(super) fn off(&self, point: [i64; 2]) -> i64 {
        let fx = point[0] - i64::from(self.at[0]) * Q;
        let fz = point[1] - i64::from(self.at[1]) * Q;
        let (x, z) = (i64::from(self.axis[0]), i64::from(self.axis[1]));
        let (len, long) = (i64::from(self.len), i64::from(self.stage));
        let inv = Recip::from_parts(len as u64, self.inv_len);
        let along = inv.div_euclid_i64((fx * x + fz * z) * Q);
        let across = inv.div_euclid_i64((fz * x - fx * z) * Q).abs();
        let open = 2 * LANE * Q;
        let slant = (across * long - along.min(len - along) * open) / i64::from(self.slant_div);
        (across - SIDE_LANES * LANE * Q).max(-along).max(along - len).max(slant)
    }

    /// Bit-exact predicate `self.off(point) >= limit` for `limit > 0`, short-circuiting on the
    /// along-axis and across-axis box checks before any division, and evaluating the end-taper slant
    /// without division (`num / d >= limit <=> num >= limit * d` for `d > 0, limit > 0`).
    #[inline]
    pub(super) fn off_at_least(&self, point: [i64; 2], limit: i64) -> bool {
        debug_assert!(limit > 0);
        let fx = point[0] - i64::from(self.at[0]) * Q;
        let fz = point[1] - i64::from(self.at[1]) * Q;
        let (x, z) = (i64::from(self.axis[0]), i64::from(self.axis[1]));
        let len = i64::from(self.len);
        // `floor(num / len) <= -limit <=> num < (1 - limit) * len`,
        // `floor(num / len) >= len + limit <=> num >= (len + limit) * len`.
        let num_along = (fx * x + fz * z) * Q;
        if num_along < (1 - limit) * len || num_along >= (len + limit) * len {
            return true;
        }
        let num_across = (fz * x - fx * z) * Q;
        let side_limit = SIDE_LANES * LANE * Q + limit;
        if num_across >= side_limit * len || num_across < (1 - side_limit) * len {
            return true;
        }
        let inv = Recip::from_parts(len as u64, self.inv_len);
        let along = inv.div_euclid_i64(num_along);
        let across = inv.div_euclid_i64(num_across).abs();
        let (long, open) = (i64::from(self.stage), 2 * LANE * Q);
        across * long - along.min(len - along) * open >= limit * i64::from(self.slant_div)
    }
}

/// How far a place keeps to itself under the ground, in voxels from its middle; a crossroads has nothing
/// there.
fn reserve(place: &ListPlace) -> Option<i64> {
    (!place.crossroads).then(|| (i64::from(place.level_radius) + 128).min(MARGIN))
}

/// What one link's tunnels are sought in, used again for the next. What it holds of the land and the
/// places round the link is asked once, whatever the kind of road.
#[derive(Clone, Copy)]
pub(super) struct Tunnels {
    pub(super) links: [NearLink; NEAR],
    pub(super) link_count: usize,
    /// The places of `rect`, row by row.
    places: [ListPlace; PLACES],
    rect: Rect,
    loaded: bool,
    /// The lowest land over the walls of the widest bore at each test, `i32::MAX` where not asked.
    walls: [i32; HELD],
    /// Whether a tunnel is alone at each test: 0 where not asked, else 1 for no and 2 for yes.
    alone: [u8; HELD],
    /// The road's own length from its first place to each test, in 256ths.
    pub(super) lengths: [i32; HELD],
    measured: bool,
    /// Per-stage bitmask of `links[..link_count]` that can lie within `CLEAR` of any test in the stage;
    /// bit `s` of `stage_ready` marks `stage_mask[s]` as populated for the current link.
    stage_mask: [[u64; STAGE_WORDS]; STATIONS - 1],
    stage_ready: u64,
    /// The tunnel this link has tried so far, in 256ths of a voxel.
    tried: i64,
}

/// The link a tunnel is sought for.
pub(super) struct Sought<'a> {
    pub line: &'a Line,
    /// The lowest and highest land under the road at each test.
    pub under: &'a [[i32; 2]],
    /// Its two places and how far their level ground reaches.
    pub places: [Place; 2],
    pub radius: [i64; 2],
    pub ends: [Square; 2],
}

/// Tests that lie deep enough for a bore, one after the other, and the first and last of them that have to
/// be in one; all `t` of the road.
#[derive(Clone, Copy)]
pub(super) struct Run {
    pub low: i64,
    pub high: i64,
    pub must: Option<(i64, i64)>,
}

/// What a road's tests leave open as they are gone over in order: the run of deep ones at hand, and a deep
/// cut that waits for a mouth after it.
#[derive(Default)]
pub(super) struct Walk {
    run: Option<Run>,
    /// The `t` of the first test whose cut asks the next deep one for a bore.
    asked: Option<i64>,
}

impl Walk {
    /// Takes the test at `t`: whether its cut is deeper than a road may have, so that it `needs` a bore or a
    /// mouth near it, and whether it is `deep` enough to be bored. `long` is the road's own length between
    /// two `t`, and `served` whether a mouth already made lies within `BEFORE` of this test. Returns the run
    /// that the test ends, or `Err` where the road's kind cannot be.
    pub(super) fn test(
        &mut self,
        t: i64,
        needs: bool,
        deep: bool,
        long: impl Fn(i64, i64) -> i64,
        mut served: impl FnMut() -> bool,
    ) -> Result<Option<Run>, ()> {
        if deep {
            let asked = self.asked.take();
            if asked.is_some_and(|from| long(from, t) > BEFORE * Q) {
                return Err(());
            }
            let run = self.run.get_or_insert(Run { low: t, high: t, must: None });
            run.high = t;
            if needs || asked.is_some() {
                run.must = Some((run.must.map_or(t, |(first, _)| first), t));
            }
            return Ok(None);
        }
        if needs {
            // The run just before serves it from its end. Without one, a mouth already made does, or the
            // next deep test has to.
            if let Some(run) = &mut self.run {
                run.must = Some((run.must.map_or(run.high, |(first, _)| first), run.high));
            } else if !served() {
                self.asked.get_or_insert(t);
            }
        }
        Ok(self.run.take())
    }

    /// The run that is open when the tests end.
    pub(super) fn end(self) -> Option<Run> {
        self.run
    }
}

/// The bore of a run of tests from `low` to `high` that has to hold `must`, or `None` where neither try
/// holds. It first reaches as far to both sides as the run and `most` allow, since a mouth is best where
/// the cut before it is shallow, and then as little as it may. `long` is the road's own length between
/// two `t`, and `tried` what the link has tried, which each try is added to before `holds` tests it.
#[cfg(test)]
pub(super) fn bore_of(
    bounds: [i64; 2],
    must: (i64, i64),
    long: impl Fn(i64, i64) -> i64,
    limit: i64,
    tried: &mut i64,
    holds: impl FnMut([i64; 2]) -> bool,
) -> Option<[i64; 2]> {
    let mut counts = Counts::NONE;
    bore_of_mode::<false>(bounds, must, long, limit, tried, &mut counts, holds)
}

pub(super) fn bore_of_mode<const COUNT: bool>(
    [low, high]: [i64; 2],
    (first, last): (i64, i64),
    long: impl Fn(i64, i64) -> i64,
    most: i64,
    tried: &mut i64,
    counts: &mut Counts,
    mut holds: impl FnMut([i64; 2]) -> bool,
) -> Option<[i64; 2]> {
    if COUNT {
        counts.bore_runs += 1;
    }
    let step = 4096 / TESTS;
    let (shortest, allowed) = (LEAST * Q, TRIED * Q);
    if long(first, last) > most {
        return None;
    }
    let grown = {
        // One rule for growth: as far as the run, the longest and what is left to try allow.
        let most = most.min(allowed - *tried);
        let (mut from, mut to) = (first, last);
        loop {
            if COUNT {
                counts.bore_grow_steps += 1;
            }
            let before = (from, to);
            if from > low && long(from - step, to) <= most {
                from -= step;
            }
            if to < high && long(from, to + step) <= most {
                to += step;
            }
            if (from, to) == before {
                break [from, to];
            }
        }
    };
    // A test at a time, one side and then the other, until it is long enough.
    let short = {
        let (mut from, mut to) = (first, last);
        while long(from, to) < shortest && (from > low || to < high) {
            if COUNT {
                counts.bore_grow_steps += 1;
            }
            if from > low {
                from -= step;
            }
            if to < high && long(from, to) < shortest {
                to += step;
            }
        }
        [from, to]
    };
    for [from, to] in [grown, short] {
        let length = long(from, to);
        if length < shortest || length > most || *tried + length > allowed {
            continue;
        }
        *tried += length;
        if COUNT {
            counts.bore_tries += 1;
        }
        if holds([from, to]) {
            return Some([from, to]);
        }
        if COUNT {
            counts.cover_rejected += 1;
        }
    }
    None
}

/// Whether ground as `ground` reads it, at a node in voxels from the square's corner, covers the bore that
/// `road` of `kind` has from `bore`'s first `t` to its second. From a voxel behind the mouths on: at every
/// node over it and within 4 m and one facet, 10 m over the road, and high enough for a whole layer of rock
/// cells round the room. In that first voxel, where the floor is already the bore's: not under the road, as
/// far out as the room goes. Returns the nodes looked at, those whose ground was read, and the verdict.
#[cfg(test)]
pub(super) fn covers(
    road: &LinkRoad,
    kind: &Road,
    bore: [i64; 2],
    mut ground: impl FnMut([i64; 2]) -> i64,
) -> (u32, u32, bool) {
    let (looked, grounds, _, _, holds) = covers_mode::<true>(road, kind, bore, |at, _| ground(at));
    (looked, grounds, holds)
}

pub(super) fn covers_mode<const COUNT: bool>(
    road: &LinkRoad,
    kind: &Road,
    bore: [i64; 2],
    mut ground: impl FnMut([i64; 2], Near) -> i64,
) -> (u32, u32, u32, u32, bool) {
    let room = (kind.half_width + BORE_SIDE) * Q;
    let mut grounds = 0u32;
    let (looked, cols, advances, holds) = strip_mode::<COUNT>(road, bore, kind.half_width + STRIP_REACH, |at, near| {
        let behind = road.inside(bore, near.stage) >= Q;
        if !behind && near.away > room {
            return true;
        }
        if COUNT {
            grounds += 1;
        }
        let ground = ground(at, near);
        if !behind {
            return ground >= near.height;
        }
        // Two nodes away from a node of the room the ground is still over it: task/map-squares, "Tunnels".
        let roofed =
            (near.height + BORE_CROWN * Q + 13 * kind.rise * Q / 100).div_euclid(NODE * Q) * NODE * Q + 2 * NODE * Q;
        let thin_layer = near.away <= (kind.half_width + LAYER_REACH) * Q && ground <= roofed;
        !thin_layer && ground >= near.height + (BORE_CROWN + COVER) * Q
    });
    (looked, grounds, cols, advances, holds)
}

/// Goes over the nodes of the strip `wide` voxels to each side of the road's middle between `bore`'s two
/// `t`, its mouths included: `kept` gets each, in voxels from the square's corner, until it says to stop.
/// No node comes twice and nothing is remembered: the road leaves its axis by at most 27.7 degrees, so
/// every column of nodes across the axis's longer part meets it once, and from there the distance only
/// grows both ways. Returns the nodes looked at and whether all were kept.
#[cfg(test)]
pub(super) fn strip(
    road: &LinkRoad,
    bore: [i64; 2],
    wide: i64,
    kept: impl FnMut([i64; 2], Near) -> bool,
) -> (u32, bool) {
    let (looked, _, _, all) = strip_mode::<true>(road, bore, wide, kept);
    (looked, all)
}

pub(super) fn strip_mode<const COUNT: bool>(
    road: &LinkRoad,
    [from, to]: [i64; 2],
    wide: i64,
    mut kept: impl FnMut([i64; 2], Near) -> bool,
) -> (u32, u32, u32, bool) {
    let axis = road.axis.map(i64::from);
    // `u` runs along the axis's longer part, the way the road goes, and `v` across it.
    let main = usize::from(axis[0].abs() < axis[1].abs());
    let sign = axis[main].signum();
    let turned = |p: [i64; 2]| [p[main] * sign, p[1 - main]];
    let middle = |t: i64| turned(road.point(t));
    let tangent = |t: i64| {
        let (_, slant) = road.offset(t);
        let long = i64::from(road.len) / i64::from(road.stages);
        turned([axis[0] * long - axis[1] * slant, axis[1] * long + axis[0] * slant])
    };
    let mouths = [(middle(from), tangent(from), 1), (middle(to), tangent(to), -1)];
    let [(low, low_slope, _), (high, high_slope, _)] = mouths;
    let reach = wide * Q + Q / 2;
    let node = NODE * Q;
    let step = 4096 / TESTS;
    let (mut t, mut here, mut next) = (from, low, middle((from + step).min(to)));
    let (mut looked, mut cols, mut advances) = (0u32, 0u32, 0u32);
    for i in -(reach - low[0]).div_euclid(node)..=(high[0] + reach).div_euclid(node) {
        if COUNT {
            cols += 1;
        }
        let u = i * node;
        // Where the column meets the road, drawn on straight past the mouths.
        let cross = if u <= low[0] {
            low[1] + (u - low[0]) * low_slope[1] / low_slope[0]
        } else if u >= high[0] {
            high[1] + (u - high[0]) * high_slope[1] / high_slope[0]
        } else {
            while next[0] < u {
                if COUNT {
                    advances += 1;
                }
                (t, here, next) = (t + step, next, middle(t + 2 * step));
            }
            here[1] + (u - here[0]) * (next[1] - here[1]) / (next[0] - here[0]).max(1)
        };
        // What of the column lies between the mouths' own normals. No road turns so far from its axis
        // that the column leaves the strip farther out than this.
        let (mut lo, mut hi) = (cross - reach * 7 / 2, cross + reach * 7 / 2);
        for (mouth, slope, side) in mouths {
            // side ((u - mouth) along + (v - mouth) across) >= -(a voxel along), so that no node at a mouth
            // is left out by a rounding: which nodes are behind it, the road says below.
            let slack = Q * (slope[0] * slope[0] + slope[1] * slope[1]).isqrt();
            let (c, a) = (side * (u - mouth[0]) * slope[0] + slack, side * slope[1]);
            if a > 0 {
                lo = lo.max(mouth[1] - c.div_euclid(a));
            } else if a < 0 {
                hi = hi.min(mouth[1] + c.div_euclid(-a));
            } else if c < 0 {
                hi = lo - 1;
            }
        }
        if lo > hi {
            continue;
        }
        let start = cross.clamp(lo, hi).div_euclid(node);
        for (mut k, way) in [(start, -1), (start + 1, 1)] {
            while (lo..=hi).contains(&(k * node)) {
                if COUNT {
                    looked += 1;
                }
                let mut at = [0; 2];
                (at[main], at[1 - main]) = (i * NODE * sign, k * NODE);
                let Some(near) = road.near(at.map(|at| at * Q)).filter(|near| near.away <= wide * Q) else {
                    break;
                };
                if road.inside([from, to], near.stage) >= 0 && !kept(at, near) {
                    return (looked, cols, advances, false);
                }
                k += way;
            }
        }
    }
    (looked, cols, advances, true)
}

impl Tunnels {
    pub const fn new() -> Self {
        Self {
            links: [NearLink::NONE; NEAR],
            link_count: 0,
            places: [ListPlace::NONE; PLACES],
            rect: Rect { low: [0; 2], high: [0; 2] },
            loaded: false,
            walls: [i32::MAX; HELD],
            alone: [0; HELD],
            lengths: [0; HELD],
            measured: false,
            stage_mask: [[0; STAGE_WORDS]; STATIONS - 1],
            stage_ready: 0,
            tried: 0,
        }
    }

    /// Forgets the last link.
    pub(super) fn start_mode<const COUNT: bool>(&mut self, counts: &mut Counts) {
        (self.loaded, self.measured, self.tried, self.stage_ready) = (false, false, 0, 0);
        self.walls = [i32::MAX; HELD];
        self.alone = [0; HELD];
        if COUNT {
            counts.resets += (2 * HELD) as u32;
        }
    }

    /// Takes the places and the links that the tunnels of the link between `ends` keep off.
    #[cfg(test)]
    pub(super) fn load(&mut self, survey: &mut Survey, ends: [Square; 2]) {
        self.load_mode::<{ super::COUNT_DEFAULT }>(survey, ends);
    }

    pub(super) fn load_mode<const COUNT: bool>(&mut self, survey: &mut Survey, ends: [Square; 2]) {
        self.rect = Rect::bore_places(ends[0], ends[1]);
        let corner = survey.square.map(|n| n * SQUARE);
        for (slot, square) in self.places.iter_mut().zip(self.rect.squares()) {
            let place = survey.place_mode::<COUNT>(square);
            *slot = ListPlace::of(&place, survey.places, corner);
            if COUNT {
                survey.asked.counts.tunnel_places_loaded += 1;
            }
        }
        self.link_count = 0;
        let origins = Rect::bore_origins(ends[0], ends[1]);
        for from in origins.squares() {
            for to in survey.links_mode::<COUNT>(from).of(from).filter(|&to| to > from && origins.holds(to)) {
                if [from, to] == ends {
                    continue;
                }
                let line = Line::between(survey.spot_mode::<COUNT>(from), survey.spot_mode::<COUNT>(to));
                self.links[self.link_count] = NearLink::of(&line, corner);
                self.link_count += 1;
                if COUNT {
                    survey.asked.counts.tunnel_links_loaded += 1;
                }
            }
        }
        self.loaded = true;
        self.stage_ready = 0;
    }

    /// The nine places round `square`, which lies between a link's ends.
    fn places_round(&self, square: Square) -> impl Iterator<Item = &ListPlace> {
        let wide = self.rect.high[0] - self.rect.low[0] + 1;
        Rect::neighbours(square).squares().map(move |near| {
            debug_assert!(self.rect.holds(near));
            &self.places[((near[1] - self.rect.low[1]) * wide + near[0] - self.rect.low[0]) as usize]
        })
    }

    /// Builds the bitmask of `links[..link_count]` that can lie within `CLEAR` of any test in `stage`
    /// (`8*stage..=8*stage+8`).
    ///
    /// Proof: `measure_mode` upper-bounds each eighth-stage's continuous curve length by the trapezoidal
    /// rule on convex speed with `+1` rounding slack, so every test `p` in `8*stage..=8*stage+8` lies
    /// within Euclidean distance `half_arc + 4` of `mid = road.point((8*stage + 4) * 512)`. Each term of
    /// `NearLink::off` has Lipschitz constant `< (1 + 1/len_link) * (1 + 1/8192)` plus `< 3` units of
    /// floor rounding, so `off(mid) >= CLEAR * Q + half_arc + 4 * Q` guarantees `off(p) >= CLEAR * Q`
    /// for every test in the stage.
    fn build_stage_mask<const COUNT: bool>(&mut self, road: &LinkRoad, stage: usize, counts: &mut Counts) {
        let j0 = stage * TESTS as usize;
        let jm = j0 + (TESTS as usize / 2);
        let j1 = j0 + TESTS as usize;
        let mid = road.point(jm as i64 * (4096 / TESTS));
        let half_arc = i64::from((self.lengths[j1] - self.lengths[jm]).max(self.lengths[jm] - self.lengths[j0]));
        let limit = CLEAR * Q + half_arc + 4 * Q;
        let mut mask = [0u64; STAGE_WORDS];
        for (i, link) in self.links[..self.link_count].iter().enumerate() {
            if !link.off_at_least(mid, limit) {
                mask[i / 64] |= 1u64 << (i % 64);
            }
        }
        if COUNT {
            counts.links_looked += self.link_count as u32;
        }
        self.stage_mask[stage] = mask;
        self.stage_ready |= 1u64 << stage;
    }

    /// Plain reference implementation of `free_mode`, kept for tests.
    #[cfg(test)]
    pub(super) fn free_plain(&self, point: [i64; 2]) -> bool {
        let square = point.map(|at| at.div_euclid(SQUARE * Q));
        let near = |end: [i32; 2], axis: [i16; 2]| {
            (0..2).all(|i| {
                let end = i64::from(end[i]) + i64::from(axis[i]);
                (end.div_euclid(SQUARE) - square[i]).abs() <= 3
            })
        };
        let links = self.links[..self.link_count]
            .iter()
            .filter(|link| near(link.at, [0; 2]) && near(link.at, link.axis))
            .all(|link| link.off_plain(point) >= CLEAR * Q);
        let holds = self.rect.squares().count();
        links
            && self.places[..holds].iter().all(|place| {
                let Some(reserve) = reserve(place) else {
                    return true;
                };
                let [dx, dz] = [0, 1].map(|i| i64::from(place.at[i]) - point[i]);
                (dx * dx + dz * dz).isqrt() >= (reserve + FOOTPRINT + BETWEEN) * Q
            })
    }

    /// Whether a tunnel's middle may be at `point`, in 256ths from the square's corner: no other link's
    /// corridor with its banks and no place's reserve within its footprint. A link that comes so near has
    /// both ends within three squares of the point's, so at most the links between 7 by 7 squares are held.
    pub(super) fn free_mode<const COUNT: bool>(
        &mut self,
        survey: &mut Survey,
        road: &LinkRoad,
        j: usize,
        point: [i64; 2],
    ) -> bool {
        let stage = (j / TESTS as usize).min(usize::from(road.stages) - 1);
        if (self.stage_ready >> stage) & 1 == 0 {
            self.build_stage_mask::<COUNT>(road, stage, &mut survey.asked.counts);
        }
        let square = point.map(|at| at.div_euclid(SQUARE * Q));
        let near = |end: [i32; 2], axis: [i16; 2]| {
            (0..2).all(|i| {
                let end = i64::from(end[i]) + i64::from(axis[i]);
                (end.div_euclid(SQUARE) - square[i]).abs() <= 3
            })
        };
        let counts = &mut survey.asked.counts;
        if COUNT {
            counts.free_calls += 1;
        }
        let mask = self.stage_mask[stage];
        for (word_idx, mut bits) in mask.into_iter().enumerate() {
            let base = word_idx * 64;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let link = &self.links[base + bit];
                if !(near(link.at, [0; 2]) && near(link.at, link.axis)) {
                    continue;
                }
                if COUNT {
                    counts.link_tests += 1;
                    #[cfg(any(test, feature = "test-hooks"))]
                    record_link_call(*link, point);
                }
                if !link.off_at_least(point, CLEAR * Q) {
                    return false;
                }
            }
        }
        let holds = ((self.rect.high[0] - self.rect.low[0] + 1) * (self.rect.high[1] - self.rect.low[1] + 1)) as usize;
        self.places[..holds].iter().all(|place| {
            let Some(reserve) = reserve(place) else {
                return true;
            };
            if COUNT {
                counts.reserve_tests += 1;
            }
            let [dx, dz] = [0, 1].map(|i| i64::from(place.at[i]) - point[i]);
            let limit = (reserve + FOOTPRINT + BETWEEN) * Q;
            dx.abs() >= limit || dz.abs() >= limit || dx * dx + dz * dz >= limit * limit
        })
    }

    /// Plain reference implementation of `measure_mode`, kept for tests.
    #[cfg(test)]
    pub(super) fn measure_plain(&mut self, road: &LinkRoad) {
        let long = i64::from(road.len) / i64::from(road.stages) + 1;
        let speed = |j: usize| {
            let (_, slant) = road.offset(j as i64 * 4096 / TESTS);
            (long * long + slant * slant).isqrt() + 1
        };
        self.lengths[0] = 0;
        for j in 1..=usize::from(road.stages) * TESTS as usize {
            let part = (speed(j - 1) + speed(j) + 2 * TESTS - 1) / (2 * TESTS);
            self.lengths[j] = self.lengths[j - 1] + part as i32;
        }
    }

    /// The length of the road's own line to each test: over each eighth of a stage no more than the mean of
    /// its speeds at both ends, since its slope is linear between.
    pub(super) fn measure_mode<const COUNT: bool>(&mut self, road: &LinkRoad, counts: &mut Counts) {
        if self.measured {
            return;
        }
        let long = i64::from(road.len) / i64::from(road.stages) + 1;
        let long2 = long * long;
        let speed = |j: usize| {
            let (_, slant) = road.offset(j as i64 * (4096 / TESTS));
            noise::isqrt(long2 + slant * slant) + 1
        };
        self.lengths[0] = 0;
        let mut prev = speed(0);
        if COUNT {
            counts.measure_speeds += 1;
        }
        for j in 1..=usize::from(road.stages) * TESTS as usize {
            let cur = speed(j);
            let part = (prev + cur + 2 * TESTS - 1) / (2 * TESTS);
            self.lengths[j] = self.lengths[j - 1] + part as i32;
            prev = cur;
            if COUNT {
                counts.measure_speeds += 1;
            }
        }
        self.measured = true;
    }

    /// Finds the tunnels of `road` for the heights and the kind it has, and writes them into it. False, with
    /// none in it, where it would need one that may not be.
    pub(super) fn bore_mode<const COUNT: bool>(
        &mut self,
        survey: &mut Survey,
        sought: &Sought,
        road: &mut LinkRoad,
    ) -> bool {
        let found = self.bores_mode::<COUNT>(survey, sought, road);
        if !found {
            road.clear_bores();
            if COUNT {
                survey.asked.counts.resets += MAX_BORES as u32;
                survey.asked.counts.bores_rejected += 1;
            }
        }
        found
    }

    fn bores_mode<const COUNT: bool>(&mut self, survey: &mut Survey, sought: &Sought, road: &mut LinkRoad) -> bool {
        let map = survey.map;
        let kind = map.roads[usize::from(road.kind)];
        let (cut, most) = (kind.cut * Q, kind.tunnel * Q);
        // The bore's walls from the road's middle, for this kind and for the widest.
        let wall = (kind.half_width + BORE_SIDE) * Q;
        let widest = (map.roads.iter().map(|road| road.half_width).max().unwrap_or(0) + BORE_SIDE) * Q;
        let line = sought.line;
        let (whole, len) = (road.whole(), line.len);
        let tests = line.stages * TESTS as usize + 1;
        if !self.loaded {
            self.load_mode::<COUNT>(survey, sought.ends);
        }
        self.measure_mode::<COUNT>(road, &mut survey.asked.counts);
        // A mouth keeps off its places' reserves, which the test below sees to, and at a crossroads off its
        // middle by 16 m.
        let off_end = sought.places.map(|place| {
            let radius = survey.places.level_radius(place.kind);
            (if place.kind.is_none() { 32 } else { (radius + 128).min(MARGIN) }) * Q
        });
        // The lowest that a place's own bank may leave at `from` along the link from it, less the wall.
        let bank = |i: usize, from: i64| {
            let band = (from - sought.radius[i] * Q - wall).max(0);
            sought.places[i].height + band / 4 + band * band / (256 * Q)
        };
        let mut tests_open = Walk::default();
        for j in 0..tests {
            let [low, high] = sought.under[j];
            if [low, high] == UNHELD {
                continue;
            }
            let (low, high) = (i64::from(low), i64::from(high));
            let t = j as i64 * 4096 / TESTS;
            let height = road.height_at(t);
            if COUNT {
                survey.asked.counts.heights_held += 1;
            }
            if height - low > cut {
                return false;
            }
            let needs = high - height > cut;
            let on = t * len / whole;
            let (off, _) = road.offset(t);
            let clear = on >= off_end[0] && len - on >= off_end[1];
            let mut over = low.min(bank(0, on)).min(bank(1, len - on));
            let clear = clear
                && (over - height < MOUTH * Q || {
                    if self.alone[j] == 0 {
                        let point = road.point(t);
                        let free = self.free_mode::<COUNT>(survey, road, j, point);
                        self.alone[j] = 1 + u8::from(free);
                    }
                    self.alone[j] == 2
                });
            if clear && over - height >= MOUTH * Q {
                if self.walls[j] == i32::MAX {
                    let land = [-widest, widest].map(|side| {
                        let [x, z] = line.spot(on, off + side);
                        map.land_with(&mut survey.asked.noise, survey.seed, x, z) as i32
                    });
                    if COUNT {
                        survey.asked.counts.wall_lands += 2;
                    }
                    self.walls[j] = land[0].min(land[1]);
                }
                over = over.min(self.walls[j].into());
            }
            let deep = clear && over - height >= MOUTH * Q;
            // Only before a mouth may the cut be half as deep again: the ground on one side has to be deep
            // enough for one, which the check of the mouths below sees to.
            if needs && !deep && high - height > cut * 3 / 2 {
                return false;
            }
            if COUNT {
                survey.asked.counts.walk_tests += 1;
            }
            let mut mouth_checks = 0u32;
            let ended = tests_open.test(
                t,
                needs,
                deep,
                |a, b| self.long(a, b),
                || self.near_a_mouth_mode::<COUNT>(road, t, &mut mouth_checks),
            );
            if COUNT {
                survey.asked.counts.mouth_checks += mouth_checks;
            }
            let Ok(ended) = ended else {
                return false;
            };
            if !ended.is_none_or(|run| self.close_mode::<COUNT>(survey, road, run, most)) {
                return false;
            }
        }
        if !tests_open.end().is_none_or(|run| self.close_mode::<COUNT>(survey, road, run, most)) {
            return false;
        }
        // Deeper than a cut only within 64 m of a mouth, by the road's own length.
        road.bored > 0 && self.deep_near_mouths::<COUNT>(survey, sought, road, tests, cut)
    }

    fn deep_near_mouths<const COUNT: bool>(
        &self,
        survey: &mut Survey,
        sought: &Sought,
        road: &LinkRoad,
        tests: usize,
        cut: i64,
    ) -> bool {
        (0..tests).all(|j| {
            let [_, high] = sought.under[j];
            if sought.under[j] == UNHELD {
                return true;
            }
            let t = j as i64 * 4096 / TESTS;
            if COUNT {
                survey.asked.counts.heights_held += 1;
            }
            road.within(t) >= 0
                || i64::from(high) - road.height_at(t) <= cut
                || self.near_a_mouth_mode::<COUNT>(road, t, &mut survey.asked.counts.mouth_checks)
        })
    }

    /// Whether a mouth of `road` lies within `BEFORE` of the test at `t`, along the road.
    pub(super) fn near_a_mouth_mode<const COUNT: bool>(&self, road: &LinkRoad, t: i64, checked: &mut u32) -> bool {
        #[cfg(any(test, feature = "test-hooks"))]
        let before = if COUNT { *checked } else { 0 };
        let mut mouths = road.bores[..usize::from(road.bored)].iter().flatten();
        let hit = mouths.any(|&mouth| {
            if COUNT {
                *checked += 1;
            }
            self.long(t, mouth.into()).abs() <= BEFORE * Q
        });
        #[cfg(any(test, feature = "test-hooks"))]
        if COUNT {
            let delta = *checked - before;
            if delta > 0 {
                record_mouth_call(road, &self.lengths, t, delta);
            }
        }
        hit
    }

    /// The road's own length from `from` to `to`, both `t` of tests.
    fn long(&self, from: i64, to: i64) -> i64 {
        let at = |t: i64| i64::from(self.lengths[(t * TESTS / 4096) as usize]);
        at(to) - at(from)
    }

    /// Gives a run that has to be bored its bore. False where it may have none.
    fn close_mode<const COUNT: bool>(&mut self, survey: &mut Survey, road: &mut LinkRoad, run: Run, most: i64) -> bool {
        let Some(needs) = run.must else {
            return true;
        };
        let slot = usize::from(road.bored);
        if slot == MAX_BORES {
            return false;
        }
        let mut tried = self.tried;
        let mut bore_counts = Counts::NONE;
        let found = bore_of_mode::<COUNT>(
            [run.low, run.high],
            needs,
            |a, b| self.long(a, b),
            most,
            &mut tried,
            &mut bore_counts,
            |bore| {
                road.bores[slot] = bore.map(|t| t as i32);
                road.bored = slot as u8 + 1;
                let holds = self.covered_mode::<COUNT>(survey, road, bore);
                road.bored = slot as u8;
                holds
            },
        );
        if COUNT {
            let counts = &mut survey.asked.counts;
            counts.bore_runs += bore_counts.bore_runs;
            counts.bore_grow_steps += bore_counts.bore_grow_steps;
            counts.bore_tries += bore_counts.bore_tries;
            counts.cover_rejected += bore_counts.cover_rejected;
        }
        self.tried = tried;
        road.bored += u8::from(found.is_some());
        found.is_some()
    }

    /// Whether the ground as it will be covers the bore that `road` has from `bore`'s first `t` to its
    /// second.
    #[cfg(test)]
    pub(super) fn covered(&self, survey: &mut Survey, road: &LinkRoad, bore: [i64; 2]) -> bool {
        self.covered_mode::<{ super::COUNT_DEFAULT }>(survey, road, bore)
    }

    pub(super) fn covered_mode<const COUNT: bool>(&self, survey: &mut Survey, road: &LinkRoad, bore: [i64; 2]) -> bool {
        #[cfg(any(test, feature = "test-hooks"))]
        if COUNT {
            record_cover_call(road, bore);
        }
        let kind = &survey.map.roads[usize::from(road.kind)];
        let (map, seed, square) = (survey.map, survey.seed, survey.square);
        let noise = &mut survey.asked.noise;
        let (looked, grounds, cols, advances, holds) = covers_mode::<COUNT>(road, kind, bore, |at, near| {
            self.ground_with(noise, (map, seed), square, road, at, near)
        });
        if COUNT {
            let counts = &mut survey.asked.counts;
            counts.nodes_looked += looked;
            counts.cover_lands += grounds;
            counts.nodes_shaped += grounds;
            counts.strip_cols += cols;
            counts.strip_advances += advances;
        }
        holds
    }

    /// The ground at the node `at` voxels from the square's corner, as the cover reads it: what `road`
    /// and the nine places round the node's own square make of it. No other road reaches it.
    #[cfg(test)]
    pub(super) fn ground(&self, map: &super::Map, seed: u64, square: Square, road: &LinkRoad, at: [i64; 2]) -> i64 {
        let world = [0, 1].map(|i| square[i] * SQUARE + at[i]);
        let own = world.map(|at| at.div_euclid(SQUARE));
        let places = self.places_round(own);
        super::ground::foot_with(
            &mut super::noise::Uncached,
            map,
            seed,
            world,
            at.map(|at| at * Q),
            places,
            std::slice::from_ref(road),
        )
        .ground
    }

    fn ground_with(
        &self,
        src: &mut impl super::noise::Source,
        (map, seed): (&super::Map, u64),
        square: Square,
        road: &LinkRoad,
        at: [i64; 2],
        near: Near,
    ) -> i64 {
        let world = [0, 1].map(|i| square[i] * SQUARE + at[i]);
        let own = world.map(|at| at.div_euclid(SQUARE));
        let places = self.places_round(own);
        super::ground::foot_with_near(src, (map, seed), world, at.map(|at| at * Q), places, road, near).ground
    }
}

/// Captures actual generator calls made during counted (`COUNT = true`) worst-batch calibration and
/// profile preparation. Compiled out of `COUNT = false` instantiations and normal builds.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Default)]
pub(super) struct CallCapture {
    pub mouth_calls: Vec<(LinkRoad, Box<[i32; HELD]>, i64, u32)>,
    pub link_calls: Vec<(NearLink, [i32; 2])>,
    pub cover_calls: Vec<(usize, LinkRoad, [i64; 2])>,
    pub current_link: usize,
    pub want_mouths: bool,
    pub want_links: bool,
    pub want_covers: bool,
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    static CAPTURE: RefCell<Option<CallCapture>> = const { RefCell::new(None) };
}

#[cfg(any(test, feature = "test-hooks"))]
pub(super) fn with_capture<R>(cap: CallCapture, f: impl FnOnce() -> R) -> (R, CallCapture) {
    struct Guard(Option<CallCapture>);
    impl Drop for Guard {
        fn drop(&mut self) {
            CAPTURE.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let prev = CAPTURE.with(|slot| slot.borrow_mut().replace(cap));
    let _guard = Guard(prev);
    let result = f();
    let taken = CAPTURE.with(|slot| slot.borrow_mut().take()).expect("active capture");
    (result, taken)
}

#[cfg(any(test, feature = "test-hooks"))]
pub(super) fn set_capture_link(idx: usize) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut() {
            cap.current_link = idx;
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_mouth_call(road: &LinkRoad, lengths: &[i32; HELD], t: i64, delta: u32) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && cap.want_mouths
        {
            cap.mouth_calls.push((*road, Box::new(*lengths), t, delta));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_link_call(link: NearLink, point: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && cap.want_links
        {
            let pt = point.map(|v| i32::try_from(v).expect("tunnel test point fits i32"));
            cap.link_calls.push((link, pt));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_cover_call(road: &LinkRoad, bore: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && cap.want_covers
        {
            let link = cap.current_link;
            cap.cover_calls.push((link, *road, bore));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::costliest::CASES;
    use crate::world::map::route::Routing;
    use crate::world::map::{Asked, NearLinks};

    fn check_near_link(link: &NearLink, seed: u64) {
        let [ax, az] = link.axis.map(i64::from);
        let [atx, atz] = link.at.map(|v| i64::from(v) * Q);
        let (len, long, open, sdiv) =
            (i64::from(link.len), i64::from(link.stage), 2 * LANE * Q, i64::from(link.slant_div));
        // Point from (along, across) in link frame, exact up to rounding.
        let at_frame = |along: i64, across: i64| -> [i64; 2] {
            [atx + ((ax * along - az * across) / len), atz + ((az * along + ax * across) / len)]
        };
        let limits = [1, CLEAR * Q, CLEAR * Q + 10_000];
        let mut points: Vec<[i64; 2]> = Vec::new();
        for &lim in &limits {
            // Start end, far end, and both parallel corridor walls.
            for d in [-2, -1, 0, 1, 2] {
                points.push(at_frame(-lim + d, 0));
                points.push(at_frame(len + lim + d, 0));
                let side = SIDE_LANES * LANE * Q + lim + d;
                points.push(at_frame(len / 2, side));
                points.push(at_frame(len / 2, -side));
            }
            // Both slanted end-tapers on both sides of the axis.
            for &s in &[0, len / 8, len / 4, len / 2, 3 * len / 4, len] {
                let crit = (s * open + lim * sdiv) / long;
                for d in [-3, -1, 0, 1, 3] {
                    points.push(at_frame(s, crit + d));
                    points.push(at_frame(s, -(crit + d)));
                    points.push(at_frame(len - s, crit + d));
                    points.push(at_frame(len - s, -(crit + d)));
                }
            }
        }
        // Extreme world's-end-scale relative coordinates and drawn points.
        for &big in &[-10_000 * Q, -1, 0, 1, 10_000 * Q] {
            points.push([big, -big]);
            points.push([big, big]);
        }
        for i in 0..120_i64 {
            let h0 = noise::draw(seed, 901, [i, 0]) as i64;
            let h1 = noise::draw(seed, 902, [i, 1]) as i64;
            let dx = (h0.rem_euclid(4096 * Q)) - 2048 * Q;
            let dz = (h1.rem_euclid(4096 * Q)) - 2048 * Q;
            points.push([atx + dx, atz + dz]);
        }
        for pt in points {
            let want = link.off_plain(pt);
            assert_eq!(link.off(pt), want, "off mismatch at {pt:?}");
            for &lim in &limits {
                assert_eq!(
                    link.off_at_least(pt, lim),
                    want >= lim,
                    "off_at_least({pt:?}, {lim}) mismatch (off={want})"
                );
            }
        }
    }

    fn check_synthetic_free_edges(survey: &mut Survey) {
        let mut road = LinkRoad {
            ends: [[0, 0], [3, 0]],
            start: [0, 0],
            axis: [1920, 0],
            len: 1920 * Q as i32,
            stages: 30,
            ..LinkRoad::NONE
        }
        .with_line();
        // Curved road swinging ±2 lanes/stage to maximize half_arc and test tight stage-mask boundaries.
        for i in 1..=30 {
            road.side[i] = match i % 8 {
                1 | 7 => 2,
                2 | 6 => 4,
                3 | 5 => 6,
                4 => 8,
                _ => 0,
            };
        }
        road.finish_aabb();
        let mut tunnels = Box::new(Tunnels::new());
        let mut counts = Counts::NONE;
        tunnels.start_mode::<false>(&mut counts);
        tunnels.rect = Rect { low: [-1, -1], high: [1, 1] };
        tunnels.loaded = true;
        tunnels.measure_mode::<false>(&road, &mut counts);

        // Place synthetic NearLinks at exact CLEAR * Q ± 1 from stage start, midpoint, and last test.
        let targets = [
            road.point(8 * 512),      // stage 1 start
            road.point(12 * 512),     // stage 1 mid
            road.point(15 * 512),     // stage 1 last
            road.point(30 * 8 * 512), // final stage endpoint j = stages * 8
        ];
        let mut n = 0usize;
        for pt in targets {
            let base_x = pt[0] / Q;
            for delta in [-1_i64, 0, 1] {
                let target_z = pt[1] + (SIDE_LANES * LANE * Q + CLEAR * Q + delta);
                let line = Line::between([base_x - 256, target_z / Q], [base_x + 256, target_z / Q]);
                let mut nl = NearLink::of(&line, [0, 0]);
                // Shift `at[1]` within 1 voxel so point hits exact boundary around CLEAR * Q.
                nl.at[1] = (target_z.div_euclid(Q)) as i32;
                tunnels.links[n] = nl;
                n += 1;
            }
        }
        tunnels.link_count = n;

        // Place synthetic reserves at exact limit^2 ± 1, axis edges, both signs, and a crossroads.
        let p_test = road.point(4 * 512);
        let lim = (48 + 128 + FOOTPRINT + BETWEEN) * Q;
        let places_cfg: [(i64, i64, bool); 9] = [
            (lim - 1, 0, false),
            (lim, 0, false),
            (lim + 1, 0, false),
            (0, -(lim - 1), false),
            (0, -lim, false),
            (0, -(lim + 1), false),
            // Diagonal: floor(sqrt(dx^2 + dz^2)) == lim - 1 vs lim.
            (lim * 3 / 5, lim * 4 / 5, false),
            (lim * 3 / 5 - 1, lim * 4 / 5, false),
            (0, 0, true), // crossroads has no reserve
        ];
        for (slot, (dx, dz, crossroads)) in tunnels.places.iter_mut().zip(places_cfg) {
            *slot = ListPlace {
                at: [(p_test[0] + dx) as i32, (p_test[1] + dz) as i32],
                height: 0,
                level_radius: 48,
                crossroads,
            };
        }

        // Check in reverse order (including j = stages * 8) to exercise lazy stage mask in any order.
        let tests = usize::from(road.stages) * TESTS as usize + 1;
        for j in (0..tests).rev() {
            let pt = road.point(j as i64 * 512);
            assert_eq!(
                tunnels.free_mode::<false>(survey, &road, j, pt),
                tunnels.free_plain(pt),
                "synthetic free_mode mismatch at j={j}"
            );
        }
    }

    #[test]
    fn fast_free_and_near_link_match_plain() {
        // Synthetic links across all orientations, lengths (4..=59 stages), and coordinates.
        let synth = [
            Line::between([0, 0], [1024, 0]),
            Line::between([0, 0], [-1024, 0]),
            Line::between([0, 0], [0, -1024]),
            Line::between([-500, 700], [1300, -650]),
            Line::between([100, 100], [356, 228]),
            Line::between([-10_000, 9_000], [-6_224, 9_000]),
        ];
        for (i, line) in synth.iter().enumerate() {
            check_near_link(&NearLink::of(line, [0, 0]), 500 + i as u64);
        }

        // Real links and every tunnel test on CASES[2] (full load_mode + measure_mode + free_mode).
        let case = &CASES[2];
        let map = case.content.map();
        let (mut asked, mut near, mut routing, mut tunnels) =
            (Box::new(Asked::new()), NearLinks::NONE, Box::new(Routing::new()), Box::new(Tunnels::new()));
        let mut survey = Survey::new(&map, case.seed, case.square, &mut asked).expect("places");
        survey.near_links(&mut near);
        let costs = map.way.expect("way");
        let corner = case.square.map(|n| n * SQUARE);
        let mut checked_links = 0usize;
        let mut checked_tests = 0usize;
        for &ends in near.as_slice() {
            let places = ends.map(|sq| survey.place(sq));
            let line = Line::between(places[0].at, places[1].at);
            survey.sample_way_lands_mode::<false>(&line, &mut routing);
            let mut road = LinkRoad {
                ends: ends.map(|e| e.map(|v| v as i32)),
                start: [0, 1].map(|i| ((places[0].at[i] - corner[i]) * Q) as i32),
                axis: line.axis.map(|v| v as i16),
                len: line.len as i32,
                stages: line.stages as u8,
                ..LinkRoad::NONE
            }
            .with_line();
            let mut dummy = Counts::NONE;
            routing.way_mode::<false>(&line, &costs, 0, 0, &mut road.side, &mut dummy);
            tunnels.start_mode::<false>(&mut dummy);
            tunnels.load_mode::<false>(&mut survey, ends);
            tunnels.measure_mode::<false>(&road, &mut dummy);
            if checked_links < 6 && tunnels.link_count > 0 {
                check_near_link(&tunnels.links[0], 700 + checked_links as u64);
                checked_links += 1;
            }
            let tests = line.stages * TESTS as usize + 1;
            for j in 0..tests {
                let pt = road.point(j as i64 * (4096 / TESTS));
                assert_eq!(
                    tunnels.free_mode::<false>(&mut survey, &road, j, pt),
                    tunnels.free_plain(pt),
                    "real free_mode mismatch on {ends:?} j={j}"
                );
                checked_tests += 1;
            }
        }
        assert!(checked_tests > 1000, "too few real tunnel tests checked: {checked_tests}");
        check_synthetic_free_edges(&mut survey);
    }

    #[test]
    fn fast_measure_matches_plain() {
        let mut fast = Box::new(Tunnels::new());
        let mut plain = Box::new(Tunnels::new());
        let mut check_road = |road: &LinkRoad, label: &str| {
            let mut counts = Counts::NONE;
            fast.start_mode::<true>(&mut counts);
            fast.measure_mode::<true>(road, &mut counts);
            plain.measure_plain(road);
            let tests = usize::from(road.stages) * TESTS as usize + 1;
            assert_eq!(fast.lengths[..tests], plain.lengths[..tests], "measure mismatch on {label}");
            assert_eq!(counts.measure_speeds, tests as u32, "measure_speeds count on {label}");
        };

        // Synthetic edge roads: shortest (4 stages, straight & steep zigzag) and longest (59 stages).
        for &(stages, len, zigzag) in &[
            (4u8, 256 * Q as i32, false),
            (4u8, 256 * Q as i32, true),
            (59u8, 3776 * Q as i32, false),
            (59u8, 3776 * Q as i32, true),
        ] {
            let mut road = LinkRoad { len, stages, ..LinkRoad::NONE }.with_line();
            if zigzag {
                for i in 1..=usize::from(stages) {
                    road.side[i] = match i % 4 {
                        1 | 3 => 2,
                        2 => 4,
                        _ => 0,
                    };
                }
            }
            check_road(&road, &format!("synth stages={stages} zigzag={zigzag}"));
        }

        // All real roads across CASES[..3].
        let mut checked = 0usize;
        for case in &CASES[..3] {
            let map = case.content.map();
            let (mut builder, mut list) =
                (Box::new(crate::world::map::Builder::new()), Box::new(crate::world::map::List::new()));
            builder.build_uncounted(&map, case.seed, case.square, &mut list);
            for road in &list.roads[..list.road_count] {
                check_road(road, &format!("case {:?} {:?}", case.square, road.ends));
                checked += 1;
            }
        }
        assert!(checked >= 9, "too few real roads checked: {checked}");
    }
}
