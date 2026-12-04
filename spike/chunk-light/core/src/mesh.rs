//! Chunk meshing into neutral vertex data: no GPU types, the client picks its formats
//! (D-WAITJHUJJGGWCIPM). Faces between a block and a non-opaque neighbour are kept, with
//! per-corner sky light, block light and ambient occlusion; faces whose four corners agree merge
//! greedily, so a merged quad shades exactly like the faces it replaces.
//!
//! A corner's light is the brightest of the non-opaque voxels in front of the face around that
//! corner, never their average, so a face is never drawn darker than the voxel in front of it,
//! which is what the sim light reports there.

use crate::blocks::{AIR, BlockId};
use crate::coords::{ChunkPos, EDGE, VOLUME, local_index};
use crate::world::World;

/// One quad corner. Quads are four consecutive vertices, counter-clockwise seen from outside;
/// the client indexes them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vertex {
    /// Chunk-local corner position, 0..=EDGE.
    pub x: u8,
    pub y: u8,
    pub z: u8,
    /// Face direction, in `coords::DIRS` order.
    pub face: u8,
    pub block: BlockId,
    /// Sky light in the high nibble, block light in the low one.
    pub light: u8,
    /// Ambient occlusion, 0 (darkest) to 3 (open).
    pub ao: u8,
}

const P: usize = EDGE + 2;
const PADDED: usize = P * P * P;

const fn padded(x: usize, y: usize, z: usize) -> usize {
    x + P * (z + P * y)
}

/// Reusable buffers for meshing one chunk at a time.
pub struct Mesher {
    blocks: Vec<BlockId>,
    opaque: Vec<bool>,
    light: Vec<u8>,
    mask: Vec<u64>,
}

/// Face axes: the normal's axis, then the two tangent axes with u × v along +normal.
const AXES: [(usize, usize, usize); 3] = [(0, 1, 2), (1, 2, 0), (2, 0, 1)];

impl Mesher {
    pub fn new() -> Self {
        Self {
            blocks: vec![AIR; PADDED],
            opaque: vec![false; PADDED],
            light: vec![0; PADDED],
            mask: vec![0; EDGE * EDGE],
        }
    }

    /// Copies the chunk and a one-voxel shell of its neighbours. An unloaded neighbour counts as
    /// opaque and dark, so no face is made towards it.
    fn gather(&mut self, world: &World, pos: ChunkPos) {
        for oy in -1..=1i32 {
            for oz in -1..=1i32 {
                for ox in -1..=1i32 {
                    let slot = world.slot(pos.offset([ox, oy, oz]));
                    // The range of local coordinates this neighbour contributes, per axis.
                    let span = |o: i32| match o {
                        -1 => (EDGE - 1, EDGE, 0usize),
                        0 => (0, EDGE, 1),
                        _ => (0, 1, EDGE + 1),
                    };
                    let ((x0, x1, px), (y0, y1, py), (z0, z1, pz)) = (span(ox), span(oy), span(oz));
                    for y in y0..y1 {
                        for z in z0..z1 {
                            for x in x0..x1 {
                                let p = padded(px + x - x0, py + y - y0, pz + z - z0);
                                match slot {
                                    Some(s) => {
                                        let chunk = world.chunk(s);
                                        let i = local_index(x, y, z);
                                        self.blocks[p] = chunk.blocks.get(i);
                                        self.opaque[p] = chunk.blocks.is_opaque(i);
                                        self.light[p] = chunk.light[i];
                                    }
                                    None => {
                                        self.blocks[p] = AIR;
                                        self.opaque[p] = true;
                                        self.light[p] = 0;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Meshes the chunk in `slot` into `out` (cleared first); returns the quad count.
    pub fn mesh(&mut self, world: &World, slot: u32, out: &mut Vec<Vertex>) -> usize {
        out.clear();
        let chunk = world.chunk(slot);
        if chunk.blocks.uniform() == Some(AIR) {
            return 0;
        }
        self.gather(world, chunk.pos);
        for (axis, u_axis, v_axis) in AXES {
            for positive in [false, true] {
                let face = (2 * axis + usize::from(positive)) as u8;
                for layer in 1..=EDGE {
                    self.slice(axis, u_axis, v_axis, positive, layer, face, out);
                }
            }
        }
        out.len() / 4
    }

    #[allow(clippy::too_many_arguments)]
    fn slice(&mut self, axis: usize, ua: usize, va: usize, positive: bool, layer: usize, face: u8, out: &mut Vec<Vertex>) {
        let step = |a: usize| [1, P * P, P][a];
        let normal = step(axis) as isize * if positive { 1 } else { -1 };
        let (du, dv) = (step(ua) as isize, step(va) as isize);
        self.mask.fill(0);
        for v in 0..EDGE {
            for u in 0..EDGE {
                let mut c = [0usize; 3];
                c[axis] = layer;
                c[ua] = u + 1;
                c[va] = v + 1;
                let p = padded(c[0], c[1], c[2]);
                let block = self.blocks[p];
                let front = (p as isize + normal) as usize;
                if block == AIR || self.opaque[front] || self.blocks[front] == block {
                    continue;
                }
                // Corners in (u, v) order (0,0), (1,0), (1,1), (0,1).
                let mut corners = [(0u8, 0u8); 4];
                for (k, (cu, cv)) in [(-1, -1), (1, -1), (1, 1), (-1, 1)].into_iter().enumerate() {
                    let s1 = (front as isize + cu * du) as usize;
                    let s2 = (front as isize + cv * dv) as usize;
                    let diagonal = (front as isize + cu * du + cv * dv) as usize;
                    let (o1, o2, od) = (self.opaque[s1], self.opaque[s2], self.opaque[diagonal]);
                    let ao = if o1 && o2 { 0 } else { 3 - o1 as u8 - o2 as u8 - od as u8 };
                    let mut light = self.light[front];
                    let mut brighten = |q: usize| {
                        let l = self.light[q];
                        light = (light & 0x0f).max(l & 0x0f) | (light & 0xf0).max(l & 0xf0);
                    };
                    if !o1 {
                        brighten(s1);
                    }
                    if !o2 {
                        brighten(s2);
                    }
                    if !od && !(o1 && o2) {
                        brighten(diagonal);
                    }
                    corners[k] = (light, ao);
                }
                if corners.iter().all(|&c| c == corners[0]) {
                    let (light, ao) = corners[0];
                    self.mask[u + EDGE * v] = u64::from(block) << 16 | u64::from(light) << 8 | u64::from(ao) | 1 << 40;
                } else {
                    emit(out, axis, ua, va, positive, layer, (u, v), (1, 1), face, block, corners);
                }
            }
        }
        // Greedy merge of the uniform faces.
        for v in 0..EDGE {
            let mut u = 0;
            while u < EDGE {
                let key = self.mask[u + EDGE * v];
                if key == 0 {
                    u += 1;
                    continue;
                }
                let mut w = 1;
                while u + w < EDGE && self.mask[u + w + EDGE * v] == key {
                    w += 1;
                }
                let mut h = 1;
                'grow: while v + h < EDGE {
                    for k in 0..w {
                        if self.mask[u + k + EDGE * (v + h)] != key {
                            break 'grow;
                        }
                    }
                    h += 1;
                }
                for dv in 0..h {
                    self.mask[u + EDGE * (v + dv)..u + w + EDGE * (v + dv)].fill(0);
                }
                let corner = ((key >> 8) as u8, key as u8 & 3);
                emit(out, axis, ua, va, positive, layer, (u, v), (w, h), face, (key >> 16) as BlockId, [corner; 4]);
                u += w;
            }
        }
    }
}

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::too_many_arguments)]
fn emit(
    out: &mut Vec<Vertex>,
    axis: usize,
    ua: usize,
    va: usize,
    positive: bool,
    layer: usize,
    (u, v): (usize, usize),
    (w, h): (usize, usize),
    face: u8,
    block: BlockId,
    corners: [(u8, u8); 4],
) {
    // Padded layer `layer` is local voxel layer - 1; a positive face sits on the voxel's far side.
    let plane = (layer - 1 + usize::from(positive)) as u8;
    let at = |k: usize| {
        let (cu, cv) = [(0, 0), (w, 0), (w, h), (0, h)][k];
        let mut c = [0u8; 3];
        c[axis] = plane;
        c[ua] = (u + cu) as u8;
        c[va] = (v + cv) as u8;
        let (light, ao) = corners[k];
        Vertex { x: c[0], y: c[1], z: c[2], face, block, light, ao }
    };
    // u × v points along +normal, so (0,0), (1,0), (1,1), (0,1) winds counter-clockwise from
    // outside a positive face; a negative face takes them in reverse.
    if positive {
        out.extend([at(0), at(1), at(2), at(3)]);
    } else {
        out.extend([at(0), at(3), at(2), at(1)]);
    }
}

/// Worst case quads for one chunk (a 3D checkerboard), for sizing a client buffer.
pub const MAX_QUADS: usize = VOLUME / 2 * 6;
