//! Toy worldgen: integer-only hash-based value noise over cubic chunks. No floats anywhere
//! (D-276Z5EFVMZJ73CIW), so the output is bit-exact on every platform.

use crate::hash::Fnv1a;

pub(crate) const CHUNK_EDGE: usize = 16;
pub(crate) const CHUNK_VOLUME: usize = CHUNK_EDGE * CHUNK_EDGE * CHUNK_EDGE;

/// Lattice spacing in voxels; a chunk spans `CELLS` cells and so `CELLS + 1` lattice points per axis.
const CELL: usize = 8;
const CELLS: usize = CHUNK_EDGE / CELL;
const POINTS: usize = CELLS + 1;

pub(crate) type Chunk = [u8; CHUNK_VOLUME];

/// Chunks per axis in the digest block; the block is centred on the origin chunk.
const DIGEST_BLOCK_EDGE_MAX: u32 = 64;

fn lattice_value(seed: u64, x: i32, y: i32, z: i32) -> u32 {
    let mut hash = Fnv1a::new();
    hash.write_u64(seed);
    hash.write_i32(x);
    hash.write_i32(y);
    hash.write_i32(z);
    // The low byte of FNV-1a is the weakest; fold the high half into it.
    let h = hash.finish();
    ((h ^ (h >> 32)) & 0xff) as u32
}

/// Linear interpolation by `t` out of `CELL`, exact in integers.
fn lerp(a: u32, b: u32, t: u32) -> u32 {
    a * (CELL as u32 - t) + b * t
}

/// Writes the chunk at chunk coordinates (`cx`, `cy`, `cz`) into `out`.
pub(crate) fn generate_chunk(seed: u64, cx: i32, cy: i32, cz: i32, out: &mut Chunk) {
    let mut lattice = [[[0u32; POINTS]; POINTS]; POINTS];
    for (i, plane) in lattice.iter_mut().enumerate() {
        for (j, row) in plane.iter_mut().enumerate() {
            for (k, value) in row.iter_mut().enumerate() {
                let gx = cx.wrapping_mul(CELLS as i32).wrapping_add(i as i32);
                let gy = cy.wrapping_mul(CELLS as i32).wrapping_add(j as i32);
                let gz = cz.wrapping_mul(CELLS as i32).wrapping_add(k as i32);
                *value = lattice_value(seed, gx, gy, gz);
            }
        }
    }
    for z in 0..CHUNK_EDGE {
        for y in 0..CHUNK_EDGE {
            for x in 0..CHUNK_EDGE {
                let (i, fx) = (x / CELL, (x % CELL) as u32);
                let (j, fy) = (y / CELL, (y % CELL) as u32);
                let (k, fz) = (z / CELL, (z % CELL) as u32);
                let l = |di: usize, dj: usize, dk: usize| lattice[i + di][j + dj][k + dk];
                let x00 = lerp(l(0, 0, 0), l(1, 0, 0), fx);
                let x10 = lerp(l(0, 1, 0), l(1, 1, 0), fx);
                let x01 = lerp(l(0, 0, 1), l(1, 0, 1), fx);
                let x11 = lerp(l(0, 1, 1), l(1, 1, 1), fx);
                let y0 = lerp(x00, x10, fy);
                let y1 = lerp(x01, x11, fy);
                // Each lerp scales by CELL (8), so three of them scale by 512.
                let value = lerp(y0, y1, fz) / (CELL * CELL * CELL) as u32;
                out[(z * CHUNK_EDGE + y) * CHUNK_EDGE + x] = value as u8;
            }
        }
    }
}

const WALK_EDGE: u32 = 8;
/// Chunks on the fixed walk from the origin that servers stream digests of.
pub(crate) const WALK_CHUNKS: u32 = WALK_EDGE * WALK_EDGE * WALK_EDGE;

/// Generates chunk `index` of the walk; the index wraps.
pub(crate) fn generate_walk_chunk(seed: u64, index: u32, out: &mut Chunk) {
    let walk = index % WALK_CHUNKS;
    let (x, y, z) = (walk % WALK_EDGE, walk / WALK_EDGE % WALK_EDGE, walk / (WALK_EDGE * WALK_EDGE));
    generate_chunk(seed, x as i32, y as i32, z as i32, out);
}

pub(crate) fn chunk_digest(chunk: &Chunk) -> u64 {
    let mut digest = Fnv1a::new();
    digest.write(chunk);
    digest.finish()
}

/// Digest of the `edge`³ block of chunks centred on the origin chunk. `None` if `edge` is
/// zero or above the cap.
pub fn block_digest(seed: u64, edge: u32) -> Option<u64> {
    if edge == 0 || edge > DIGEST_BLOCK_EDGE_MAX {
        return None;
    }
    let low = -((edge / 2) as i32);
    let mut chunk = [0u8; CHUNK_VOLUME];
    let mut digest = Fnv1a::new();
    for dz in 0..edge as i32 {
        for dy in 0..edge as i32 {
            for dx in 0..edge as i32 {
                generate_chunk(seed, low + dx, low + dy, low + dz, &mut chunk);
                digest.write(&chunk);
            }
        }
    }
    Some(digest.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_inputs_give_same_chunk() {
        let (mut a, mut b) = ([0u8; CHUNK_VOLUME], [0u8; CHUNK_VOLUME]);
        generate_chunk(7, -3, 2, 9, &mut a);
        generate_chunk(7, -3, 2, 9, &mut b);
        assert_eq!(a, b);
    }

    #[test]
    fn neighbouring_chunks_agree_on_their_shared_face() {
        let (mut a, mut b) = ([0u8; CHUNK_VOLUME], [0u8; CHUNK_VOLUME]);
        generate_chunk(1, 0, 0, 0, &mut a);
        generate_chunk(1, 1, 0, 0, &mut b);
        // The lattice at the shared boundary is identical, so b's x=0 plane continues a's x=15
        // plane smoothly: the step between them is at most one cell's worth of change.
        let step = a[15].abs_diff(b[0]);
        assert!(step <= 255 / CELL as u8 + 1);
    }

    #[test]
    fn digest_rejects_bad_edges() {
        assert!(block_digest(0, 0).is_none());
        assert!(block_digest(0, 65).is_none());
    }
}
