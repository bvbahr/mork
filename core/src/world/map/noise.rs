//! Value noise with 16 bits of fraction, so that the slow fields do not step.

use super::super::worldgen::mix;

/// The map's noise fields' salts.
pub(super) const CLIMATE: [u64; 2] = [100, 102];
pub(super) const PUSH: u64 = 77;
pub(super) const DISTRICT: u64 = 104;
/// The first of three, one an octave of the land.
pub(super) const LAND: u64 = 110;
/// The first of four, one a spot a place may take.
pub(super) const SPOT: u64 = 120;
pub(super) const DRAW: u64 = 130;
pub(super) const TIE: u64 = 131;
/// Which plots ask for a lone building, and of which kind.
pub(super) const LONE: u64 = 140;
/// The first of four, one a spot a lone building may take.
pub(super) const LONE_SPOT: u64 = 141;
/// The first of two, one a size of [`ragged`]'s lobes: those of a place's edge and those of a border's patches.
pub(super) const PLACE_EDGE: u64 = 150;
pub(super) const PATCHES: u64 = 152;

/// The first of two, one an end of a link: the arch its road is laid round.
pub(super) const BEND: u64 = 150;

/// A number drawn for the seed, the salt and a point of whole numbers. The world's end lies 2^30 voxels
/// out, so every such point fits an `i32`.
pub(super) fn draw(seed: u64, salt: u64, at: [i64; 2]) -> u64 {
    mix(seed, salt, at[0] as i32, 0, at[1] as i32)
}

/// The middle of `value`'s range.
pub(super) const MIDDLE: i64 = 32640;

/// Smoothstepped value noise in 0..=65280, in cells of `1 << shift` voxels.
#[cfg(test)]
pub(super) fn value_plain(seed: u64, salt: u64, x: i64, z: i64, shift: u32) -> i64 {
    let size = 1i64 << shift;
    let cell = [x >> shift, z >> shift];
    // `t` in 0..size to 0..=65536, smoothstepped.
    let ease = |t: i64| {
        let t = (t << 16) >> shift;
        (t * t * (3 * 65536 - 2 * t)) >> 32
    };
    let (fx, fz) = (ease(x & (size - 1)), ease(z & (size - 1)));
    let corner = |dx, dz| (draw(seed, salt, [cell[0] + dx, cell[1] + dz]) & 0xff) as i64;
    let near = corner(0, 0) * (65536 - fx) + corner(1, 0) * fx;
    let far = corner(0, 1) * (65536 - fx) + corner(1, 1) * fx;
    (near * (65536 - fz) + far * fz) >> 24
}

/// Smoothstep fraction in `0..=65536` for `t = coord & ((1 << shift) - 1)`.
#[inline]
fn ease(t: i64, shift: u32) -> i64 {
    let t = (t << 16) >> shift;
    (t * t * (3 * 65536 - 2 * t)) >> 32
}

/// Bilinear interpolation of four `0..=255` cell corners at `(fx, fz)` in `0..=65536`, bit-exact to
/// `(near * (65536 - fz) + far * fz) >> 24`.
#[inline]
fn bilerp(c: [u8; 4], fx: i64, fz: i64) -> i64 {
    let [c00, c10, c01, c11] = c.map(i64::from);
    let near = (c00 << 16) + (c10 - c00) * fx;
    let far = (c01 << 16) + (c11 - c01) * fx;
    ((near << 16) + (far - near) * fz) >> 24
}

#[inline]
pub(super) fn draw_corners(seed: u64, salt: u64, cell: [i64; 2]) -> [u8; 4] {
    [
        (draw(seed, salt, [cell[0], cell[1]]) & 0xff) as u8,
        (draw(seed, salt, [cell[0] + 1, cell[1]]) & 0xff) as u8,
        (draw(seed, salt, [cell[0], cell[1] + 1]) & 0xff) as u8,
        (draw(seed, salt, [cell[0] + 1, cell[1] + 1]) & 0xff) as u8,
    ]
}

/// Smoothstepped value noise in 0..=65280, in cells of `1 << shift` voxels.
#[inline]
pub fn value(seed: u64, salt: u64, x: i64, z: i64, shift: u32) -> i64 {
    let mask = (1i64 << shift) - 1;
    let (fx, fz) = (ease(x & mask, shift), ease(z & mask, shift));
    bilerp(draw_corners(seed, salt, [x >> shift, z >> shift]), fx, fz)
}

/// How far an edge between two kinds of ground is out at a column, -32640..=32640 ([`MIDDLE`]) of the most it may be:
/// lobes of 32 m and of 16 m, eased once more so that they reach the ends of it.
pub(super) fn ragged(seed: u64, salt: u64, x: i64, z: i64) -> i64 {
    const MOST: i64 = 2 * MIDDLE;
    let lobes = (value(seed, salt, x, z, 6) + value(seed, salt + 1, x, z, 5)) / 2;
    lobes * lobes * (3 * MOST - 2 * lobes) / (MOST * MOST) - MIDDLE
}

/// The most [`ragged`] differs between two columns at most `reach` apart on both axes.
///
/// A [`value`] changes by at most two parts of its range over a cell gone through slantwise: with one corner unlike
/// the three others, which is the steepest, by `e'(x)(1 - e(z)) + e'(z)(1 - e(x))` of the ease `e`, 1.99 at most.
/// Rounding takes under 3 of a value and 1 of their mean. The last ease makes one and a half times as much of that at
/// most, and rounds once more.
pub(super) const fn ragged_change(reach: i64) -> i64 {
    let lobes = reach * 2 * 2 * MIDDLE * (64 + 32) / (64 * 32) / 2 + 4;
    (3 * lobes + 1) / 2 + 1
}

/// Exact integer square root for all `v in 0..=i64::MAX` via IEEE-754 `f64::sqrt` plus a one-step
/// exactness correction. `(r + 1)^2 <= 3_037_000_501^2 < u64::MAX`, so the checks never overflow.
#[inline]
pub(super) fn isqrt(v: i64) -> i64 {
    debug_assert!(v >= 0);
    let u = v as u64;
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut r = (u as f64).sqrt() as u64;
    if r * r > u {
        r -= 1;
    } else if (r + 1) * (r + 1) <= u {
        r += 1;
    }
    r as i64
}

/// Exact integer square root for all `0 <= v < 2^52` (`k = isqrt(v) < 2^26`): `v as f64` is exact,
/// `f64::sqrt(v) >= k` by monotonicity, and for `(k+1)^2 - 1` the gap `1/(2(k+1)) >= 2^-27 > 2^-28 =
/// 0.5 ulp` below `k + 1`, so nearest-even `f64::sqrt` is strictly `< k + 1` with no correction needed.
#[inline]
pub(super) fn isqrt_small(v: i64) -> i64 {
    debug_assert!((0..(1i64 << 52)).contains(&v));
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let r = (v as u64 as f64).sqrt() as i64;
    r
}

/// Exact Barrett reciprocal for unsigned and signed integer division by a runtime positive `d: u64`.
/// With `m = floor((2^64 - 1) / d)`, `q = floor(n * m / 2^64)` satisfies `0 <= n - q * d < 2 * d` for
/// every `n: u64` and `d >= 1`, so at most one `+1` correction gives exact `n / d`.
#[derive(Clone, Copy)]
pub(super) struct Recip {
    d: u64,
    m: u64,
}

impl Recip {
    pub(super) const ONE: Self = Self { d: 1, m: u64::MAX };

    #[inline]
    pub(super) const fn from_parts(d: u64, m: u64) -> Self {
        Self { d, m }
    }

    #[inline]
    pub(super) const fn mult(self) -> u64 {
        self.m
    }

    #[inline]
    pub(super) fn new(d: u64) -> Self {
        debug_assert!(d > 0);
        Self { d, m: u64::MAX / d }
    }

    #[inline]
    pub(super) fn div_u64(self, n: u64) -> u64 {
        let mut q = ((u128::from(n) * u128::from(self.m)) >> 64) as u64;
        if n - q * self.d >= self.d {
            q += 1;
        }
        q
    }

    #[inline]
    pub(super) fn div_i64(self, n: i64) -> i64 {
        let q = self.div_u64(n.unsigned_abs());
        if n < 0 { q.wrapping_neg() as i64 } else { q as i64 }
    }

    #[inline]
    pub(super) fn div_euclid_i64(self, n: i64) -> i64 {
        let abs = n.unsigned_abs();
        let q = self.div_u64(abs);
        if n >= 0 {
            q as i64
        } else if q * self.d == abs {
            q.wrapping_neg() as i64
        } else {
            (q + 1).wrapping_neg() as i64
        }
    }
}

/// Source of noise values and cached map reciprocals, monomorphized for uncached (`Uncached`) and
/// per-square cached (`NoiseCache`) callers.
pub(super) trait Source {
    fn climate_pair(&mut self, seed: u64, x: i64, z: i64) -> [i64; 2];
    fn fade_recip(&mut self, denom: u64) -> Recip;
    fn land_oct(&mut self, seed: u64, oct: usize, x: i64, z: i64, shift: u32) -> i64;
    fn district(&mut self, seed: u64, x: i64, z: i64) -> i64;
}

/// Zero-sized uncached source for standalone calls (`Map::land`, `Map::country`, `List::foot`).
pub(super) struct Uncached;

impl Source for Uncached {
    #[inline]
    fn climate_pair(&mut self, seed: u64, x: i64, z: i64) -> [i64; 2] {
        let [ux, uz] = [ease(x & 4095, 12), ease(z & 4095, 12)];
        let c12 = [x >> 12, z >> 12];
        let v100 = bilerp(draw_corners(seed, CLIMATE[0], c12), ux, uz);
        let v102 = bilerp(draw_corners(seed, CLIMATE[1], c12), ux, uz);
        let [vx, vz] = [ease(x & 2047, 11), ease(z & 2047, 11)];
        let c11 = [x >> 11, z >> 11];
        let v101 = bilerp(draw_corners(seed, CLIMATE[0] + 1, c11), vx, vz);
        let v103 = bilerp(draw_corners(seed, CLIMATE[1] + 1, c11), vx, vz);
        [(2 * v100 + v101) / 3, (2 * v102 + v103) / 3]
    }

    #[inline]
    fn fade_recip(&mut self, denom: u64) -> Recip {
        Recip::new(denom)
    }

    #[inline]
    fn land_oct(&mut self, seed: u64, oct: usize, x: i64, z: i64, shift: u32) -> i64 {
        if oct == 3 && (x | z).trailing_zeros() >= 3 {
            return ((draw(seed, LAND + 3, [x >> 3, z >> 3]) & 0xff) as i64) << 8;
        }
        value(seed, LAND + oct as u64, x, z, shift)
    }

    #[inline]
    fn district(&mut self, seed: u64, x: i64, z: i64) -> i64 {
        value(seed, DISTRICT, x, z, 13)
    }
}

#[derive(Clone, Copy)]
struct Cell {
    cx: i32,
    cz: i32,
    c: [u8; 4],
}

impl Cell {
    const EMPTY: Self = Self { cx: i32::MIN, cz: 0, c: [0; 4] };
}

#[derive(Clone, Copy)]
struct PairCell {
    cx: i32,
    cz: i32,
    c0: [u8; 4],
    c1: [u8; 4],
}

impl PairCell {
    const EMPTY: Self = Self { cx: i32::MIN, cz: 0, c0: [0; 4], c1: [0; 4] };
}

/// Direct-mapped per-square cache of noise cell corners and start-fade reciprocal, owned inside
/// `Builder`'s scratch (`Asked`) and cleared at the start of every square.
#[derive(Clone, Copy)]
pub(super) struct NoiseCache {
    seed: u64,
    fade_denom: u64,
    fade_recip: Recip,
    climate12: [PairCell; 4],
    climate11: [PairCell; 16],
    land10: [Cell; 16],
    land8: [Cell; 16],
    land6: [Cell; 64],
    district13: [Cell; 4],
}

impl NoiseCache {
    pub(super) const SLOTS: u32 = 4 + 16 + 16 + 16 + 64 + 4;

    pub(super) const fn new() -> Self {
        Self {
            seed: 0,
            fade_denom: 0,
            fade_recip: Recip::ONE,
            climate12: [PairCell::EMPTY; 4],
            climate11: [PairCell::EMPTY; 16],
            land10: [Cell::EMPTY; 16],
            land8: [Cell::EMPTY; 16],
            land6: [Cell::EMPTY; 64],
            district13: [Cell::EMPTY; 4],
        }
    }

    pub(super) fn clear(&mut self) {
        self.fade_denom = 0;
        for slot in &mut self.climate12 {
            slot.cx = i32::MIN;
        }
        for slot in &mut self.climate11 {
            slot.cx = i32::MIN;
        }
        for slot in &mut self.land10 {
            slot.cx = i32::MIN;
        }
        for slot in &mut self.land8 {
            slot.cx = i32::MIN;
        }
        for slot in &mut self.land6 {
            slot.cx = i32::MIN;
        }
        for slot in &mut self.district13 {
            slot.cx = i32::MIN;
        }
    }

    #[cold]
    pub(super) fn reset_seed(&mut self, seed: u64) {
        self.clear();
        self.seed = seed;
    }

    #[inline]
    pub(super) fn ensure_seed(&mut self, seed: u64) {
        if self.seed != seed {
            self.reset_seed(seed);
        }
    }

    #[inline]
    fn get_cell<const N: usize, const MASK: i32, const BITS: u32>(
        table: &mut [Cell; N],
        seed: u64,
        salt: u64,
        cell: [i64; 2],
    ) -> [u8; 4] {
        let (cx, cz) = (cell[0] as i32, cell[1] as i32);
        if cx == i32::MIN || i64::from(cx) != cell[0] || i64::from(cz) != cell[1] {
            return draw_corners(seed, salt, cell);
        }
        let idx = ((cx & MASK) | ((cz & MASK) << BITS)) as usize;
        let slot = &mut table[idx];
        if slot.cx == cx && slot.cz == cz {
            return slot.c;
        }
        let c = draw_corners(seed, salt, cell);
        *slot = Cell { cx, cz, c };
        c
    }

    #[inline]
    fn get_pair<const N: usize, const MASK: i32, const BITS: u32>(
        table: &mut [PairCell; N],
        seed: u64,
        salts: [u64; 2],
        cell: [i64; 2],
    ) -> ([u8; 4], [u8; 4]) {
        let (cx, cz) = (cell[0] as i32, cell[1] as i32);
        if cx == i32::MIN || i64::from(cx) != cell[0] || i64::from(cz) != cell[1] {
            return (draw_corners(seed, salts[0], cell), draw_corners(seed, salts[1], cell));
        }
        let idx = ((cx & MASK) | ((cz & MASK) << BITS)) as usize;
        let slot = &mut table[idx];
        if slot.cx == cx && slot.cz == cz {
            return (slot.c0, slot.c1);
        }
        let (c0, c1) = (draw_corners(seed, salts[0], cell), draw_corners(seed, salts[1], cell));
        *slot = PairCell { cx, cz, c0, c1 };
        (c0, c1)
    }
}

impl Source for NoiseCache {
    #[inline]
    fn climate_pair(&mut self, seed: u64, x: i64, z: i64) -> [i64; 2] {
        self.ensure_seed(seed);
        let [ux, uz] = [ease(x & 4095, 12), ease(z & 4095, 12)];
        let (c100, c102) = Self::get_pair::<4, 1, 1>(&mut self.climate12, seed, CLIMATE, [x >> 12, z >> 12]);
        let (v100, v102) = (bilerp(c100, ux, uz), bilerp(c102, ux, uz));

        let [vx, vz] = [ease(x & 2047, 11), ease(z & 2047, 11)];
        let (c101, c103) =
            Self::get_pair::<16, 3, 2>(&mut self.climate11, seed, [CLIMATE[0] + 1, CLIMATE[1] + 1], [x >> 11, z >> 11]);
        let (v101, v103) = (bilerp(c101, vx, vz), bilerp(c103, vx, vz));

        [(2 * v100 + v101) / 3, (2 * v102 + v103) / 3]
    }

    #[inline]
    fn fade_recip(&mut self, denom: u64) -> Recip {
        if self.fade_denom != denom {
            self.fade_denom = denom;
            self.fade_recip = Recip::new(denom);
        }
        self.fade_recip
    }

    #[inline]
    fn land_oct(&mut self, seed: u64, oct: usize, x: i64, z: i64, shift: u32) -> i64 {
        if oct == 3 {
            if (x | z).trailing_zeros() >= 3 {
                return ((draw(seed, LAND + 3, [x >> 3, z >> 3]) & 0xff) as i64) << 8;
            }
            return value(seed, LAND + 3, x, z, 3);
        }
        self.ensure_seed(seed);
        let mask = (1i64 << shift) - 1;
        let (fx, fz) = (ease(x & mask, shift), ease(z & mask, shift));
        let cell = [x >> shift, z >> shift];
        let salt = LAND + oct as u64;
        let c = match oct {
            0 => Self::get_cell::<16, 3, 2>(&mut self.land10, seed, salt, cell),
            1 => Self::get_cell::<16, 3, 2>(&mut self.land8, seed, salt, cell),
            _ => Self::get_cell::<64, 7, 3>(&mut self.land6, seed, salt, cell),
        };
        bilerp(c, fx, fz)
    }

    #[inline]
    fn district(&mut self, seed: u64, x: i64, z: i64) -> i64 {
        self.ensure_seed(seed);
        let (fx, fz) = (ease(x & 8191, 13), ease(z & 8191, 13));
        let c = Self::get_cell::<4, 1, 1>(&mut self.district13, seed, DISTRICT, [x >> 13, z >> 13]);
        bilerp(c, fx, fz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_and_recip_match_exact() {
        const MAX_ROOT: i64 = 3_037_000_499;
        assert_eq!(isqrt(0), 0);
        assert_eq!(isqrt(1), 1);
        assert_eq!(isqrt(i64::MAX), i64::MAX.isqrt());
        assert_eq!(isqrt_small(0), 0);
        assert_eq!(isqrt_small((1i64 << 52) - 1), ((1i64 << 52) - 1).isqrt());

        // Every n^2 - 1, n^2, n^2 + 1 for n = 1..=20_000 (both isqrt and isqrt_small).
        for n in 1..=20_000_i64 {
            let sq = n * n;
            for v in [sq - 1, sq, sq + 1] {
                let want = v.isqrt();
                assert_eq!(isqrt(v), want, "isqrt({v}) at n={n}");
                assert_eq!(isqrt_small(v), want, "isqrt_small({v}) at n={n}");
            }
        }

        // Power-of-two edges up to MAX_ROOT (for isqrt) and (1 << 26) - 1 (for isqrt_small).
        for bits in 15..=31_u32 {
            let base = 1i64 << bits;
            for delta in -16..=16_i64 {
                let n = base + delta;
                if !(1..=MAX_ROOT).contains(&n) {
                    continue;
                }
                let sq = n * n;
                for v in [sq - 1, sq, sq.saturating_add(1)] {
                    let want = v.isqrt();
                    assert_eq!(isqrt(v), want, "isqrt({v}) at n={n}");
                    if v < (1i64 << 52) {
                        assert_eq!(isqrt_small(v), want, "isqrt_small({v}) at n={n}");
                    }
                }
            }
        }
        // Boundary around 2^26 - 1 for isqrt_small.
        for n in ((1i64 << 26) - 64)..(1i64 << 26) {
            let sq = n * n;
            for v in [sq - 1, sq, sq + 1] {
                if v < (1i64 << 52) {
                    assert_eq!(isqrt_small(v), v.isqrt(), "isqrt_small({v}) at n={n}");
                }
            }
        }

        // Drawn values across the full i64 and < 2^52 ranges.
        for i in 0..10_000_i64 {
            let h = draw(777, 1, [i, i ^ 0x55aa]);
            let v_full = (h & (i64::MAX as u64)) as i64;
            assert_eq!(isqrt(v_full), v_full.isqrt(), "drawn full {v_full}");
            let v_small = (h & ((1u64 << 52) - 1)) as i64;
            assert_eq!(isqrt_small(v_small), v_small.isqrt(), "drawn small {v_small}");
        }
        check_recip();
    }

    fn check_recip() {
        let divisors: &[u64] = &[
            1,
            2,
            3,
            7,
            100,
            255,
            256,
            257,
            1023,
            1024,
            65_535,
            262_144,
            u64::from(u32::MAX),
            1 << 32,
            (1u64 << 40) - 1,
            i64::MAX as u64,
            u64::MAX,
        ];
        for &d in divisors {
            let r = Recip::new(d);
            let mut u_cases = vec![0, 1, u64::MAX - 1, u64::MAX];
            for k in [d.saturating_sub(1), d, d.saturating_add(1), d.saturating_mul(2).saturating_sub(1)] {
                u_cases.push(k);
            }
            for n in u_cases {
                assert_eq!(r.div_u64(n), n / d, "div_u64({n}, {d})");
            }
            if let Ok(di) = i64::try_from(d) {
                for n in [
                    i64::MIN,
                    i64::MIN + 1,
                    -di.saturating_mul(2).saturating_sub(1),
                    (-di).saturating_sub(1),
                    -di,
                    -di + 1,
                    -1,
                    0,
                    1,
                    di - 1,
                    di,
                    di.saturating_add(1),
                    i64::MAX,
                ] {
                    if n == i64::MIN && di == 1 {
                        continue;
                    }
                    assert_eq!(r.div_i64(n), n / di, "div_i64({n}, {di})");
                    assert_eq!(r.div_euclid_i64(n), n.div_euclid(di), "div_euclid_i64({n}, {di})");
                }
            }
        }
        for i in 0..5_000_i64 {
            let h0 = draw(888, 2, [i, 1]);
            let h1 = draw(888, 3, [i, 2]);
            let d = (h0 % 5_000_000) + 1;
            let r = Recip::new(d);
            assert_eq!(r.div_u64(h1), h1 / d);
            let ni = h1 as i64;
            let di = d as i64;
            assert_eq!(r.div_i64(ni), ni / di);
            assert_eq!(r.div_euclid_i64(ni), ni.div_euclid(di));
        }
    }

    /// What the short way over many columns rests on: a ragged edge changes by no more than is reckoned, and by not so
    /// much less that the reckoning would hold of anything.
    #[test]
    fn a_ragged_edge_changes_no_more_than_is_reckoned() {
        for reach in [1, 2, 8] {
            let mut most = 0;
            for i in 0..400_000_i64 {
                let [x, z] = [i * 7 % 6_151, i * 3 / 5];
                let from = ragged(5, PATCHES, x, z);
                for [dx, dz] in [[1, 1], [1, -1], [1, 0], [0, 1]] {
                    most = most.max((ragged(5, PATCHES, x + dx * reach, z + dz * reach) - from).abs());
                }
            }
            let reckoned = ragged_change(reach);
            assert!(most <= reckoned && 2 * most > reckoned, "{most} of {reckoned} by {reach}");
        }
    }
}
