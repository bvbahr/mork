//! A chunk's mesh, made from its lit neighbourhood into neutral quads: no GPU types, the client
//! picks its own formats (D-WAITJHUJJGGWCIPM). A face is kept between a block and a neighbour that
//! is neither opaque nor the same block, with per-corner sky light, block light and ambient
//! occlusion; faces whose four corners agree merge greedily, so a merged quad shades exactly like
//! the faces it replaces.
//!
//! A corner's light is the brightest of the open voxels in front of the face around that corner,
//! never their average. Every corner of a face is so at least as bright as the voxel in front of
//! it, which is where the sim reads the face's light, and so is any blend of the corners: a face
//! is never drawn darker than the sim (D-DN5S2O3ILYK6OQWP).

use super::block::{AIR, MorkBlockId};
use super::coords::{EDGE, VOLUME, local_xyz};
use super::light::{CENTRE, LightVolume, SIDE, volume_index};

/// The most quads a chunk's mesh can have: a 3D checkerboard, every block showing six faces.
pub const MAX_QUADS: usize = VOLUME / 2 * 6;

/// One quad, packed into three words the client's shader unpacks:
/// - `0`: corner 0's chunk-local position, x, y and z 5 bits each, the face 3 bits (in
///   `-x, +x, -y, +y, -z, +z` order), and its width and height less one, 4 bits each.
/// - `1`: the block, 16 bits, then each corner's ambient occlusion, 2 bits each (0 darkest, 3 open).
/// - `2`: each corner's light, a byte each (`light::Light`).
///
/// Corners go round the face counter-clockwise in its (u, v) plane, u × v along the axis: (0, 0),
/// (w, 0), (w, h), (0, h). The axes are (y, z) for an x face, (z, x) for y and (x, y) for z.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quad(pub [u32; 3]);

/// Each face's normal axis and the two axes it spans, u × v along the normal.
pub const AXES: [(usize, usize, usize); 3] = [(0, 1, 2), (1, 2, 0), (2, 0, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub light: u8,
    pub ao: u8,
}

impl Quad {
    fn new(origin: [usize; 3], face: usize, (w, h): (usize, usize), block: MorkBlockId, corners: [Corner; 4]) -> Self {
        let position = origin[0] | origin[1] << 5 | origin[2] << 10;
        let shape = face << 15 | (w - 1) << 18 | (h - 1) << 22;
        let ao = corners.iter().enumerate().fold(0, |ao, (k, c)| ao | u32::from(c.ao) << (2 * k));
        let light = corners.iter().enumerate().fold(0, |light, (k, c)| light | u32::from(c.light) << (8 * k));
        Self([(position | shape) as u32, u32::from(block) | ao << 16, light])
    }

    pub fn origin(self) -> [usize; 3] {
        let w = self.0[0] as usize;
        [w & 31, w >> 5 & 31, w >> 10 & 31]
    }

    pub fn face(self) -> usize {
        (self.0[0] >> 15 & 7) as usize
    }

    pub fn size(self) -> (usize, usize) {
        ((self.0[0] >> 18 & 15) as usize + 1, (self.0[0] >> 22 & 15) as usize + 1)
    }

    pub fn block(self) -> MorkBlockId {
        (self.0[1] & 0xffff) as MorkBlockId
    }

    pub fn corner(self, k: usize) -> Corner {
        Corner { light: (self.0[2] >> (8 * k)) as u8, ao: (self.0[1] >> (16 + 2 * k) & 3) as u8 }
    }
}

/// What meshing keeps between chunks, made once so that meshing allocates nothing.
pub struct Mesher {
    /// One slice's faces that may merge, by `u + EDGE * v`: the block, light and ambient occlusion
    /// their corners share, and a bit saying a face is there; 0 for none.
    mask: Vec<u64>,
}

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

/// The volume index step along each axis.
const STEP: [isize; 3] = [1, (SIDE * SIDE) as isize, SIDE as isize];

/// Whether the face of `voxel` towards `front` is seen.
fn shows(volume: &LightVolume, voxel: usize, front: usize) -> bool {
    let block = volume.id(voxel);
    block != AIR && !volume.opaque(front) && volume.id(front) != block
}

impl Mesher {
    pub fn new() -> Self {
        Self { mask: vec![0; EDGE * EDGE] }
    }

    /// Whether the centre chunk of `volume`, laid, has any face to draw: most chunks of a view
    /// are all air or buried, and need no light.
    pub fn has_faces(volume: &LightVolume) -> bool {
        (0..VOLUME).any(|i| {
            let (x, y, z) = local_xyz(i);
            let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
            STEP.iter().any(|&step| {
                shows(volume, voxel, voxel.wrapping_add_signed(step))
                    || shows(volume, voxel, voxel.wrapping_sub_signed(step))
            })
        })
    }

    /// Meshes the centre chunk of `volume`, lit, into `out`, which it clears first.
    pub fn mesh(&mut self, volume: &LightVolume, out: &mut Vec<Quad>) {
        out.clear();
        for (axis, ua, va) in AXES {
            for positive in [false, true] {
                for layer in 0..EDGE {
                    self.slice(volume, (axis, ua, va), positive, layer, out);
                }
            }
        }
    }

    fn slice(
        &mut self,
        volume: &LightVolume,
        (axis, ua, va): (usize, usize, usize),
        positive: bool,
        layer: usize,
        out: &mut Vec<Quad>,
    ) {
        let face = 2 * axis + usize::from(positive);
        let normal = if positive { STEP[axis] } else { -STEP[axis] };
        let (du, dv) = (STEP[ua], STEP[va]);
        let at = |v: usize, step: isize| v.wrapping_add_signed(step);
        self.mask.fill(0);
        for v in 0..EDGE {
            for u in 0..EDGE {
                let mut c = [CENTRE; 3];
                c[axis] += layer;
                c[ua] += u;
                c[va] += v;
                let voxel = volume_index(c[0], c[1], c[2]);
                let block = volume.id(voxel);
                let front = at(voxel, normal);
                if !shows(volume, voxel, front) {
                    continue;
                }
                let corner = |(cu, cv): (isize, isize)| {
                    let (side_u, side_v) = (at(front, cu * du), at(front, cv * dv));
                    let diagonal = at(side_u, cv * dv);
                    let (ou, ov, od) = (volume.opaque(side_u), volume.opaque(side_v), volume.opaque(diagonal));
                    let ao = if ou && ov { 0 } else { 3 - u8::from(ou) - u8::from(ov) - u8::from(od) };
                    // The diagonal is seen round an open side only.
                    let seen = [(side_u, !ou), (side_v, !ov), (diagonal, !(od || ou && ov))];
                    let light =
                        seen.into_iter().filter(|(_, open)| *open).fold(volume.light(front), |light, (q, _)| {
                            let other = volume.light(q);
                            (light & 0x0f).max(other & 0x0f) | (light & 0xf0).max(other & 0xf0)
                        });
                    Corner { light, ao }
                };
                let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
                let origin = |(u, v): (usize, usize)| {
                    let mut o = [0; 3];
                    o[axis] = layer + usize::from(positive);
                    o[ua] = u;
                    o[va] = v;
                    o
                };
                if corners.iter().all(|c| *c == corners[0]) {
                    let Corner { light, ao } = corners[0];
                    self.mask[u + EDGE * v] = u64::from(block) << 16 | u64::from(light) << 8 | u64::from(ao) | 1 << 40;
                } else {
                    out.push(Quad::new(origin((u, v)), face, (1, 1), block, corners));
                }
            }
        }
        // Greedy merge of the faces whose corners agree.
        for v in 0..EDGE {
            let mut u = 0;
            while u < EDGE {
                let key = self.mask[u + EDGE * v];
                if key == 0 {
                    u += 1;
                    continue;
                }
                let w = (u..EDGE).take_while(|&x| self.mask[x + EDGE * v] == key).count();
                let h = (v..EDGE)
                    .take_while(|&y| self.mask[u + EDGE * y..u + w + EDGE * y].iter().all(|&k| k == key))
                    .count();
                for y in v..v + h {
                    self.mask[u + EDGE * y..u + w + EDGE * y].fill(0);
                }
                let corner = Corner { light: (key >> 8) as u8, ao: key as u8 & 3 };
                let mut o = [0; 3];
                o[axis] = layer + usize::from(positive);
                o[ua] = u;
                o[va] = v;
                out.push(Quad::new(o, face, (w, h), (key >> 16) as MorkBlockId, [corner; 4]));
                u += w;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::test_world;
    use crate::world::ChunkPos;
    use crate::world::chunk::air;
    use crate::world::coords::{SHIFT, local_xyz};
    use crate::world::light::{NEIGHBOUR_COLUMNS, NEIGHBOURS, block, neighbour_offset, sky};
    use crate::world::worldgen::Generator;

    /// Lights and meshes the seed's chunk `centre`, its neighbours all generated.
    fn generated(seed: u64, centre: ChunkPos) -> (LightVolume, Vec<Quad>) {
        let (table, worldgen) = (test_world().table(), test_world().worldgen);
        let mut generator = Generator::new();
        let mut scratch = air();
        let tops: [_; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
            let (dx, dz) = ((c % 3) as i32 - 1, (c / 3) as i32 - 1);
            generator.column_tops(&worldgen, seed, centre.x + dx, centre.z + dz, &table, &mut scratch)
        });
        let mut volume = LightVolume::new();
        volume.begin(centre, std::array::from_fn(|c| &tops[c]));
        for n in 0..NEIGHBOURS {
            let [dx, dy, dz] = neighbour_offset(n);
            generator.generate_chunk(
                &worldgen,
                seed,
                ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz),
                &mut scratch,
            );
            volume.lay(n, scratch.iter().copied(), &table);
        }
        volume.flood(&table);
        let mut quads = Vec::with_capacity(MAX_QUADS);
        Mesher::new().mesh(&volume, &mut quads);
        (volume, quads)
    }

    /// The unit faces a quad covers: each one's block voxel and the voxel in front, in the volume.
    fn faces(quad: Quad) -> impl Iterator<Item = (usize, usize)> {
        let (axis, ua, va) = AXES[quad.face() / 2];
        let positive = quad.face() % 2 == 1;
        let (w, h) = quad.size();
        (0..h).flat_map(move |v| {
            (0..w).map(move |u| {
                let mut c = quad.origin().map(|o| o + CENTRE);
                c[ua] += u;
                c[va] += v;
                let (block_at, front_at) = if positive { (c[axis] - 1, c[axis]) } else { (c[axis], c[axis] - 1) };
                let mut b = c;
                b[axis] = block_at;
                let mut f = c;
                f[axis] = front_at;
                (volume_index(b[0], b[1], b[2]), volume_index(f[0], f[1], f[2]))
            })
        })
    }

    /// Chunks with terrain, caves, a building with lamps, and the open sky above a slope.
    fn scenes() -> Vec<(u64, ChunkPos)> {
        let seed = 5;
        let building = crate::world::worldgen::plot_building(&test_world().worldgen, seed, 0, 0).expect("a building");
        let inside = ChunkPos::new(building.min_x >> SHIFT, (building.base + 3) >> SHIFT, building.min_z >> SHIFT);
        let surface = crate::world::worldgen::surface_height(seed, 40, 40);
        vec![
            (seed, inside),
            (seed, ChunkPos::new(2, surface >> SHIFT, 2)),
            (seed, ChunkPos::new(2, (surface >> SHIFT) - 3, 2)),
        ]
    }

    #[test]
    fn every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it() {
        for (seed, centre) in scenes() {
            let (volume, quads) = generated(seed, centre);
            assert!(!quads.is_empty(), "{centre:?} has faces to draw");
            let mut drawn = vec![0u8; VOLUME * 6];
            for quad in &quads {
                for (k, (block_voxel, front)) in faces(*quad).enumerate() {
                    assert_eq!(volume.id(block_voxel), quad.block(), "{centre:?} {quad:?} face {k}");
                    assert!(!volume.opaque(front));
                    for corner in (0..4).map(|k| quad.corner(k)) {
                        let sim = volume.light(front);
                        assert!(
                            sky(corner.light) >= sky(sim) && block(corner.light) >= block(sim),
                            "{centre:?} {quad:?}"
                        );
                    }
                    let (x, y, z) = (
                        block_voxel % SIDE - CENTRE,
                        block_voxel / (SIDE * SIDE) - CENTRE,
                        block_voxel / SIDE % SIDE - CENTRE,
                    );
                    drawn[(x | z << SHIFT | y << (2 * SHIFT)) * 6 + quad.face()] += 1;
                }
            }
            // Every face that should show is drawn exactly once.
            for i in 0..VOLUME {
                let (x, y, z) = local_xyz(i);
                let voxel = volume_index(CENTRE + x, CENTRE + y, CENTRE + z);
                for face in 0..6 {
                    let (axis, _, _) = AXES[face / 2];
                    let step = if face % 2 == 1 { STEP[axis] } else { -STEP[axis] };
                    let front = voxel.wrapping_add_signed(step);
                    let shows =
                        volume.id(voxel) != AIR && !volume.opaque(front) && volume.id(front) != volume.id(voxel);
                    assert_eq!(drawn[i * 6 + face], u8::from(shows), "{centre:?} voxel {x} {y} {z} face {face}");
                }
            }
        }
    }

    #[test]
    fn a_quad_keeps_what_it_was_made_of() {
        let corners = [
            Corner { light: 0xf3, ao: 3 },
            Corner { light: 0x01, ao: 0 },
            Corner { light: 0x7a, ao: 2 },
            Corner { light: 0, ao: 1 },
        ];
        let quad = Quad::new([16, 0, 7], 5, (16, 3), 300, corners);
        assert_eq!((quad.origin(), quad.face(), quad.size(), quad.block()), ([16, 0, 7], 5, (16, 3), 300));
        assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
    }
}
