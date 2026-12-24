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

/// A number drawn for the seed, the salt and a point of whole numbers. The world's end lies 2^30 voxels
/// out, so every such point fits an `i32`.
pub(super) fn draw(seed: u64, salt: u64, at: [i64; 2]) -> u64 {
    mix(seed, salt, at[0] as i32, 0, at[1] as i32)
}

/// The middle of `value`'s range.
pub(super) const MIDDLE: i64 = 32640;

/// Smoothstepped value noise in 0..=65280, in cells of `1 << shift` voxels.
pub(super) fn value(seed: u64, salt: u64, x: i64, z: i64, shift: u32) -> i64 {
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
