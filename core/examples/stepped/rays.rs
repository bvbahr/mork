//! Rays in a scene, as an aim and a blow cast them. After the scene (`faceted/scene.rs`) come `ASKS` rays, each the place
//! it starts from (the chunk's 3 × i32 and the offset's 3 × f32), its direction (3 × i16) and its reach in metres (f32).

use mork_core::actors::position::MorkPosition;
use mork_core::movement::facets::ray::{Cast, HitKind, cast};
use mork_core::world::coords::VoxelPos;

use super::scene::{ORIGIN, Scene, along};
use super::{CHUNK_CELLS, METRE};
use crate::drawn::{Case, Rng, fold};

const ASKS: usize = 64;
/// A chunk's edge in metres.
const CHUNK: i32 = CHUNK_CELLS as i32 * 2;

pub struct Rays {
    scene: Scene,
    asks: Vec<Ask>,
}

struct Ask {
    from: MorkPosition,
    direction: [i16; 3],
    reach: f32,
}

impl Case for Rays {
    const SEED: u64 = 0x7261_7973;
    const AT_ONCE: usize = 1;

    fn drawn(r: &mut Rng, kind: usize) -> Self {
        let scene = Scene::drawn(r, kind);
        let asks = (0..ASKS)
            .map(|_| Ask {
                from: if scene.ground { eyes(r, &scene) } else { anywhere(r) },
                direction: direction(r),
                reach: r.one(&[3.0, 5.0, 5.0, 6.0, 40.0, 0.5]),
            })
            .collect();
        Self { scene, asks }
    }

    fn ground(&self) -> bool {
        self.scene.ground
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.scene.write(out);
        for Ask { from, direction, reach } in &self.asks {
            out.extend(from.chunk.iter().flat_map(|c| c.to_le_bytes()));
            out.extend(from.offset.iter().flat_map(|o| o.to_le_bytes()));
            out.extend(direction.iter().flat_map(|d| d.to_le_bytes()));
            out.extend(reach.to_le_bytes());
        }
    }

    const ASKS: usize = ASKS;

    fn kinds(&self) -> Vec<(&'static str, usize)> {
        let met: Vec<_> = self.asks.iter().map(|ask| (ask, ask.cast(&self.scene))).collect();
        let of = |name, is: fn(&Ask, &Cast) -> bool| (name, met.iter().filter(|(ask, cast)| is(ask, cast)).count());
        vec![
            of("a ray that begins in what is solid", |_, cast| kind(cast) == 2),
            of("a ray to a face", |_, cast| kind(cast) == 3),
            of("a ray to a facet", |_, cast| kind(cast) == 4),
            of("a ray that meets nothing", |_, cast| kind(cast) == 0),
            of("a ray to a chunk that isn't held", |_, cast| kind(cast) == 1),
            of("a ray along an axis", |ask, _| ask.direction.iter().filter(|&&d| d == 0).count() == 2),
            of("a ray that goes as far along two axes", |ask, _| {
                let [x, y, z] = ask.direction.map(i16::unsigned_abs);
                x != 0 && (x == y || x == z) || y != 0 && y == z
            }),
            of("a ray from a voxel's side", |ask, _| ask.from.offset.iter().any(|o| (o * 2.0).fract() == 0.0)),
        ]
    }

    fn rare(&self) -> Vec<(&'static str, usize)> {
        let far = |ask: &&Ask| matches!(ask.cast(&self.scene), Cast::Hit(hit) if hit.distance > CHUNK as f32);
        vec![("a ray of over a chunk to what it meets", self.asks.iter().filter(far).count())]
    }

    fn answer(&self) -> u64 {
        fold(self.asks.iter().flat_map(|ask| told(&ask.cast(&self.scene))))
    }

    /// The rays alone.
    fn timed(&self) -> u64 {
        self.asks.iter().fold(0, |sum, ask| match ask.cast(&self.scene) {
            Cast::Hit(hit) => sum.wrapping_add(hit.distance.to_bits().into()),
            _ => sum,
        })
    }
}

impl Ask {
    fn cast(&self, scene: &Scene) -> Cast {
        cast(&self.from, self.direction, self.reach, scene)
    }
}

/// What a cast came to, by a number.
const fn kind(cast: &Cast) -> i64 {
    match cast {
        Cast::Miss => 0,
        Cast::Unheld(_) => 1,
        Cast::Hit(hit) => match hit.kind {
            HitKind::Inside => 2,
            HitKind::Face(_) => 3,
            HitKind::Facet(_) => 4,
        },
    }
}

/// Its number, the voxel, whether there is one before it and which, the face's normal or the facet's gradient, and the
/// distance's bits.
fn told(cast: &Cast) -> [i64; 12] {
    let (voxel, before, side, distance) = match cast {
        Cast::Miss => ([0; 3], None, [0; 3], 0.0),
        Cast::Unheld(voxel) => (of(*voxel), None, [0; 3], 0.0),
        Cast::Hit(hit) => {
            let side = match hit.kind {
                HitKind::Inside => [0; 3],
                HitKind::Face(side) | HitKind::Facet(side) => side,
            };
            (of(hit.voxel), hit.before.map(of), side, hit.distance)
        }
    };
    let ([x, y, z], [bx, by, bz], [sx, sy, sz]) = (voxel, before.unwrap_or_default(), side);
    let bits = i64::from(distance.to_bits());
    let [x, y, z, bx, by, bz, sx, sy, sz] = [x, y, z, bx, by, bz, sx, sy, sz].map(i64::from);
    [kind(cast), x, y, z, before.is_some().into(), bx, by, bz, sx, sy, sz, bits]
}

const fn of(voxel: VoxelPos) -> [i32; 3] {
    [voxel.x, voxel.y, voxel.z]
}

/// A place in units from the scene's middle.
fn place(at: [i32; 3]) -> MorkPosition {
    let origin = [ORIGIN.x, ORIGIN.y, ORIGIN.z];
    MorkPosition {
        chunk: std::array::from_fn(|i| origin[i] + at[i].div_euclid(CHUNK * METRE)),
        offset: at.map(|c| c.rem_euclid(CHUNK * METRE) as f32 / METRE as f32),
    }
}

/// The eyes of a body that rests on the ground.
fn eyes(r: &mut Rng, scene: &Scene) -> MorkPosition {
    let body = scene.resting(r);
    let up = body.low[1] + (body.high[1] - body.low[1]) / 20 * 19;
    place([i32::midpoint(body.low[0], body.high[0]), up, i32::midpoint(body.low[2], body.high[2])])
}

/// A place in the scene, often on a side or an edge of a voxel or by one, and at times by less than a unit.
fn anywhere(r: &mut Rng) -> MorkPosition {
    let most = CHUNK * METRE - 2;
    let mut from = place([0; 3].map(|_: i32| along(r, most)));
    for offset in &mut from.offset {
        match r.to(16) {
            0 => *offset = r.one(&[0.0, 1e-30, 1e-9, 3e-9, 1.0 / 1024.0, 7.999_999_5]),
            1 => *offset = r.within(0, (1 << 24) - 1) as f32 / (1 << 21) as f32,
            _ => {}
        }
    }
    from
}

/// Any way, or one along an axis or the diagonal of some, of which many edges and corners are met.
fn direction(r: &mut Rng) -> [i16; 3] {
    loop {
        let most = r.one(&[1, 1, 3, 16, 32_767, 32_767, 32_767, 32_767]);
        let mut way = [0; 3].map(|_: i32| r.within(-most, most) as i16);
        match r.to(16) {
            0 => way = [0; 3].map(|_: i32| r.one(&[i16::MIN, 0, i16::MAX])),
            1 | 2 => way[r.to(3) as usize] = 0,
            3 => way[r.to(3) as usize] = way[r.to(3) as usize],
            _ => {}
        }
        if way != [0; 3] {
            return way;
        }
    }
}
