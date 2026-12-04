//! Correctness of light across edits, loads and replication, and of the column heights.

use crate::blocks::{AIR, BlockId, CONCRETE, GLASS, GLOWSTICK, LAMP, STONE, is_opaque};
use crate::coords::{AREA, ChunkPos, EDGE, FLOOR_HEIGHT, MAX_CHUNK_Y, MAX_Y, MIN_Y, VOLUME, VoxelPos, WorldPos};
use crate::hash::SplitMix;
use crate::mesh::{Mesher, Vertex};
use crate::sim::{Cone, Sky};
use crate::world::{Role, World, WorldError};
use crate::worldgen::{block_at, surface_height};

const E: i32 = EDGE as i32;

fn load_box(world: &mut World, centre: ChunkPos, radius: i32) {
    for dy in -radius..=radius {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                world.load_chunk(centre.offset([dx, dy, dz])).expect("room in the pool");
            }
        }
    }
}

fn snapshot(world: &World) -> Vec<(ChunkPos, Vec<u8>)> {
    let mut chunks: Vec<_> = world.loaded_slots().map(|s| (world.chunk(s).pos, world.chunk(s).light.to_vec())).collect();
    chunks.sort_by_key(|c| c.0);
    chunks
}

/// Panics at the first voxel where `world`'s light differs from `expected`.
fn assert_light(world: &World, expected: &[(ChunkPos, Vec<u8>)], context: &str) {
    for (pos, light) in expected {
        let s = world.slot(*pos).expect("same chunks loaded");
        let actual = &world.chunk(s).light;
        if let Some(i) = (0..VOLUME).find(|&i| actual[i] != light[i]) {
            let v = pos.voxel(i);
            panic!(
                "{context}: light at {v:?} is sky {} block {}, expected sky {} block {}",
                actual[i] >> 4,
                actual[i] & 15,
                light[i] >> 4,
                light[i] & 15
            );
        }
    }
}

/// Recomputes from scratch and checks the incremental light matched it.
fn assert_matches_scratch(world: &mut World, context: &str) {
    let incremental = snapshot(world);
    world.relight_all();
    assert_light(world, &incremental, context);
}

/// The true topmost opaque voxel: loaded chunks as they are, the rest as generated.
fn brute_height(world: &World, x: i32, z: i32) -> i32 {
    let mut y = MAX_Y - 1;
    while y >= MIN_Y {
        let v = VoxelPos::new(x, y, z);
        let block = world.block(v).unwrap_or_else(|| block_at(world.seed(), v));
        if is_opaque(block) {
            return y;
        }
        y -= 1;
    }
    FLOOR_HEIGHT
}

fn surface_voxel(seed: u64, x: i32, z: i32) -> VoxelPos {
    VoxelPos::new(x, surface_height(seed, x, z), z)
}

#[test]
fn streamed_light_matches_light_from_scratch() {
    let seed = 3;
    let mut world = World::new(seed, Role::Authority, 64, 64);
    let centre = surface_voxel(seed, 40, 40).chunk();
    let mut order: Vec<_> = (0..27).collect();
    let mut rng = SplitMix::new(seed);
    for k in (1..order.len()).rev() {
        order.swap(k, rng.below(k as u32 + 1) as usize);
    }
    for k in order {
        world.load_chunk(centre.offset([k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1])).expect("room in the pool");
    }
    assert_matches_scratch(&mut world, "after streaming");
}

#[test]
fn edits_relight_like_scratch() {
    for seed in 0..12u64 {
        let mut world = World::new(seed, Role::Authority, 64, 64);
        let mut rng = SplitMix::new(seed ^ 0xed17);
        let base = surface_voxel(seed, rng.range(-500, 500), rng.range(-500, 500));
        load_box(&mut world, base.chunk(), 1);
        assert_matches_scratch(&mut world, "before edits");
        let reach = E / 2 + 4;
        for step in 0..60 {
            let (x, z) = (base.x + rng.range(-reach, reach), base.z + rng.range(-reach, reach));
            let (v, block): (VoxelPos, BlockId) = match rng.below(4) {
                // At the column's top: digs it away, or builds on it.
                0 => {
                    let h = world.height(x, z);
                    let v = if rng.below(2) == 0 { VoxelPos::new(x, h, z) } else { VoxelPos::new(x, h + 1 + rng.range(0, 6), z) };
                    (v, if v.y == h { AIR } else { STONE })
                }
                _ => {
                    let v = VoxelPos::new(x, base.y + rng.range(-reach, reach), z);
                    (v, [AIR, AIR, STONE, CONCRETE, GLASS, GLOWSTICK, LAMP][rng.below(7) as usize])
                }
            };
            if world.slot(v.chunk()).is_none() {
                continue;
            }
            world.set_block(v, block).expect("loaded");
            assert_eq!(world.height(x, z), brute_height(&world, x, z), "seed {seed} step {step}: height");
            assert_matches_scratch(&mut world, &format!("seed {seed} step {step}: {block} at {v:?}"));
        }
    }
}

/// A roof built 320 m (40 chunks of 16) above a client's interest volume, or at the world's top
/// if that is nearer, darkens the ground under it on the client, through the column summaries
/// alone; tearing it down brings the light back.
#[test]
fn roof_far_above_reaches_the_replica() {
    let seed = 7;
    let ground = surface_voxel(seed, 300, -200);
    let mut server = World::new(seed, Role::Authority, 64, 64);
    let mut client = World::new(seed, Role::Replica, 64, 64);
    load_box(&mut server, ground.chunk(), 1);
    load_box(&mut client, ground.chunk(), 1);
    let open = snapshot(&client);
    assert_light(&server, &open, "before the roof");
    let ground_top = server.height(ground.x, ground.z);

    let roof_y = (ground.y + 640).min(MAX_Y - 1);
    assert!(roof_y >> crate::coords::SHIFT > ground.chunk().y + 2, "the roof is outside the interest volume");
    let half = 12;
    for z in ground.z - half..ground.z + half {
        for x in ground.x - half..ground.x + half {
            let v = VoxelPos::new(x, roof_y, z);
            server.load_chunk(v.chunk()).expect("room in the pool");
            server.set_block(v, CONCRETE).expect("loaded");
        }
    }
    replicate(&server, &mut client, ground, half);
    assert_light(&server, &snapshot(&client), "client under the roof");
    let above_ground = VoxelPos::new(ground.x, ground_top + 1, ground.z);
    let (sky, _) = client.voxel_light(above_ground).expect("loaded");
    assert!(sky < 15, "sky under the roof is {sky}");
    assert_matches_scratch(&mut client, "client after the roof");

    for z in ground.z - half..ground.z + half {
        for x in ground.x - half..ground.x + half {
            server.set_block(VoxelPos::new(x, roof_y, z), AIR).expect("loaded");
        }
    }
    replicate(&server, &mut client, ground, half);
    assert_light(&client, &open, "client after the roof came down");
}

fn replicate(server: &World, client: &mut World, around: VoxelPos, half: i32) {
    let (low, high) = (VoxelPos::new(around.x - half, 0, around.z - half), VoxelPos::new(around.x + half, 0, around.z + half));
    for cz in low.column().z..=high.column().z {
        for cx in low.column().x..=high.column().x {
            let pos = crate::coords::ColumnPos { x: cx, z: cz };
            let column = server.column(pos).expect("server column");
            let heights: [i32; AREA] = column.heights;
            client.apply_column(pos, &heights, column.version);
        }
    }
}

#[test]
fn night_is_dark_underground_and_moonlit_outside() {
    let seed = 1;
    let mut world = World::new(seed, Role::Authority, 128, 64);
    let ground = surface_voxel(seed, 0, 0);
    load_box(&mut world, ground.chunk(), 1);
    let h = world.height(ground.x, ground.z);
    let at = |v: VoxelPos| WorldPos::voxel_centre(v);
    let sky_point = at(VoxelPos::new(ground.x, h + 1, ground.z));
    let moon = Sky { level: 4 };
    assert_eq!(world.light_at(sky_point, moon), 4);
    assert_eq!(world.light_at(sky_point, Sky { level: 15 }), 15);

    // A sealed stone box below the surface: pitch black, lit only by what is inside.
    let c = VoxelPos::new(ground.x, h - 12, ground.z);
    load_box(&mut world, c.chunk(), 1);
    for dz in -3..=3i32 {
        for dy in -3..=3i32 {
            for dx in -3..=3i32 {
                let shell = dx.abs() == 3 || dy.abs() == 3 || dz.abs() == 3;
                world.set_block(c.offset([dx, dy, dz]), if shell { STONE } else { AIR }).expect("loaded");
            }
        }
    }
    let inside = at(c);
    assert_eq!(world.light_at(inside, Sky { level: 15 }), 0);
    world.set_block(c.offset([2, 0, 0]), GLOWSTICK).expect("loaded");
    assert_eq!(world.light_at(inside, moon), 8);

    // A flashlight from one wall to the other, then blocked by a pillar.
    world.set_block(c.offset([2, 0, 0]), AIR).expect("loaded");
    let cone = Cone {
        origin: at(c.offset([-2, 0, 0])),
        direction: [1.0, 0.0, 0.0],
        cos_half_angle: 0.9,
        range: 16.0,
        level: 15,
    };
    let target = at(c.offset([2, 0, 0]));
    assert!(world.perceived_light(target, moon, &[cone]) > 10);
    assert_eq!(world.cone_light(&cone, at(c.offset([2, 2, -2]))), 0, "outside the cone");
    world.set_block(c.offset([1, 0, 0]), STONE).expect("loaded");
    assert_eq!(world.perceived_light(target, moon, &[cone]), 0);

    // The pillar is what a ray from the wall strikes; the box's wall is past it.
    let hit = world.raycast(cone.origin, cone.direction, 16.0).expect("the pillar");
    assert_eq!((hit.voxel, hit.before), (c.offset([1, 0, 0]), c));
    let up = world.raycast(at(c), [0.0, 1.0, 0.0], 16.0).expect("the ceiling");
    assert_eq!(up.voxel, c.offset([0, 3, 0]));
    assert_eq!(world.raycast(at(c), [0.0, 1.0, 0.0], 2.0), None, "short of the ceiling");
}

#[test]
fn a_lone_block_in_the_sky_meshes_to_six_lit_faces() {
    let seed = 2;
    let mut world = World::new(seed, Role::Authority, 64, 64);
    let high = ChunkPos::new(0, MAX_CHUNK_Y - 2, 0);
    load_box(&mut world, high, 1);
    assert_eq!(world.load_chunk(ChunkPos::new(0, MAX_CHUNK_Y, 0)), Err(WorldError::OutOfWorld));
    let v = high.voxel(crate::coords::local_index(EDGE / 2, EDGE / 2, EDGE / 2));
    world.set_block(v, STONE).expect("loaded");
    let mut out: Vec<Vertex> = Vec::new();
    let quads = Mesher::new().mesh(&world, world.slot(high).expect("loaded"), &mut out);
    assert_eq!(quads, 6);
    assert!(out.iter().all(|v| v.ao == 3));
    // Under the block the voxel is at 14, but a corner takes its brightest open neighbour.
    assert!(out.iter().all(|v| v.light >> 4 == 15), "every corner sees open sky");
}
