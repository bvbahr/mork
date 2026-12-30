//! A link's road as a square's list holds it, and its curve: an even quadratic spline over the lanes it
//! stands on and over its heights at the stations. Positions are 256ths of a voxel from the square's own
//! corner, so they fit 32 bits wherever the square lies, and products take 64.

use super::noise::{self, Recip};
use super::{LANE, MAX_BORES, OFFSET_UNIT, Q, ROAD_REACH, SIDE_LANES, STATIONS};

/// Precomputed Barrett multipliers `floor((2^64 - 1) / s)` for stage counts `1..STATIONS`.
const INV_STAGES: [u64; STATIONS] = {
    let mut table = [0u64; STATIONS];
    let mut s = 1usize;
    while s < STATIONS {
        table[s] = u64::MAX / s as u64;
        s += 1;
    }
    table
};

/// The road of one link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LinkRoad {
    /// The squares of its two places, the lower first.
    pub ends: [[i32; 2]; 2],
    /// Its first place, from the square's corner.
    pub start: [i32; 2],
    /// From its first place to its second, in voxels, and the length of that.
    pub axis: [i16; 2],
    pub len: i32,
    /// Precomputed Barrett multiplier `u64::MAX / len as u64` for exact division by `len`.
    pub inv_len: u64,
    /// Tight voxel bounding box `[min_x, max_x, min_z, max_z]` around every spot with
    /// `near.away <= ROAD_REACH * Q`, from the square's corner.
    pub aabb: [i16; 4],
    pub stages: u8,
    /// Its kind, by its index in `Map::roads`.
    pub kind: u8,
    pub main: bool,
    /// How far off the straight line it stands at each station, in `OFFSET_UNIT`s.
    pub side: [i16; STATIONS],
    /// Its height at each station, in 256ths.
    pub height: [i32; STATIONS],
    /// Where it runs in tunnels, from and to, as `t`; the first `bored` of them.
    pub bores: [[i32; 2]; MAX_BORES],
    pub bored: u8,
}

/// What one record of a list may take at most, with room for a road's tunnels.
const _: () = assert!(size_of::<LinkRoad>() <= 608);

/// Where a spot lies beside a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Near {
    /// From the road's middle.
    pub away: i64,
    pub height: i64,
    /// Along the road's straight line from its first place, to the nearest point of its middle.
    pub along: i64,
    /// The nearest point's `t`.
    pub stage: i64,
}

/// How far a road's lane reaches to each side of its link, and past its ends, before nothing of it can be
/// near.
const ACROSS: i64 = (SIDE_LANES * LANE + 128) * Q;
const PAST: i64 = 128 * Q;

impl LinkRoad {
    pub const NONE: Self = Self {
        ends: [[0; 2]; 2],
        start: [0; 2],
        axis: [0; 2],
        len: 0,
        inv_len: 0,
        aabb: [1, -1, 1, -1],
        stages: 0,
        kind: 0,
        main: false,
        side: [0; STATIONS],
        height: [0; STATIONS],
        bores: [[0; 2]; MAX_BORES],
        bored: 0,
    };

    /// Populates derived line divisors (`inv_len`) and voxel bounding box (`aabb`).
    pub fn with_line(mut self) -> Self {
        self.inv_len = Recip::new(self.len as u64).mult();
        self.finish_aabb();
        self
    }

    /// Tight voxel bounding box `[min_x, max_x, min_z, max_z]` around every spot with
    /// `near.away <= ROAD_REACH * Q`.
    ///
    /// Proof from the spline's limits: for `t in [0, whole]`, the quadratic B-spline `(on(t), off(t))`
    /// has non-negative basis weights summing to `2^25` (at the end half-stages `i = 0, f >= 2048` and
    /// `i = stages, g >= 2048`, substituting `control(-1) = 2*s_0 - s_1` and
    /// `control(stages + 1) = 2*s_n - s_{n-1}` still leaves non-negative weights on the two real end
    /// stations), so `(on(t), off(t))` stays in the convex hull of station points
    /// `(i * chord / stages, side[i] * OFFSET_UNIT)` up to `< 1` unit of floor rounding. Any spot with
    /// `near.away <= ROAD_REACH * Q` has `sqrt(da^2 + dc^2) < ROAD_REACH * Q + 1`, and inverting the
    /// orthogonal projection `(along, across)` scales distances by `chord / L <= 1`, so its `(x, z)`
    /// stays within `ROAD_REACH * Q + 1` plus `< 1` voxel of integer rounding of the station hull.
    /// Padding the station hull by `ROAD_REACH + 2` voxels guarantees nothing outside `aabb` has
    /// `near.away <= ROAD_REACH * Q`, so `ground::foot` and `lone::clear_mode` are unchanged.
    pub fn finish_aabb(&mut self) {
        let [ax, az] = self.axis.map(i64::from);
        let [sx, sz] = self.start.map(i64::from);
        let chord = i64::from(self.len);
        let inv_chord = self.inv_chord();
        let inv_stages = self.inv_stages();
        let (mut min_x, mut max_x, mut min_z, mut max_z) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
        for i in 0..=usize::from(self.stages) {
            let on = inv_stages.div_u64((i as u64) * (chord as u64)) as i64;
            let off = i64::from(self.side[i]) * OFFSET_UNIT;
            let px = sx + inv_chord.div_euclid_i64((ax * on - az * off) * Q);
            let pz = sz + inv_chord.div_euclid_i64((az * on + ax * off) * Q);
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_z = min_z.min(pz);
            max_z = max_z.max(pz);
        }
        let pad = (ROAD_REACH + 2) * Q;
        let to_i16 = |v: i64| i16::try_from(v).expect("a road's bounding box fits i16 voxels");
        self.aabb = [
            to_i16((min_x - pad).div_euclid(Q)),
            to_i16((max_x + pad + Q - 1).div_euclid(Q)),
            to_i16((min_z - pad).div_euclid(Q)),
            to_i16((max_z + pad + Q - 1).div_euclid(Q)),
        ];
    }

    /// Whether `spot` (in 256ths from the square's corner) lies inside the road's shaping box.
    #[inline]
    pub fn in_aabb(&self, spot: [i64; 2]) -> bool {
        debug_assert!(self.aabb[0] <= self.aabb[1] && self.aabb[2] <= self.aabb[3]);
        spot[0] >= i64::from(self.aabb[0]) * Q
            && spot[0] <= i64::from(self.aabb[1]) * Q
            && spot[1] >= i64::from(self.aabb[2]) * Q
            && spot[1] <= i64::from(self.aabb[3]) * Q
    }

    #[inline]
    fn inv_chord(&self) -> Recip {
        debug_assert!(self.len > 0 && self.inv_len == u64::MAX / self.len as u64);
        Recip::from_parts(self.len as u64, self.inv_len)
    }

    #[inline]
    fn inv_stages(&self) -> Recip {
        let s = usize::from(self.stages);
        debug_assert!((1..STATIONS).contains(&s));
        Recip::from_parts(s as u64, INV_STAGES[s])
    }

    pub fn clear_bores(&mut self) {
        (self.bores, self.bored) = ([[0; 2]; MAX_BORES], 0);
    }

    /// How far inside a tunnel the road is at `t`, along its straight line from the nearer mouth in 256ths
    /// of a voxel; below 0 where it is in none.
    pub fn within(&self, t: i64) -> i64 {
        self.bores[..usize::from(self.bored)].iter().map(|bore| self.inside(bore.map(i64::from), t)).max().unwrap_or(-1)
    }

    /// `within` for the one bore between `bore`'s two `t`.
    #[inline]
    pub fn inside(&self, [from, to]: [i64; 2], t: i64) -> i64 {
        let num = (t - from).min(to - t) * i64::from(self.len);
        // `whole = stages << 12`, so `div_euclid(whole) == (num >> 12).div_euclid(stages)` for all signs.
        self.inv_stages().div_euclid_i64(num >> 12)
    }

    /// The `t` level with `spot` across the road's straight line, or that of the nearer end past one.
    pub fn abreast(&self, spot: [i64; 2]) -> i64 {
        let inv = self.inv_chord();
        let [x, z] = [0, 1].map(|i| (spot[i] - i64::from(self.start[i])) * i64::from(self.axis[i]));
        let along = inv.div_euclid_i64((x + z) * Q);
        let whole = self.whole();
        if along <= 0 {
            0
        } else if along >= i64::from(self.len) {
            whole
        } else {
            inv.div_u64((along * whole) as u64) as i64
        }
    }

    /// Its middle at `t`, in 256ths from its list's square's corner.
    pub fn point(&self, t: i64) -> [i64; 2] {
        let [x, z] = self.axis.map(i64::from);
        let len = i64::from(self.len);
        let on =
            if t >= 0 { self.inv_stages().div_u64(((t * len) >> 12) as u64) as i64 } else { t * len / self.whole() };
        let (off, _) = self.offset(t);
        let inv = self.inv_chord();
        [
            i64::from(self.start[0]) + inv.div_euclid_i64((x * on - z * off) * Q),
            i64::from(self.start[1]) + inv.div_euclid_i64((z * on + x * off) * Q),
        ]
    }

    /// The stages' parameter at the road's far end, `t` in 4096ths of a stage.
    pub fn whole(&self) -> i64 {
        i64::from(self.stages) << 12
    }

    /// How far off its straight line the road's middle lies at `t`, and how much that grows over a stage.
    pub fn offset(&self, t: i64) -> (i64, i64) {
        spline(|i| i64::from(self.side[i]) * OFFSET_UNIT, usize::from(self.stages), t)
    }

    pub fn height_at(&self, t: i64) -> i64 {
        spline(|i| i64::from(self.height[i]), usize::from(self.stages), t).0
    }

    /// Where `spot` lies beside the road, if it may be near enough to be shaped by it. The nearest point of
    /// the middle is found in three steps, which leaves it under a tenth of a voxel off along the link for a
    /// spot within 31 voxels of the middle, the cover's strip and a node's reach (measured, not proven).
    /// Farther out it is as near as three steps come, and every square finds the same.
    pub(super) fn near(&self, spot: [i64; 2]) -> Option<Near> {
        let from = [0, 1].map(|i| spot[i] - i64::from(self.start[i]));
        let axis = self.axis.map(i64::from);
        let chord = i64::from(self.len);
        let inv = self.inv_chord();
        let along = inv.div_euclid_i64((from[0] * axis[0] + from[1] * axis[1]) * Q);
        let across = inv.div_euclid_i64((from[1] * axis[0] - from[0] * axis[1]) * Q);
        if across.abs() > ACROSS || along < -PAST || along > chord + PAST {
            return None;
        }
        let whole = self.whole();
        let stage = |a: i64| {
            if a <= 0 {
                0
            } else if a >= chord {
                whole
            } else {
                inv.div_u64((a * whole) as u64) as i64
            }
        };
        let inv_stages = self.inv_stages();
        let long = inv_stages.div_u64(chord as u64) as i64;
        let long2 = long * long;
        // Each step starts on the road, so that a spot past an end does not throw the next one off.
        let mut foot = along;
        let mut last_t = -1;
        let mut last_off = 0;
        for _ in 0..3 {
            let start = foot.clamp(0, chord);
            let st = stage(start);
            let (off, slant) = self.offset(st);
            (last_t, last_off) = (st, off);
            foot = if slant == 0 {
                along
            } else {
                start + ((along - start) * long2 + (across - off) * slant * long).div_euclid(long2 + slant * slant)
            };
            if foot.clamp(0, chord) == start {
                break;
            }
        }
        let t = stage(foot);
        let off = if t == last_t { last_off } else { self.offset(t).0 };
        let on = inv_stages.div_u64(((t * chord) >> 12) as u64) as i64;
        let [da, dc] = [along - on, across - off];
        Some(Near { away: noise::isqrt(da * da + dc * dc), height: self.height_at(t), along: on, stage: t })
    }

    #[cfg(test)]
    pub(super) fn inside_plain(&self, [from, to]: [i64; 2], t: i64) -> i64 {
        ((t - from).min(to - t) * i64::from(self.len)).div_euclid(self.whole())
    }

    #[cfg(test)]
    pub(super) fn abreast_plain(&self, spot: [i64; 2]) -> i64 {
        let [x, z] = [0, 1].map(|i| (spot[i] - i64::from(self.start[i])) * i64::from(self.axis[i]));
        let along = ((x + z) * Q).div_euclid(i64::from(self.len));
        (along * self.whole()).div_euclid(i64::from(self.len)).clamp(0, self.whole())
    }

    #[cfg(test)]
    pub(super) fn point_plain(&self, t: i64) -> [i64; 2] {
        let [x, z] = self.axis.map(i64::from);
        let (on, len) = (t * i64::from(self.len) / self.whole(), i64::from(self.len));
        let (off, _) = self.offset(t);
        [
            i64::from(self.start[0]) + ((x * on - z * off) * Q).div_euclid(len),
            i64::from(self.start[1]) + ((z * on + x * off) * Q).div_euclid(len),
        ]
    }

    #[cfg(test)]
    pub(super) fn near_plain(&self, spot: [i64; 2]) -> Option<Near> {
        let from = [0, 1].map(|i| spot[i] - i64::from(self.start[i]));
        let axis = self.axis.map(i64::from);
        let chord = i64::from(self.len);
        let along = ((from[0] * axis[0] + from[1] * axis[1]) * Q).div_euclid(chord);
        let across = ((from[1] * axis[0] - from[0] * axis[1]) * Q).div_euclid(chord);
        if across.abs() > ACROSS || along < -PAST || along > chord + PAST {
            return None;
        }
        let whole = self.whole();
        let stage = |along: i64| (along * whole).div_euclid(chord).clamp(0, whole);
        let long = chord / i64::from(self.stages);
        let mut foot = along;
        for _ in 0..3 {
            let from = foot.clamp(0, chord);
            let (off, slant) = self.offset(stage(from));
            foot = from
                + ((along - from) * long * long + (across - off) * slant * long)
                    .div_euclid(long * long + slant * slant);
        }
        let t = stage(foot);
        let (off, _) = self.offset(t);
        let on = t * chord / whole;
        let [da, dc] = [along - on, across - off];
        Some(Near { away: (da * da + dc * dc).isqrt(), height: self.height_at(t), along: on, stage: t })
    }
}

/// The value and the slope over a stage of the even quadratic spline over `at` at `t` stages in 4096ths,
/// of `stages` stages.
fn spline(at: impl Fn(usize) -> i64, stages: usize, t: i64) -> (i64, i64) {
    let last = stages as i64;
    // One control value past each end, which keeps the end's slope.
    let control = |i: i64| {
        if i < 0 {
            2 * at(0) - at(1)
        } else if i > last {
            2 * at(stages) - at(stages - 1)
        } else {
            at(i as usize)
        }
    };
    let i = (t + 2048) >> 12;
    let f = t + 2048 - (i << 12);
    let (p, q, r) = (control(i - 1), control(i), control(i + 1));
    let g = 4096 - f;
    let value = (p * g * g + q * (4096 * 4096 + 2 * f * g) + r * f * f) >> 25;
    let slope = ((q - p) * g + (r - q) * f) >> 12;
    (value, slope)
}

#[cfg(test)]
mod tests {
    use super::super::costliest::CASES;
    use super::super::ground::{foot_plain, foot_with_near};
    use super::super::noise::Uncached;
    use super::super::{Builder, LANE_UNITS, List, SQUARE};
    use super::*;

    #[test]
    fn fast_near_matches_plain() {
        // Real roads (curved, sloped, bored, both signs of axis) plus synthetic straight & edge roads.
        let case = &CASES[2];
        let map = case.content.map();
        let (mut builder, mut list) = (Builder::new(), List::new());
        builder.build(&map, case.seed, case.square, &mut list);
        let mut roads: Vec<LinkRoad> = list.roads[..list.road_count].to_vec();
        // Straight road, negative axis, short 4-stage road, max 59-stage road.
        for (start, axis, stages, curved) in [
            ([0, 0], [1024i16, 0], 16u8, false),
            ([2048 * Q as i32, -512 * Q as i32], [-931, -427], 16, true),
            ([-300 * Q as i32, 400 * Q as i32], [256, -128], 4, false),
            ([-1000 * Q as i32, -1000 * Q as i32], [2715, 2715], 59, true),
        ] {
            let [ax, az] = axis.map(i64::from);
            let len = ((ax * ax + az * az) * Q * Q).isqrt() as i32;
            let mut r = LinkRoad {
                start,
                axis,
                len,
                stages,
                bores: [[512, i32::from(stages) * 4096 - 512], [0; 2]],
                bored: 1,
                ..LinkRoad::NONE
            }
            .with_line();
            if curved {
                for s in 1..usize::from(stages) {
                    r.side[s] = ((s as i64 * 5) % 13 - 6) as i16 * LANE_UNITS as i16 + 37;
                    r.height[s] = (s as i32 - 10) * 1200;
                }
                r.finish_aabb();
            }
            roads.push(r);
        }

        for (ri, road) in roads.iter().enumerate() {
            let whole = road.whole();
            let [sx, sz] = road.start.map(i64::from);
            let [ax, az] = road.axis.map(i64::from);
            // Road ends, just past both ends, mouths, straight & curved middles, negative & distant spots.
            let mut spots = vec![
                [sx, sz],
                [sx + ax * Q, sz + az * Q],
                [sx - PAST - Q, sz - PAST - Q],
                [sx + ax * Q + PAST + Q, sz + az * Q + PAST + Q],
                [0, 0],
                [-500 * Q, -500 * Q],
                [SQUARE * Q, SQUARE * Q],
            ];
            for step in 0..=8_i64 {
                let t = whole * step / 8;
                assert_eq!(road.point(t), road.point_plain(t), "point road {ri} t={t}");
                let p = road.point(t);
                for dx in [-129 * Q, -30 * Q, 0, 17 * Q, 129 * Q] {
                    for dz in [-30 * Q, 0, 30 * Q] {
                        spots.push([p[0] + dx, p[1] + dz]);
                    }
                }
            }
            // Drawn spots around the road (both signs).
            for i in 0..200_i64 {
                let h = noise::draw(505, ri as u64, [i, -i]);
                let ox = (i64::from(h as i32) % (4096 * Q)) - 2048 * Q;
                let oz = (i64::from((h >> 32) as i32) % (4096 * Q)) - 2048 * Q;
                spots.push([sx + ox, sz + oz]);
            }
            for spot in spots {
                assert_eq!(road.near(spot), road.near_plain(spot), "near road {ri} spot={spot:?}");
                assert_eq!(road.abreast(spot), road.abreast_plain(spot), "abreast road {ri} spot={spot:?}");
            }
            for &bore in &road.bores[..usize::from(road.bored)] {
                let b = bore.map(i64::from);
                for t in [0, b[0] - 512, b[0] - 1, b[0], b[0] + 1, (b[0] + b[1]) / 2, b[1] - 1, b[1], b[1] + 512, whole]
                {
                    assert_eq!(road.inside(b, t), road.inside_plain(b, t), "inside road {ri} t={t}");
                }
            }
        }

        // Verify handed-off `foot_with_near` equals `foot_plain` on a real bored road across mouths & banks.
        let corner = case.square.map(|n| n * SQUARE);
        let places = &list.places[..list.place_count];
        let bored_road = list.roads[..list.road_count].iter().find(|r| r.bored > 0).expect("bored road");
        let mut checked = 0;
        for gx in (0..=SQUARE).step_by(16) {
            for gz in (0..=SQUARE).step_by(16) {
                let spot = [gx * Q, gz * Q];
                if let Some(near) = bored_road.near(spot) {
                    let world = [corner[0] + gx, corner[1] + gz];
                    let want =
                        foot_plain(&map, case.seed, world, spot, places.iter(), std::slice::from_ref(bored_road));
                    let got =
                        foot_with_near(&mut Uncached, (&map, case.seed), world, spot, places.iter(), bored_road, near);
                    assert_eq!(got, want, "foot_with_near at {world:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "expected cover/bank hits, got {checked}");
    }
}
