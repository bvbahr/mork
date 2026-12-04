//! Wire-size proxies for what the authority replicates (D-X64KZJS6PXJEYSZI): a single edit, an
//! edited chunk as a difference from the generated one, and a column summary. Light and meshes
//! never travel. Encodings are plain LEB128 varints, uncompressed: sizes to compare 16 and 32,
//! not a protocol.

use crate::blocks::BlockId;
use crate::coords::{AREA, ChunkPos, EDGE, VOLUME};
use crate::world::Column;

pub fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

/// One block edit as an event: chunk, the chunk version it moves to, voxel and block.
pub fn encode_edit(out: &mut Vec<u8>, chunk: ChunkPos, version: u32, index: usize, block: BlockId) {
    for c in [chunk.x, chunk.y, chunk.z] {
        put_varint(out, zigzag(i64::from(c)));
    }
    put_varint(out, u64::from(version));
    put_varint(out, index as u64);
    put_varint(out, u64::from(block));
}

/// An edited chunk as state: runs of unchanged voxels alternating with runs of changed ones and
/// their blocks, against the generated chunk.
pub fn encode_chunk_diff(out: &mut Vec<u8>, generated: &[BlockId; VOLUME], current: impl Fn(usize) -> BlockId) {
    let mut i = 0;
    while i < VOLUME {
        let same = (i..VOLUME).take_while(|&k| current(k) == generated[k]).count();
        put_varint(out, same as u64);
        i += same;
        if i == VOLUME {
            break;
        }
        let changed = (i..VOLUME).take_while(|&k| current(k) != generated[k]).count();
        put_varint(out, changed as u64);
        for k in i..i + changed {
            put_varint(out, u64::from(current(k)));
        }
        i += changed;
    }
}

/// A column summary as full state: version, then every height as a difference from the previous
/// one (columns are smooth, so most fit a byte).
pub fn encode_column_full(out: &mut Vec<u8>, column: &Column) {
    put_varint(out, u64::from(column.version));
    let mut previous = 0i64;
    for &h in &column.heights {
        put_varint(out, zigzag(i64::from(h) - previous));
        previous = i64::from(h);
    }
}

/// A column summary as a difference from the generated heights, which the client computes from
/// the terrain seed: version, count, then (index, height) for each column that differs.
pub fn encode_column_delta(out: &mut Vec<u8>, column: &Column) {
    put_varint(out, u64::from(column.version));
    let changed = (0..AREA).filter(|&c| column.heights[c] != column.generated[c]);
    put_varint(out, changed.clone().count() as u64);
    for c in changed {
        put_varint(out, c as u64);
        put_varint(out, zigzag(i64::from(column.heights[c])));
    }
}

/// Chunks whose box meets a sphere of `radius` voxels around the centre of chunk (0, 0, 0): the
/// interest volume's chunk count.
pub fn chunks_in_sphere(radius: i32) -> usize {
    let edge = EDGE as i64;
    let centre = edge / 2;
    let reach = (i64::from(radius) + centre) / edge + 1;
    let mut count = 0;
    for cz in -reach..=reach {
        for cy in -reach..=reach {
            for cx in -reach..=reach {
                let near = |c: i64| (centre.clamp(c * edge, c * edge + edge - 1) - centre).pow(2);
                if near(cx) + near(cy) + near(cz) <= i64::from(radius).pow(2) {
                    count += 1;
                }
            }
        }
    }
    count
}

/// Chunk columns whose square meets a circle of `radius` voxels: how many column summaries a
/// client holds.
pub fn columns_in_circle(radius: i32) -> usize {
    let edge = EDGE as i64;
    let centre = edge / 2;
    let reach = (i64::from(radius) + centre) / edge + 1;
    let mut count = 0;
    for cz in -reach..=reach {
        for cx in -reach..=reach {
            let near = |c: i64| (centre.clamp(c * edge, c * edge + edge - 1) - centre).pow(2);
            if near(cx) + near(cz) <= i64::from(radius).pow(2) {
                count += 1;
            }
        }
    }
    count
}
