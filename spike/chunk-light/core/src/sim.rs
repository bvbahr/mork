//! Sim light: how lit a point is, for perception on the server, with no GPU. Rendering draws
//! from the same voxel light and adds only what is at least as bright, so what a player sees and
//! what a zombie perceives have one source of truth.
//!
//! Points are chunk plus offset (D-NSOU4ADVCOQXUYOB); geometry between two points runs in the
//! frame of the first one's chunk, so it is as precise far out as at the origin.

use crate::blocks::{MAX_LIGHT, is_opaque};
use crate::coords::{VoxelPos, WorldPos};
use crate::world::World;

/// How much of the sky light the sky gives now, 0..=15: 15 at noon, a few at a moonlit night,
/// 0 on a moonless one.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub level: u8,
}

/// A cone of light, such as a flashlight.
#[derive(Clone, Copy, Debug)]
pub struct Cone {
    pub origin: WorldPos,
    /// Unit length.
    pub direction: [f32; 3],
    /// Cosine of the half angle.
    pub cos_half_angle: f32,
    /// Voxels; the light fades linearly to nothing here.
    pub range: f32,
    pub level: u8,
}

impl World {
    /// The voxel light at `p`, sky scaled by `sky`: the brighter of block and sky. Unloaded is
    /// dark.
    pub fn light_at(&self, p: WorldPos, sky: Sky) -> u8 {
        self.voxel_light(p.voxel())
            .map_or(0, |(s, b)| b.max((u16::from(s) * u16::from(sky.level) / u16::from(MAX_LIGHT)) as u8))
    }

    /// The level `cone` gives at `p`: 0 outside the cone, past its range or behind an opaque
    /// voxel.
    pub fn cone_light(&self, cone: &Cone, p: WorldPos) -> u8 {
        let a = cone.origin.offset;
        let b = p.relative_to(cone.origin.chunk);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if distance >= cone.range {
            return 0;
        }
        if distance > 0.0 {
            let along = d[0] * cone.direction[0] + d[1] * cone.direction[1] + d[2] * cone.direction[2];
            if along < distance * cone.cos_half_angle {
                return 0;
            }
        }
        if !self.clear_line(cone.origin, p) {
            return 0;
        }
        (f32::from(cone.level) * (1.0 - distance / cone.range)).round() as u8
    }

    /// The light a perceiver sees at `p`: voxel light, and the brightest cone that reaches it.
    pub fn perceived_light(&self, p: WorldPos, sky: Sky, cones: &[Cone]) -> u8 {
        cones.iter().map(|c| self.cone_light(c, p)).fold(self.light_at(p, sky), u8::max)
    }

    /// Whether the segment from `from` to `to` passes no opaque voxel, the end voxels excluded:
    /// an Amanatides-Woo walk in `from`'s chunk frame. Unloaded voxels block.
    pub fn clear_line(&self, from: WorldPos, to: WorldPos) -> bool {
        let base = from.chunk.voxel(0);
        let a = from.offset;
        let b = to.relative_to(from.chunk);
        let cell = |p: [f32; 3]| p.map(|c| c.floor() as i32);
        let (mut v, target) = (cell(a), cell(b));
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let mut step = [0i32; 3];
        let mut t_max = [f32::INFINITY; 3];
        let mut t_delta = [f32::INFINITY; 3];
        for k in 0..3 {
            if d[k] > 0.0 {
                step[k] = 1;
                t_max[k] = ((v[k] + 1) as f32 - a[k]) / d[k];
                t_delta[k] = 1.0 / d[k];
            } else if d[k] < 0.0 {
                step[k] = -1;
                t_max[k] = (a[k] - v[k] as f32) / -d[k];
                t_delta[k] = -1.0 / d[k];
            }
        }
        let steps = (0..3).map(|k| (target[k] - v[k]).abs()).sum::<i32>();
        for _ in 0..steps {
            let k = if t_max[0] < t_max[1] {
                if t_max[0] < t_max[2] { 0 } else { 2 }
            } else if t_max[1] < t_max[2] {
                1
            } else {
                2
            };
            v[k] += step[k];
            t_max[k] += t_delta[k];
            if v == target {
                return true;
            }
            match self.block(VoxelPos::new(base.x + v[0], base.y + v[1], base.z + v[2])) {
                Some(id) if !is_opaque(id) => {}
                _ => return false,
            }
        }
        true
    }
}
