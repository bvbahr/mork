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
    BORE_CROWN, BORE_SIDE, Counts, LANE, MARGIN, MAX_BORES, MAX_HALF_WIDTH, NODE, PARTNERS, Place, Q, Rect, Road,
    SIDE_LANES, SQUARE, STAGE, STATIONS, Square, Survey, TESTS,
};

/// The rock over the crown from a mouth's middle on, and beside the bore, in voxels.
pub(super) const COVER: i64 = 8;
/// The land a test needs over the road to be bored: the crown, the cover and 2 m for bumps and push.
pub(super) const MOUTH: i64 = BORE_CROWN + COVER + 4;
/// The shortest tunnel, in voxels: 7 m behind each mouth, and a whole cell of the room between them.
pub(super) const LEAST: i64 = 36;
/// The most tunnel one link may try, in voxels, over all kinds and both tries of each bore.
pub(super) const TRIED: i64 = 600;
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
pub(super) const STRIP_REACH: i64 = BORE_SIDE + COVER + 6;

/// Per-try bounds on one `strip` / `covers` walk of measured length `L` voxels (`L_q = L * Q`),
/// from the 56-voxel strip on the 4-voxel lattice widened by a cell's half-diagonal (`2 * sqrt(2)`)
/// with at most 2 misses per column and bend radius `>= 232` voxels:
/// - columns iterated: `cols <= L / 4 + 15.25` (`4 * Q * cols <= L_q + 61 * Q`)
/// - nodes kept (and grounds read): `kept <= 4 * L + 25` (`Q * kept <= 4 * L_q + 25 * Q`)
/// - nodes looked at: `looked <= 5 * L + 75` (`Q * looked <= 5 * L_q + 75 * Q`)
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_COLS_DEN: u32 = 4;
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_COLS_BASE_NUM: u32 = 61;
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_KEPT_PER_V: u32 = 4;
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_KEPT_BASE: u32 = 25;
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_LOOKED_PER_V: u32 = 5;
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const TRY_LOOKED_BASE: u32 = 75;

// The kept and looked-at bounds hold for every try, from `LEAST` on. A node that `strip` keeps, or drops
// past a mouth, lies within its width and `ROUNDING` of the bore's own arc, and at most a voxel and
// `ROUNDING` past either mouth; the cells round such nodes, 2 voxels to each side, cover no node twice
// (task/map-squares, PROOFS.md 2). In 256ths, so their area is in 256ths squared.
#[cfg(any(test, feature = "test-hooks"))]
const _: () = {
    const ROUNDING: i64 = 12;
    // A cell's half diagonal, rounded up.
    const CELL: i64 = (2 * (NODE / 2 * Q) * (NODE / 2 * Q)).isqrt() + 1;
    const ACROSS: i64 = (MAX_HALF_WIDTH + STRIP_REACH) * Q + ROUNDING + CELL;
    const PAST: i64 = Q + ROUNDING + CELL;
    let node = NODE * NODE * Q;
    let shortest = LEAST * Q;
    let area = 2 * ACROSS * shortest + 4 * ACROSS * PAST;
    let kept = node * (TRY_KEPT_PER_V as i64 * shortest + TRY_KEPT_BASE as i64 * Q);
    // Beside them, two nodes a column that end the walk to its side.
    let cols = (shortest + TRY_COLS_BASE_NUM as i64 * Q) / TRY_COLS_DEN as i64;
    let looked = node * (TRY_LOOKED_PER_V as i64 * shortest + TRY_LOOKED_BASE as i64 * Q);
    assert!(area <= kept && area + 2 * node * cols <= looked);
    // And a longer try has more room under them still.
    assert!(2 * ACROSS <= node * TRY_KEPT_PER_V as i64);
    assert!(2 * ACROSS + 2 * node / TRY_COLS_DEN as i64 <= node * TRY_LOOKED_PER_V as i64);
};

/// Sums the per-try cover bounds over the most tries a link may make (`MAX_ROADS * bores * 2` tries
/// whose measured lengths total at most `tried` voxels): `(cols, kept, looked)`.
#[cfg(any(test, feature = "test-hooks"))]
pub(super) const fn link_cover_bounds(tried: u32, bores: u32) -> (u32, u32, u32) {
    let attempts = super::MAX_ROADS as u32 * bores * 2;
    let cols = (tried + TRY_COLS_BASE_NUM * attempts) / TRY_COLS_DEN;
    let kept = TRY_KEPT_PER_V * tried + TRY_KEPT_BASE * attempts;
    let looked = TRY_LOOKED_PER_V * tried + TRY_LOOKED_BASE * attempts;
    (cols, kept, looked)
}

/// The most squares whose places' reserves one link's tunnels keep off (`bore_places`, 5 by 4).
pub(super) const PLACES: usize = 5 * 4;
/// The most links between the squares whose links they keep off (`bore_origins`, 7 by 6): the links make a
/// plane graph without triangles, which has at most twice as many as its places, less four.
pub(super) const NEAR: usize = 2 * 7 * 6 - 4;
/// 64-bit words per per-stage near-link bitmask (`128 >= NEAR = 80`, claiming no cap below `NEAR`).
const STAGE_WORDS: usize = 2;
const _: () = assert!(NEAR <= STAGE_WORDS * 64 && STATIONS - 1 <= 64);

// Why `bore_places` (+1) and `bore_origins` (+2) miss no reserve, cover neighbour or near link:
//
// 1. Every `road.point(t)` of link `[a, b]` lies within `SIDE_LANES * LANE + 1` voxels of `[p_a, p_b]`,
//    and every cover-strip node within `SIDE_LANES * LANE + MAX_HALF_WIDTH + STRIP_REACH + 2` voxels, both
//    strictly under `MARGIN`, so all stay inside `spanning(a, b, 0)`. Thus `places_round` (±1) stays inside
//    `bore_places = spanning(a, b, 1)`, and any place outside `bore_places` lies at least
//    `SQUARE + 2 * MARGIN - SIDE_LANES * LANE - 1` away on some axis, past `MARGIN + FOOTPRINT + BETWEEN`.
// 2. Any link `[c, d]` with an end outside `bore_origins = spanning(a, b, 2)` has WLOG `c[0] <= lo[0] - 3`.
//    Every partner offset has `|off| <= 2` and `|off[i]| == 2 => |off[1 - i]| == 1`:
//    - If `d[0] <= lo[0] - 2`, segment `[p_c, p_d]` lies at least `u2` from `p`, so
//      `off(p) >= (u2 / sqrt(2) - SIDE_LANES * LANE - 1) * Q >= CLEAR * Q`.
//    - If `c[0] == lo[0] - 3` and `d[0] == lo[0] - 1`, then `|d[1] - c[1]| == 1`, so the link's axis angle
//      `|beta|` (`tan <= dz_max / dx_min`) and end-taper angle `alpha` (`tan <= open / min_long`) satisfy
//      `alpha + |beta| < 90 deg` (`open * dz_max < min_long * dx_min`). At the far end `p_d`,
//      `(p - p_d)_x >= u1` forces `max(along - len, slant(len - along)) >= (u1 / sqrt(2) - 2) * Q >= CLEAR * Q`.
const _: () = {
    let (mut max_major, mut max_minor, mut i) = (0i64, 0i64, 0usize);
    while i < PARTNERS.len() {
        let (ax, az) = (PARTNERS[i][0].abs(), PARTNERS[i][1].abs());
        let (hi, lo) = if ax >= az { (ax, az) } else { (az, ax) };
        assert!(hi <= 2);
        if hi == 2 {
            assert!(lo == 1);
        }
        if hi > max_major {
            max_major = hi;
        }
        if lo > max_minor {
            max_minor = lo;
        }
        i += 1;
    }
    assert!((max_major + 3) as usize * (max_minor + 3) as usize == PLACES);
    assert!(2 * (max_major + 5) as usize * (max_minor + 5) as usize - 4 == NEAR);

    assert!(SIDE_LANES * LANE + MAX_HALF_WIDTH + STRIP_REACH + 2 < MARGIN);
    let u2 = SQUARE + 2 * MARGIN - SIDE_LANES * LANE - 2;
    assert!(u2 > MARGIN + FOOTPRINT + BETWEEN);

    let side_clear = CLEAR + SIDE_LANES * LANE + 1;
    assert!(u2 * u2 >= 2 * side_clear * side_clear);

    let dx_min = SQUARE + 2 * MARGIN;
    let dz_max = 2 * SQUARE - 2 * MARGIN;
    let min_long = (STAGE * Q * dx_min) / (dx_min + STAGE / 2);
    let open = 2 * LANE * Q;
    assert!(open * dz_max < min_long * dx_min);
    let u1 = 2 * MARGIN - SIDE_LANES * LANE - 3;
    let taper_clear = CLEAR + 2;
    assert!(u1 * u1 >= 2 * taper_clear * taper_clear);
};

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

    /// Whether both ends of this link lie within three squares of `square`, the point's own square.
    #[inline]
    pub(super) fn ends_near(&self, square: Square) -> bool {
        let near = |end: [i32; 2], axis: [i16; 2]| {
            (0..2).all(|i| {
                let end = i64::from(end[i]) + i64::from(axis[i]);
                (end.div_euclid(SQUARE) - square[i]).abs() <= 3
            })
        };
        near(self.at, [0; 2]) && near(self.at, self.axis)
    }

    /// Full per-link clearance check of `Tunnels::free_mode`: returns `true` when either end lies past
    /// three squares of `square`, or `off(point) >= limit`. Shared with the `link_tests` make-up.
    #[inline]
    pub(super) fn check_clear(&self, square: Square, point: [i64; 2], limit: i64) -> bool {
        !self.ends_near(square) || self.off_at_least(point, limit)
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

/// Whether `point` lies clear of `place`'s underground reserve. Shared with the `reserve_tests` make-up.
#[inline]
pub(super) fn reserve_clear(place: &ListPlace, point: [i64; 2]) -> bool {
    let Some(reserve) = reserve(place) else {
        return true;
    };
    let [dx, dz] = [0, 1].map(|i| i64::from(place.at[i]) - point[i]);
    let limit = (reserve + FOOTPRINT + BETWEEN) * Q;
    dx.abs() >= limit || dz.abs() >= limit || dx * dx + dz * dz >= limit * limit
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
    /// Scratch for `has_room_cell`, kept in `Builder` rather than on the stack.
    pub(super) room: RoomWindow,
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

/// The nodes an axis of the window in which `has_room_cell` seeks a cell, and how many of them lie before
/// the node at or under the bore's middle.
pub(super) const ROOM_NODES: usize = 8;
const ROOM_BACK: usize = 3;
/// `[floor, top]` voxel levels of the window's nodes, `[i32::MAX, i32::MIN]` outside the room.
pub(super) type RoomWindow = [[[i32; 2]; ROOM_NODES]; ROOM_NODES];

/// Whether `bore` holds a whole `NODE × NODE` lattice cell of room: four corners with
/// `near.away <= (half_width + BORE_SIDE) * Q` and `inside >= 14 * Q` that share at least `NODE`
/// voxels of air between their highest floor and lowest crown. Reads no land.
#[cfg(test)]
pub(super) fn has_room_cell(room: &mut RoomWindow, road: &LinkRoad, half_width: i64, bore: [i64; 2]) -> bool {
    has_room_cell_mode::<false>(room, road, half_width, bore, &mut 0)
}

/// `has_room_cell`, adding its `near` calls to `nears` where it counts: 4 for the cell that holds the
/// bore's middle, and where that one fails, the other 60 of the window.
///
/// A long bore has its room in that first cell. Where it has not, the bore is so short that every node of
/// its room lies under 16 voxels from the middle, so inside the window (task/map-squares, PROOFS.md 5).
pub(super) fn has_room_cell_mode<const COUNT: bool>(
    room: &mut RoomWindow,
    road: &LinkRoad,
    half_width: i64,
    bore: [i64; 2],
    nears: &mut u32,
) -> bool {
    let mid = road.point((bore[0] + bore[1]) / 2);
    let first = mid.map(|v| (v.div_euclid(NODE * Q) - ROOM_BACK as i64) * NODE);
    let reach = (half_width + BORE_SIDE) * Q;
    let mut levels = |ix: usize, iz: usize| {
        if COUNT {
            *nears += 1;
        }
        let at = [first[0] + ix as i64 * NODE, first[1] + iz as i64 * NODE].map(|v| v * Q);
        match road.near(at) {
            Some(near) if near.away <= reach && road.inside(bore, near.stage) >= 14 * Q => {
                let floor = (near.height + NODE * Q - 1).div_euclid(NODE * Q) * NODE;
                let top = (near.height + BORE_CROWN * Q).div_euclid(NODE * Q) * NODE;
                [floor as i32, top as i32]
            }
            _ => [i32::MAX, i32::MIN],
        }
    };
    let cell = |room: &RoomWindow, ix: usize, iz: usize| {
        let c = [room[ix][iz], room[ix + 1][iz], room[ix][iz + 1], room[ix + 1][iz + 1]];
        c.iter().all(|&[fl, _]| fl != i32::MAX) && {
            let floor = c.iter().map(|&[fl, _]| fl).max().unwrap_or(i32::MAX);
            let top = c.iter().map(|&[_, tp]| tp).min().unwrap_or(i32::MIN);
            i64::from(floor) + NODE <= i64::from(top)
        }
    };
    let own = ROOM_BACK..=ROOM_BACK + 1;
    for ix in own.clone() {
        for iz in own.clone() {
            room[ix][iz] = levels(ix, iz);
        }
    }
    if cell(room, ROOM_BACK, ROOM_BACK) {
        return true;
    }
    for (ix, row) in room.iter_mut().enumerate() {
        for (iz, slot) in row.iter_mut().enumerate() {
            if !(own.contains(&ix) && own.contains(&iz)) {
                *slot = levels(ix, iz);
            }
        }
    }
    (0..ROOM_NODES - 1).any(|ix| (0..ROOM_NODES - 1).any(|iz| cell(room, ix, iz)))
}

/// The bore of a run of tests from `low` to `high` that has to hold `must`, or `None` where neither try
/// holds. It first reaches as far to both sides as the run and `most` allow, since a mouth is best where
/// the cut before it is shallow, and then as little as it may (growing by at most two extra tests, one at
/// a time, if the shortest candidate lacks a whole room cell). A bore without a room cell is not tried,
/// and no bore is asked for a room cell twice. `long` is the road's own length between two `t`, and `tried`
/// what the link has tried, which each try is added to before `holds` tests it.
#[cfg(test)]
pub(super) fn bore_of(
    bounds: [i64; 2],
    must: (i64, i64),
    long: impl Fn(i64, i64) -> i64,
    limit: i64,
    tried: &mut i64,
    mut has_room: impl FnMut([i64; 2]) -> bool,
    mut holds: impl FnMut([i64; 2]) -> bool,
) -> Option<[i64; 2]> {
    let mut counts = Counts::NONE;
    bore_of_mode::<false, ()>(
        bounds,
        must,
        long,
        limit,
        tried,
        &mut counts,
        &mut (),
        |(), bore| has_room(bore),
        |(), bore| holds(bore),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn bore_of_mode<const COUNT: bool, S>(
    [low, high]: [i64; 2],
    (first, last): (i64, i64),
    long: impl Fn(i64, i64) -> i64,
    most: i64,
    tried: &mut i64,
    counts: &mut Counts,
    state: &mut S,
    mut has_room: impl FnMut(&mut S, [i64; 2]) -> bool,
    mut holds: impl FnMut(&mut S, [i64; 2]) -> bool,
) -> Option<[i64; 2]> {
    if COUNT {
        counts.bore_runs += 1;
    }
    let step = 4096 / TESTS;
    let (shortest, allowed) = (LEAST * Q, TRIED * Q);
    if long(first, last) > most {
        return None;
    }
    let grown = grow_to_limit::<COUNT>([low, high], (first, last), &long, most.min(allowed - *tried), step, counts);
    let mut asked_grown: Option<([i64; 2], bool)> = None;
    let grown_len = long(grown[0], grown[1]);
    if grown_len >= shortest && grown_len <= most && *tried + grown_len <= allowed {
        if COUNT {
            counts.room_checks += 1;
        }
        let ok = has_room(state, grown);
        asked_grown = Some((grown, ok));
        if ok {
            *tried += grown_len;
            if COUNT {
                counts.bore_tries += 1;
            }
            if holds(state, grown) {
                return Some(grown);
            }
            if COUNT {
                counts.cover_rejected += 1;
            }
        }
    }
    // A test at a time, one side and then the other, until it is long enough, then at most two more
    // single-test steps if it still lacks a whole cell of room.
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
    let mut short_ok = false;
    for extra in 0..=2 {
        let bore = [from, to];
        let length = long(from, to);
        if length < shortest || length > most || *tried + length > allowed {
            break;
        }
        let ok = match asked_grown {
            Some((asked, result)) if asked == bore => result,
            _ => {
                if COUNT {
                    counts.room_checks += 1;
                }
                has_room(state, bore)
            }
        };
        if ok {
            short_ok = true;
            break;
        }
        if extra == 2 || !grow_one(&mut from, &mut to, low, high, step, extra == 0) {
            break;
        }
        if COUNT {
            counts.bore_grow_steps += 1;
        }
    }
    let short = [from, to];
    if short_ok && asked_grown != Some((short, true)) {
        let length = long(short[0], short[1]);
        *tried += length;
        if COUNT {
            counts.bore_tries += 1;
        }
        if holds(state, short) {
            return Some(short);
        }
        if COUNT {
            counts.cover_rejected += 1;
        }
    }
    None
}

fn grow_to_limit<const COUNT: bool>(
    [low, high]: [i64; 2],
    (mut from, mut to): (i64, i64),
    long: impl Fn(i64, i64) -> i64,
    most: i64,
    step: i64,
    counts: &mut Counts,
) -> [i64; 2] {
    // One rule for growth: as far as the run, the longest and what is left to try allow.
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
            return [from, to];
        }
    }
}

fn grow_one(from: &mut i64, to: &mut i64, low: i64, high: i64, step: i64, left_first: bool) -> bool {
    if left_first && *from > low {
        *from -= step;
        true
    } else if !left_first && *to < high {
        *to += step;
        true
    } else if *from > low {
        *from -= step;
        true
    } else if *to < high {
        *to += step;
        true
    } else {
        false
    }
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
            room: [[[0; 2]; ROOM_NODES]; ROOM_NODES],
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
            #[cfg(any(test, feature = "test-hooks"))]
            if COUNT {
                record_look_call(*link, mid, limit);
            }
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
    /// corridor with its banks and no place's reserve within its footprint. A link that comes so near lies
    /// inside `bore_origins` (at most 7 by 6 squares), and `ends_near` keeps the 3-square end test per point.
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
                if COUNT {
                    if !link.ends_near(square) {
                        continue;
                    }
                    counts.link_tests += 1;
                    #[cfg(any(test, feature = "test-hooks"))]
                    record_link_call(*link, point);
                    if !link.off_at_least(point, CLEAR * Q) {
                        return false;
                    }
                } else if !link.check_clear(square, point, CLEAR * Q) {
                    return false;
                }
            }
        }
        let holds = ((self.rect.high[0] - self.rect.low[0] + 1) * (self.rect.high[1] - self.rect.low[1] + 1)) as usize;
        self.places[..holds].iter().all(|place| {
            if place.crossroads {
                return true;
            }
            if COUNT {
                counts.reserve_tests += 1;
                #[cfg(any(test, feature = "test-hooks"))]
                record_reserve_call(*place, point);
            }
            reserve_clear(place, point)
        })
    }

    /// The length of the road's own line to each test: over each eighth of a stage no more than the mean of
    /// its speeds at both ends, since its slope is linear between.
    pub(super) fn measure_mode<const COUNT: bool>(&mut self, road: &LinkRoad, counts: &mut Counts) {
        if self.measured {
            return;
        }
        let long = i64::from(road.len) / i64::from(road.stages) + 1;
        let speed = |j: usize| {
            let (_, slant) = road.offset(j as i64 * 4096 / TESTS);
            (long * long + slant * slant).isqrt() + 1
        };
        self.lengths[0] = 0;
        for j in 1..=usize::from(road.stages) * TESTS as usize {
            let part = (speed(j - 1) + speed(j) + 2 * TESTS - 1) / (2 * TESTS);
            self.lengths[j] = self.lengths[j - 1] + part as i32;
            if COUNT {
                counts.measure_speeds += 2;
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
        long_of(&self.lengths, from, to)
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
        let half_width = survey.map.roads[usize::from(road.kind)].half_width;
        let Self { places, rect, lengths, room, tried, .. } = self;
        let rect = *rect;
        let mut tried_now = *tried;
        let mut bore_counts = Counts::NONE;
        let found = bore_of_mode::<COUNT, LinkRoad>(
            [run.low, run.high],
            needs,
            |a, b| long_of(lengths, a, b),
            most,
            &mut tried_now,
            &mut bore_counts,
            road,
            |road, bore| {
                #[cfg(any(test, feature = "test-hooks"))]
                if COUNT {
                    record_room_call(road, half_width, bore);
                }
                has_room_cell_mode::<COUNT>(room, road, half_width, bore, &mut 0)
            },
            |road, bore| {
                road.bores[slot] = bore.map(|t| t as i32);
                road.bored = slot as u8 + 1;
                let holds = covered_with::<COUNT>(places, rect, survey, road, bore);
                road.bored = slot as u8;
                holds
            },
        );
        if COUNT {
            let counts = &mut survey.asked.counts;
            counts.bore_runs += bore_counts.bore_runs;
            counts.bore_grow_steps += bore_counts.bore_grow_steps;
            counts.room_checks += bore_counts.room_checks;
            counts.bore_tries += bore_counts.bore_tries;
            counts.cover_rejected += bore_counts.cover_rejected;
        }
        *tried = tried_now;
        road.bored += u8::from(found.is_some());
        found.is_some()
    }

    /// Whether the ground as it will be covers the bore that `road` has from `bore`'s first `t` to its
    /// second.
    #[cfg(test)]
    pub(super) fn covered(&self, survey: &mut Survey, road: &LinkRoad, bore: [i64; 2]) -> bool {
        covered_with::<{ super::COUNT_DEFAULT }>(&self.places, self.rect, survey, road, bore)
    }

    /// The ground at the node `at` voxels from the square's corner, as the cover reads it: what `road`
    /// and the nine places round the node's own square make of it. No other road reaches it.
    #[cfg(test)]
    pub(super) fn ground(&self, map: &super::Map, seed: u64, square: Square, road: &LinkRoad, at: [i64; 2]) -> i64 {
        let world = [0, 1].map(|i| square[i] * SQUARE + at[i]);
        let own = world.map(|at| at.div_euclid(SQUARE));
        let places = places_round_of(&self.places, self.rect, own);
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
}

fn long_of(lengths: &[i32; HELD], from: i64, to: i64) -> i64 {
    let at = |t: i64| i64::from(lengths[(t * TESTS / 4096) as usize]);
    at(to) - at(from)
}

fn places_round_of(places: &[ListPlace; PLACES], rect: Rect, square: Square) -> impl Iterator<Item = &ListPlace> {
    let wide = rect.high[0] - rect.low[0] + 1;
    Rect::neighbours(square).squares().map(move |near| {
        debug_assert!(rect.holds(near));
        &places[((near[1] - rect.low[1]) * wide + near[0] - rect.low[0]) as usize]
    })
}

fn covered_with<const COUNT: bool>(
    places: &[ListPlace; PLACES],
    rect: Rect,
    survey: &mut Survey,
    road: &LinkRoad,
    bore: [i64; 2],
) -> bool {
    let kind = &survey.map.roads[usize::from(road.kind)];
    let (map, seed, square) = (survey.map, survey.seed, survey.square);
    let noise = &mut survey.asked.noise;
    let (looked, grounds, cols, advances, holds) = covers_mode::<COUNT>(road, kind, bore, |at, near| {
        let world = [0, 1].map(|i| square[i] * SQUARE + at[i]);
        let own = world.map(|at| at.div_euclid(SQUARE));
        let around = places_round_of(places, rect, own);
        super::ground::foot_with_near(noise, (map, seed), world, at.map(|at| at * Q), around, road, near).ground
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

/// Captures actual generator calls made during counted (`COUNT = true`) worst-batch calibration.
/// Compiled out of `COUNT = false` instantiations and normal builds.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Default)]
pub(super) struct CallCapture {
    pub mouth_calls: Vec<(LinkRoad, Box<[i32; HELD]>, i64, u32)>,
    pub look_calls: Vec<(NearLink, [i32; 2], i32)>,
    pub link_calls: Vec<(NearLink, [i32; 2])>,
    pub reserve_calls: Vec<(ListPlace, [i32; 2])>,
    pub room_calls: Vec<(LinkRoad, u8, [i32; 2])>,
    pub lone_near_calls: Vec<(u8, [i32; 2])>,
    pub lone_near_hits: u32,
    pub lone_grounds: Vec<[i32; 2]>,
    pub want: u8,
}

/// cbindgen:ignore
#[cfg(any(test, feature = "test-hooks"))]
impl CallCapture {
    pub const MOUTHS: u8 = 1 << 0;
    pub const LOOKS: u8 = 1 << 1;
    pub const LINKS: u8 = 1 << 2;
    pub const RESERVES: u8 = 1 << 3;
    pub const LONE_NEAR: u8 = 1 << 4;
    pub const ROOMS: u8 = 1 << 5;
    pub const LONE_GROUND: u8 = 1 << 6;
    pub const TUNNELS: u8 = Self::MOUTHS | Self::LOOKS | Self::LINKS | Self::RESERVES | Self::ROOMS;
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
fn record_mouth_call(road: &LinkRoad, lengths: &[i32; HELD], t: i64, delta: u32) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::MOUTHS) != 0
        {
            cap.mouth_calls.push((*road, Box::new(*lengths), t, delta));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_look_call(link: NearLink, mid: [i64; 2], limit: i64) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::LOOKS) != 0
        {
            let pt = mid.map(|v| i32::try_from(v).expect("stage mid fits i32"));
            let lim = i32::try_from(limit).expect("stage mask limit fits i32");
            cap.look_calls.push((link, pt, lim));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_link_call(link: NearLink, point: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::LINKS) != 0
        {
            let pt = point.map(|v| i32::try_from(v).expect("tunnel test point fits i32"));
            cap.link_calls.push((link, pt));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_reserve_call(place: ListPlace, point: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::RESERVES) != 0
        {
            let pt = point.map(|v| i32::try_from(v).expect("tunnel test point fits i32"));
            cap.reserve_calls.push((place, pt));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
fn record_room_call(road: &LinkRoad, half_width: i64, bore: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::ROOMS) != 0
        {
            let hw = u8::try_from(half_width).expect("half_width fits u8");
            let b = bore.map(|t| i32::try_from(t).expect("bore t fits i32"));
            cap.room_calls.push((*road, hw, b));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
pub(super) fn record_lone_ground(spot: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::LONE_GROUND) != 0
        {
            cap.lone_grounds.push(spot.map(|v| i32::try_from(v).expect("lone spot fits i32")));
        }
    });
}

#[cfg(any(test, feature = "test-hooks"))]
pub(super) fn record_lone_near(road_idx: usize, spot: [i64; 2]) {
    CAPTURE.with(|slot| {
        if let Some(cap) = slot.borrow_mut().as_mut()
            && (cap.want & CallCapture::LONE_NEAR) != 0
        {
            cap.lone_near_hits += 1;
            let pt = spot.map(|v| i32::try_from(v).expect("lone spot fits i32"));
            cap.lone_near_calls.push((road_idx as u8, pt));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::LANE_UNITS;
    use crate::world::map::bend::Bend;
    use crate::world::map::costliest::CASES;
    use crate::world::map::route::Routing;
    use crate::world::map::{Asked, NearLinks};

    fn check_near_link(link: &NearLink, seed: u64) {
        let [ax, az] = link.axis.map(i64::from);
        let [atx, atz] = link.at.map(|v| i64::from(v) * Q);
        let (len, long, open, sdiv) =
            (i64::from(link.len), i64::from(link.stage), 2 * LANE * Q, i64::from(link.slant_div));
        // Inverse projection from link frame (along, across) in 256ths back to square-relative 256ths.
        let at_frame = |along: i64, across: i64| -> [i64; 2] {
            let dx = ((i128::from(ax) * i128::from(along) - i128::from(az) * i128::from(across)) * i128::from(Q))
                .div_euclid(i128::from(len)) as i64;
            let dz = ((i128::from(az) * i128::from(along) + i128::from(ax) * i128::from(across)) * i128::from(Q))
                .div_euclid(i128::from(len)) as i64;
            [atx + dx, atz + dz]
        };
        let check_straddle = |label: &str, lim: i64, step: &dyn Fn(i64) -> [i64; 2]| {
            let mut found = None;
            for d in -6..=6_i64 {
                let (p_in, p_out) = (step(d), step(d + 1));
                let (o_in, o_out) = (link.off_plain(p_in), link.off_plain(p_out));
                if o_in < lim && o_out >= lim {
                    found = Some((p_in, o_in, p_out, o_out));
                    break;
                }
            }
            let (p_in, o_in, p_out, o_out) = found
                .unwrap_or_else(|| panic!("{label}: failed to straddle lim={lim} (len={len}, axis={:?})", link.axis));
            assert!(o_in < lim && o_out >= lim);
            assert_eq!(link.off(p_in), o_in, "{label}: off mismatch inside");
            assert_eq!(link.off(p_out), o_out, "{label}: off mismatch outside");
            assert!(!link.off_at_least(p_in, lim), "{label}: inside falsely accepted (off={o_in}, lim={lim})");
            assert!(link.off_at_least(p_out, lim), "{label}: outside falsely rejected (off={o_out}, lim={lim})");
        };

        let limits = [1, 160 * Q, CLEAR * Q, CLEAR * Q + 10_000];
        let full_width = len >= SIDE_LANES * long;
        let slant_s = (2 * long + 1).min(len / 4);
        for &lim in &limits {
            // Start end and far end.
            check_straddle("start_end", lim, &|d| at_frame(-lim - d, 0));
            check_straddle("far_end", lim, &|d| at_frame(len + lim + d, 0));
            // Parallel corridor walls (only active when link reaches full SIDE_LANES width at midpoint).
            if full_width {
                let side = SIDE_LANES * LANE * Q + lim;
                check_straddle("pos_wall", lim, &|d| at_frame(len / 2, side + d));
                check_straddle("neg_wall", lim, &|d| at_frame(len / 2, -(side + d)));
            }
            // Both slanted end-tapers on both sides of the axis.
            let crit = (slant_s * open + lim * sdiv).div_euclid(long);
            check_straddle("start_slant_pos", lim, &|d| at_frame(slant_s, crit + d));
            check_straddle("start_slant_neg", lim, &|d| at_frame(slant_s, -(crit + d)));
            check_straddle("far_slant_pos", lim, &|d| at_frame(len - slant_s, crit + d));
            check_straddle("far_slant_neg", lim, &|d| at_frame(len - slant_s, -(crit + d)));
        }

        // Extreme world's-end-scale relative coordinates and drawn points.
        let mut extra = Vec::new();
        for &big in &[-10_000 * Q, -1, 0, 1, 10_000 * Q] {
            extra.push([big, -big]);
            extra.push([big, big]);
        }
        for i in 0..120_i64 {
            let h0 = noise::draw(seed, 901, [i, 0]) as i64;
            let h1 = noise::draw(seed, 902, [i, 1]) as i64;
            let dx = (h0.rem_euclid(4096 * Q)) - 2048 * Q;
            let dz = (h1.rem_euclid(4096 * Q)) - 2048 * Q;
            extra.push([atx + dx, atz + dz]);
        }
        for pt in extra {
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

    /// Exact `lim - 1` vs `lim` equality check on every face of `NearLink::off_at_least`, including
    /// exact slant-divisor equality (`across * long - s * open == lim * slant_div`).
    fn check_exact_near_link_faces() {
        let nl = NearLink::of(&Line::between([0, 0], [1280, 0]), [0, 0]);
        let (len, long, open, sdiv) = (i64::from(nl.len), i64::from(nl.stage), 2 * LANE * Q, i64::from(nl.slant_div));
        let lim = 160 * Q;
        let side = SIDE_LANES * LANE * Q + lim;
        let s = 2 * long + 1;
        assert_eq!((s * open + lim * sdiv) % long, 0, "slant test must hit exact divisor equality");
        let crit = (s * open + lim * sdiv) / long;
        let cases: [(&str, [i64; 2], [i64; 2]); 8] = [
            ("start_end", [-(lim - 1), 0], [-lim, 0]),
            ("far_end", [len + lim - 1, 0], [len + lim, 0]),
            ("pos_wall", [len / 2, side - 1], [len / 2, side]),
            ("neg_wall", [len / 2, -(side - 1)], [len / 2, -side]),
            ("start_slant_pos", [s, crit - 1], [s, crit]),
            ("start_slant_neg", [s, -(crit - 1)], [s, -crit]),
            ("far_slant_pos", [len - s, crit - 1], [len - s, crit]),
            ("far_slant_neg", [len - s, -(crit - 1)], [len - s, -crit]),
        ];
        for (label, p_in, p_out) in cases {
            assert_eq!(nl.off_plain(p_in), lim - 1, "{label}: inside plain distance");
            assert_eq!(nl.off_plain(p_out), lim, "{label}: outside plain distance");
            assert!(!nl.off_at_least(p_in, lim), "{label}: inside accepted");
            assert!(nl.off_at_least(p_out, lim), "{label}: outside rejected");
        }
    }

    fn empty_tunnels(road: &LinkRoad) -> Box<Tunnels> {
        let mut tunnels = Box::new(Tunnels::new());
        let mut counts = Counts::NONE;
        tunnels.start_mode::<false>(&mut counts);
        tunnels.rect = Rect { low: [-1, -1], high: [1, 1] };
        tunnels.loaded = true;
        // Mark all reserve slots as crossroads so no place interferes unless explicitly set.
        for slot in &mut tunnels.places {
            slot.crossroads = true;
        }
        tunnels.measure_mode::<false>(road, &mut counts);
        tunnels
    }

    fn synthetic_curved_road() -> LinkRoad {
        let mut road = LinkRoad {
            ends: [[0, 0], [3, 0]],
            start: [0, 0],
            axis: [1920, 0],
            len: 1920 * Q as i32,
            stages: 30,
            ..LinkRoad::NONE
        };
        // Curved road swinging ±2 lanes/stage to maximize half_arc and test stage-mask slack.
        for i in 1..=30 {
            let lane: i16 = match i % 8 {
                1 | 7 => 2,
                2 | 6 => 4,
                3 | 5 => 6,
                4 => 8,
                _ => 0,
            };
            road.side[i] = lane * LANE_UNITS as i16;
        }
        road.with_line()
    }

    fn check_synthetic_link_edges(survey: &mut Survey, base_road: &LinkRoad) {
        // 1. Isolated NearLink cases at exact CLEAR * Q - 1 vs CLEAR * Q across stage start/mid/last,
        //    j = stages * 8, and both 64-bit words of `stage_mask` (indices 0, 64, NEAR - 1).
        //    Each link is 1280 voxels (20 stages) so it opens to the full SIDE_LANES * LANE = 256 v.
        //    `side_sign` places the link on the side `pt` bulges toward so `mid` lies past CLEAR * Q
        //    when j != stage mid, proving `half_arc` slack is required in `build_stage_mask`.
        let far_link = NearLink::of(&Line::between([0, 20_000], [1280, 20_000]), [0, 0]);
        let link_cases: [(&str, usize, usize, i64); 4] = [
            ("stage1_start_word0", 8, 0, -1),
            ("stage1_mid_word1", 12, 64, 1),
            ("stage1_last_word1", 15, NEAR - 1, 1),
            ("final_test_word1", 30 * 8, NEAR - 1, -1),
        ];
        for (label, j, slot_idx, side_sign) in link_cases {
            let raw_pt = base_road.point(j as i64 * 512);
            let mut road_out = *base_road;
            road_out.start[1] = -raw_pt[1].rem_euclid(Q) as i32;
            road_out.finish_aabb();
            let mut road_in = road_out;
            road_in.start[1] += side_sign as i32;
            road_in.finish_aabb();

            let pt_out = road_out.point(j as i64 * 512);
            let pt_in = road_in.point(j as i64 * 512);
            assert_eq!(pt_out[1].rem_euclid(Q), 0, "{label}: pt_out must sit on whole voxel");
            let base_x = pt_out[0].div_euclid(Q);
            let link_z = pt_out[1] / Q + side_sign * (SIDE_LANES * LANE + CLEAR);
            let nl = NearLink::of(&Line::between([base_x - 640, link_z], [base_x + 640, link_z]), [0, 0]);

            // Assert plain distances straddle CLEAR * Q by exactly 1/256 voxel before testing free_mode.
            assert_eq!(nl.off_plain(pt_in), CLEAR * Q - 1, "{label}: plain inside distance");
            assert_eq!(nl.off_plain(pt_out), CLEAR * Q, "{label}: plain outside distance");
            let stage = (j / TESTS as usize).min(usize::from(road_in.stages) - 1);
            let mid_in = road_in.point((stage * TESTS as usize + TESTS as usize / 2) as i64 * 512);
            if j != stage * TESTS as usize + TESTS as usize / 2 {
                assert!(
                    nl.off_plain(mid_in) > CLEAR * Q,
                    "{label}: stage midpoint must lie past CLEAR * Q to exercise stage_mask slack"
                );
            }

            let mut t_in = empty_tunnels(&road_in);
            let mut t_out = empty_tunnels(&road_out);
            for t in [&mut t_in, &mut t_out] {
                for slot in &mut t.links[..slot_idx] {
                    *slot = far_link;
                }
                t.links[slot_idx] = nl;
                t.link_count = slot_idx + 1;
            }
            assert!(!t_in.free_plain(pt_in), "{label}: free_plain must refuse inside");
            assert!(!t_in.free_mode::<false>(survey, &road_in, j, pt_in), "{label}: free_mode must refuse inside");
            assert!(!t_in.free_mode::<true>(survey, &road_in, j, pt_in), "{label}: free_mode<true> must refuse inside");
            assert!(t_out.free_plain(pt_out), "{label}: free_plain must accept outside");
            assert!(t_out.free_mode::<false>(survey, &road_out, j, pt_out), "{label}: free_mode must accept outside");
            assert!(
                t_out.free_mode::<true>(survey, &road_out, j, pt_out),
                "{label}: free_mode<true> must accept outside"
            );
        }

        // 2. Isolated `ends_near` 3-square boundary on both ends (far end in sq 3 vs 4; start end in sq -3 vs -4).
        let pt = base_road.point(8 * 512);
        assert_eq!(pt.map(|v| v.div_euclid(SQUARE * Q)), [0, 0]);
        let y_v = pt[1].div_euclid(Q);
        let ends_cases = [
            (
                "ends_near_far",
                NearLink::of(&Line::between([0, y_v], [3 * SQUARE, y_v]), [0, 0]),
                NearLink::of(&Line::between([0, y_v], [4 * SQUARE, y_v]), [0, 0]),
            ),
            (
                "ends_near_start",
                NearLink::of(&Line::between([-3 * SQUARE, y_v], [0, y_v]), [0, 0]),
                NearLink::of(&Line::between([-4 * SQUARE, y_v], [0, y_v]), [0, 0]),
            ),
        ];
        for (label, nl_in, nl_out) in ends_cases {
            assert!(nl_in.off_plain(pt) < CLEAR * Q && nl_out.off_plain(pt) < CLEAR * Q, "{label}: plain inside");
            assert!(nl_in.ends_near([0, 0]) && !nl_out.ends_near([0, 0]), "{label}: ends_near straddle");
            let (mut t_in, mut t_out) = (empty_tunnels(base_road), empty_tunnels(base_road));
            (t_in.links[0], t_in.link_count) = (nl_in, 1);
            (t_out.links[0], t_out.link_count) = (nl_out, 1);
            assert!(!t_in.free_plain(pt), "{label}: free_plain inside");
            assert!(!t_in.free_mode::<false>(survey, base_road, 8, pt), "{label}: free_mode inside");
            assert!(!t_in.free_mode::<true>(survey, base_road, 8, pt), "{label}: free_mode<true> inside");
            assert!(t_out.free_plain(pt), "{label}: free_plain outside");
            assert!(t_out.free_mode::<false>(survey, base_road, 8, pt), "{label}: free_mode outside");
            assert!(t_out.free_mode::<true>(survey, base_road, 8, pt), "{label}: free_mode<true> outside");
        }
    }

    fn check_synthetic_reserve_edges(survey: &mut Survey, base_road: &LinkRoad) {
        // 3. Isolated reserve cases: one place per Tunnels, both sides of `limit`, verified by plain distance.
        //    `level_radius = 51` gives `lim = (51 + 128 + FOOTPRINT + BETWEEN) * Q = 215 * Q`, divisible by 5
        //    so the 3-4-5 diagonal hits `dx^2 + dz^2 == lim^2` exactly.
        let p_test = base_road.point(4 * 512);
        let lim = (51 + 128 + FOOTPRINT + BETWEEN) * Q;
        assert_eq!(lim % 5, 0);
        let (d3, d4) = (lim * 3 / 5, lim * 4 / 5);
        let reserve_cases: [(&str, usize, [i64; 2], [i64; 2]); 8] = [
            ("reserve_pos_x", 0, [lim - 1, 0], [lim, 0]),
            ("reserve_neg_x", 1, [-(lim - 1), 0], [-lim, 0]),
            ("reserve_pos_z", 2, [0, lim - 1], [0, lim]),
            ("reserve_neg_z", 3, [0, -(lim - 1)], [0, -lim]),
            ("reserve_diag_pp", 4, [d3 - 1, d4], [d3, d4]),
            ("reserve_diag_np", 5, [-(d3 - 1), d4], [-d3, d4]),
            ("reserve_diag_pn", 6, [d3 - 1, -d4], [d3, -d4]),
            ("reserve_diag_nn", 8, [-(d3 - 1), -d4], [-d3, -d4]),
        ];
        for (label, slot, off_in, off_out) in reserve_cases {
            let plain_in = (off_in[0] * off_in[0] + off_in[1] * off_in[1]).isqrt();
            let plain_out = (off_out[0] * off_out[0] + off_out[1] * off_out[1]).isqrt();
            assert_eq!(plain_in, lim - 1, "{label}: plain inside distance");
            assert_eq!(plain_out, lim, "{label}: plain outside distance");

            let mut t_in = empty_tunnels(base_road);
            t_in.places[slot] = ListPlace {
                at: [(p_test[0] + off_in[0]) as i32, (p_test[1] + off_in[1]) as i32],
                height: 0,
                level_radius: 51,
                crossroads: false,
                kind: 0,
            };
            assert!(!t_in.free_plain(p_test), "{label}: free_plain must refuse inside");
            assert!(!t_in.free_mode::<false>(survey, base_road, 4, p_test), "{label}: free_mode must refuse inside");

            let mut t_out = empty_tunnels(base_road);
            t_out.places[slot] = ListPlace {
                at: [(p_test[0] + off_out[0]) as i32, (p_test[1] + off_out[1]) as i32],
                height: 0,
                level_radius: 51,
                crossroads: false,
                kind: 0,
            };
            assert!(t_out.free_plain(p_test), "{label}: free_plain must accept outside");
            assert!(t_out.free_mode::<false>(survey, base_road, 4, p_test), "{label}: free_mode must accept outside");
        }

        // 4. Isolated crossroads case (no reserve even at distance 0) and MARGIN-clamped reserve.
        let mut t_cross = empty_tunnels(base_road);
        let cross_at = [p_test[0] as i32, p_test[1] as i32];
        assert_eq!(i64::from(cross_at[0]) - p_test[0], 0);
        t_cross.places[0] = ListPlace { at: cross_at, height: 0, level_radius: 51, crossroads: true, kind: u8::MAX };
        assert!(t_cross.free_plain(p_test) && t_cross.free_mode::<false>(survey, base_road, 4, p_test));

        let lim_max = (MARGIN + FOOTPRINT + BETWEEN) * Q;
        let (off_in, off_out) = (lim_max - 1, lim_max);
        assert!(off_in < lim_max && off_out == lim_max);
        let (mut t_in, mut t_out) = (empty_tunnels(base_road), empty_tunnels(base_road));
        t_in.places[0] = ListPlace {
            at: [(p_test[0] + off_in) as i32, p_test[1] as i32],
            height: 0,
            level_radius: 256,
            crossroads: false,
            kind: 0,
        };
        t_out.places[0] = ListPlace {
            at: [(p_test[0] + off_out) as i32, p_test[1] as i32],
            height: 0,
            level_radius: 256,
            crossroads: false,
            kind: 0,
        };
        assert!(!t_in.free_plain(p_test) && !t_in.free_mode::<false>(survey, base_road, 4, p_test));
        assert!(t_out.free_plain(p_test) && t_out.free_mode::<false>(survey, base_road, 4, p_test));

        // 5. Reverse-order lazy stage_mask evaluation across every test including j = stages * 8.
        let mut tunnels = empty_tunnels(base_road);
        let mid_pt = base_road.point(12 * 512);
        tunnels.links[0] = NearLink::of(
            &Line::between([mid_pt[0] / Q - 640, mid_pt[1] / Q + 300], [mid_pt[0] / Q + 640, mid_pt[1] / Q + 300]),
            [0, 0],
        );
        tunnels.link_count = 1;
        let tests = usize::from(base_road.stages) * TESTS as usize + 1;
        let (mut blocked, mut free) = (0usize, 0usize);
        for j in (0..tests).rev() {
            let pt = base_road.point(j as i64 * 512);
            let want = tunnels.free_plain(pt);
            assert_eq!(tunnels.free_mode::<false>(survey, base_road, j, pt), want, "reverse mismatch j={j}");
            if want {
                free += 1;
            } else {
                blocked += 1;
            }
        }
        assert!(blocked > 0 && free > 0, "reverse sweep must exercise both outcomes");
    }

    fn check_synthetic_free_edges(survey: &mut Survey) {
        let base_road = synthetic_curved_road();
        check_synthetic_link_edges(survey, &base_road);
        check_synthetic_reserve_edges(survey, &base_road);
    }

    #[test]
    fn fast_free_and_near_link_match_plain() {
        check_exact_near_link_faces();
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
        check_synthetic_free_edges(&mut survey);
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
            routing.way_mode::<false>(&line, &costs, &Bend::NONE, [0, 0], &mut road.side, &mut dummy);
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
    }

    /// Holds `build_stage_mask` at its exact rounded limit `CLEAR * Q + half_arc + 4 * Q`: a link at
    /// `limit - 1` enters the stage mask and is tested by `free_mode`, while one at `limit` stays out.
    #[test]
    fn stage_mask_holds_at_its_own_rounded_limit() {
        let case = &CASES[2];
        let map = case.content.map();
        let mut asked = Box::new(Asked::new());
        let mut survey = Survey::new(&map, case.seed, case.square, &mut asked).expect("places");
        let base_road = synthetic_curved_road();
        let far_link = NearLink::of(&Line::between([0, 20_000], [1280, 20_000]), [0, 0]);
        let cases: [(&str, usize, usize, i64, bool); 4] = [
            ("stage1_word0_pos", 1, 0, 1, false),
            ("stage1_word1_neg", 1, NEAR - 1, -1, false),
            ("stage3_word1_pos", 3, 64, 1, true),
            ("stage3_word1_neg", 3, NEAR - 1, -1, true),
        ];
        for (label, stage, slot_idx, side_sign, asymmetric) in cases {
            let j0 = stage * TESTS as usize;
            let jm = j0 + (TESTS as usize / 2);
            let j1 = j0 + TESTS as usize;
            let probe = empty_tunnels(&base_road);
            let lo_half = i64::from(probe.lengths[jm] - probe.lengths[j0]);
            let hi_half = i64::from(probe.lengths[j1] - probe.lengths[jm]);
            let half_arc = hi_half.max(lo_half);
            assert!(half_arc > (STAGE / 2) * Q, "{label}: expected curved half_arc > straight half-stage");
            assert_ne!(half_arc % Q, 0, "{label}: expected rounded half_arc with non-zero sub-voxel part");
            if asymmetric {
                assert_ne!(lo_half, hi_half, "{label}: expected unequal half-stage arcs");
            }
            let limit = CLEAR * Q + half_arc + 4 * Q;

            let raw_mid = base_road.point(jm as i64 * (4096 / TESTS));
            let mut road_out = base_road;
            road_out.start[1] = -(raw_mid[1] + side_sign * limit).rem_euclid(Q) as i32;
            road_out.finish_aabb();
            let mut road_in = road_out;
            road_in.start[1] += side_sign as i32;
            road_in.finish_aabb();

            let mid_out = road_out.point(jm as i64 * (4096 / TESTS));
            let mid_in = road_in.point(jm as i64 * (4096 / TESTS));
            assert_eq!((mid_out[1] + side_sign * limit).rem_euclid(Q), 0, "{label}: mid_out + limit not on voxel");
            let base_x = mid_out[0].div_euclid(Q);
            let link_z = (mid_out[1] + side_sign * limit) / Q + side_sign * (SIDE_LANES * LANE);
            let nl = NearLink::of(&Line::between([base_x - 640, link_z], [base_x + 640, link_z]), [0, 0]);
            assert_eq!(nl.off_plain(mid_in), limit - 1, "{label}: inside link must sit at limit - 1");
            assert_eq!(nl.off_plain(mid_out), limit, "{label}: outside link must sit at limit");

            let setup = |road: &LinkRoad| {
                let mut t = empty_tunnels(road);
                assert_eq!(t.lengths[j0..=j1], probe.lengths[j0..=j1], "{label}: shift changed lengths");
                for slot in &mut t.links[..slot_idx] {
                    *slot = far_link;
                }
                t.links[slot_idx] = nl;
                t.link_count = slot_idx + 1;
                t
            };
            let bit_set = |t: &Tunnels| (t.stage_mask[stage][slot_idx / 64] >> (slot_idx % 64)) & 1 == 1;

            let mut t_in = setup(&road_in);
            survey.asked.counts = Counts::NONE;
            assert!(t_in.free_mode::<true>(&mut survey, &road_in, jm, mid_in), "{label}: inside must still be free");
            assert!(bit_set(&t_in), "{label}: link at limit - 1 must enter stage_mask");
            assert_eq!(survey.asked.counts.links_looked, (slot_idx + 1) as u32, "{label}: inside links_looked");
            assert_eq!(survey.asked.counts.link_tests, 1, "{label}: link at limit - 1 must be tested");

            let mut t_out = setup(&road_out);
            survey.asked.counts = Counts::NONE;
            assert!(t_out.free_mode::<true>(&mut survey, &road_out, jm, mid_out), "{label}: outside must be free");
            assert!(!bit_set(&t_out), "{label}: link at limit must stay out of stage_mask");
            assert_eq!(survey.asked.counts.links_looked, (slot_idx + 1) as u32, "{label}: outside links_looked");
            assert_eq!(survey.asked.counts.link_tests, 0, "{label}: link at limit must not be tested");

            let (mut f_in, mut f_out) = (setup(&road_in), setup(&road_out));
            assert!(f_in.free_mode::<false>(&mut survey, &road_in, jm, mid_in) && bit_set(&f_in));
            assert!(f_out.free_mode::<false>(&mut survey, &road_out, jm, mid_out) && !bit_set(&f_out));
        }
    }
}
