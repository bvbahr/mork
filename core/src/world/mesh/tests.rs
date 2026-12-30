use super::slopes::slope_corners;
use super::*;
use crate::content::tests_support::{test_block, test_ladder, test_shared};
use crate::session::tests_support::store_alone;
use crate::session::{MAX_PAGES_PER_MESH, PAGE_LADDERS, PAGE_QUADS, PageKind, page_header, paged};
use crate::world::ChunkPos;
use crate::world::block::MORK_SHAPE_LADDER_FIRST;
use crate::world::chunk::{SLOT_BYTES, air, store, words};
use crate::world::coords::VoxelPos;
use crate::world::coords::{AREA, SHIFT, local_xyz};
use crate::world::day::LEVEL_THOUSANDTHS;
use crate::world::light::{
    ACTOR_BOX_CHUNKS, ACTOR_BOX_CHUNKS_A_SIDE, ActorBox, Body, CARRIED_BLOCKS_SIDE, CARRIED_GRID_SIDE,
    CARRIED_GRID_VOXELS, CARRIED_LIGHT_BYTES, MAX_LIGHT, NEIGHBOUR_COLUMNS, NEIGHBOURS, NO_TOP, POOLED_EDGES,
    POOLED_OFFSETS, SkyLevels, block, box_chunk_offset, carried_corner, carried_level, grid_index, neighbour,
    neighbour_offset, pack, perceived, pooled_side, sky,
};
use crate::world::voxel::{RampMode, Voxel};
use crate::world::worldgen::Generator;

mod faceted;
mod sloped;

/// Lights and meshes the seed's chunk `centre`, its neighbours all generated.
fn generated(seed: u64, centre: ChunkPos) -> (LightVolume, Vec<Quad>) {
    generated_marked(seed, centre, |_| RampMode::Default)
}

/// `generated` with each voxel of every chunk, by its index, in the mode `mode` gives it.
fn generated_marked(seed: u64, centre: ChunkPos, mode: impl Fn(usize) -> RampMode) -> (LightVolume, Vec<Quad>) {
    let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
    let mut generator = Generator::new();
    let mut scratch = air();
    let tops: [_; NEIGHBOUR_COLUMNS] = std::array::from_fn(|c| {
        let (dx, dz) = ((c % 3) as i32 - 1, (c / 3) as i32 - 1);
        generator.column_tops(&worldgen, seed, centre.x + dx, centre.z + dz, &table, &mut scratch)
    });
    let mut volume = LightVolume::new();
    volume.begin(centre, std::array::from_fn(|c| &tops[c]));
    let mut slot = vec![0; SLOT_BYTES];
    for n in 0..NEIGHBOURS {
        let [dx, dy, dz] = neighbour_offset(n);
        generator.generate_chunk(
            &worldgen,
            seed,
            ChunkPos::new(centre.x + dx, centre.y + dy, centre.z + dz),
            &mut scratch,
        );
        for (i, voxel) in scratch.iter_mut().enumerate() {
            *voxel = Voxel::new(voxel.block(), mode(i)).expect("it fits");
        }
        // Read back as a mesh job reads them, so the words reach the mesher by its conversion.
        store(&scratch, &mut slot);
        volume.lay(n, words(&slot), &table);
    }
    volume.flood(&table);
    let mut quads = Vec::with_capacity(MAX_QUADS);
    Mesher::new().mesh(&volume, &Slopes::default(), &mut quads);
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
    let building = crate::world::worldgen::plot_building(&test_shared().worldgen(), seed, 0, 0).expect("a building");
    let inside = ChunkPos::new(building.min_x >> SHIFT, (building.base + 3) >> SHIFT, building.min_z >> SHIFT);
    let surface = crate::world::worldgen::surface_height(seed, 40, 40);
    vec![
        (seed, inside),
        (seed, ChunkPos::new(2, surface >> SHIFT, 2)),
        (seed, ChunkPos::new(2, (surface >> SHIFT) - 3, 2)),
    ]
}

/// The skies a face is judged under, their level and floor in thousandths of a level: the day's,
/// a night's moon with and without a floor, and levels and floors between whole ones, as dusk and
/// dawn pass them.
const SKIES: [(u32, u32); 7] =
    [(15_000, 1_000), (4_000, 0), (4_000, 1_000), (4_999, 1_500), (10_600, 2_999), (0, 0), (1_000, 1_000)];

/// `client/src/sky.h`'s `sky_lit`, which `pictured` stands for at a corner's whole levels, and
/// `sky.c`'s floor it takes, in levels (`carried_picture::the_copies_stand_for_the_shaders_as_they_are_written`).
const SKY_LIT_GLSL: [&str; 1] = ["return max(sky_light_level * sky.w, min(sky_light_level, 1.0) * sky_light.w);"];
const SKY_FLOOR_C: [&str; 2] = [
    "float sky_floor = (float)sky->floor_thousandths / LEVEL_THOUSANDTHS;",
    ".sky_light = { light[0], light[1], light[2], sky_floor },",
];

/// How lit a corner of light `light` is drawn under a sky of `level` and `floor` thousandths, as
/// the terrain's fragment stage draws it (client/src/terrain.c, `SKY_GLSL`'s `sky_lit`): the
/// brighter of its sky light scaled by the sky's level, unrounded, no lower than the floor where
/// any reaches, and its block light; in thousandths of a level times `MAX_LIGHT`.
fn pictured(light: u8, (level, floor): (u32, u32)) -> u32 {
    let full = u32::from(MAX_LIGHT);
    let skylit = (u32::from(sky(light)) * level).max(u32::from(sky(light)).min(1) * floor * full);
    skylit.max(u32::from(block(light)) * LEVEL_THOUSANDTHS * full)
}

/// How lit the sim perceives light `light` under the same sky (`perceived`), in the same unit.
fn simmed(light: u8, (level, floor): (u32, u32)) -> u32 {
    let whole = |thousandths: u32| u8::try_from(thousandths / LEVEL_THOUSANDTHS).expect("a sky level");
    let levels = SkyLevels { level: whole(level), floor: whole(floor) };
    u32::from(perceived(light, levels)) * LEVEL_THOUSANDTHS * u32::from(MAX_LIGHT)
}

#[test]
fn every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it() {
    for (seed, centre) in scenes() {
        let (volume, quads) = generated(seed, centre);
        assert!(!quads.is_empty(), "{centre:?} has faces to draw");
        let mut drawn = vec![0u8; VOLUME * 6];
        for quad in &quads {
            for (k, (block_voxel, front)) in faces(*quad).enumerate() {
                assert!(!volume.opaque(front));
                for corner in (0..4).map(|k| quad.corner(k)) {
                    let sim = volume.light(front);
                    assert!(sky(corner.light) >= sky(sim) && block(corner.light) >= block(sim), "{centre:?} {quad:?}");
                    for sky_of in SKIES {
                        assert!(
                            pictured(corner.light, sky_of) >= simmed(sim, sky_of),
                            "{centre:?} {quad:?} under a sky of {sky_of:?} thousandths"
                        );
                    }
                }
                // A ladder's faces are no cube's (`a_ladder_draws_its_panel_and_its_run_s_top`).
                if quad.rungs_along().is_some() {
                    continue;
                }
                assert_eq!(volume.id(block_voxel), quad.block(), "{centre:?} {quad:?} face {k}");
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
                let shows = volume.id(voxel) != AIR
                    && volume.ladder(voxel).is_none()
                    && !volume.opaque(front)
                    && volume.id(front) != volume.id(voxel);
                assert_eq!(drawn[i * 6 + face], u8::from(shows), "{centre:?} voxel {x} {y} {z} face {face}");
            }
        }
    }
}

#[test]
fn a_checkerboard_of_two_see_through_blocks_meshes_and_pages_to_the_bound_within_its_capacity() {
    let table = test_shared().table();
    let (glass, lamp) = (test_block("glass"), test_block("lamp"));
    assert!(!table.opaque(glass) && !table.opaque(lamp));
    let mut volume = LightVolume::new();
    volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    let checkerboard = |ladder_at: Option<usize>| {
        (0..VOLUME).map(move |i| {
            let (x, y, z) = local_xyz(i);
            if Some(i) == ladder_at {
                test_ladder(0)
            } else if (x + y + z) % 2 == 0 {
                glass
            } else {
                lamp
            }
        })
    };
    volume.lay(neighbour(0, 0, 0), checkerboard(None), &table);
    volume.flood(&table);
    // Sized as a worker's scratch is, so a mesh that grew it would move or widen it.
    let mut quads = Vec::with_capacity(MAX_QUADS);
    let (at, capacity) = (quads.as_ptr(), quads.capacity());
    let mut mesher = Mesher::new();
    let flat = Slopes::default();
    mesher.mesh(&volume, &flat, &mut quads);
    assert_eq!(quads.len(), 6 * VOLUME, "every face of every block shows");
    for level in 1..=COARSE_LEVELS {
        mesher.mesh_coarse(&volume, level, &mut quads);
        assert!(quads.len() <= MAX_QUADS, "level {level}: {}", quads.len());
    }
    // A ladder in place of one block leaves the others' quads a page's worth short of filling
    // their last page, and starts a page of its own.
    volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    volume.lay(neighbour(0, 0, 0), checkerboard(Some(VOLUME / 2)), &table);
    volume.flood(&table);
    mesher.mesh(&volume, &flat, &mut quads);
    let ladders = quads.iter().filter(|quad| quad.is_ladder()).count();
    assert!(ladders > 0 && !(quads.len() - ladders).is_multiple_of(PAGE_QUADS), "{ladders} ladders' faces");
    assert_eq!(paged(&quads).count(), (6 * VOLUME).div_ceil(PAGE_QUADS) + 1, "a page more than they fill");
    assert_eq!((quads.as_ptr(), quads.capacity()), (at, capacity), "the quads' scratch did not grow");
    assert!(store_alone(&quads), "the mesh's pages fit a session of the bound");
}

/// The mesh of the volume's centre chunk at `level`, 0 being every voxel.
fn meshed(volume: &LightVolume, level: usize) -> Vec<Quad> {
    let mut quads = Vec::with_capacity(MAX_QUADS);
    match level {
        0 => Mesher::new().mesh(volume, &Slopes::default(), &mut quads),
        coarse => Mesher::new().mesh_coarse(volume, coarse, &mut quads),
    }
    assert!(quads.iter().all(|quad| quad.level() == level), "each quad says the level it was meshed at");
    quads
}

/// The voxels of the cell that holds the voxel at `at`, in the volume's coordinates, when its
/// chunk is meshed at `level`: cells start at their chunk's corner.
fn cell_voxels(at: [usize; 3], level: usize) -> impl Iterator<Item = usize> {
    let edge = 1 << level;
    let corner = at.map(|c| c / edge * edge);
    (0..edge).flat_map(move |y| {
        (0..edge).flat_map(move |z| (0..edge).map(move |x| volume_index(corner[0] + x, corner[1] + y, corner[2] + z)))
    })
}

/// Whether the voxel at `at` is drawn as solid when its chunk is meshed at `level`.
fn drawn_solid(volume: &LightVolume, at: [usize; 3], level: usize) -> bool {
    cell_voxels(at, level).any(|voxel| volume.id(voxel) != AIR && volume.ladder(voxel).is_none())
}

/// The unit squares, by `u + EDGE * v`, that the quads of `face` lying `along` the face's axis cover.
fn covered(quads: &[Quad], face: usize, along: usize) -> Vec<bool> {
    let (axis, ua, va) = AXES[face / 2];
    let mut covered = vec![false; EDGE * EDGE];
    for quad in quads.iter().filter(|quad| quad.face() == face && quad.origin()[axis] == along) {
        let (w, h) = quad.size();
        for (u, v) in (0..h).flat_map(|v| (0..w).map(move |u| (quad.origin()[ua] + u, quad.origin()[va] + v))) {
            covered[u + EDGE * v] = true;
        }
    }
    covered
}

#[test]
fn chunks_meshed_at_any_two_levels_leave_no_gap_between_them() {
    for (seed, centre) in scenes() {
        for (axis, ua, va) in AXES {
            let mut next = [centre.x, centre.y, centre.z];
            next[axis] += 1;
            let (near, _) = generated(seed, centre);
            let (far, _) = generated(seed, ChunkPos::new(next[0], next[1], next[2]));
            // The faces each chunk shows the other at each level, on the plane between them.
            let near_shows: [_; COARSE_LEVELS + 1] =
                std::array::from_fn(|level| covered(&meshed(&near, level), 2 * axis + 1, EDGE));
            let far_shows: [_; COARSE_LEVELS + 1] =
                std::array::from_fn(|level| covered(&meshed(&far, level), 2 * axis, 0));
            for (near_level, far_level) in (0..=COARSE_LEVELS).flat_map(|a| (0..=COARSE_LEVELS).map(move |b| (a, b))) {
                let (near_faces, far_faces) = (&near_shows[near_level], &far_shows[far_level]);
                for (u, v) in (0..EDGE).flat_map(|v| (0..EDGE).map(move |u| (u, v))) {
                    // Both sides of the plane as the near chunk's volume holds them.
                    let mut at = [CENTRE; 3];
                    at[ua] += u;
                    at[va] += v;
                    let (mut last, mut first) = (at, at);
                    last[axis] += EDGE - 1;
                    first[axis] += EDGE;
                    let near_solid = drawn_solid(&near, last, near_level);
                    let far_solid = drawn_solid(&near, first, far_level);
                    let what = format!("{centre:?} axis {axis} levels {near_level} {far_level} at {u} {v}");
                    assert!(!near_solid || far_solid || near_faces[u + EDGE * v], "the near side is open: {what}");
                    assert!(!far_solid || near_solid || far_faces[u + EDGE * v], "the far side is open: {what}");
                }
            }
        }
    }
}

#[test]
fn a_chunk_meshes_the_same_whatever_its_marks() {
    let modes = [RampMode::Default, RampMode::Off, RampMode::On(1), RampMode::On(15)];
    for (seed, centre) in scenes() {
        let (_, plain) = generated(seed, centre);
        let (_, marked) = generated_marked(seed, centre, |i| modes[i % modes.len()]);
        assert!(!plain.is_empty(), "faces to compare");
        assert_eq!(marked, plain, "seed {seed} chunk {centre:?}");
    }
}

#[test]
fn a_coarse_mesh_draws_every_cell_that_holds_a_block_and_closes_it() {
    for (seed, centre) in scenes() {
        let (volume, fine) = generated(seed, centre);
        for level in 1..=COARSE_LEVELS {
            let quads = meshed(&volume, level);
            assert!(!quads.is_empty() && quads.len() < fine.len(), "{centre:?} level {level}: {}", quads.len());
            for face in 0..6 {
                let (axis, ua, va) = AXES[face / 2];
                // Inside the chunk: a face wherever a drawn cell meets one that is not drawn.
                for layer in 1..EDGE {
                    let faces = covered(&quads, face, layer);
                    for (u, v) in (0..EDGE).flat_map(|v| (0..EDGE).map(move |u| (u, v))) {
                        let mut front = [CENTRE; 3];
                        front[axis] += layer;
                        front[ua] += u;
                        front[va] += v;
                        let mut behind = front;
                        behind[axis] -= 1;
                        let (own, other) = if face % 2 == 1 { (behind, front) } else { (front, behind) };
                        let shows = drawn_solid(&volume, own, level) && !drawn_solid(&volume, other, level);
                        assert_eq!(
                            faces[u + EDGE * v],
                            shows,
                            "{centre:?} level {level} face {face} at {layer} {u} {v}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_coarse_face_is_no_darker_than_the_voxels_it_stands_for_are_lit_from() {
    for (seed, centre) in scenes() {
        let (volume, _) = generated(seed, centre);
        for level in 1..=COARSE_LEVELS {
            let edge = 1 << level;
            for quad in meshed(&volume, level) {
                let (axis, ua, va) = AXES[quad.face() / 2];
                let positive = quad.face() % 2 == 1;
                let (w, h) = quad.size();
                for (u, v) in (0..h).step_by(edge).flat_map(|v| (0..w).step_by(edge).map(move |u| (u, v))) {
                    let mut front = quad.origin().map(|o| o + CENTRE);
                    front[ua] += u;
                    front[va] += v;
                    let mut own = front;
                    if positive {
                        own[axis] -= edge;
                    } else {
                        front[axis] -= edge;
                    }
                    // Of another chunk's cell, the voxels laid against this chunk.
                    let against = CENTRE - 1..=CENTRE + EDGE;
                    let in_front = cell_voxels(front, level).filter(|&voxel| {
                        against.contains(&[voxel % SIDE, voxel / (SIDE * SIDE), voxel / SIDE % SIDE][axis])
                    });
                    // Inside the cell itself, only open voxels not behind an opaque block from
                    // the face's side: a solid roof or wall inside the cell hides what lies behind it.
                    let exposed_own = cell_voxels(own, level).filter(|&voxel| {
                        let at = [voxel % SIDE, voxel / (SIDE * SIDE), voxel / SIDE % SIDE];
                        let between = if positive { at[axis] + 1..own[axis] + edge } else { own[axis]..at[axis] };
                        !between.into_iter().any(|along| {
                            let mut p = at;
                            p[axis] = along;
                            volume.opaque(volume_index(p[0], p[1], p[2]))
                        })
                    });
                    for voxel in exposed_own.chain(in_front).filter(|&voxel| !volume.opaque(voxel)) {
                        let sim = volume.light(voxel);
                        for corner in (0..4).map(|k| quad.corner(k)) {
                            assert!(
                                sky(corner.light) >= sky(sim) && block(corner.light) >= block(sim),
                                "{centre:?} level {level} {quad:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_coarse_face_does_not_leak_light_across_an_opaque_barrier() {
    let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
    let (slab, lamp) = (worldgen.slab, worldgen.lamp);
    let emission = table.emission(lamp);
    assert!(table.opaque(slab) && !table.opaque(lamp) && emission > 0);

    let lit_volume = |top: i32, fill: &dyn Fn(usize, usize, usize, usize) -> MorkBlockId| {
        let mut volume = LightVolume::new();
        let tops = [top; AREA];
        volume.begin(ChunkPos::new(0, 0, 0), [&tops; NEIGHBOUR_COLUMNS]);
        for n in 0..NEIGHBOURS {
            volume.lay(
                n,
                (0..VOLUME).map(|i| {
                    let (x, y, z) = local_xyz(i);
                    fill(n, x, y, z)
                }),
                &table,
            );
        }
        volume.flood(&table);
        volume
    };
    let centre = neighbour(0, 0, 0);

    // A flat one-voxel-thick opaque roof at y = 5 (shared with y = 4 in both coarse levels)
    // with a lamp directly underneath at (8, 4, 8): the top of the roof keeps block light 0.
    let roof = lit_volume(5, &|n, x, y, z| {
        if neighbour_offset(n)[1] == 0 && y == 5 {
            slab
        } else if n == centre && (x, y, z) == (8, 4, 8) {
            lamp
        } else {
            AIR
        }
    });
    assert_eq!(block(roof.light(volume_index(CENTRE + 8, CENTRE + 4, CENTRE + 8))), emission);
    for level in 1..=COARSE_LEVELS {
        let top_quads: Vec<_> = meshed(&roof, level).into_iter().filter(|q| q.face() == 3).collect();
        assert!(!top_quads.is_empty(), "level {level} has roof quads");
        for quad in top_quads {
            for corner in (0..4).map(|k| quad.corner(k)) {
                assert_eq!(block(corner.light), 0, "level {level} roof leaked lamp light: {quad:?}");
                assert_eq!(sky(corner.light), MAX_LIGHT, "level {level} roof lost sky light: {quad:?}");
            }
        }
    }

    // The same roof at y = 6 (inside level 2's y = 4..8 cell with open sky at y = 7 above it)
    // with a dark unlit room below: the underside must not leak sky light from above the roof.
    let ceiling = lit_volume(6, &|n, _, y, _| if neighbour_offset(n)[1] == 0 && y == 6 { slab } else { AIR });
    assert_eq!(sky(ceiling.light(volume_index(CENTRE + 8, CENTRE + 5, CENTRE + 8))), 0);
    for level in 1..=COARSE_LEVELS {
        let bottom_quads: Vec<_> = meshed(&ceiling, level).into_iter().filter(|q| q.face() == 2).collect();
        assert!(!bottom_quads.is_empty(), "level {level} has ceiling quads");
        for quad in bottom_quads {
            for corner in (0..4).map(|k| quad.corner(k)) {
                assert_eq!(sky(corner.light), 0, "level {level} ceiling leaked sky light: {quad:?}");
            }
        }
    }

    // A lamp on top of the roof (y = 6 above a y = 5 roof, same level-2 cell) still lights the
    // roof's +y coarse face because no opaque block stands between the lamp and that face.
    let on_roof = lit_volume(5, &|n, x, y, z| {
        if n == centre && y == 5 {
            slab
        } else if n == centre && (x, y, z) == (8, 6, 8) {
            lamp
        } else {
            AIR
        }
    });
    let brightest = meshed(&on_roof, 2)
        .into_iter()
        .filter(|q| q.face() == 3)
        .flat_map(|q| (0..4).map(move |k| block(q.corner(k).light)))
        .max()
        .unwrap_or(0);
    assert_eq!(brightest, emission, "a lamp on top of the roof still lights its level-2 face");

    // A vertical opaque wall at x = 5 with a lamp behind it at (4, 8, 8): the +x exterior face
    // shares the cell with x = 4 at both coarse levels and must not leak block light.
    let wall = lit_volume(NO_TOP, &|n, x, y, z| {
        if neighbour_offset(n)[0] != 0 {
            AIR
        } else if x == 5 {
            slab
        } else if n == centre && (x, y, z) == (4, 8, 8) {
            lamp
        } else {
            AIR
        }
    });
    for level in 1..=COARSE_LEVELS {
        let outside_quads: Vec<_> = meshed(&wall, level).into_iter().filter(|q| q.face() == 1).collect();
        assert!(!outside_quads.is_empty(), "level {level} has +x wall quads");
        for quad in outside_quads {
            for corner in (0..4).map(|k| quad.corner(k)) {
                assert_eq!(block(corner.light), 0, "level {level} +x wall leaked lamp light: {quad:?}");
            }
        }
    }
}

/// The client's light rules, copied from its shaders (`client/src/terrain.c`, `actors_render.c`,
/// `carried.h`, `sky.h`), which draw in floating point: they compute nothing the sim does, so the
/// world's integer rule does not bind them.
#[allow(clippy::float_arithmetic, clippy::cast_precision_loss)]
mod carried_picture {
    use super::*;
    use crate::actors::position::MorkPosition;
    use crate::world::cone::tests::{WIDEST, built, built_of, shader_beam_light, world_opaque};
    use crate::world::cone::{Beam, beam_box_origin};
    use crate::world::coords::VOXELS_PER_METRE;
    // The volume's chunk, as `CENTRE` here is a carried grid's.
    use crate::world::light::CENTRE as MESHED;

    /// `sky_lit` (`SKY_LIT_GLSL`) at any level of sky light, whole or blended: under a sky whose
    /// level is `share` of the brightest and a floor of `floor` levels.
    fn sky_lit(sky_light_level: f32, share: f32, floor: f32) -> f32 {
        (sky_light_level * share).max(sky_light_level.min(1.0) * floor)
    }

    #[test]
    fn the_sky_s_floor_ramps_in_below_sky_light_1_and_is_nothing_where_none_reaches() {
        let moon = 4.0 / f32::from(MAX_LIGHT);
        for floor in [1.0, 2.0, 3.0] {
            assert_eq!(sky_lit(0.0, moon, floor), 0.0, "floor {floor}");
            assert_eq!(sky_lit(0.5, moon, floor), floor / 2.0, "floor {floor}");
            assert_eq!(sky_lit(1.0, moon, floor), floor, "floor {floor}");
        }
        // Where the sky's own light is above the floor, the floor changes nothing.
        assert_eq!(sky_lit(15.0, moon, 1.0), 4.0);
    }

    /// The sources the copies below are of. Each copy names the GLSL lines it stands for, and
    /// `the_copies_stand_for_the_shaders_as_they_are_written` finds each line in its source: a
    /// shader changed is a copy to change.
    const TERRAIN_C: &str = include_str!("../../../../client/src/terrain.c");
    const ACTORS_RENDER_C: &str = include_str!("../../../../client/src/actors_render.c");
    const CARRIED_H: &str = include_str!("../../../../client/src/carried.h");
    const CARRIED_C: &str = include_str!("../../../../client/src/carried.c");
    const SKY_H: &str = include_str!("../../../../client/src/sky.h");
    const SKY_C: &str = include_str!("../../../../client/src/sky.c");

    /// The side of each pooled copy of a light's bytes, and where it starts.
    const POOLED_SIDES: [usize; 2] = [pooled_side(POOLED_EDGES[0]), pooled_side(POOLED_EDGES[1])];
    const POOLED_AT: [usize; 2] = POOLED_OFFSETS;

    /// A light's bytes as the shaders read them: words of four, the first byte lowest.
    fn words(bytes: &[u8]) -> Vec<u32> {
        bytes.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)).collect()
    }

    const CARRIED_BLOCK_GLSL: [&str; 7] = [
        // The macro is of the C API's constant, which the core's `CARRIED_BLOCKS_SIDE` is held to.
        r#""const int CARRIED_BLOCKS = " CARRIED_VALUE(MORK_POOLED_SIDE_1) ";\n""#,
        r#""const uint CARRIED_WORDS = " CARRIED_VALUE(MORK_CARRIED_LIGHT_BYTES) "u / 4u;\n""#,
        "if (any(greaterThanEqual(uvec3(block), uvec3(CARRIED_BLOCKS)))) {",
        "uint at = uint(block.x + CARRIED_BLOCKS * (block.z + CARRIED_BLOCKS * block.y));",
        "return carried[uint(carried_at[light].w) * CARRIED_WORDS + at];",
        "return (voxel.x & 1) << 2 | (voxel.z & 1) << 3 | (voxel.y & 1) << 4;",
        "return float(block >> shift & 15u);",
    ];

    /// What `carried.h` writes over several lines or with its macros' names in it, sought with the source's
    /// layout left out (`unlaid`): where the pooled copies are, and what a block past the grid reads.
    const CARRIED_LAID_GLSL: [&str; 3] = [
        r#""const int POOLED_SIDES[2] = int[2](" CARRIED_VALUE(MORK_POOLED_SIDE_1) ", " CARRIED_VALUE(MORK_POOLED_SIDE_2) ");\n""#,
        r#""const uint POOLED_AT[2] = uint[2](" CARRIED_VALUE(MORK_POOLED_OFFSET_1) "u, " CARRIED_VALUE(MORK_POOLED_OFFSET_2) "u);\n""#,
        r#"greaterThanEqual(uvec3(block), uvec3(CARRIED_BLOCKS)))) {\n" "    return 0u;\n" "  }\n""#,
    ];

    /// A C source without its layout: no white space, and no line's continuing backslash.
    fn unlaid(source: &str) -> String {
        source.replace("\\\n", "").split_whitespace().collect()
    }

    /// The packed levels of `block` of a light's grid, counted from its first: `carried.h`'s
    /// `carried_block`.
    fn carried_block(words: &[u32], block: [i32; 3]) -> u32 {
        let side = CARRIED_BLOCKS_SIDE;
        if block.iter().any(|&c| !(0..side as i32).contains(&c)) {
            return 0;
        }
        let [x, y, z] = block.map(|c| c as usize);
        words[x + side * (z + side * y)]
    }

    /// Where a voxel's level is in its block: `carried.h`'s `carried_shift`.
    fn carried_shift(voxel: [i32; 3]) -> i32 {
        (voxel[0] & 1) << 2 | (voxel[2] & 1) << 3 | (voxel[1] & 1) << 4
    }

    /// The level in `block` at `shift`: `carried.h`'s `carried_level`.
    fn level_in(block: u32, shift: i32) -> f32 {
        (block >> shift & 15) as f32
    }

    /// The level a light whose grid's lowest corner is `corner` gives world voxel `voxel`, 0 outside the
    /// grid, read as the shaders read one voxel.
    fn voxel_level(words: &[u32], corner: [i32; 3], voxel: [i32; 3]) -> f32 {
        level_in(carried_block(words, less(voxel.map(|c| c >> 1), corner.map(|c| c >> 1))), carried_shift(voxel))
    }

    const CARRIED_CELL_GLSL: [&str; 5] = [
        "int side = POOLED_SIDES[pooled - 1];",
        "if (any(lessThan(cell, ivec3(0))) || any(greaterThanEqual(cell, ivec3(side)))) {",
        "uint at = POOLED_AT[pooled - 1] + uint(cell.x + side * (cell.z + side * cell.y));",
        "uint word = carried[uint(carried_at[light].w) * CARRIED_WORDS + (at >> 2)];",
        "return float(word >> (8u * (at & 3u)) & 255u);",
    ];

    /// A carried light's level at `cell` of its copy pooled `pooled` steps coarser than every voxel, 1 or
    /// more, counted from the copy's first cell, and 0 past the copy: `carried.h`'s `carried_cell`.
    fn carried_cell(words: &[u32], pooled: usize, cell: [i32; 3]) -> f32 {
        let side = POOLED_SIDES[pooled - 1];
        if cell.iter().any(|&c| !(0..side as i32).contains(&c)) {
            return 0.0;
        }
        let [x, y, z] = cell.map(|c| c as usize);
        let at = POOLED_AT[pooled - 1] + x + side * (z + side * y);
        (words[at >> 2] >> (8 * (at & 3)) & 255) as f32
    }

    /// GLSL's `mix`.
    fn mix_of(a: f32, b: f32, t: f32) -> f32 {
        a * (1.0 - t) + b * t
    }

    fn less(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
        std::array::from_fn(|k| a[k] - b[k])
    }

    const CARRIED_REACH_C: [&str; 13] = [
        "const uint8_t *block = bytes + (size_t)4 * (size_t)(x + BLOCKS * (z + BLOCKS * y));",
        "int32_t level = block[in >> 1] >> 4 * (in & 1) & 15;\n                    \
             if (level == 0) {\n                        continue;\n                    }\n",
        "int32_t at[3] = { 2 * x + (in & 1) - (corner[0] & 1), 2 * y + (in >> 2) - (corner[1] & 1),",
        "2 * z + (in >> 1 & 1) - (corner[2] & 1) };",
        "high[axis] = at[axis] + 1 > high[axis] ? at[axis] + 1 : high[axis];",
        "along += at[axis] > CENTRE ? at[axis] - CENTRE : CENTRE - at[axis];",
        "peak = level + along > peak ? level + along : peak;",
        "reach[6] = radius;",
        "reach[7] = peak;",
        "if ((lights->live >> slot & 1) == 0 || reach[6] < 0) {",
        "seen.reach[count][axis] = (float)(at[axis] + MORK_CARRIED_GRID_SIDE / 2) + 0.5f;",
        "seen.reach[count][3] = (float)reach[6];",
        "seen.colour[count][3] = (float)reach[7];",
    ];

    /// A grid's reach, from its corner: the box of its lit voxels, low then past high, the most voxels a lit
    /// one is from the grid's centre along the axes, -1 when none is lit, and its peak. `carried.c`'s
    /// `carried_reach`, and the light left unlisted when it lights nothing.
    #[derive(Debug, PartialEq, Eq)]
    pub(super) struct Reach {
        low: [i32; 3],
        high: [i32; 3],
        radius: i32,
        /// The most a lit voxel's level and its way from the centre come to together.
        peak: i32,
    }

    const CENTRE: i32 = CARRIED_GRID_SIDE as i32 / 2;

    impl Reach {
        /// Of a grid in which nothing is lit.
        const DARK: Self = Self { low: [CARRIED_GRID_SIDE as i32; 3], high: [0; 3], radius: -1, peak: 0 };

        /// That of a grid in which the voxel `at` is lit by `level` too.
        fn and(self, (at, level): ([i32; 3], i32)) -> Self {
            let way = at.iter().map(|c| (c - CENTRE).abs()).sum();
            Self {
                low: std::array::from_fn(|k| self.low[k].min(at[k])),
                high: std::array::from_fn(|k| self.high[k].max(at[k] + 1)),
                radius: self.radius.max(way),
                peak: self.peak.max(level + way),
            }
        }
    }

    /// The reach of the light of `bytes` whose grid's lowest corner is `corner`.
    fn reach_of(bytes: &[u8], corner: [i32; 3]) -> Reach {
        let side = CARRIED_BLOCKS_SIDE as i32;
        let mut reach = Reach::DARK;
        for y in 0..side {
            for z in 0..side {
                for x in 0..side {
                    let block = &bytes[4 * (x + side * (z + side * y)) as usize..];
                    for n in 0..8 {
                        let level = i32::from(block[n >> 1] >> (4 * (n & 1)) & 15);
                        if level != 0 {
                            let n = n as i32;
                            let [odd_x, odd_y, odd_z] = corner.map(|c| c & 1);
                            let at = [2 * x + (n & 1) - odd_x, 2 * y + (n >> 2) - odd_y, 2 * z + (n >> 1 & 1) - odd_z];
                            reach = reach.and((at, level));
                        }
                    }
                }
            }
        }
        reach
    }

    /// Whether a light of `reach` whose grid's lowest corner is `corner` is passed over at the point
    /// `p`, by reads whose voxels lie within `margin` of it along the axes together.
    fn passed_over(reach: &Reach, corner: [i32; 3], p: [f32; 3], margin: f32) -> bool {
        reach.radius < 0 || away(corner, p) > reach.radius as f32 + margin
    }

    /// How far the point `p` is from the middle of the grid whose lowest corner is `corner`, along the axes together.
    fn away(corner: [i32; 3], p: [f32; 3]) -> f32 {
        (0..3).map(|k| (p[k] - ((corner[k] + CENTRE) as f32 + 0.5)).abs()).sum()
    }

    /// The most a light of `reach` can draw at `p`: `terrain.c`'s `at_most`.
    fn at_most(reach: &Reach, corner: [i32; 3], coarse: usize, block: u32, p: [f32; 3]) -> f32 {
        let ground = coarse == 0 && block & (INTERIOR | FACET_SURFACE) == INTERIOR | FACET_SURFACE;
        let nearer = if ground { 2.5 + 1.0 / 32.0 } else { (3 << coarse) as f32 + 2.5 };
        (reach.peak as f32 + nearer - away(corner, p)).max(if ground { 3.0 } else { 0.0 })
    }

    const CARRIED_LIGHT_GLSL: [&str; 23] = [
        // An interior's shade lies above the facing: unmasked, the axis would be outside its vectors.
        "uint axis = (v_face & FACE_BITS) >> 1;",
        "out_of[axis] = (v_face & 1u) == 1u ? 0.5 : -0.5;",
        "ivec3 normal = ivec3(sign(out_of));",
        "vec3 nudge = vec3(1.0 / 256.0);",
        "nudge[axis] = 0.0;",
        "ivec3 front = ivec3(floor(p + out_of - nudge));",
        "ivec3 beyond = ivec3(floor(p + out_of + nudge));",
        "int coarse = coarse_of(v_block);",
        "float margin = float(3 << coarse) + 2.5;",
        "float nearer = blends ? 2.5 + 1.0 / 32.0 : margin;",
        "vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;",
        "float away = dot(abs(p - carried_reach[i].xyz), vec3(1.0));",
        "if (away > carried_reach[i].w + margin) {",
        "float at_most = max(carried_colour[i].w + nearer - away, blends ? 3.0 : 0.0);",
        "if (at_most <= run || !carried_shows(tint, curve, at_most, carried_colour[i].rgb)) {",
        "ivec3 first = carried_at[i].xyz >> coarse;",
        "ivec3 cell = (front >> coarse) - first;",
        "ivec3 across = (beyond >> coarse) - first;",
        "ivec3 behind = ((front - normal) >> coarse) - first - cell;",
        "float level = max(carried_cell(i, coarse, cell), carried_cell(i, coarse, cell + behind));",
        "level = max(level, max(carried_cell(i, coarse, cell_u), carried_cell(i, coarse, cell_u + behind)));",
        "level = max(level, max(carried_cell(i, coarse, cell_v), carried_cell(i, coarse, cell_v + behind)));",
        "level = max(level, max(carried_cell(i, coarse, across), carried_cell(i, coarse, across + behind)));",
    ];

    /// `terrain.c`'s bit of `v_block` for a triangle inside its voxel, how far inside carried
    /// light holds an interior's point, and the fragment stage's lines of the interior, each with the
    /// condition it stands under, as `shader_text` spells them.
    pub(super) const INTERIOR: u32 = 1 << 28;
    pub(super) const FACET_SURFACE: u32 = 1 << 21;
    /// And for a slant's slope, the two bits above it the quarter turns it rises toward.
    pub(super) const SLANT: u32 = 1 << 22;
    /// And for the slopes of a course drawn as one.
    pub(super) const COURSE: u32 = 1 << 25;
    const HOLD: f32 = 1.0 / 4096.0;
    const INTERIOR_BLOCKS_GLSL: [&str; 13] = [
        // The light's trial picks the packed shade, held to its rule by the tests of the trial's shade below.
        "#ifdef SHADE\n  \
             uint told = (v_block & SLANT) != 0u ? shade_ready(6u + (v_block >> 23 & 3u))\n            \
             : (v_block & INTERIOR) != 0u ? v_face >> 3 : shade_ready(v_face & FACE_BITS);\n  \
             vec3 face = shade_unpacked(told, v_light.x);\n",
        "#else\n  float face = faces[(v_face & FACE_BITS) >> 2][v_face & 3u];\n  if ((v_block & SLANT) != 0u) {\n    \
             uint down = 4u - (v_block >> 21 & 4u) | v_block >> 24 & 1u;\n    \
             face = 0.5 * (faces[0].w + faces[down >> 2][down & 3u]);\n  \
             } else if ((v_block & INTERIOR) != 0u) {\n    \
             face = uintBitsToFloat(v_face & ~FACE_BITS);\n  }\n#endif\n",
        "const uint INTERIOR = 1u << 28u;\nconst uint FACET_SURFACE = 1u << 21u;\nconst uint SLANT = 1u << 22u;\n\
             const uint COURSE = 1u << 25u;\n\
             ivec3 uphill_of(uint block) {\n  \
             int way = (block >> 24 & 1u) == 0u ? 1 : -1;\n  \
             return (block >> 23 & 1u) == 1u ? ivec3(way, 0, 0) : ivec3(0, 0, way);\n}\n\
             const float HOLD = 1.0 / 4096.0;\n\
             vec3 held_inside(vec3 p, uint block) {\n  \
             vec3 parity = vec3(uvec3(block >> 29, block >> 30, block >> 31) & 1u);\n  \
             vec3 low = parity + 2.0 * floor((p - parity + 0.5) * 0.5);\n  \
             return clamp(p, low + HOLD, low + 1.0 - HOLD);\n}\n\
             float held_on_course(float p, uint face) {\n  \
             float first = float(face >> 15 & 31u);\n  \
             first += 32.0 * floor((p - first + 8.0) / 32.0);\n  \
             return clamp(p, first + HOLD, first + float(face >> 20) - HOLD);\n}\n",
        "  vec3 outward = cross(dFdx(v_seen), dFdy(v_seen));\n  \
             outward = normalize(faceforward(outward, v_seen, outward));\n",
        "  bool blends = coarse == 0 && \
             (v_block & (INTERIOR | FACET_SURFACE)) == (INTERIOR | FACET_SURFACE);\n",
        "  if (carried_count.x > 0) {\n    \
             carried_tint(tint, most, curve, sky_level, sky_light.rgb);\n    \
             carried_tint(tint, most, curve, v_light.y, vec3(1.0));\n  }\n  \
             if (beam_count.x > 0) {\n    vec3 p = v_seen / VOXEL_METRES + carried_eye.xyz;\n    \
             vec3 normal = normal_of(v_face & FACE_BITS);\n    if ((v_block & SLANT) != 0u) {\n      \
             normal = (vec3(0.0, 1.0, 0.0) - vec3(uphill_of(v_block))) * sqrt(0.5);\n    \
             } else if ((v_block & INTERIOR) != 0u && (v_block & FACET_SURFACE) == 0u) {\n      \
             normal = vec3(0.0);\n    }\n    \
             carried = beam_light(p, normal, coarse > 0, curve, vec2(sky_level, v_light.y), \
             sky_light.rgb, tint, most);\n  }\n  \
             if (carried_count.x > 0) {\n    \
             carried = max(carried, carried_light(tint, most));\n  }\n",
        "  if (carried > 0.0) {\n    lit = lit_hue(lit, tint / most);\n",
        "  float mark = coarse > 0 ? CHECK_COARSE : CHECK_FINE;\n  if ((v_block & INTERIOR) != 0u) {\n    \
             mark = (v_block & SLANT) != 0u ? CHECK_SLANT + 2.0 * float(v_block >> 23 & 3u) : CHECK_SLOPE;\n  }\n",
        "lit_checked(lit, v_seen, mark)",
        "float slant_level(int i, vec3 p, ivec3 voxel, ivec3 uphill, uint reached) {\n  \
             ivec3 side = abs(uphill.zyx);\n  \
             ivec3 corner = carried_at[i].xyz;\n  \
             vec3 low = vec3(0.0), high = vec3(0.0);\n  \
             for (int k = 0; k < 12; k++) {\n    \
             if ((reached >> k & 1u) == 0u) {\n      continue;\n    }\n    \
             int row = k >> 2, along = (k & 3) - 2;\n    \
             ivec3 at = voxel + uphill * along + ivec3(0, along + 1, 0) + side * (row - 1);\n    \
             float level = carried_level(carried_block(i, (at >> 1) - (corner >> 1)), carried_shift(at));\n    \
             low[row] = max(low[row], along < 1 ? level : 0.0);\n    \
             high[row] = max(high[row], along > -2 ? level : 0.0);\n  }\n  \
             vec3 in_it = p - vec3(voxel);\n  \
             vec2 edges = mix(max(low.xy, low.yz), max(high.xy, high.yz), in_it.y);\n  \
             return mix(edges.x, edges.y, dot(in_it, vec3(side)));\n}\n",
        "    if ((v_block & SLANT) != 0u) {\n      \
             vec3 r = held_inside(p, v_block);\n      \
             vec3 course = vec3(abs(uphill_of(v_block).zyx));\n      \
             r = (v_block & COURSE) != 0u ? mix(r, vec3(held_on_course(dot(p, course), v_face)), course) : r;\n      \
             level = slant_level(i, r, ivec3(floor(r)), uphill_of(v_block), v_face >> 3);\n    \
             } else if (blends) {\n      level = ground_level(i, p, outward);\n    \
             } else if (coarse == 0) {\n      \
             level = square_level(i, (v_block & INTERIOR) != 0u ? held_inside(p, v_block) : p + out_of_face());\n    \
             } else {\n      level = coarse_level(i, p, coarse);\n    }\n",
        GROUND_LEVEL_GLSL,
        SQUARE_LEVEL_GLSL,
    ];

    /// `terrain.c`'s `uphill_of`.
    fn uphill_of(block: u32) -> [i32; 3] {
        let way = if block >> 24 & 1 == 0 { 1 } else { -1 };
        if block >> 23 & 1 == 1 { [way, 0, 0] } else { [0, 0, way] }
    }

    /// `terrain.c`'s `slant_level`, `level` giving a voxel's.
    fn slant_level(
        level: impl Fn([i32; 3]) -> f32,
        p: [f32; 3],
        voxel: [i32; 3],
        uphill: [i32; 3],
        reached: u32,
    ) -> f32 {
        let side = [uphill[2].abs(), 0, uphill[0].abs()];
        let (mut low, mut high) = ([0.0_f32; 3], [0.0_f32; 3]);
        for k in 0..12 {
            if reached >> k & 1 == 0 {
                continue;
            }
            let (row, along) = (k >> 2, (k & 3) - 2);
            let at = std::array::from_fn(|c| {
                voxel[c] + uphill[c] * along + if c == 1 { along + 1 } else { 0 } + side[c] * (row - 1)
            });
            let (row, level) = (row as usize, level(at));
            low[row] = low[row].max(if along < 1 { level } else { 0.0 });
            high[row] = high[row].max(if along > -2 { level } else { 0.0 });
        }
        let in_it: [f32; 3] = std::array::from_fn(|c| p[c] - voxel[c] as f32);
        let edge = |k: usize| mix_of(low[k].max(low[k + 1]), high[k].max(high[k + 1]), in_it[1]);
        mix_of(edge(0), edge(1), (0..3).map(|c| in_it[c] * side[c] as f32).sum())
    }

    /// `terrain.c`'s `held_inside`.
    fn held_inside(p: [f32; 3], block: u32) -> [f32; 3] {
        std::array::from_fn(|k| {
            let parity = (block >> (29 + k) & 1) as f32;
            let low = parity + 2.0 * ((p[k] - parity + 0.5) * 0.5).floor();
            p[k].clamp(low + HOLD, low + 1.0 - HOLD)
        })
    }

    /// `terrain.c`'s `held_on_course`.
    fn held_on_course(p: f32, face: u32) -> f32 {
        let first = (face >> 15 & 31) as f32;
        let first = first + 32.0 * ((p - first + 8.0) / 32.0).floor();
        p.clamp(first + HOLD, first + (face >> 20) as f32 - HOLD)
    }

    /// The levels of the nine voxels around the voxel `square` in the plane of `ua` and `va`, `ua` fastest,
    /// of a light whose grid's lowest corner is `corner`, `read` giving its packed blocks: the picks of
    /// `terrain.c`'s `square_level`.
    fn nine_of(
        read: impl Fn([i32; 3]) -> u32,
        corner: [i32; 3],
        square: [i32; 3],
        (ua, va): (usize, usize),
    ) -> [f32; 9] {
        let past = |mut from: [i32; 3], u: i32, v: i32| {
            from[ua] += u;
            from[va] += v;
            from
        };
        let lowest = past(square, -1, -1);
        let (odd_u, odd_v) = (lowest[ua] & 1, lowest[va] & 1);
        let at = less(lowest.map(|c| c >> 1), corner.map(|c| c >> 1));
        let blocks = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(u, v)| read(past(at, u, v)));
        std::array::from_fn(|k| {
            let (u, v) = (k as i32 % 3, k as i32 / 3);
            let block = blocks[(((u + odd_u) >> 1) + 2 * ((v + odd_v) >> 1)) as usize];
            level_in(block, carried_shift(past(lowest, u, v)))
        })
    }

    /// A square's blend of its four corners, each the brightest of its four voxels of the nine `m`, `gu`
    /// and `gv` across it.
    fn blended(m: [f32; 9], gu: f32, gv: f32) -> f32 {
        let most = |a: usize, b: usize, c: usize, d: usize| m[a].max(m[b]).max(m[c].max(m[d]));
        let (c00, c10) = (most(0, 1, 3, 4), most(1, 2, 4, 5));
        let (c01, c11) = (most(3, 4, 6, 7), most(4, 5, 7, 8));
        mix_of(mix_of(c00, c10, gu), mix_of(c01, c11, gu), gv)
    }

    /// `terrain.c`'s way to light a face of every voxel, and one that natural ground cuts, whose strip over the ground
    /// may look into a shut voxel.
    const SQUARE_LEVEL_GLSL: &str = "\
float level_or_over(int i, ivec3 voxel, float level) {
  ivec3 over = voxel + ivec3(0, 1, 0);
  ivec3 at = (over >> 1) - (carried_at[i].xyz >> 1);
  return level > 0.0 ? level : carried_level(carried_block(i, at), carried_shift(over));
}
vec3 out_of_face() {
  uint axis = (v_face & FACE_BITS) >> 1;
  vec3 out_of = vec3(0.0);
  out_of[axis] = (v_face & 1u) == 1u ? 0.5 : -0.5;
  return out_of;
}
float square_level(int i, vec3 r) {
  uint axis = (v_face & FACE_BITS) >> 1;
  uint ua = (axis + 1u) % 3u, va = (axis + 2u) % 3u;
  ivec3 square = ivec3(floor(r));
  float gu = r[ua] - float(square[ua]), gv = r[va] - float(square[va]);
  ivec3 du = ivec3(0), dv = ivec3(0);
  du[ua] = 1;
  dv[va] = 1;
  ivec3 lowest = square - du - dv;
  bool strip = (v_block & (INTERIOR | FACET_SURFACE)) == FACET_SURFACE && level_or_over(i, square, 0.0) > 0.0;
  ivec3 at = (lowest >> 1) - (carried_at[i].xyz >> 1);
  uint blocks[4] = uint[4](carried_block(i, at), carried_block(i, at + du),
                           carried_block(i, at + dv), carried_block(i, at + du + dv));
  int odd_u = lowest[ua] & 1, odd_v = lowest[va] & 1;
  vec4 corners = vec4(0.0);
  for (int k = 0; k < 9; k++) {
    ivec2 way = ivec2(k % 3, k / 3);
    ivec3 voxel = lowest + du * way.x + dv * way.y;
    uint block = blocks[(way.x + odd_u >> 1) + 2 * (way.y + odd_v >> 1)];
    float level = carried_level(block, carried_shift(voxel));
    if (strip) {
      level = level_or_over(i, voxel, level);
    }
    corners = max(corners, mix(vec4(0.0), vec4(level), corners_by(way)));
  }
  vec2 ends = mix(corners.xz, corners.yw, gu);
  return mix(ends.x, ends.y, gv);
}
";

    /// `terrain.c`'s way to light natural ground by a carried light.
    const GROUND_LEVEL_GLSL: &str = "\
uvec4 carried_blocks(int i, ivec3 at) {
  return uvec4(carried_block(i, at), carried_block(i, at + ivec3(1, 0, 0)),
               carried_block(i, at + ivec3(0, 0, 1)), carried_block(i, at + ivec3(1, 0, 1)));
}
uint carried_column(uvec4 b0, uvec4 b1, uvec4 b2, ivec3 odd, ivec2 way) {
  ivec2 at = way + odd.xz;
  int word = (at.x >> 1) + (at.y >> 1) * 2;
  int shift = (at.x & 1) << 2 | (at.y & 1) << 3;
  uvec3 up = uvec3(b0[word], b1[word], b2[word]) >> shift;
  uvec3 pairs = up & 15u | up >> 12 & 240u;
  uint column = pairs.x | pairs.y << 8 | pairs.z << 16;
  return odd.y == 0 ? column & 65535u : column >> 4 & 65535u;
}
bvec4 corners_by(ivec2 way) {
  return bvec4(way.x < 2 && way.y < 2, way.x > 0 && way.y < 2, way.x < 2 && way.y > 0, way.x > 0 && way.y > 0);
}
float ground_level(int i, vec3 p, vec3 outward) {
  bool leans = outward.y <= -1.0 / 64.0;
  vec3 r = p + vec3(0.0, leans ? 0.0 : 1.0 / 256.0, 0.0);
  ivec3 voxel = ivec3(floor(r)), lowest = voxel - 1;
  vec3 in_it = r - vec3(voxel);
  ivec3 at = (lowest >> 1) - (carried_at[i].xyz >> 1);
  ivec3 odd = lowest & 1;
  float past = dot(outward, vec3(0.5, 1.5, 0.5) - in_it);
  bool climbs = leans || past - abs(outward.x) - abs(outward.z) < 1.0 / 128.0;
  uvec4 b0 = carried_blocks(i, at), b1 = carried_blocks(i, at + ivec3(0, 1, 0));
  if (!climbs && (b0 | b1) == uvec4(0u)) {
    return 0.0;
  }
  uvec4 b2 = climbs && odd.y == 1 ? carried_blocks(i, at + ivec3(0, 2, 0)) : uvec4(0u);
  uint columns[5] = uint[5](0u, 0u, 0u, 0u, 0u);
  for (int k = 0; k < 9; k++) {
    columns[k >> 1] |= carried_column(b0, b1, b2, odd, ivec2(k % 3, k / 3)) << 16 * (k & 1);
  }
  uvec4 middle = uvec4(columns[2]) >> uvec4(0u, 4u, 8u, 12u) & 15u;
  bool bare = past < 1.0 / 128.0 || middle.z > 0u || middle.w <= 1u;
  float within = in_it.y < 1.0 / 256.0 ? 15.0 : 1.0;
  vec4 low = vec4(0.0), high = vec4(0.0);
  float before = 0.0, fourth = 0.0;
  bool asks = false;
  for (int k = 0; k < 9; k++) {
    ivec2 way = ivec2(k % 3, k / 3);
    vec4 levels = vec4(uvec4(columns[k >> 1]) >> uvec4(0u, 4u, 8u, 12u) + 16u * uint(k & 1) & 15u);
    float off = past + outward.x * float(way.x - 1) + outward.z * float(way.y - 1);
    vec2 column;
    if (leans) {
      float reach = dot(abs(outward), vec3(0.5)) + 1.0 / 128.0;
      for (int layer = 0; layer < 4; layer++) {
        float past_it = off + outward.y * float(layer - 2);
        float level = levels[layer];
        before = max(before, past_it >= -1.0 / 128.0 ? level : 0.0);
        if (layer < 3) {
          float cut = clamp((reach - abs(past_it)) * 32.0 + 1.0, 0.0, 1.0);
          float seen = level > 0.0 ? level * (past_it >= 0.0 ? 1.0 : cut) : levels[layer + 1] * cut;
          column.x = layer == 0 ? seen : layer == 1 ? max(column.x, seen) : column.x;
          column.y = layer == 1 ? seen : layer == 2 ? max(column.y, seen) : 0.0;
        }
      }
    } else {
      bool shut = levels.y + levels.z == 0.0;
      vec2 more = k == 4 ? vec2(within, 15.0) : vec2(1.0);
      column.x = max(levels.x <= levels.y + more.x ? levels.x : 0.0, levels.y > 0.0 ? levels.y : levels.z);
      column.y = max(levels.y <= levels.z + more.y ? levels.y : 0.0, levels.z);
      column.y = shut && climbs && bare && off < 1.0 / 128.0 ? levels.w : column.y;
      asks = asks || climbs && shut;
      vec3 fore = levels.xyz * step(outward.y * vec3(2.0, 1.0, 0.0), vec3(off + 1.0 / 128.0));
      before = max(before, max(fore.x, max(fore.y, fore.z)));
      fourth = max(fourth, levels.w * step(-1.0 / 128.0, off + outward.y));
    }
    bvec4 by = corners_by(way);
    low = max(low, mix(vec4(0.0), vec4(column.x), by));
    high = max(high, mix(vec4(0.0), vec4(column.y), by));
  }
  vec4 corners = mix(low, high, in_it.y);
  vec2 ends = mix(corners.xy, corners.zw, in_it.z);
  float most = max(max(before, asks ? fourth : 0.0), float(middle.y > 0u ? middle.y : middle.z));
  return min(mix(ends.x, ends.y, in_it.x), most * 2.0);
}
";

    /// What `v_block` says of natural ground.
    pub(super) const NATURAL: u32 = INTERIOR | FACET_SURFACE;

    /// A point of a quad, and the way out of the plane it lies in, which only natural ground asks for.
    #[derive(Clone, Copy)]
    pub(super) struct Seen {
        pub(super) at: [f32; 3],
        pub(super) outward: [f32; 3],
    }

    impl From<[f32; 3]> for Seen {
        fn from(at: [f32; 3]) -> Self {
            Self { at, outward: [0.0, 1.0, 0.0] }
        }
    }

    /// `terrain.c`'s `carried_column`: the levels of the column at `way` of four voxels, the lowest first, of the three
    /// layers of blocks.
    fn carried_column(blocks: [[u32; 4]; 3], odd: [i32; 3], way: [i32; 2]) -> [f32; 4] {
        let at = [way[0] + odd[0], way[1] + odd[2]];
        let word = ((at[0] >> 1) + (at[1] >> 1) * 2) as usize;
        let shift = (at[0] & 1) << 2 | (at[1] & 1) << 3;
        std::array::from_fn(|layer| {
            let up = layer as i32 + odd[1];
            level_in(blocks[up as usize >> 1][word], shift | (up & 1) << 4)
        })
    }

    /// `terrain.c`'s `ground_level`, of a light whose grid's lowest corner is `corner`, `read` giving its packed blocks.
    fn ground_level(read: impl Fn([i32; 3]) -> u32, corner: [i32; 3], Seen { at: p, outward }: Seen) -> f32 {
        let leans = outward[1] <= -1.0 / 64.0;
        let r = [p[0], if leans { p[1] } else { p[1] + 1.0 / 256.0 }, p[2]];
        let voxel = r.map(|c| c.floor() as i32);
        let lowest = voxel.map(|c| c - 1);
        let in_it: [f32; 3] = std::array::from_fn(|k| r[k] - voxel[k] as f32);
        let at = less(lowest.map(|c| c >> 1), corner.map(|c| c >> 1));
        let odd = lowest.map(|c| c & 1);
        let to_middle = [0.5 - in_it[0], 1.5 - in_it[1], 0.5 - in_it[2]];
        let past = (0..3).map(|k| outward[k] * to_middle[k]).sum::<f32>();
        let climbs = leans || past - outward[0].abs() - outward[2].abs() < 1.0 / 128.0;
        let layer = |y: i32| [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[x, z]| read([at[0] + x, at[1] + y, at[2] + z]));
        let (b0, b1) = (layer(0), layer(1));
        if !climbs && b0.iter().chain(&b1).all(|&block| block == 0) {
            return 0.0;
        }
        let blocks = [b0, b1, if climbs && odd[1] == 1 { layer(2) } else { [0; 4] }];
        let middle = carried_column(blocks, odd, [1, 1]);
        let bare = past < 1.0 / 128.0 || middle[2] > 0.0 || middle[3] <= 1.0;
        let within = if in_it[1] < 1.0 / 256.0 { 15.0 } else { 1.0 };
        let (mut low, mut high) = ([0.0_f32; 4], [0.0_f32; 4]);
        let (mut before, mut fourth, mut asks) = (0.0_f32, 0.0_f32, false);
        for way in (0..9).map(|k| [k % 3, k / 3]) {
            let levels = carried_column(blocks, odd, way);
            let off = past + outward[0] * (way[0] - 1) as f32 + outward[2] * (way[1] - 1) as f32;
            let column = if leans {
                let reach = outward.iter().map(|c| c.abs() * 0.5).sum::<f32>() + 1.0 / 128.0;
                let past_it = |layer: usize| off + outward[1] * (layer as f32 - 2.0);
                let seen: [f32; 3] = std::array::from_fn(|layer| {
                    let cut = ((reach - past_it(layer).abs()) * 32.0 + 1.0).clamp(0.0, 1.0);
                    match levels[layer] {
                        0.0 => levels[layer + 1] * cut,
                        level if past_it(layer) >= 0.0 => level,
                        level => level * cut,
                    }
                });
                before = (0..4).filter(|&n| past_it(n) >= -1.0 / 128.0).map(|n| levels[n]).fold(before, f32::max);
                [seen[0].max(seen[1]), seen[1].max(seen[2])]
            } else {
                let [under, own, over, above] = levels;
                let shut = own + over == 0.0;
                let more = if way == [1, 1] { [within, 15.0] } else { [1.0, 1.0] };
                let lower = (if under <= own + more[0] { under } else { 0.0 }).max(if own > 0.0 { own } else { over });
                let upper = (if own <= over + more[1] { own } else { 0.0 }).max(over);
                asks |= climbs && shut;
                for (level, down) in [(under, 2.0), (own, 1.0), (over, 0.0)] {
                    if off + 1.0 / 128.0 >= outward[1] * down {
                        before = before.max(level);
                    }
                }
                if off + outward[1] >= -1.0 / 128.0 {
                    fourth = fourth.max(above);
                }
                [lower, if shut && climbs && bare && off < 1.0 / 128.0 { above } else { upper }]
            };
            // `corners_by`.
            for (c, [x, z]) in [[0, 0], [1, 0], [0, 1], [1, 1]].into_iter().enumerate() {
                if (x..x + 2).contains(&way[0]) && (z..z + 2).contains(&way[1]) {
                    low[c] = low[c].max(column[0]);
                    high[c] = high[c].max(column[1]);
                }
            }
        }
        let corners: [f32; 4] = std::array::from_fn(|c| mix_of(low[c], high[c], in_it[1]));
        let ends = [mix_of(corners[0], corners[2], in_it[2]), mix_of(corners[1], corners[3], in_it[2])];
        let own = if middle[1] > 0.0 { middle[1] } else { middle[2] };
        let most = before.max(if asks { fourth } else { 0.0 }).max(own);
        mix_of(ends[0], ends[1], in_it[0]).min(most * 2.0)
    }

    /// How lit a carried light of `reach` whose grid's lowest corner is `corner` draws the point `p`,
    /// in world voxels, of a quad meshed `coarse` steps coarser than every voxel whose `v_face` is `said`
    /// and `v_block` `block`: `terrain.c`'s `carried_light` for one light.
    pub(super) fn pictured_carried(
        words: &[u32],
        reach: &Reach,
        corner: [i32; 3],
        said: u32,
        coarse: usize,
        block: u32,
        seen: impl Into<Seen>,
    ) -> f32 {
        let seen = seen.into();
        let p = seen.at;
        let face = (said & FACE_BITS) as usize;
        let (axis, ua, va) = AXES[face / 2];
        let mut out_of = [0.0; 3];
        out_of[axis] = if face % 2 == 1 { 0.5 } else { -0.5 };
        let normal = out_of.map(|c: f32| if c == 0.0 { 0 } else { c.signum() as i32 });
        let mut nudge = [1.0 / 256.0; 3];
        nudge[axis] = 0.0;
        if passed_over(reach, corner, p, (3 << coarse) as f32 + 2.5) {
            return 0.0;
        }
        if coarse == 0 {
            if block & NATURAL == NATURAL {
                return ground_level(|block| carried_block(words, block), corner, seen);
            }
            let inside = block & INTERIOR != 0;
            let mut r = if inside { held_inside(p, block) } else { std::array::from_fn(|k| p[k] + out_of[k]) };
            if block & SLANT != 0 && block & COURSE != 0 {
                let along = if uphill_of(block)[0] == 0 { 0 } else { 2 };
                r[along] = held_on_course(p[along], said);
            }
            let square = r.map(|c| c.floor() as i32);
            if block & SLANT != 0 {
                return slant_level(|at| voxel_level(words, corner, at), r, square, uphill_of(block), said >> 3);
            }
            let (gu, gv) = (r[ua] - square[ua] as f32, r[va] - square[va] as f32);
            let mut nine = nine_of(|block| carried_block(words, block), corner, square, (ua, va));
            let over = |[x, y, z]: [i32; 3]| voxel_level(words, corner, [x, y + 1, z]);
            if block & NATURAL == FACET_SURFACE && over(square) > 0.0 {
                for (k, level) in nine.iter_mut().enumerate().filter(|(_, level)| **level == 0.0) {
                    let mut voxel = square;
                    voxel[ua] += k as i32 % 3 - 1;
                    voxel[va] += k as i32 / 3 - 1;
                    *level = over(voxel);
                }
            }
            return blended(nine, gu, gv);
        }
        let front: [i32; 3] = std::array::from_fn(|k| (p[k] + out_of[k] - nudge[k]).floor() as i32);
        let beyond: [i32; 3] = std::array::from_fn(|k| (p[k] + out_of[k] + nudge[k]).floor() as i32);
        let first = corner.map(|c| c >> coarse);
        let cell = less(front.map(|c| c >> coarse), first);
        let across = less(beyond.map(|c| c >> coarse), first);
        let behind = less(less(less(front, normal).map(|c| c >> coarse), first), cell);
        let read = |c: [i32; 3]| {
            carried_cell(words, coarse, c).max(carried_cell(words, coarse, std::array::from_fn(|k| c[k] + behind[k])))
        };
        let mut level = read(cell);
        if cell != across {
            let (mut cell_u, mut cell_v) = (cell, cell);
            cell_u[ua] = across[ua];
            cell_v[va] = across[va];
            level = level.max(read(cell_u)).max(read(cell_v)).max(read(across));
        }
        level
    }

    /// A carried light as the client holds it, whose levels are the given ones by its grid's place in the world.
    pub(super) struct Lamp {
        words: Vec<u32>,
        reach: Reach,
        corner: [i32; 3],
    }

    impl Lamp {
        /// One held in the voxel `eye`.
        pub(super) fn of(eye: VoxelPos, level: impl Fn([i32; 3]) -> u8) -> Self {
            let corner = carried_corner(eye);
            let at = [corner.x, corner.y, corner.z];
            let mut bytes = vec![0; CARRIED_LIGHT_BYTES];
            pack(corner, |x, y, z| level([at[0] + x as i32, at[1] + y as i32, at[2] + z as i32]), &mut bytes);
            Self { words: words(&bytes), reach: reach_of(&bytes, at), corner: at }
        }

        /// How lit it draws the point `p` of a quad whose `v_face` and `v_block` are given, which say how coarse it is.
        pub(super) fn drawn(&self, (said, block): (u32, u32), seen: impl Into<Seen>) -> f32 {
            pictured_carried(&self.words, &self.reach, self.corner, said, (block >> 16 & 3) as usize, block, seen)
        }
    }

    /// A grid's levels, a byte each by `grid_index`: any from 0 to `MAX_LIGHT` by `salt` within `radius`
    /// voxels of its centre along the axes and, short of the whole grid, above a floor below the centre,
    /// as a light by a wall lights; 0 elsewhere.
    fn rough_voxels(salt: u32, radius: i32) -> Vec<u8> {
        let side = CARRIED_GRID_SIDE as i32;
        let floor = if radius >= 3 * CENTRE { 0 } else { CENTRE - radius / 2 };
        let mut voxels = vec![0; CARRIED_GRID_VOXELS];
        for (i, level) in voxels.iter_mut().enumerate() {
            let at = [i as i32 % side, i as i32 / (side * side), i as i32 / side % side];
            if at[1] < floor || at.iter().map(|c| (c - CENTRE).abs()).sum::<i32>() > radius {
                continue;
            }
            let h = (i as u32 ^ salt).wrapping_mul(0x9e37_79b1);
            *level = ((h ^ h >> 16) % (u32::from(MAX_LIGHT) + 1)) as u8;
        }
        voxels
    }

    /// The bytes of the carried light whose grid's lowest corner is `corner` and levels are `voxels`.
    fn packed(corner: VoxelPos, voxels: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; CARRIED_LIGHT_BYTES];
        pack(corner, |x, y, z| voxels[grid_index(x, y, z)], &mut bytes);
        bytes
    }

    /// The carried light of `rough_voxels` at `corner`.
    fn rough_grid(corner: VoxelPos, salt: u32, radius: i32) -> Vec<u8> {
        packed(corner, &rough_voxels(salt, radius))
    }

    /// The level of world voxel `voxel` among `voxels`, a grid's by `grid_index` whose lowest corner is
    /// `corner`; 0 outside it. What every packed read is held to.
    fn plain_level(voxels: &[u8], corner: [i32; 3], voxel: [i32; 3]) -> f32 {
        let at = less(voxel, corner);
        if at.iter().any(|c| !(0..CARRIED_GRID_SIDE as i32).contains(c)) {
            return 0.0;
        }
        let [x, y, z] = at.map(|c| c as usize);
        f32::from(voxels[grid_index(x, y, z)])
    }

    /// Lowest corners of grids, odd and even and of either sign on each axis.
    const CORNERS: [[i32; 3]; 4] = [[-7, 4, -30], [8, -5, 13], [-12, -9, 6], [3, 16, -21]];

    /// World voxels in and up to `past` voxels around the grid whose lowest corner is `corner`.
    fn voxels_about(corner: [i32; 3], past: i32) -> impl Iterator<Item = [i32; 3]> {
        let span = -past..CARRIED_GRID_SIDE as i32 + past;
        let rows = span.clone().flat_map(move |y| span.clone().map(move |z| (y, z)));
        rows.flat_map(move |(y, z)| {
            (-past..CARRIED_GRID_SIDE as i32 + past).map(move |x| [corner[0] + x, corner[1] + y, corner[2] + z])
        })
    }

    /// Over the generated scenes, a light carried at places of either parity on each axis: the client's
    /// bytes hold the flood's level of every voxel, and 0 in the blocks' voxels outside the grid.
    #[test]
    fn a_packed_light_holds_the_flood_s_level_of_every_voxel() {
        let (table, worldgen) = (test_shared().table(), test_shared().worldgen());
        let (mut generator, mut scratch) = (Generator::new(), air());
        let (mut lit, mut slot) = (ActorBox::new(), vec![0; SLOT_BYTES]);
        let (mut voxels, mut bytes) = (vec![0; CARRIED_GRID_VOXELS], vec![0; CARRIED_LIGHT_BYTES]);
        // How many lights of each parity of the corner, x's bit first, light anything.
        let (mut shone, mut negative) = ([0; 8], 0);
        let elsewhere = ChunkPos::new(-3, crate::world::worldgen::surface_height(5, -40, -40) >> SHIFT, -3);
        for (seed, centre) in scenes().into_iter().chain([(5, elsewhere)]) {
            // A body of the most voxels, so that eyes of every parity in it stand in the open.
            let low = VoxelPos::new((centre.x << SHIFT) + 3, (centre.y << SHIFT) + 3, (centre.z << SHIFT) + 3);
            let body = Body { low, high: VoxelPos::new(low.x + 8, low.y + 8, low.z + 8) };
            let first = body.box_origin().chunk();
            let side = ACTOR_BOX_CHUNKS_A_SIDE as i32;
            let tops: Vec<_> = (0..side * side)
                .map(|c| {
                    generator.column_tops(&worldgen, seed, first.x + c % side, first.z + c / side, &table, &mut scratch)
                })
                .collect();
            lit.begin(body, std::array::from_fn(|c| &tops[c]));
            for n in 0..ACTOR_BOX_CHUNKS {
                let [dx, dy, dz] = box_chunk_offset(n).map(|d| d as i32);
                let chunk = ChunkPos::new(first.x + dx, first.y + dy, first.z + dz);
                generator.generate_chunk(&worldgen, seed, chunk, &mut scratch);
                store(&scratch, &mut slot);
                lit.lay(n, |index| crate::world::chunk::voxel(&slot, index).block(), &table);
            }
            for n in 0..27 {
                let eye = VoxelPos::new(low.x + n % 3 * 3, low.y + n / 9 * 3, low.z + n / 3 % 3 * 3);
                let corner = carried_corner(eye);
                let at = [corner.x, corner.y, corner.z];
                lit.carried_voxels(eye, MAX_LIGHT - (n % 4) as u8, &mut voxels);
                bytes.fill(0xee);
                lit.carried(eye, MAX_LIGHT - (n % 4) as u8, &mut bytes);
                let odd = at.map(|c| (c & 1) as usize);
                shone[odd[0] | odd[1] << 1 | odd[2] << 2] += usize::from(voxels.iter().any(|&level| level > 0));
                negative += usize::from(at.iter().any(|&c| c < 0));
                let words = words(&bytes);
                for voxel in voxels_about(at, 2) {
                    let level = plain_level(&voxels, at, voxel);
                    let [x, y, z] = voxel;
                    assert_eq!(voxel_level(&words, at, voxel), level, "{at:?} at {voxel:?}, as the shaders read it");
                    let read = carried_level(&bytes, corner, VoxelPos::new(x, y, z));
                    assert_eq!(f32::from(read), level, "{at:?} at {voxel:?}, as the core reads it");
                }
            }
        }
        assert!(shone.iter().all(|&lights| lights > 0) && negative > 0, "{shone:?} by parity, {negative} below 0");
    }

    /// A face of every voxel reads four blocks of a light, whichever way it faces and wherever it lies in
    /// and about the grid, and finds in them the nine voxels' own levels, so draws their very blend.
    #[test]
    fn a_face_reads_the_nine_voxels_levels_from_four_blocks() {
        for (salt, at) in CORNERS.into_iter().enumerate() {
            let voxels = rough_voxels(salt as u32, WHOLE);
            let bytes = packed(VoxelPos::new(at[0], at[1], at[2]), &voxels);
            let (reach, words) = (reach_of(&bytes, at), words(&bytes));
            for (n, square) in voxels_about(at, 2).enumerate() {
                // Each square on one of the axes, the next one on another.
                let face = n % 6;
                let (axis, ua, va) = AXES[face / 2];
                let reads = std::cell::Cell::new(0);
                let read = |block| {
                    reads.set(reads.get() + 1);
                    carried_block(&words, block)
                };
                let nine = nine_of(read, at, square, (ua, va));
                let plain: [f32; 9] = std::array::from_fn(|k| {
                    let mut voxel = square;
                    voxel[ua] += k as i32 % 3 - 1;
                    voxel[va] += k as i32 / 3 - 1;
                    plain_level(&voxels, at, voxel)
                });
                assert_eq!(nine, plain, "face {face} of {at:?} at {square:?}");
                assert_eq!(reads.get(), 4, "reads a light");
                // A point of the face the square is in front of.
                let mut p = square.map(|c| c as f32);
                p[axis] += if face % 2 == 1 { 0.0 } else { 1.0 };
                let (gu, gv) = ((n % 8) as f32 / 8.0, (n / 8 % 8) as f32 / 8.0);
                p[ua] += gu;
                p[va] += gv;
                let drawn = pictured_carried(&words, &reach, at, face as u32, 0, 0, p);
                assert_eq!(drawn, blended(plain, gu, gv), "face {face} of {at:?} drawn at {p:?}");
            }
        }
    }

    /// Natural ground reads the levels of its own layer, the one under it and the two over it from the blocks they lie
    /// in, whichever parity it and the grid start at.
    fn reads_the_voxels_of_four_layers(corners: std::ops::Range<usize>) {
        for (salt, at) in corners.map(|n| (n, CORNERS[n])) {
            let voxels = rough_voxels(salt as u32 + 3, WHOLE);
            let words = words(&packed(VoxelPos::new(at[0], at[1], at[2]), &voxels));
            for (n, voxel) in voxels_about(at, 2).enumerate() {
                let layer = |up: i32| -> [f32; 9] {
                    std::array::from_fn(|k| {
                        let (x, z) = (k as i32 % 3 - 1, k as i32 / 3 - 1);
                        plain_level(&voxels, at, [voxel[0] + x, voxel[1] + up, voxel[2] + z])
                    })
                };
                let layers = [-1, 0, 1, 2].map(layer);
                let [under, own, over, above] = layers;
                let open = |k: usize| if own[k] > 0.0 { own[k] } else { over[k] };
                // Looked at from a hair over it, a point in the layer under takes its own voxel there whole.
                let within = n / 8 % 8 == 0;
                let roofed = |lower: f32, upper: f32| lower > upper + 1.0;
                let below = |k: usize| {
                    let shut = roofed(under[k], own[k]) && !(within && k == 4);
                    if shut { open(k) } else { under[k].max(open(k)) }
                };
                let share = [n % 8, n / 8 % 8, n / 64 % 8].map(|n| n as f32 / 8.0);
                let s = 0.5_f32.sqrt();
                // Nothing is lit past twice the brightest of these voxels the ground does not hide, or the point's own.
                let hold = |outward: [f32; 3], at: [f32; 3], layers: usize| {
                    let seen = |k: usize, up: usize| {
                        let middle = [k % 3, up, k / 3].map(|n| n as f32 - 0.5);
                        (0..3).map(|n| outward[n] * (middle[n] - at[n])).sum::<f32>() >= -1.0 / 128.0
                    };
                    let all = (0..layers).flat_map(|up| (0..9).map(move |k| (k, up)));
                    let in_sight = all.filter(|&(k, up)| seen(k, up)).map(|(k, up)| [under, own, over, above][up][k]);
                    2.0 * in_sight.fold(open(4), f32::max)
                };
                // Ground that hangs over the point and ground that leans out: a corner has the most of the eight voxels at
                // it, each by whether the plane goes through it, or it is before it.
                for outward in [[0.0, -1.0, 0.0], [-s, -s, 0.0]] {
                    let of = |n: usize| {
                        let at = [n % 3, n / 9, n / 3 % 3].map(|c| c as i32 - 1);
                        let to = [0, 1, 2].map(|k| at[k] as f32 + 0.5 - share[k]);
                        let before = (0..3).map(|k| outward[k] * to[k]).sum::<f32>();
                        let half = outward.iter().map(|c: &f32| c.abs() / 2.0).sum::<f32>();
                        let level = |up: usize| layers[n / 9 + up][n % 9];
                        // Past where the plane touches it a voxel fades out over a 32nd.
                        let cut = (1.0 - 32.0 * (before.abs() - half - 1.0 / 128.0)).clamp(0.0, 1.0);
                        if level(0) == 0.0 { level(1) * cut } else { level(0) * if before > 0.0 { 1.0 } else { cut } }
                    };
                    let eight = |n: usize| [n & 1, n >> 1 & 1, n >> 2].map(|c| c as i32);
                    let about: [f32; 27] = std::array::from_fn(of);
                    let corner = |at: [i32; 3]| {
                        let voxels = (0..8).map(|n| [0, 1, 2].map(|k| (at[k] + eight(n)[k]) as usize));
                        voxels.map(|[x, y, z]| about[x + 3 * (z + 3 * y)]).fold(0.0, f32::max)
                    };
                    let weight = |at: [i32; 3]| {
                        (0..3).map(|k| if at[k] == 1 { share[k] } else { 1.0 - share[k] }).product::<f32>()
                    };
                    let plain = (0..8).map(|n| corner(eight(n)) * weight(eight(n))).sum::<f32>();
                    let plain = plain.min(hold(outward, share, 4));
                    let p = [0, 1, 2].map(|k| voxel[k] as f32 + share[k]);
                    let drawn = ground_level(|block| carried_block(&words, block), at, Seen { at: p, outward });
                    assert!((drawn - plain).abs() < 1e-3, "{at:?} at {p:?}: {drawn} for {plain}");
                }
                // Level ground at the point, and ground that rises along x and along z.
                for outward in [[0.0, 1.0, 0.0], [-s, s, 0.0], [0.0, s, -s]] {
                    let filled = |k: usize| {
                        let (x, z) = (k as i32 % 3 - 1, k as i32 / 3 - 1);
                        // The middle of the voxel over the ground's in that column, from the point.
                        let to = [x as f32 + 0.5 - share[0], 1.5 - share[1], z as f32 + 0.5 - share[2]];
                        (0..3).map(|k| outward[k] * to[k]).sum::<f32>() < 1.0 / 128.0
                    };
                    let a_floor = !filled(4) && over[4] == 0.0 && above[4] > 1.0;
                    let climbed = |k: usize| match open(k) {
                        0.0 if filled(k) && !a_floor => above[k],
                        _ if roofed(own[k], over[k]) && k != 4 => over[k],
                        _ => own[k].max(over[k]),
                    };
                    let blend = |of: &dyn Fn(usize) -> f32| blended(std::array::from_fn(of), share[0], share[2]);
                    let climbs = (0..9).any(filled) && (0..9).any(|k| open(k) == 0.0);
                    let plain = mix_of(blend(&below), blend(&climbed), share[1]);
                    let plain = plain.min(hold(outward, share, if climbs { 4 } else { 3 }));
                    // The way up is taken off again: the rule looks a hair over the point.
                    let p = [0, 1, 2].map(|k| voxel[k] as f32 + share[k] - if k == 1 { 1.0 / 256.0 } else { 0.0 });
                    let drawn = ground_level(|block| carried_block(&words, block), at, Seen { at: p, outward });
                    assert!((drawn - plain).abs() < 1e-3, "{at:?} at {p:?}: {drawn} for {plain}");
                }
            }
        }
    }

    #[test]
    fn ground_reads_the_voxels_of_four_layers_from_their_blocks() {
        reads_the_voxels_of_four_layers(0..CORNERS.len() / 2);
    }

    #[test]
    fn ground_reads_the_voxels_of_four_layers_in_other_grids() {
        reads_the_voxels_of_four_layers(CORNERS.len() / 2..CORNERS.len());
    }

    /// The eight voxels an actor's fragment reads have their own levels, wherever its grid starts.
    #[test]
    fn an_actor_reads_the_eight_voxels_levels_at_any_parity() {
        for (salt, at) in CORNERS.into_iter().enumerate() {
            let voxels = rough_voxels(salt as u32, WHOLE);
            let words = words(&packed(VoxelPos::new(at[0], at[1], at[2]), &voxels));
            for lowest in voxels_about(at, 2) {
                let plain: [f32; 8] = std::array::from_fn(|k| {
                    let k = k as i32;
                    plain_level(&voxels, at, [lowest[0] + (k & 1), lowest[1] + (k >> 2), lowest[2] + (k >> 1 & 1)])
                });
                assert_eq!(eight_of(&words, at, less(lowest, at)), plain, "{at:?} at {lowest:?}");
            }
        }
    }

    /// A grid's reach as the client finds it in the packed bytes is that of its voxels one by one.
    #[test]
    fn a_light_s_reach_is_its_voxels_whichever_way_its_blocks_start() {
        for (salt, at) in CORNERS.into_iter().enumerate() {
            for radius in [WHOLE, 9, 2, 0] {
                let voxels = rough_voxels(salt as u32 + 5, radius);
                let bytes = packed(VoxelPos::new(at[0], at[1], at[2]), &voxels);
                let plain = voxels_about([0; 3], 0)
                    .map(|voxel| (voxel, plain_level(&voxels, [0; 3], voxel) as i32))
                    .filter(|&(_, level)| level > 0)
                    .fold(Reach::DARK, Reach::and);
                assert_eq!(reach_of(&bytes, at), plain, "{at:?} within {radius}");
            }
        }
        assert_eq!(reach_of(&vec![0; CARRIED_LIGHT_BYTES], [1; 3]), Reach::DARK);
    }

    /// Nothing is drawn brighter than the most the client takes a light to give there, by which it passes it over:
    /// whatever is drawn, by lights as bright as their way from the centre leaves them, with any voxels dark or dimmer.
    #[test]
    fn a_light_draws_no_more_than_its_way_leaves_it() {
        // Every kind the shader tells apart, each with its step: only a plain face is ever meshed coarser.
        let kinds = [
            (NATURAL, 0),
            (FACET_SURFACE, 0),
            (INTERIOR, 0),
            (SLANT | INTERIOR, 0),
            (0, 0),
            (0, 1),
            (0, COARSE_LEVELS),
        ];
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut roll = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / 16_777_216.0
        };
        let mut lit = [0_usize; 7];
        for round in 0..150 {
            let at = CORNERS[round % 4];
            let (power, dark, dim) = (2 + (roll() * 14.0) as i32, roll() * roll(), roll() * roll());
            let voxels: Vec<u8> = (0..CARRIED_GRID_VOXELS as i32)
                .map(|i| {
                    let side = CARRIED_GRID_SIDE as i32;
                    let way: i32 =
                        [i % side, i / (side * side), i / side % side].iter().map(|c| (c - CENTRE).abs()).sum();
                    let level = (power - way).max(0);
                    if roll() < dark {
                        0
                    } else if roll() < dim {
                        (roll() * level as f32) as u8
                    } else {
                        level as u8
                    }
                })
                .collect();
            let bytes = packed(VoxelPos::new(at[0], at[1], at[2]), &voxels);
            let (reach, words) = (reach_of(&bytes, at), words(&bytes));
            for n in 0..3000 {
                let (kind, coarse) = kinds[n % 7];
                let span = power as f32 * roll().max(0.1);
                let mut p: [f32; 3] =
                    std::array::from_fn(|k| (at[k] + CENTRE) as f32 + 0.5 + (roll() * 2.0 - 1.0) * span);
                let said = (roll() * 6.0) as u32;
                if kind & INTERIOR == 0 {
                    let axis = AXES[said as usize / 2].0;
                    p[axis] = p[axis].round();
                }
                let way: [f32; 3] = std::array::from_fn(|_| roll() * 2.0 - 1.0);
                let long = way.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-3);
                let block = kind | ((roll() * 4.0) as u32) << 23 | ((roll() * 8.0) as u32) << 29;
                let said = if kind & SLANT != 0 { said | ((roll() * 4096.0) as u32) << 3 } else { said };
                let seen = Seen { at: p, outward: way.map(|c| c / long) };
                let drawn = pictured_carried(&words, &reach, at, said, coarse, block, seen);
                let most = at_most(&reach, at, coarse, block, p);
                assert!(
                    drawn <= most,
                    "{drawn} over {most} at {p:?}, {block:#x} at step {coarse}, of a light at {at:?}"
                );
                lit[n % 7] += usize::from(drawn > 0.0);
            }
        }
        assert!(lit.iter().all(|&points| points > 1000), "{lit:?}");
    }

    /// Every voxel of a grid, the whole of it lit.
    const WHOLE: i32 = 3 * CENTRE;

    #[test]
    fn a_face_a_carried_light_reaches_is_no_darker_than_its_grid_in_front_of_it() {
        // Points across each unit square of a face, or each cell's square of a coarse one, its
        // edges among them, where the square meets the next and the voxel in front may be another.
        const ACROSS: [f32; 5] = [0.0, 0.05, 0.5, 0.95, 1.0];
        // Grids meeting the chunk at a corner, across it and along an edge, by levels that jump,
        // whole or lit only near their centre: the rule holds of any grid, not only of those a
        // flood makes, and a light passed over is one that lights nothing there.
        const GRIDS: [([i32; 3], i32); 5] = [
            ([-20, -3, 9], WHOLE),
            ([-6, -6, -6], WHOLE),
            ([7, -25, 2], WHOLE),
            ([-10, -10, -4], 5),
            ([-3, -14, -8], 8),
        ];
        // How many squares a grid lights, in every scene.
        let mut reached = [0usize; GRIDS.len()];
        for (seed, centre) in scenes() {
            let (volume, _) = generated(seed, centre);
            let first = [centre.x << SHIFT, centre.y << SHIFT, centre.z << SHIFT];
            for (k, (offset, radius)) in GRIDS.into_iter().enumerate() {
                let corner = VoxelPos::new(first[0] + offset[0], first[1] + offset[1], first[2] + offset[2]);
                let at = [corner.x, corner.y, corner.z];
                let bytes = rough_grid(corner, k as u32, radius);
                let reach = reach_of(&bytes, at);
                let words = words(&bytes);
                let grid = |v: [i32; 3]| voxel_level(&words, at, v);
                let reached = &mut reached[k];
                for level in 0..=COARSE_LEVELS {
                    let edge = 1 << level;
                    for quad in meshed(&volume, level) {
                        let (axis, ua, va) = AXES[quad.face() / 2];
                        let (w, h) = quad.size();
                        let squares = (0..h).step_by(edge).flat_map(|v| (0..w).step_by(edge).map(move |u| (u, v)));
                        for (u, v) in squares {
                            // The voxels whose light the square stands for: the one in front of it,
                            // or every voxel of the cells it and the cell in front hold.
                            let mut square: [i32; 3] = std::array::from_fn(|k| first[k] + quad.origin()[k] as i32);
                            square[ua] += u as i32;
                            square[va] += v as i32;
                            let (mut front, mut own) = (square, square);
                            if quad.face() % 2 == 1 {
                                own[axis] -= 1;
                            } else {
                                front[axis] -= 1;
                            }
                            let lit = if level == 0 {
                                grid(front)
                            } else {
                                let cells = [own, front].map(|v| v.map(|c| c.div_euclid(edge as i32) * edge as i32));
                                cells
                                    .iter()
                                    .flat_map(|cell| {
                                        (0..edge as i32).flat_map(move |y| {
                                            (0..edge as i32).flat_map(move |z| {
                                                (0..edge as i32).map(move |x| [cell[0] + x, cell[1] + y, cell[2] + z])
                                            })
                                        })
                                    })
                                    .map(grid)
                                    .fold(0.0, f32::max)
                            };
                            *reached += usize::from(lit > 0.0);
                            for (fu, fv) in ACROSS.into_iter().flat_map(|fu| ACROSS.into_iter().map(move |fv| (fu, fv)))
                            {
                                let mut p = square.map(|c| c as f32);
                                p[ua] += fu * edge as f32;
                                p[va] += fv * edge as f32;
                                let drawn = pictured_carried(&words, &reach, at, quad.face() as u32, level, 0, p);
                                assert!(
                                    drawn >= lit,
                                    "{centre:?} grid {k} level {level} {quad:?} at {p:?}: {drawn} < {lit}"
                                );
                            }
                        }
                    }
                }
            }
        }
        // Each grid lights faces somewhere, so no grid passes for lighting none.
        assert!(reached.iter().all(|&squares| squares > 0), "every grid reaches faces: {reached:?}");
    }

    /// The steps a carried light drew across a face of every voxel, which made night read janky
    /// (task/night-tune DESIGN): the light is continuous where two squares meet, so it changes
    /// only by blending, and fades to nothing across the voxel past the last one lit.
    #[test]
    fn a_face_of_every_voxel_is_lit_without_a_step_where_its_squares_meet() {
        let rough = rough_grid(VoxelPos::new(0, 0, 0), 21, WHOLE);
        let (reach, rough) = (reach_of(&rough, [0; 3]), words(&rough));
        let side = CARRIED_GRID_SIDE as i32;
        // A floor (+y) and a wall (-x) through the grid, at each voxel's edge, approached from
        // either side.
        for (face, plane) in [(3, CENTRE), (0, CENTRE + 2)] {
            let (axis, ua, va) = AXES[face / 2];
            for edge in -1..=side {
                for step in 0..side * 8 {
                    let mut p = [0.0; 3];
                    p[axis] = plane as f32;
                    p[va] = step as f32 / 8.0;
                    let (mut before, mut after) = (p, p);
                    // Past the reach of the edge's own nudge, and near enough that a blend between
                    // levels at most MAX_LIGHT apart moves less than the bound.
                    before[ua] = edge as f32 - 0.01;
                    after[ua] = edge as f32;
                    let (a, b) = (
                        pictured_carried(&rough, &reach, [0; 3], face as u32, 0, 0, before),
                        pictured_carried(&rough, &reach, [0; 3], face as u32, 0, 0, after),
                    );
                    assert!((a - b).abs() <= 0.16, "face {face} at {after:?}: {a} then {b}");
                }
            }
        }
        // A light of one lit voxel fades to nothing across the voxels around it.
        let mut one = vec![0; CARRIED_GRID_VOXELS];
        one[grid_index(CENTRE as usize, CENTRE as usize, CENTRE as usize)] = 8;
        let one = packed(VoxelPos::new(0, 0, 0), &one);
        let (reach, one) = (reach_of(&one, [0; 3]), words(&one));
        let centre = CENTRE as f32;
        let at = |u: f32| pictured_carried(&one, &reach, [0; 3], 3, 0, 0, [u, centre, centre + 0.5]);
        assert_eq!(at(centre + 0.5), 8.0, "the lit voxel's middle");
        assert!(at(centre - 0.5) > 0.0 && at(centre - 0.5) < 8.0, "fading over the voxel before it");
        assert_eq!(at(centre - 1.0), 0.0, "and nothing a voxel past it");
    }

    /// `terrain.c`'s ladder: its vertex stage's pull of a panel off its wall, and its fragment stage's
    /// cut of all of a ladder's face but its rails and rungs, at the point it lights.
    const LADDER_VERTEX_GLSL: [&str; 4] = [
        "const float PANEL_GAP = 1.0 / 16.0;",
        "uint axis = face >> 1;",
        "if (axis != 1u) {",
        "v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;",
    ];
    const LADDER_GLSL: [&str; 10] = [
        "uint across = (block & RUNGS_ALONG_Z) != 0u ? 2u : 0u;",
        "uint climb = 3u - (face >> 1) - across;",
        "float parity = (block & ODD_ACROSS) != 0u ? 1.0 : 0.0;",
        "float off_middle = mod(p[across] - parity + 0.5, 2.0) - 1.0;",
        "bool joined = (block & (off_middle < 0.0 ? JOINED_LOW : JOINED_HIGH)) != 0u;",
        "float from_middle = abs(off_middle);",
        "bool rail = !joined && from_middle > 0.32 && from_middle < 0.44;",
        "bool rung = (joined || from_middle < 0.44) && abs(fract(p[climb] * 2.0) - 0.5) < 0.1;",
        "return !rail && !rung;",
        "if (cut(v_seen / VOXEL_METRES + carried_eye.xyz, v_block, v_face)) {",
    ];
    const PANEL_GAP: f32 = 1.0 / 16.0;

    /// `terrain.c`'s fragment stage's reading of the flat bits its vertex stage writes.
    const FLAT_BITS_GLSL: [&str; 6] = [
        "const uint FACE_BITS = 7u;",
        "const uint RUNGS_ALONG_Z = 1u << 24u;",
        "const uint JOINED_LOW = 1u << 25u;",
        "const uint JOINED_HIGH = 1u << 26u;",
        "const uint ODD_ACROSS = 1u << 27u;",
        "return int(block >> 16 & 3u);",
    ];

    /// `terrain.c`'s facet vertex dispatch (`TERRAIN_VS_MAIN`) and helper (`TERRAIN_VS_FACET`).
    const FACET_VERTEX_GLSL: [&str; 29] = [
        "const uint FACET = 1u << 31u;",
        "const uint FACET_SURFACE = 1u << 21u;",
        "const uint FACET_CUT = 1u << 27u;",
        "uint extra = quads[at + 3u];",
        "if ((extra & FACET) != 0u) {",
        "draw_facet(header, shape, look, light, extra, face);",
        "return;",
        "uint vi = min(uint(gl_VertexID), 2u);",
        "vec3 cell_at = vec3(uvec3(extra >> 27u & 3u, extra >> 29u & 3u, light >> 30u & 3u) * 4u);",
        "vec3 p0 = cell_at + vec3(uvec3(shape, shape >> 9u, shape >> 18u) & 511u) / 64.0;",
        "vec3 p1 = cell_at + vec3(uvec3(look, look >> 9u, look >> 18u) & 511u) / 64.0;",
        "vec3 p2 = cell_at + vec3(uvec3(extra, extra >> 9u, extra >> 18u) & 511u) / 64.0;",
        "vec3 place = vi == 0u ? p0 : vi == 1u ? p1 : p2;",
        "uint lit = light >> (8u * vi);",
        "v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), 3.0);",
        "uint block = (shape >> 27u) | ((light >> 24u & 63u) << 5u);",
        "bool is_cut = (look & FACET_CUT) != 0u;",
        "v_block = is_cut ? block | FACET_SURFACE : block;",
        "v_block = block | slant_bits(word, uvec3(middle));",
        "vec3 n = cross(p1 - p0, p2 - p0);",
        "v_face = (n2 > 0.0 ? shade_packed(n / sqrt(n2)) : shade_ready(face)) << 3 | face;",
        "vec3 side = vec3(n.x > 0.0 ? faces[0].y : faces[0].x, n.y > 0.0 ? faces[0].w : faces[0].z, n.z > 0.0 ? faces[1].y : faces[1].x);",
        "float share = n2 > 0.0 ? dot(n * n, side) / n2 : faces[face >> 2][face & 3u];",
        "v_face = (floatBitsToUint(share) & ~FACE_BITS) | face;",
        "v_block |= INTERIOR | FACET_SURFACE;",
        "const uint SLANT_QUAD = 1u << 30u;",
        "const uint SLANT = 1u << 22u;",
        "const uint SLOPE_PIECE = 3u << 16u;",
        "vec3 middle = (p0 + p1 + p2) / 3.0;",
    ];

    /// `terrain.c`'s `reached_face`.
    fn reached_face(word: u32, face: u32) -> u32 {
        (word & 0xfff) << 3 | face
    }

    /// `terrain.c`'s `slant_bits`.
    fn slant_bits(word: u32, voxel: [u32; 3]) -> u32 {
        INTERIOR | SLANT | (word >> 12 & 3) << 23 | ((voxel[0] & 1) | (voxel[1] & 1) << 1 | (voxel[2] & 1) << 2) << 29
    }

    /// The normal of the triangle from its corners.
    fn normal_across(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> [f32; 3] {
        let e1: [f32; 3] = std::array::from_fn(|k| p1[k] - p0[k]);
        let e2: [f32; 3] = std::array::from_fn(|k| p2[k] - p0[k]);
        [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]]
    }

    /// `terrain.c`'s facet crack coordinates (`TERRAIN_VS_FACET` + `TERRAIN_VS_MAIN`, `#ifdef CRACKS`).
    const FACET_CRACK_GLSL: [&str; 9] = [
        "vec3 chunk_off = vec3(header.xyz & 3) * float(\" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) \");",
        "if (is_cut) {",
        "normal[face >> 1] = is_slope ? 0.0 : (face & 1u) == 1u ? 1.0 : -1.0;",
        "uvec3 voxel = uvec3(clamp(floor(middle - normal * 0.25), vec3(0.0), vec3(15.0)));",
        "v_crack = crack_point(place, voxel) + chunk_off;",
        "float nlen = length(n);",
        "vec3 inward = nlen > 0.0 ? n / nlen * (1.0 / 512.0) : vec3(0.0);",
        "v_crack = clamp(place - inward, vec3(1.0 / 1024.0), vec3(float(\" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) \") - 1.0 / 1024.0)) + chunk_off;",
        "v_block |= (grid & 31u) << 11 | (grid >> 5) << 18;",
    ];

    /// Mirror of `draw_facet`'s `#ifdef CRACKS` coordinate calculation for vertex `id` (`0..3`) in chunk `chunk`.
    fn facet_crack(quad: Quad, chunk: [i32; 3], id: usize, grid: u32) -> ([f32; 3], u32) {
        let v = [0, 1, 2].map(|k| facet_vertex(quad, k));
        let (p0, p1, p2) = (v[0].place, v[1].place, v[2].place);
        let place = v[id.min(2)].place;
        let is_cut = quad.0[1] & (1 << 27) != 0;
        let face = quad.face();
        let n = normal_across(p0, p1, p2);
        let is_slope = v[0].block & SLANT != 0;
        let chunk_off = chunk.map(|c| ((c & 3) * 16) as f32);
        let v_crack = if is_cut {
            let mut normal = [0.0f32; 3];
            if !is_slope {
                normal[face >> 1] = if face & 1 == 1 { 1.0 } else { -1.0 };
            }
            let voxel: [f32; 3] =
                std::array::from_fn(|k| (((p0[k] + p1[k] + p2[k]) / 3.0 - normal[k] * 0.25).floor()).clamp(0.0, 15.0));
            std::array::from_fn(|k| place[k] + (voxel[k] + 0.5 - place[k]) / 1024.0 + chunk_off[k])
        } else {
            let nlen = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let inward = if nlen > 0.0 { n.map(|c| c / nlen / 512.0) } else { [0.0; 3] };
            std::array::from_fn(|k| (place[k] - inward[k]).clamp(1.0 / 1024.0, 16.0 - 1.0 / 1024.0) + chunk_off[k])
        };
        let v_block = v[id.min(2)].block | ((grid & 31) << 11) | ((grid >> 5) << 18);
        (v_crack, v_block)
    }

    /// What `draw_facet` in `terrain.c` hands on for one vertex `id` (`0..4`) of a `FACET` quad.
    pub(super) struct FacetVertex {
        /// Chunk-local position in voxels (exact multiples of 1/64).
        pub place: [f32; 3],
        /// Sky light, block light, and AO (`3`).
        pub light: [u32; 3],
        pub block: u32,
        pub face: u32,
    }

    /// Mirror of `draw_facet` in `client/src/terrain.c`.
    pub(super) fn facet_vertex(quad: Quad, id: usize) -> FacetVertex {
        assert!(quad.is_facet(), "expected a FACET quad");
        let [shape, look, light, extra] = quad.0;
        let face = look >> 28 & 7;
        let vi = id.min(2) as u32;
        let cell_at = [(extra >> 27 & 3) * 4, (extra >> 29 & 3) * 4, (light >> 30 & 3) * 4].map(|c| c as f32);
        let decode = |w: u32| -> [f32; 3] {
            [
                cell_at[0] + (w & 511) as f32 / 64.0,
                cell_at[1] + (w >> 9 & 511) as f32 / 64.0,
                cell_at[2] + (w >> 18 & 511) as f32 / 64.0,
            ]
        };
        let (p0, mut p1, mut p2) = (decode(shape), decode(look), decode(extra));
        let is_slope = look & 3 << 16 == 3 << 16;
        let word = look >> 9 & 127 | (extra >> 9 & 127) << 7;
        if is_slope {
            let turns = word >> 12;
            let (axis, way) = (if turns & 1 == 1 { 0 } else { 2 }, if turns < 2 { 1.0 } else { -1.0 });
            for p in [&mut p1, &mut p2] {
                p[1] = p0[1] + (p[axis] - p0[axis]) * way;
            }
        }
        let place = match vi {
            0 => p0,
            1 => p1,
            _ => p2,
        };
        let lit = light >> (8 * vi);
        let v_light = [lit >> 4 & 15, lit & 15, 3];
        let block = (shape >> 27) | ((light >> 24 & 63) << 5);
        let is_cut = look & (1 << 27) != 0;
        let mut v_block = if is_cut { block | FACET_SURFACE } else { block };
        let mut v_face = face;
        let n = normal_across(p0, p1, p2);
        if is_slope {
            v_face = reached_face(word, face);
            v_block = block | slant_bits(word, std::array::from_fn(|k| ((p0[k] + p1[k] + p2[k]) / 3.0) as u32));
        } else if !is_cut {
            let n2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
            let side = [
                if n[0] > 0.0 { FACES[0][1] } else { FACES[0][0] },
                if n[1] > 0.0 { FACES[0][3] } else { FACES[0][2] },
                if n[2] > 0.0 { FACES[1][1] } else { FACES[1][0] },
            ];
            let tone = if n2 > 0.0 {
                (n[0] * n[0] * side[0] + n[1] * n[1] * side[1] + n[2] * n[2] * side[2]) / n2
            } else {
                FACES[(face >> 2) as usize][(face & 3) as usize]
            };
            v_face = (tone.to_bits() & !FACE_BITS) | face;
            v_block |= INTERIOR | FACET_SURFACE;
        }
        FacetVertex { place, light: v_light, block: v_block, face: v_face }
    }

    /// `terrain.c`'s way to draw a piece of a joined face (`TERRAIN_VS_JOINED`), and where it is taken. The chunk's edge,
    /// a value of C's between two of its strings, is left out as `shader_text` has it.
    const JOINED_BLOCKS_GLSL: [&str; 2] = [
        "#ifndef LADDERS\nconst uint JOINED = 1u << 29u;\nconst uint COURSE = 1u << 25u;\nconst uint NUMBER = 31u;\n\
             const uint RISING_OFFSET = 15u;\n\
             void draw_joined(ivec4 header, uint shape, uint look, uint light, uint extra, uint face) {\n  \
             uint k = CORNERS[gl_VertexID];\n  \
             uint pair = (k < 2u ? look : extra) >> 10u * (k & 1u);\n  \
             uint plane = shape & NUMBER, a = pair & NUMBER, b = pair >> 5 & NUMBER;\n  \
             uvec3 along = uvec3(plane, a, b);\n  \
             uvec3 corner = face < 2u ? along : face < 4u ? along.zxy : along.yzx;\n  \
             v_block = shape >> 12 & 2047u;\n  v_face = face;\n  \
             if ((extra & SLANT_QUAD) != 0u) {\n    \
             uint word = (shape >> 5 & 127u) | (look >> 20 & 127u) << 7;\n    \
             uint turns = word >> REACHED_BITS;\n    \
             bool along_x = (turns & 1u) == 1u, rising = turns < 2u;\n    \
             uint uphill = rising ? b + RISING_OFFSET - plane : plane - b;\n    \
             corner = along_x ? uvec3(uphill, b, a) : uvec3(a, b, uphill);\n    \
             uvec4 heights = uvec4(look >> 5, look >> 15, extra >> 5, extra >> 15) & NUMBER;\n    \
             uint low = min(min(heights.x, heights.y), min(heights.z, heights.w));\n    \
             uint first = rising ? low + RISING_OFFSET - plane : plane - low - 1u;\n    \
             v_block |= slant_bits(word, along_x ? uvec3(first, low, 0u) : uvec3(0u, low, first)) | COURSE;\n    \
             uvec4 ends = uvec4(look, look >> 10, extra, extra >> 10) & NUMBER;\n    \
             uint from = min(min(ends.x, ends.y), min(ends.z, ends.w)), \
             to = max(max(ends.x, ends.y), max(ends.z, ends.w));\n    \
             ivec3 chunk = header.xyz - eye_chunk.xyz;\n    \
             uint start = uint(int(from) + (along_x ? chunk.z : chunk.x) * ) & 31u;\n    \
             v_face = reached_face(word, face) | start << 15 | to - from << 20;\n  }\n  \
             vec3 place = vec3(corner);\n  \
             v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n  \
             uint lit = light >> (8u * k);\n  \
             v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), 3.0);\n  \
             gl_Position = view_proj * vec4(v_seen, 1.0);\n}\n#endif\n",
        "    if ((extra & JOINED) != 0u) {\n      \
             draw_joined(header, shape, look, light, extra, face);\n      return;\n    }\n",
    ];

    /// Mirror of `draw_joined` in `client/src/terrain.c`, for the corner `k` of a joined quad in the eye's chunk.
    pub(super) fn joined_corner(quad: Quad, k: usize) -> FacetVertex {
        joined_corner_in([0; 3], quad, k)
    }

    /// The same in the chunk that lies `chunk` from the eye's, its place still by its own.
    fn joined_corner_in(chunk: [i32; 3], quad: Quad, k: usize) -> FacetVertex {
        let [shape, look, light, extra] = quad.0;
        assert!(quad.is_joined() && look & SLOPED != 0 && extra >> 31 == 0, "drawn as another form: {quad:?}");
        let face = look >> 28 & 7;
        let pair = if k < 2 { look } else { extra } >> (10 * (k & 1));
        let (plane, a, b) = (shape & 31, pair & 31, pair >> 5 & 31);
        let mut corner = match face >> 1 {
            0 => [plane, a, b],
            1 => [b, plane, a],
            _ => [a, b, plane],
        };
        let (mut v_block, mut v_face) = (shape >> 12 & 2047, face);
        if extra & 1 << 30 != 0 {
            let word = shape >> 5 & 127 | (look >> 20 & 127) << 7;
            let turns = word >> 12;
            let (along_x, rising) = (turns & 1 == 1, turns < 2);
            let uphill = if rising { b + 15 - plane } else { plane - b };
            corner = if along_x { [uphill, b, a] } else { [a, b, uphill] };
            let low = [look >> 5, look >> 15, extra >> 5, extra >> 15].map(|height| height & 31).into_iter().min();
            let low = low.expect("four corners");
            let first = if rising { low + 15 - plane } else { plane - low - 1 };
            v_block |= slant_bits(word, if along_x { [first, low, 0] } else { [0, low, first] }) | COURSE;
            let ends = [look, look >> 10, extra, extra >> 10].map(|end| end & 31);
            let from = ends.into_iter().min().expect("four corners");
            let to = ends.into_iter().max().expect("four corners");
            let start = (from as i32 + if along_x { chunk[2] } else { chunk[0] } * EDGE as i32).cast_unsigned() & 31;
            v_face = reached_face(word, face) | start << 15 | (to - from) << 20;
        }
        let lit = light >> (8 * k);
        FacetVertex {
            place: corner.map(|c| c as f32),
            light: [lit >> 4 & 15, lit & 15, 3],
            block: v_block,
            face: v_face,
        }
    }

    /// The joined quad's vertex `id` as it is drawn.
    pub(super) fn joined_vertex(quad: Quad, id: usize) -> FacetVertex {
        joined_corner(quad, [1, 2, 0, 3][id])
    }

    /// `terrain.c`'s vertex stage.
    pub(super) const VERTEX_GLSL: [&str; 20] = [
        "const uint CORNERS[4] = uint[4](1u, 2u, 0u, 3u);",
        "const uint SLOPED = 1u << 31u;",
        "const uint RISE_BITS = 127u;",
        "const uint WHOLE_RISES = 64u | 64u << 7u | 64u << 14u | 64u << 21u;",
        "const uint INTERIOR = 1u << 28u;",
        "const uint RUNGS_ALONG_Z_BIT = 1u << 3u;",
        "const uint JOINED_BITS = 3u << 4u;",
        "uint shape = quads[at];",
        "uint look = quads[at + 1u];",
        "uint light = quads[at + 2u];",
        "uint face = look >> 28 & 7u;",
        "uint axis = face >> 1;",
        "uint level = look & 3u;",
        "uint k = CORNERS[gl_VertexID];",
        "uvec3 corner = uvec3(shape & 15u, shape >> 4 & 15u, shape >> 8 & 15u);",
        "uvec3 along = uvec3(side * size, (k == 1u || k == 2u) ? size : 0u, k >= 2u ? size : 0u);",
        "corner += axis == 0u ? along : axis == 1u ? along.zxy : along.yzx;",
        "uint lit = light >> (8u * k);",
        "v_light = vec3(float(lit >> 4 & 15u), float(lit & 15u), float(shape >> (23u + 2u * k) & 3u));",
        "const uint FACE_BITS = 7u;",
    ];

    /// `terrain.c`'s wall-finish vertex constants, slid crack lookup, and fragment shading.
    const FINISH_VERTEX_GLSL: [&str; 10] = [
        "const uint SLID_BIT = 1u << 27u;",
        "const float SLIDE_STEP = float(\" GLSL_VALUE(MORK_MAX_SLIDE_MM) \") / (3000.0 * VOXEL_METRES);",
        "vec3 corner_slide(uint look, uint k, uint axis) {",
        "int code = int(look >> (3u + 6u * k));",
        "vec3 shift = vec3(0.0, float(bitfieldExtract(code, 0, 3)), float(bitfieldExtract(code, 3, 3))) * SLIDE_STEP;",
        "return axis == 0u ? shift : axis == 1u ? shift.zxy : shift.yzx;",
        "vec3 crack_slid(vec3 place, uint face) {",
        "place[face >> 1] += (face & 1u) == 1u ? -1.0 / 1024.0 : 1.0 / 1024.0;",
        "return clamp(place, vec3(1.0 / 1024.0), vec3(float(\" GLSL_VALUE(MORK_CHUNK_EDGE_VOXELS) \") - 1.0 / 1024.0));",
        "vec3 crack = slid ? crack_slid(place, face) : crack_point(place, voxel);",
    ];
    const FINISH_FRAGMENT_GLSL: [&str; 9] = [
        "uniform vec4 dirts[KINDS];",
        "vec3 finished(vec3 colour, uint block) {",
        "uint tone = block >> 6 & 7u, dirt = block >> 9 & 3u;",
        "if (tone == 0u) {",
        "vec4 soil = dirts[min(block & 63u, KINDS - 1u)];",
        "if (dirt != 0u) {",
        "colour = mix(colour, soil.rgb, 0.375 + 0.175 * float(dirt));",
        "return colour * (1.0 + soil.a * (float(tone) - 4.0) / 3.0);",
        "vec3 albedo = finished(colours[min(v_block & 63u, KINDS - 1u)].rgb, v_block);",
    ];

    const SLIDE_STEP: f32 = crate::world::block::MAX_SLIDE_MM as f32 / (3000.0 * (1.0 / VOXELS_PER_METRE as f32));

    /// Mirror of `terrain.c`'s `crack_slid`, in chunk-local voxels before adding `chunk_off`.
    fn crack_slid(mut place: [f32; 3], face: usize) -> [f32; 3] {
        place[face >> 1] += if face & 1 == 1 { -1.0 / 1024.0 } else { 1.0 / 1024.0 };
        place.map(|c| c.clamp(1.0 / 1024.0, EDGE as f32 - 1.0 / 1024.0))
    }

    /// Mirror of `terrain.c`'s `finished`.
    fn finished_colour(mut colour: [f32; 3], block: u32, dirts: &[[f32; 4]; MORK_BLOCK_KINDS]) -> [f32; 3] {
        let (tone, dirt) = (block >> 6 & 7, block >> 9 & 3);
        if tone == 0 {
            return colour;
        }
        let soil = dirts[(block & 63).min(MORK_BLOCK_KINDS as u32 - 1) as usize];
        if dirt != 0 {
            let mix = 0.375 + 0.175 * dirt as f32;
            colour = std::array::from_fn(|c| mix_of(colour[c], soil[c], mix));
        }
        let scale = 1.0 + soil[3] * (tone as f32 - 4.0) / 3.0;
        colour.map(|c| c * scale)
    }

    /// The vertex stage's lines that stand under a condition, each with it, as `shader_text`
    /// spells them: a line found on its own says nothing of when it runs.
    const VERTEX_BLOCKS_GLSL: [&str; 12] = [
        "  if ((face & 1u) == 0u && (k & 1u) == 1u) {\n    k = 4u - k;\n  }\n",
        "  uint interior = 0u;\n  float height = -1.0;\n  v_face = face;\n#ifndef LADDERS\n  \
             if ((look & SLOPED) != 0u) {\n    \
             level = 0u;\n    \
             if (axis == 1u) {\n      \
             uint turn = shape >> 31;\n      \
             uint own = ((gl_VertexID == 3 ? 3u : 1u) + turn) & 3u;\n      \
             uint triangle = RISE_BITS << 7u * turn | RISE_BITS << 7u * (turn + 2u) | RISE_BITS << 7u * own;\n      \
             uint rises = look & triangle;\n      \
             k = (k + turn) & 3u;\n      \
             if (rises == 0u) {\n        \
             if ((gl_VertexID == 0 || gl_VertexID == 3) && (shape >> 4 & 15u) == 0u) {\n          \
             k = turn;\n        }\n      \
             } else if (rises != (triangle & WHOLE_RISES)) {\n        \
             interior = INTERIOR | ((shape & 1u) | (shape >> 3 & 2u) | (shape >> 6 & 4u)) << 29;\n        \
             vec4 rise = vec4(uvec4(look, look >> 7, look >> 14, look >> 21) & RISE_BITS);\n        \
             bool near_z = own == 0u || own == 3u;\n        \
             vec3 n = vec3(near_z ? rise.x - rise.w : rise.y - rise.z, RISE_ONE, \
             own < 2u ? rise.x - rise.y : rise.w - rise.z);\n\
             #ifdef SHADE\n        \
             v_face = shade_packed(normalize(n)) << 3 | face;\n\
             #else\n        \
             float share = dot(n * n, vec3(n.x > 0.0 ? faces[0].y : faces[0].x, faces[0].w, \
             n.z > 0.0 ? faces[1].y : faces[1].x)) / dot(n, n);\n        \
             v_face = floatBitsToUint(share) & ~FACE_BITS | face;\n\
             #endif\n        \
             slant_slope(quads[at + 3u], shape, face, interior);\n      }\n    }\n    \
             height = float(shape >> 4 & 15u) + float(look >> 7u * k & RISE_BITS) / RISE_ONE;\n  }\n\
             #endif\n  uint size = 1u << level;\n",
        "  vec3 place = vec3(corner);\n  place.y = height < 0.0 ? place.y : height;\n#ifndef LADDERS\n  \
             bool slid = (look & (SLOPED | SLID_BIT)) == SLID_BIT;\n  if (slid) {\n    \
             place += corner_slide(look, k, axis);\n  }\n#endif\n  \
             v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;\n",
        "#endif\n  v_block |= interior;\n",
        "  uint side = face & 1u;\n#ifdef LADDERS\n  if (axis != 1u) {\n    side ^= 1u;\n  }\n#endif\n",
        "#ifdef LADDERS\n  if (axis != 1u) {\n    \
             v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;\n  }\n#endif\n",
        "  v_block = shape >> 12 & 2047u | level << 16;\n#ifdef LADDERS\n  \
             v_block |= (look & (RUNGS_ALONG_Z_BIT | JOINED_BITS)) << 21;\n  \
             v_block |= (shape >> ((look & RUNGS_ALONG_Z_BIT) != 0u ? 8u : 0u) & 1u) << 27u;\n#endif\n",
        "const uint REACHED_BITS = 12u;\nuint reached_face(uint word, uint face) {\n  \
             return (word & (1u << REACHED_BITS) - 1u) << 3 | face;\n}\n",
        "uint slant_bits(uint word, uvec3 voxel) {\n  \
             return INTERIOR | SLANT | (word >> REACHED_BITS & 3u) << 23 | \
             ((voxel.x & 1u) | (voxel.y & 1u) << 1 | (voxel.z & 1u) << 2) << 29;\n}\n",
        "void slant_slope(uint word, uint shape, uint face, inout uint interior) {\n  \
             if ((word & SLANT_QUAD) != 0u) {\n    \
             interior = slant_bits(word, uvec3(shape, shape >> 4, shape >> 8));\n    \
             v_face = reached_face(word, face);\n  }\n}\n",
        "  bool is_slope = (look & SLOPE_PIECE) == SLOPE_PIECE;\n  \
             uint word = (look >> 9u & 127u) | (extra >> 9u & 127u) << 7u;\n  if (is_slope) {\n    \
             uint turns = word >> REACHED_BITS;\n    \
             vec2 way = ((turns & 1u) == 1u ? vec2(1.0, 0.0) : vec2(0.0, 1.0)) * (turns < 2u ? 1.0 : -1.0);\n    \
             p1.y = p0.y + dot(p1.xz - p0.xz, way);\n    \
             p2.y = p0.y + dot(p2.xz - p0.xz, way);\n  }\n",
        "  if (is_slope) {\n    v_face = reached_face(word, face);\n    \
             v_block = block | slant_bits(word, uvec3(middle));\n  } else if (!is_cut) {\n",
    ];

    /// The text a C source's string literals spell, its comments and the C between them left
    /// out, so that the shaders' lines are found in the order they are compiled in.
    fn shader_text(source: &str) -> String {
        let mut text = String::new();
        let mut rest = source;
        while let Some(at) = rest.find(['"', '/']) {
            rest = &rest[at..];
            if let Some(comment) = rest.strip_prefix("/*") {
                rest = comment.split_once("*/").map_or("", |(_, after)| after);
            } else if let Some(comment) = rest.strip_prefix("//") {
                rest = comment.split_once('\n').map_or("", |(_, after)| after);
            } else if let Some(literal) = rest.strip_prefix('"') {
                let (body, after) = literal.split_once('"').unwrap_or((literal, ""));
                text.push_str(&body.replace("\\n", "\n"));
                rest = after;
            } else {
                rest = &rest[1..];
            }
        }
        text
    }

    /// What the vertex stage hands on for one vertex of a quad's strip.
    pub(super) struct Vertex {
        /// Chunk-local, in sixteenths of a voxel, which a panel's gap off its wall is one of.
        pub at: [u32; 3],
        /// How far a slope's corner stands above `at`, in `RISE_ONE`ths of a voxel.
        pub rise: u32,
        /// Per-axis slide steps (`-3..=3`) unpacked from `SLID_BIT`, `[0; 3]` when unslid.
        pub slide: [i8; 3],
        /// Sky light, block light and ambient occlusion.
        pub light: [u32; 3],
        pub block: u32,
        pub face: u32,
    }

    /// The vertex `id` of `quad`'s strip, drawn by the ladders' pipeline or the other.
    pub(super) fn vertex(quad: Quad, id: usize, ladders: bool) -> Vertex {
        let [shape, look, light, extra] = quad.0;
        let face = look >> 28 & 7;
        let axis = (face >> 1) as usize;
        let sloped = !ladders && look & 1 << 31 != 0;
        let level = if sloped { 0 } else { look & 3 };
        let size = 1 << level;
        let mut k = [1, 2, 0, 3][id];
        if face & 1 == 0 && k & 1 == 1 {
            k = 4 - k;
        }
        let mut interior = 0;
        let mut said = face;
        if sloped && axis == 1 {
            let turn = shape >> 31;
            let own = (if id == 3 { 3 } else { 1 } + turn) & 3;
            let triangle = 127 << (7 * turn) | 127 << (7 * (turn + 2)) | 127 << (7 * own);
            let rises = look & triangle;
            k = (k + turn) & 3;
            if rises == 0 {
                if (id == 0 || id == 3) && (shape >> 4) % 16 == 0 {
                    k = turn;
                }
            } else if rises != triangle & (64 | 64 << 7 | 64 << 14 | 64 << 21) {
                interior = INTERIOR | (shape & 1 | shape >> 3 & 2 | shape >> 6 & 4) << 29;
                let rise: [f32; 4] = std::array::from_fn(|k| (look >> (7 * k) & 127) as f32);
                let along_x = if own == 0 || own == 3 { rise[0] - rise[3] } else { rise[1] - rise[2] };
                let along_z = if own < 2 { rise[0] - rise[1] } else { rise[3] - rise[2] };
                let n = [along_x, RISE_ONE as f32, along_z];
                said = share_of(n).to_bits() & !FACE_BITS | face;
                if extra & 1 << 30 != 0 {
                    interior = slant_bits(extra, [shape, shape >> 4, shape >> 8]);
                    said = reached_face(extra, face);
                }
            }
        }
        let mut corner = [shape & 15, shape >> 4 & 15, shape >> 8 & 15];
        let mut far = face & 1;
        if ladders && axis != 1 {
            far ^= 1;
        }
        corner[axis] += far * size;
        corner[(axis + 1) % 3] += if k == 1 || k == 2 { size } else { 0 };
        corner[(axis + 2) % 3] += if k >= 2 { size } else { 0 };
        let mut rise = 0;
        if sloped {
            corner[1] = shape >> 4 & 15;
            rise = look >> (7 * k) & 127;
        }
        let mut at = corner.map(|c| c * 16);
        if ladders && axis != 1 {
            at[axis] = if face & 1 == 1 { at[axis] + 1 } else { at[axis] - 1 };
        }
        let is_slid = !ladders && (look & (SLOPED | SLID_BIT)) == SLID_BIT;
        let mut slide = [0i8; 3];
        if is_slid {
            let code = look >> (3 + 6 * k);
            slide[(axis + 1) % 3] = (((code & 7) as i8) << 5) >> 5;
            slide[(axis + 2) % 3] = ((((code >> 3) & 7) as i8) << 5) >> 5;
        }
        let lit = light >> (8 * k);
        let mut block = shape >> 12 & 2047 | level << 16;
        if ladders {
            let along_z = 1 << 3;
            block |= (look & (along_z | 3 << 4)) << 21;
            block |= (shape >> if look & along_z != 0 { 8 } else { 0 } & 1) << 27;
        }
        block |= interior;
        Vertex { at, rise, slide, light: [lit >> 4 & 15, lit & 15, shape >> (23 + 2 * k) & 3], block, face: said }
    }

    /// `terrain.c`'s bits of `v_face` that hold the facing.
    pub(super) const FACE_BITS: u32 = 7;

    /// Content's shade by facing, as `terrain.c`'s `faces` holds it (`-x, +x, -y, +y`, then `-z,
    /// +z`), every side unlike the others.
    const FACES: [[f32; 4]; 2] = [[0.55, 0.65, 0.4, 1.0], [0.75, 0.85, 0.0, 0.0]];

    /// The shade of a surface whose normal, pointing up, is `n`: each axis's side by the square
    /// of the normal's share along it.
    fn share_of(n: [f32; 3]) -> f32 {
        let side = [
            if n[0] > 0.0 { FACES[0][1] } else { FACES[0][0] },
            FACES[0][3],
            if n[2] > 0.0 { FACES[1][1] } else { FACES[1][0] },
        ];
        let squares = n.map(|c| c * c);
        squares.iter().zip(side).map(|(square, side)| square * side).sum::<f32>() / squares.iter().sum::<f32>()
    }

    /// The fragment stage's `coarse_of`.
    pub(super) fn coarse_of(block: u32) -> u32 {
        block >> 16 & 3
    }

    /// Ground of stone and glass in steps under open air, with blocks and lamps scattered over it,
    /// so that its faces are seen every way, lit and shaded unequally.
    fn rough_ground() -> LightVolume {
        let (stone, glass, lamp) = (test_block("stone"), test_block("glass"), test_block("lamp"));
        laid(|at| {
            let [x, y, z] = at.map(|c| c as u32);
            let h = (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b) ^ z.wrapping_mul(0xc2b2_ae35))
                .wrapping_mul(0x2545_f491)
                >> 24;
            let ground = EDGE as u32 + 3 + (x / 3 + z / 5) % 9;
            match (y < ground, h) {
                (true, 0..=15) | (false, 0..=5) => glass,
                (true, 16..=19) | (false, 6) => lamp,
                (true, 40..) | (false, 7..=20) => stone,
                _ => AIR,
            }
        })
    }

    /// Ladders of one facing side by side and alone, on either parity, their panels on the chunk's
    /// side.
    fn ladders_in_a_row((facing, axis, toward_wall): (usize, usize, bool)) -> LightVolume {
        let layer = if toward_wall { EDGE - 1 } else { 0 };
        laid(|at| {
            let local = at.map(|c| c.wrapping_sub(crate::world::light::CENTRE));
            if local[axis] == layer && local[1] == 4 && [2, 3, 4, 7, 10].contains(&local[across(axis)]) {
                test_ladder(facing)
            } else {
                AIR
            }
        })
    }

    /// The layout of a quad's words may move, what the shader makes of an ordinary quad may not: the
    /// digest of every vertex of a fine, a coarse and the ladders' meshes.
    #[test]
    fn an_ordinary_quad_decodes_to_what_it_did() {
        // Blocks by their place here, so that the test pack's ids are no part of the digest.
        let known: Vec<u32> = ["stone", "glass", "lamp"]
            .map(test_block)
            .into_iter()
            .chain((0..4).map(test_ladder))
            .map(u32::from)
            .collect();
        let ground = rough_ground();
        let meshes = (0..=COARSE_LEVELS).map(|level| meshed(&ground, level)).chain(
            FACINGS
                .into_iter()
                .flat_map(|facing| [meshed(&run_against_a_wall(facing), 0), meshed(&ladders_in_a_row(facing), 0)]),
        );
        // FNV-1a over every value.
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        for quads in meshes {
            for quad in quads {
                let ladders = quad.is_ladder();
                for id in 0..4 {
                    let v = vertex(quad, id, ladders);
                    let block = known.iter().position(|&b| b == v.block & 63).expect("a block laid");
                    let bits = if ladders { v.block >> 24 & 15 } else { 0 };
                    let values = [v.face, block as u32, coarse_of(v.block), bits];
                    for value in v.at.into_iter().chain(v.light).chain(values) {
                        digest = (digest ^ u64::from(value)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
        assert_eq!(digest, 0x23ee_d27d_c20f_ae44, "a quad is drawn otherwise than it was");
    }

    /// A slope's rises set the bits that say a level or a ladder elsewhere, and are neither.
    #[test]
    fn every_rise_stays_a_slope() {
        // The voxel (3, 2, 1), its face +y.
        let (voxel, facing) = (0x123, 3 << FACE_SHIFT);
        let face = Quad([voxel, facing, 0, 0]);
        let ladder = Quad([voxel, facing | LADDER_BIT, 0, 0]);
        let bits = (0..28).map(|bit| 1u32 << bit).chain([(1 << 28) - 1]);
        let bits = bits.map(|rises| Quad([voxel, SLOPED | facing | rises, 0, 0]));
        // And every mix of a few real rises, along either diagonal.
        let real = (0..5usize.pow(4)).flat_map(|n| {
            let rises = std::array::from_fn(|k| [0, 4, 40, 63, 64][n / 5usize.pow(k as u32) % 5]);
            [Diagonal::Main, Diagonal::Anti]
                .map(|diagonal| Quad::top([3, 2, 1], 0, Slope { rises, diagonal }, [face.corner(0); 4]))
        });
        for slope in bits.chain(real) {
            let rises: [u32; 4] = std::array::from_fn(|k| slope.0[1] >> (7 * k) & 127);
            let field = Field::Slope { rises: rises.map(|rise| rise as u8) };
            let said = (slope.field(), slope.is_ladder(), slope.rungs_along(), slope.level());
            assert_eq!(said, (field, false, None, 0), "{slope:?}");
            assert_eq!((slope.origin(), slope.face(), slope.size()), ([3, 2, 1], 3, (1, 1)), "{slope:?}");
            let quads = [face, slope, ladder];
            assert!(paged(&quads).eq([&quads[..2], &quads[2..]]), "{slope:?}");
            let header = page_header(ChunkPos::new(0, 0, 0), PageKind::Faces, &[slope])[3].cast_unsigned();
            assert_eq!(header & PAGE_LADDERS, 0, "{slope:?}");
            let turn = (slope.0[0] >> 31) as usize;
            // Only the other pipeline draws it: a slope is in no ladders' page.
            for id in 0..4 {
                let (drawn, flat) = (vertex(slope, id, false), vertex(face, (id + turn) % 4, false));
                let corner = [1, 2, 0, 3][id];
                if turn == 0 {
                    assert_eq!([drawn.at[0], drawn.at[2]], [flat.at[0], flat.at[2]], "{slope:?}");
                }
                assert_eq!((drawn.at[1], drawn.face & FACE_BITS), (2 * 16, 3), "{slope:?}");
                assert_eq!(drawn.rise, rises[(corner + turn) % 4], "{slope:?} vertex {id}");
                // No level, and none of a ladder's rungs or joins.
                assert_eq!((coarse_of(drawn.block), drawn.block >> 24 & 7), (0, 0), "{slope:?}");
            }
            // An interior says the parity of its voxel, (3, 2, 1).
            for triangle in [[0, 1, 2], [1, 2, 3]].map(|ids| ids.map(|id| vertex(slope, id, false))) {
                let flat_at = |rise| triangle.iter().all(|vertex| vertex.rise == rise);
                let inside = if flat_at(0) || flat_at(64) { 0 } else { INTERIOR | 0b101 << 29 };
                assert_eq!(triangle[2].block & (0xf << 28), inside, "{slope:?}");
            }
        }
    }

    /// Where the point `p`, in voxels, of `quad` is drawn: a panel off its wall.
    fn drawn_at(quad: Quad, mut p: [f32; 3]) -> [f32; 3] {
        let axis = quad.face() / 2;
        if quad.rungs_along().is_some() && axis != 1 {
            p[axis] += if quad.face() % 2 == 1 { PANEL_GAP } else { -PANEL_GAP };
        }
        p
    }

    /// Whether the point `p`, in voxels, drawn of `quad` is cut away.
    fn cut(quad: Quad, p: [f32; 3]) -> bool {
        if !quad.is_ladder() {
            return false;
        }
        // `v_block`'s bits of a ladder, from 24: rungs along z, joined low, joined high, odd across.
        let block = vertex(quad, 0, true).block;
        let across = if block & 1 << 24 != 0 { 2 } else { 0 };
        let climb = 3 - quad.face() / 2 - across;
        let parity = (block >> 27 & 1) as f32;
        let off_middle = (p[across] - parity + 0.5).rem_euclid(2.0) - 1.0;
        let joined = block & if off_middle < 0.0 { 1 << 25 } else { 1 << 26 } != 0;
        let from_middle = off_middle.abs();
        let rail = !joined && from_middle > 0.32 && from_middle < 0.44;
        let rung = (joined || from_middle < 0.44) && ((p[climb] * 2.0).rem_euclid(1.0) - 0.5).abs() < 0.1;
        !rail && !rung
    }

    /// The ladders' faces of `run_against_a_wall` for each facing, with the facing.
    fn ladder_faces() -> impl Iterator<Item = ((usize, usize, bool), Quad)> {
        FACINGS.into_iter().flat_map(|facing| {
            let quads = meshed(&run_against_a_wall(facing), 0);
            quads.into_iter().filter(|quad| quad.rungs_along().is_some()).map(move |quad| (facing, quad))
        })
    }

    /// A vertex's place, in voxels of its chunk.
    fn place(vertex: &Vertex) -> [f32; 3] {
        let mut at = std::array::from_fn(|a| vertex.at[a] as f32 / 16.0 + f32::from(vertex.slide[a]) * SLIDE_STEP);
        at[1] += vertex.rise as f32 / RISE_ONE as f32;
        at
    }

    /// The two triangles of `quad`'s strip, each ending on the vertex that gives it its flat
    /// values.
    fn triangles(quad: Quad) -> [[Vertex; 3]; 2] {
        [[0, 1, 2], [1, 2, 3]].map(|ids| ids.map(|id| vertex(quad, id, false)))
    }

    /// Twice the area of a triangle seen from above, its sign the way its corners go round.
    fn area(triangle: &[Vertex; 3]) -> f32 {
        let [a, b, c] = [0, 1, 2].map(|i| place(&triangle[i]));
        (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])
    }

    /// How a triangle's three corners stand: all at 0 or all at a whole voxel, where it lies on the
    /// voxel lattice, else neither.
    fn lattice(triangle: &[Vertex; 3]) -> Option<u32> {
        [0, RISE_ONE as u32].into_iter().find(|&rise| triangle.iter().all(|vertex| vertex.rise == rise))
    }

    #[test]
    fn a_sloped_top_is_drawn_at_the_model_s_corners() {
        let corners = [Corner { light: 0, ao: 3 }; 4];
        let singles = [[64, 0, 0, 0], [0, 64, 0, 0], [0, 0, 64, 0], [0, 0, 0, 64]];
        let others = [[5, 21, 40, 64], [1, 2, 3, 4], [64, 64, 64, 0]];
        for rises in singles.into_iter().chain(others) {
            for diagonal in [Diagonal::Main, Diagonal::Anti] {
                let slope = Slope { rises, diagonal };
                let seen = format!("{slope:?}");
                // Above the floor, then on it.
                let [quad, floor] = [7, 0].map(|y| Quad::top([3, y, 9], 5, slope, corners));
                let of = |vertex: &Vertex| {
                    let [x, y, z] = place(vertex);
                    assert_eq!(y - vertex.rise as f32 / RISE_ONE as f32, 7.0, "{seen}: over its voxel's floor");
                    [x as usize - 3, z as usize - 9]
                };
                let mut met = Vec::new();
                for id in 0..4 {
                    let drawn = vertex(quad, id, false);
                    let [u, v] = of(&drawn);
                    assert_eq!(drawn.rise, u32::from(rises[2 * u + v]), "{seen}: corner ({u}, {v})");
                    met.push([u, v]);
                }
                met.sort_unstable();
                assert_eq!(met, [[0, 0], [0, 1], [1, 0], [1, 1]], "{seen}");
                // The edge the strip's triangles share is the model's diagonal.
                let mut shared = [1, 2].map(|id| of(&vertex(quad, id, false)));
                shared.sort_unstable();
                let joined = match diagonal {
                    Diagonal::Main => [[0, 0], [1, 1]],
                    Diagonal::Anti => [[0, 1], [1, 0]],
                };
                assert_eq!(shared, joined, "{seen}");
                let flat = triangles(Quad::new(Grid::FINE, [3, 7, 9], 3, 5, corners));
                for ((drawn, flat), on_floor) in triangles(quad).iter().zip(&flat).zip(&triangles(floor)) {
                    assert_eq!(area(drawn), area(flat), "{seen}: seen from above as the flat top is");
                    // Only a chunk's floor has a flat top left under it to show in its place.
                    if lattice(drawn) == Some(0) {
                        assert_eq!(area(on_floor), 0.0, "{seen}: collapsed on the floor");
                    } else {
                        assert_eq!(area(on_floor), area(flat), "{seen}: drawn on the floor");
                    }
                }
            }
        }
    }

    /// Points of a triangle, by the weights of its corners: inside, and near each corner and edge,
    /// by .998 and, within the light check's margin, by .9995.
    fn weights() -> Vec<[f32; 3]> {
        let mut weights = vec![[1.0 / 3.0; 3], [0.6, 0.3, 0.1]];
        for turn in 0..3 {
            for near in
                [[0.998, 0.001, 0.001], [0.999, 0.0005, 0.0005], [0.499, 0.499, 0.002], [0.499_75, 0.499_75, 0.0005]]
            {
                weights.push(std::array::from_fn(|k| near[(k + turn) % 3]));
            }
        }
        weights
    }

    fn within(triangle: &[Vertex; 3], weights: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|k| (0..3).map(|i| weights[i] * place(&triangle[i])[k]).sum())
    }

    /// Rises and a diagonal for the `n`th of a run of slopes: both halves flat at 0 and at a whole
    /// voxel among them, and everything between.
    fn some_slope(n: usize) -> Slope {
        const RISES: [u8; 5] = [0, 0, 40, 64, 64];
        let h = (n as u32).wrapping_mul(0x9e37_79b1) >> 8;
        let mut rises: [u8; 4] = std::array::from_fn(|k| RISES[(h / 5u32.pow(k as u32) % 5) as usize]);
        if rises == [0; 4] {
            rises[n % 4] = 64;
        }
        let diagonal = if h >> 12 & 1 == 0 { Diagonal::Main } else { Diagonal::Anti };
        Slope { rises, diagonal }
    }

    /// The voxel whose light the pixels of a sloped top's triangle are drawn no darker than: the one
    /// its points lie in, which for a triangle a whole voxel up is the one above the slope's. The
    /// flat bit that says which way it is lit is asked for on the way.
    fn shown(triangle: &[Vertex; 3], voxel: [usize; 3]) -> [usize; 3] {
        let interior = triangle[2].block & INTERIOR != 0;
        assert_eq!(interior, lattice(triangle).is_none(), "{:?}", triangle.each_ref().map(place));
        let up = usize::from(lattice(triangle) == Some(RISE_ONE as u32));
        [voxel[0], voxel[1] + up, voxel[2]]
    }

    #[test]
    fn an_interior_is_shaded_by_its_triangle_s_own_normal() {
        let corners = [Corner { light: 0, ao: 3 }; 4];
        let others = [[5, 21, 40, 64], [64, 40, 21, 5], [1, 2, 3, 4], [64, 0, 63, 0]];
        let diagonals = |rises| [Diagonal::Main, Diagonal::Anti].map(|diagonal| Slope { rises, diagonal });
        let mut interiors = 0;
        for slope in (0..256).map(some_slope).chain(others.into_iter().flat_map(diagonals)) {
            for triangle in triangles(Quad::top([3, 7, 9], 5, slope, corners)) {
                if lattice(&triangle).is_some() {
                    assert_eq!(triangle[2].face, 3, "{slope:?}: a face keeps its own shade");
                    continue;
                }
                interiors += 1;
                let [a, b, c] = triangle.each_ref().map(place);
                let [u, v] = [b, c].map(|to| std::array::from_fn::<f32, 3, _>(|k| to[k] - a[k]));
                let cross: [f32; 3] =
                    std::array::from_fn(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
                let up = cross.map(|c| c * cross[1].signum());
                let share = f32::from_bits(triangle[2].face & !FACE_BITS);
                assert_eq!(triangle[2].face & FACE_BITS, 3, "{slope:?}");
                // Each axis's factor is the one of the facing on the normal's side of it, found as
                // the fragment stage finds a face's: not by `share_of`, which the vertex copy uses.
                let factor = |facing: usize| FACES[facing >> 2][facing & 3];
                let squares = up.map(|c| c * c);
                let weighted: f32 = (0..3).map(|k| squares[k] * factor(2 * k + usize::from(up[k] > 0.0))).sum();
                let expected = weighted / squares.iter().sum::<f32>();
                assert!((share - expected).abs() < 1e-5, "{slope:?}: {share} for {expected}");
            }
        }
        assert!(interiors > 100, "{interiors}");
    }

    #[test]
    fn a_slope_is_no_darker_than_the_sim_where_it_lies() {
        // Baked light: every corner is at least as bright as the voxel, so every blend is.
        let volume = rough_ground();
        let index = |[x, y, z]: [usize; 3]| volume_index(MESHED + x, MESHED + y, MESHED + z);
        let [mut interiors, mut raised, mut flat, mut under_shut, mut under_darker] = [0; 5];
        for n in 0..VOLUME {
            let (x, y, z) = local_xyz(n);
            let own = index([x, y, z]);
            if volume.opaque(own) || !volume.opaque(own.wrapping_add_signed(-STEP[1])) {
                continue;
            }
            let slope = some_slope(n);
            let quad = Quad::top([x, y, z], 1, slope, slope_corners(&volume, own, slope.rises));
            let above = own.wrapping_add_signed(STEP[1]);
            for triangle in triangles(quad) {
                let target = index(shown(&triangle, [x, y, z]));
                if volume.opaque(target) {
                    continue;
                }
                match lattice(&triangle) {
                    None => interiors += 1,
                    Some(0) => flat += 1,
                    Some(_) => raised += 1,
                }
                under_shut += u32::from(volume.opaque(above));
                under_darker += u32::from(
                    SKIES.iter().any(|&sky| simmed(volume.light(above), sky) < simmed(volume.light(own), sky)),
                );
                for vertex in triangle {
                    let light = (vertex.light[0] << 4 | vertex.light[1]) as u8;
                    for sky in SKIES {
                        let (drawn, sim) = (pictured(light, sky), simmed(volume.light(target), sky));
                        assert!(drawn >= sim, "{slope:?} at {:?}: {drawn} under {sim}", [x, y, z]);
                    }
                }
            }
        }
        let met = [interiors, raised, flat, under_shut, under_darker];
        assert!(met.iter().all(|&met| met > 20), "every kind of slope was met: {met:?}");

        // Carried light: a grid of unlike levels, shut voxels among them.
        let corner = VoxelPos::new(-6, -6, -6);
        let at = [corner.x, corner.y, corner.z];
        let [mut under_shut, mut under_darker] = [0; 2];
        for salt in [3, 31] {
            let bytes = rough_grid(corner, salt, WHOLE);
            let (reach, words) = (reach_of(&bytes, at), words(&bytes));
            let cell = |v: [usize; 3]| voxel_level(&words, at, v.map(|c| c as i32));
            for n in (0..VOLUME).step_by(7) {
                let (x, y, z) = local_xyz(n);
                let slope = some_slope(n);
                let quad = Quad::top([x, y, z], 1, slope, [Corner { light: 0, ao: 3 }; 4]);
                under_shut += u32::from(cell([x, y + 1, z]) == 0.0);
                under_darker += u32::from(cell([x, y + 1, z]) < cell([x, y, z]));
                for triangle in triangles(quad) {
                    let sim = cell(shown(&triangle, [x, y, z]));
                    for weight in weights() {
                        let p = within(&triangle, weight);
                        let drawn = pictured_carried(&words, &reach, at, 3, 0, triangle[2].block, p);
                        // Past the rounding of a blend of equal levels.
                        assert!(drawn >= sim - 1e-4, "{slope:?} at {p:?}: {drawn} under {sim}");
                    }
                }
            }
        }
        assert!(under_shut > 20 && under_darker > 100, "{under_shut} {under_darker}");

        beams_light_a_slope_no_darker_than_the_sim();
    }

    /// The beams' part of the test above: the sim asked at the very point an interior's pixel shows.
    fn beams_light_a_slope_no_darker_than_the_sim() {
        let centre = VoxelPos::new(8, 8, 8);
        let origin = beam_box_origin(centre);
        let orig = [origin.x, origin.y, origin.z];
        let eye = [8.5, 8.5, 8.5];
        let from = MorkPosition { chunk: [0; 3], offset: eye.map(|at| at / VOXELS_PER_METRE as f32) };
        let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
        let drawn_by = |words: &[u32], beam: &Beam, block: u32, p: [f32; 3]| {
            let normal = if block & INTERIOR != 0 { [0.0; 3] } else { [0.0, 1.0, 0.0] };
            shader_beam_light(words, orig, beam, false, p, normal)
        };

        let world = built(centre);
        let shut = |v: [usize; 3]| world_opaque(VoxelPos::new(v[0] as i32, v[1] as i32, v[2] as i32));
        let [mut lit, mut shadowed, mut under_shut] = [0; 3];
        for quarters in 0..4 {
            let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarters * quarter, 0);
            for n in (0..VOLUME).step_by(5) {
                let (x, y, z) = local_xyz(n);
                if shut([x, y, z]) {
                    continue;
                }
                let slope = some_slope(n);
                let quad = Quad::top([x, y, z], 1, slope, [Corner { light: 0, ao: 3 }; 4]);
                under_shut += u32::from(shut([x, y + 1, z]));
                for triangle in triangles(quad) {
                    if shut(shown(&triangle, [x, y, z])) {
                        continue;
                    }
                    for weight in weights() {
                        let p = within(&triangle, weight);
                        // On the lattice it is a face, whose light the sim has out of it.
                        let out = if lattice(&triangle).is_some() { 1.0 / 256.0 } else { 0.0 };
                        let sim = f32::from(beam.light_at([p[0], p[1] + out, p[2]], world_opaque));
                        let drawn = drawn_by(&world, &beam, triangle[2].block, p);
                        assert!(drawn >= sim, "{slope:?} at {p:?}: {drawn} under {sim}");
                        lit += u32::from(sim > 0.0);
                        shadowed += u32::from(sim == 0.0 && beam.reach(p).is_some_and(|level| level >= 1.0));
                    }
                }
            }
        }
        assert!(lit > 1000 && shadowed > 1000 && under_shut > 10, "{lit} {shadowed} {under_shut}");

        // A walk that passes a thousandth under an opaque corner: a 256th up, it is blocked.
        let wall = VoxelPos::new(9, 9, 8);
        let words = built_of(centre, |v| v == wall);
        let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarter, 0);
        let along = (8.999 - eye[1]) / (10.0 - eye[0]);
        let p = [12.5, eye[1] + 4.0 * along, 8.5];
        let block = triangles(Quad::top([12, 9, 8], 1, some_slope(1), [Corner { light: 0, ao: 3 }; 4]))
            .map(|triangle| triangle[2].block)
            .into_iter()
            .find(|block| block & INTERIOR != 0)
            .expect("a slope with a triangle inside its voxel");
        let sim = f32::from(beam.light_at(p, |v| v == wall));
        assert!(sim > 0.0, "the walk passes under the corner");
        assert!(drawn_by(&words, &beam, block, p) >= sim);

        // A walk that passes just over an opaque voxel to a point a ten-thousandth from its
        // voxel's side: ending further in, it is blocked.
        let wall = VoxelPos::new(10, 8, 8);
        let words = built_of(centre, |v| v == wall);
        let eye = [8.5, 8.625_032, 8.5];
        let from = MorkPosition { chunk: [0; 3], offset: eye.map(|at| at / VOXELS_PER_METRE as f32) };
        let beam = Beam::new(WIDEST, MAX_LIGHT, &from, quarter, 0);
        let p = [12.0001, 9.5, 8.5];
        let along_z = Slope { rises: [0, 64, 0, 64], diagonal: Diagonal::Main };
        let block = triangles(Quad::top([12, 9, 8], 1, along_z, [Corner { light: 0, ao: 3 }; 4]))[0][2].block;
        assert!(block & INTERIOR != 0);
        let sim = f32::from(beam.light_at(p, |v| v == wall));
        assert!(sim > 0.0, "the walk passes over the voxel");
        assert!(drawn_by(&words, &beam, block, p) >= sim);
    }

    #[test]
    fn a_corner_lifted_a_whole_voxel_is_shaded_by_the_layer_above() {
        // A floor, and on it a block, or a wall two high, toward +x of the slope's voxel; then the
        // block again with a ceiling over the slope's voxel.
        let (floor, x, z) = (MESHED + 5, MESHED + 8, MESHED + 8);
        let stone = test_block("stone");
        let occluded = |raised: usize, ceiling: bool| {
            let volume = laid(|at| {
                let block = at[0] == x + 1 && at[2] == z && (floor..floor + raised).contains(&at[1]);
                let shut = block || at[1] < floor || ceiling && at == [x, floor + 1, z];
                if shut { stone } else { AIR }
            });
            // The two corners toward the block stand a whole voxel up.
            slope_corners(&volume, volume_index(x, floor, z), [0, 0, 64, 64]).map(|corner| corner.ao)
        };
        assert_eq!(occluded(1, false), [3; 4], "floor beside: nothing stands over the raised corners");
        // Quad corners 2 and 3 are the ones toward +x.
        assert_eq!(occluded(2, false), [3, 3, 2, 2], "a wall stands over them");
        assert_eq!(occluded(1, true), [3, 3, 2, 2], "shut above its own cell, as the flat corner is");
    }

    #[test]
    fn a_ladder_s_face_is_drawn_in_its_voxel_and_a_carried_light_lights_it_as_its_wall_s_face() {
        const ACROSS: [f32; 5] = [0.0, 0.05, 0.5, 0.95, 1.0];
        let corner = VoxelPos::new(-6, -6, -6);
        let at = [corner.x, corner.y, corner.z];
        let bytes = rough_grid(corner, 31, WHOLE);
        let (reach, words) = (reach_of(&bytes, at), words(&bytes));
        for ((facing, ..), quad) in ladder_faces() {
            let (axis, ua, va) = AXES[quad.face() / 2];
            let origin = quad.origin().map(|c| c as i32);
            // The ladder's voxel, under a top and on a panel's side of the wall; and the voxel in
            // front of the face, whose light a face is drawn no darker than.
            let mut own = origin;
            own[axis] -= i32::from(quad.face() % 2 == 0 || axis == 1);
            let mut front = origin;
            front[axis] -= i32::from(quad.face() % 2 == 0);
            for (fu, fv) in ACROSS.into_iter().flat_map(|fu| ACROSS.into_iter().map(move |fv| (fu, fv))) {
                let mut p = origin.map(|c| c as f32);
                p[ua] += fu;
                p[va] += fv;
                let drawn = drawn_at(quad, p);
                let seen = format!("facing {facing} {quad:?} at {p:?}");
                if axis == 1 {
                    assert_eq!(drawn, p, "{seen}: a top lies where it is meshed");
                } else {
                    assert!(
                        (drawn[axis] - p[axis]).abs() > f32::EPSILON && drawn[axis].floor() as i32 == own[axis],
                        "{seen}: {drawn:?}"
                    );
                }
                let (lit, wall_s) = (
                    pictured_carried(&words, &reach, at, quad.face() as u32, 0, 0, drawn),
                    pictured_carried(&words, &reach, at, quad.face() as u32, 0, 0, p),
                );
                assert_eq!(lit, wall_s, "{seen}: lit as the face it stands for");
                assert!(lit >= voxel_level(&words, at, front), "{seen}: no darker than in front");
            }
        }
    }

    #[test]
    fn a_ladder_s_rails_run_up_its_climb_and_its_rungs_cross_them() {
        const SAMPLES: usize = 100;
        let mut tops = 0;
        for ((facing, axis, _), quad) in ladder_faces() {
            let normal = quad.face() / 2;
            let across = across(axis);
            // A panel is climbed up, a top over toward the wall.
            let climb = if normal == 1 { axis } else { 1 };
            tops += usize::from(normal == 1);
            let (_, ua, va) = AXES[normal];
            assert_eq!([across, climb].map(|k| k == ua || k == va), [true; 2], "facing {facing} {quad:?}");
            let drawn = |a: f32, c: f32| {
                let mut p = quad.origin().map(|c| c as f32);
                p[across] += a;
                p[climb] += c;
                !cut(quad, drawn_at(quad, p))
            };
            let at = |i: usize| i as f32 / SAMPLES as f32;
            // How many bands are drawn along a line round the voxel.
            let bands = |on: &dyn Fn(f32) -> bool| {
                (0..SAMPLES).filter(|&i| on(at(i)) && !on(at(i + SAMPLES - 1) - 1.0)).count()
            };
            let seen = format!("facing {facing} {quad:?}");
            assert!((0..SAMPLES).all(|i| drawn(0.12, at(i)) && drawn(0.88, at(i))), "{seen}: rails all the way up");
            assert!(
                (0..SAMPLES).all(|i| !drawn(0.02, at(i)) && !drawn(0.98, at(i))),
                "{seen}: a gap at a lone ladder's sides"
            );
            assert_eq!(bands(&|c| drawn(0.5, c)), 2, "{seen}: two rungs a voxel");
            assert_eq!(bands(&|a| drawn(a, 0.0)), 2, "{seen}: two rails between rungs");
        }
        assert_eq!(tops, FACINGS.len(), "each facing's run has its top");
    }

    /// A ladder voxel for `ladders_side_by_side_are_drawn_as_one`: its place across the ladder and its
    /// row, from the chunk's origin (`usize::MAX` is the chunk before), its facing, and whether a
    /// ladder is to be joined to it on its lower side and its higher.
    type Placed = (usize, usize, usize, [bool; 2]);

    #[test]
    fn ladders_side_by_side_are_drawn_as_one() {
        for (facing, axis, toward_wall) in FACINGS {
            let (opposite, turned) = ((facing + 2) % 4, (facing + 1) % 4);
            // Columns of unlike heights: three wide at row 4, two at row 5, one at row 6, with a ladder
            // of another facing at either end, which joins nothing. Then a pair across each of the
            // chunk's sides.
            let placed: [Placed; 12] = [
                (3, 4, facing, [false, true]),
                (4, 4, facing, [true, true]),
                (5, 4, facing, [true, false]),
                (6, 4, opposite, [false, false]),
                (3, 5, facing, [false, true]),
                (4, 5, facing, [true, false]),
                (2, 5, turned, [false, false]),
                (3, 6, facing, [false, false]),
                (0, 8, facing, [true, false]),
                (usize::MAX, 8, facing, [false, true]),
                (EDGE - 1, 10, facing, [false, true]),
                (EDGE, 10, facing, [true, false]),
            ];
            let across = across(axis);
            let layer = if toward_wall { WALL - 1 } else { WALL + 1 };
            let volume = laid(|at| {
                let local = at.map(|c| c.wrapping_sub(crate::world::light::CENTRE));
                let here = placed.iter().find(|p| local[axis] == layer && (local[across], local[1]) == (p.0, p.1));
                here.map_or(AIR, |p| test_ladder(p.2))
            });
            let quads = meshed(&volume, 0);
            let mut seen_at = Vec::new();
            for quad in quads.iter().filter(|quad| quad.is_ladder()) {
                if quad.block() != test_ladder(facing) {
                    assert_eq!(quad.0[1] & (JOINED_LOW_BIT | JOINED_HIGH_BIT), 0, "facing {facing}: {quad:?}");
                    continue;
                }
                let row = quad.origin()[1] - usize::from(quad.face() == 3);
                let &(column, _, _, joined) = placed
                    .iter()
                    .find(|p| (p.0, p.1) == (quad.origin()[across], row))
                    .expect("a face of a ladder placed");
                seen_at.push((column, row, quad.face() == 3));
                let climb = if quad.face() == 3 { axis } else { 1 };
                let drawn = |a: f32, c: f32| {
                    let mut p = quad.origin().map(|c| c as f32);
                    p[across] += a;
                    p[climb] += c;
                    !cut(*quad, drawn_at(*quad, p))
                };
                let seen = format!("facing {facing}, the ladder at {column} {row}: {quad:?}");
                // Between rungs, and on a rung.
                let (between, rung) = (0.0, 0.25);
                for (side, rail_at, edge) in [(1, 0.88, 0.98), (0, 0.12, 0.02)] {
                    assert_eq!(drawn(rail_at, between), !joined[side], "{seen}: side {side}'s rail");
                    assert_eq!(drawn(edge, rung), joined[side], "{seen}: side {side}'s rung to the edge");
                    assert!(drawn(rail_at, rung), "{seen}: side {side}'s rung");
                    // At the edge itself and a hair past it, where rounding can put a fragment.
                    let (at_edge, outward) = if side == 0 { (0.0, -1e-4) } else { (1.0, 1e-4) };
                    for a in [at_edge, at_edge + outward] {
                        assert_eq!(drawn(a, rung), joined[side], "{seen}: side {side}'s rung at {a}");
                    }
                }
                assert!(drawn(0.5, rung) && !drawn(0.5, between), "{seen}: the rungs' middle");
            }
            // The chunk before and the one after hold their own ladders' faces.
            for &(column, row, ..) in placed.iter().filter(|p| p.0 < EDGE && p.2 == facing) {
                assert!(seen_at.contains(&(column, row, false)), "facing {facing}: a panel at {column} {row}");
            }
            for (column, row) in [(3, 6), (4, 5), (5, 4), (0, 8), (EDGE - 1, 10)] {
                assert!(seen_at.contains(&(column, row, true)), "facing {facing}: a top at {column} {row}");
            }
        }
    }

    const CARRIED_AT_POINT_GLSL: [&str; 11] = [
        "vec3 off = abs(p - carried_reach[i].xyz);",
        "if (off.x + off.y + off.z > carried_reach[i].w + 4.5) {",
        "vec3 q = p - 0.5;",
        "vec3 f = q - vec3(b);",
        "ivec3 first = b + carried_at[i].xyz;",
        "for (int k = 0; k < 8; k++) {",
        "ivec3 v = first + ivec3(k & 1, k >> 2, (k >> 1) & 1);",
        "c[k] = carried_level(carried_block(i, (v >> 1) - (carried_at[i].xyz >> 1)), carried_shift(v));",
        "float low = mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.z);",
        "float high = mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.z);",
        "return max(c[in_it.x + 4 * in_it.y + 2 * in_it.z], mix(low, high, f.y));",
    ];

    /// The levels of the eight voxels from the one `b` voxels from the lowest corner `corner` of a light's
    /// grid, x fastest, then z, then y: the reads of `actors_render.c`'s `carried_at_point`.
    fn eight_of(words: &[u32], corner: [i32; 3], b: [i32; 3]) -> [f32; 8] {
        let first: [i32; 3] = std::array::from_fn(|k| b[k] + corner[k]);
        std::array::from_fn(|k| {
            let k = k as i32;
            let v = [first[0] + (k & 1), first[1] + (k >> 2), first[2] + ((k >> 1) & 1)];
            level_in(carried_block(words, less(v.map(|c| c >> 1), corner.map(|c| c >> 1))), carried_shift(v))
        })
    }

    /// `actors_render.c`'s `carried_at_point` and the test it is asked after: a carried light's level
    /// at `p`, in voxels from its grid's lowest corner, `corner`.
    fn carried_at_point(words: &[u32], reach: &Reach, corner: [i32; 3], p: [f32; 3]) -> f32 {
        if passed_over(reach, [0; 3], p, 4.5) {
            return 0.0;
        }
        let q = p.map(|c| c - 0.5);
        let b = q.map(|c| c.floor() as i32);
        let f: [f32; 3] = std::array::from_fn(|k| q[k] - b[k] as f32);
        let c = eight_of(words, corner, b);
        let low = mix_of(mix_of(c[0], c[1], f[0]), mix_of(c[2], c[3], f[0]), f[2]);
        let high = mix_of(mix_of(c[4], c[5], f[0]), mix_of(c[6], c[7], f[0]), f[2]);
        let in_it: [i32; 3] = std::array::from_fn(|k| p[k].floor() as i32 - b[k]);
        c[(in_it[0] + 4 * in_it[1] + 2 * in_it[2]) as usize].max(mix_of(low, high, f[1]))
    }

    #[test]
    fn an_actor_is_drawn_no_darker_than_a_carried_light_lights_the_voxel_it_shows() {
        for (salt, radius) in [(11, WHOLE), (12, 6)] {
            let corner = [-7, 3, -30];
            let bytes = rough_grid(VoxelPos::new(corner[0], corner[1], corner[2]), salt, radius);
            let (reach, words) = (reach_of(&bytes, corner), words(&bytes));
            let span = (CARRIED_GRID_SIDE as u32 + 2) * 100;
            for i in 0..20_000u32 {
                let h = i.wrapping_mul(0x9e37_79b1);
                // Points over the grid and a voxel past it, a few hundredths of a voxel apart, edges
                // and centres among them.
                let p = [h % 3109, (h >> 11) % 3109, (h >> 22) % 997].map(|c| (c % span) as f32 / 100.0 - 1.0);
                let voxel = std::array::from_fn(|k| p[k].floor() as i32 + corner[k]);
                let drawn = carried_at_point(&words, &reach, corner, p);
                assert!(drawn >= voxel_level(&words, corner, voxel), "at {p:?}");
            }
        }
    }

    const BRIGHTNESS_GLSL: [&str; 2] =
        ["#define SKY_GAMMA 2.2f", "return level > 0.0 ? pow(min(level / curve.z, 1.0), curve.x) : 0.0;"];

    /// The light curve's `brightness` (client/src/sky.h) under a curve of `exponent`.
    fn brightness(exponent: f32, level: f32) -> f32 {
        if level > 0.0 { (level / f32::from(MAX_LIGHT)).min(1.0).powf(exponent) } else { 0.0 }
    }

    /// The picture's encoded light in each channel of the sources `(level, colour)`, as `terrain.c` and
    /// `actors_render.c` draw them: the brightest level's encoded brightness, in the hue `carried_tint`
    /// gathers.
    fn gathered(curve: f32, sources: &[(f32, [f32; 3])]) -> [f32; 3] {
        let encoded = |level| brightness(curve, level).powf(1.0 / 2.2);
        let (mut tint, mut most) = ([0.0f32; 3], 0.0f32);
        for &(level, colour) in sources.iter().filter(|(level, _)| *level > 0.0) {
            tint = std::array::from_fn(|c| tint[c].max(colour[c] * encoded(level)));
            most = most.max(encoded(level));
        }
        let level = sources.iter().map(|(level, _)| *level).fold(0.0, f32::max);
        tint.map(|t| if most > 0.0 { encoded(level) * t / most } else { 0.0 })
    }

    const GATHERED_GLSL: [&str; 6] = [
        "if (level > 0.0) {",
        "return pow(brightness(curve, level), 1.0 / GAMMA);",
        "return any(greaterThan(colour * encoded_light(curve, level), tint));",
        "float encoded = encoded_light(curve, level);",
        "tint = max(tint, colour * encoded);",
        "most = max(most, encoded);",
    ];
    const GATHERED_TERRAIN_GLSL: [&str; 7] = [
        "float level = max(max(sky_level, v_light.y), carried);",
        "lit = lit_hue(lit, tint / most);",
        "if (i > 0 && carried_colour[i].rgb != carried_colour[i - 1].rgb) {",
        "carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);",
        "if (at_most <= run || !carried_shows(tint, curve, at_most, carried_colour[i].rgb)) {",
        "run = max(run, level);",
        "carried_tint(tint, most, curve, run, carried_colour[carried_count.x - 1].rgb);",
    ];
    const GATHERED_ACTORS_GLSL: [&str; 6] = [
        "level = max(level, carried);",
        "vec3 hue = most > 0.0 ? tint / most : vec3(0.0);",
        "if (i > 0 && carried_colour[i].rgb != carried_colour[i - 1].rgb) {",
        "carried_tint(tint, most, curve, run, carried_colour[i - 1].rgb);",
        "run = max(run, carried);",
        "carried_tint(tint, most, curve, run, carried_colour[max(carried_count.x - 1, 0)].rgb);",
    ];
    /// `carried.c` lists the lights by colour, so that each colour's run is gathered once.
    const LISTED_BY_COLOUR_C: [&str; 2] = [
        "for (int32_t j = i; j > 0 && listed_after(&seen, j - 1, j); j--) {",
        "return seen->colour[a][channel] > seen->colour[b][channel];",
    ];

    #[test]
    fn the_copies_stand_for_the_shaders_as_they_are_written() {
        // Each stage's lines are sought in its own source: both declare some, `INTERIOR` among
        // them, and the other stage's copy must not stand for a line changed in one.
        let (vertex, fragment) = TERRAIN_C
            .split_once("static const char *const TERRAIN_VS =")
            .and_then(|(_, rest)| rest.split_once("static const char *const TERRAIN_FS_HEAD ="))
            .and_then(|(vertex, rest)| Some((vertex, rest.split_once("typedef struct TerrainPlacement")?.0)))
            .expect("terrain.c declares its vertex stage, then its fragment stage, then what places them");
        let sources: [(&str, &str, &[&str]); 20] = [
            ("terrain.c", vertex, &VERTEX_GLSL),
            ("terrain.c", vertex, &FINISH_VERTEX_GLSL),
            ("terrain.c", vertex, &FACET_VERTEX_GLSL),
            ("terrain.c", vertex, &FACET_CRACK_GLSL),
            ("terrain.c", vertex, &LADDER_VERTEX_GLSL),
            ("terrain.c", fragment, &FLAT_BITS_GLSL),
            ("terrain.c", fragment, &FINISH_FRAGMENT_GLSL),
            ("sky.h", SKY_H, &SKY_LIT_GLSL),
            ("sky.c", SKY_C, &SKY_FLOOR_C),
            ("carried.h", CARRIED_H, &CARRIED_BLOCK_GLSL),
            ("carried.h", CARRIED_H, &CARRIED_CELL_GLSL),
            ("carried.c", CARRIED_C, &CARRIED_REACH_C),
            ("terrain.c", fragment, &CARRIED_LIGHT_GLSL),
            ("actors_render.c", ACTORS_RENDER_C, &CARRIED_AT_POINT_GLSL),
            ("sky.h", SKY_H, &BRIGHTNESS_GLSL),
            ("carried.h", CARRIED_H, &GATHERED_GLSL),
            ("terrain.c", fragment, &GATHERED_TERRAIN_GLSL),
            ("actors_render.c", ACTORS_RENDER_C, &GATHERED_ACTORS_GLSL),
            ("carried.c", CARRIED_C, &LISTED_BY_COLOUR_C),
            ("terrain.c", fragment, &LADDER_GLSL),
        ];
        for (name, source, lines) in sources {
            for line in lines {
                assert!(source.contains(line), "client/src/{name} no longer says `{line}`: change its copy here");
            }
        }
        let carried = unlaid(CARRIED_H);
        for text in CARRIED_LAID_GLSL {
            assert!(
                carried.contains(&unlaid(text)),
                "client/src/carried.h no longer says `{text}`: change its copy here"
            );
        }
        let (vertex, fragment) = (shader_text(vertex), shader_text(fragment));
        let rise = format!("const float RISE_ONE = {RISE_ONE}.0;\n");
        assert!(vertex.contains(&rise), "client/src/terrain.c counts a rise otherwise than `{rise}`");
        let blocks = VERTEX_BLOCKS_GLSL.iter().chain(&JOINED_BLOCKS_GLSL).map(|block| (&vertex, block));
        for (stage, block) in blocks.chain(INTERIOR_BLOCKS_GLSL.iter().map(|block| (&fragment, block))) {
            assert!(stage.contains(block), "client/src/terrain.c no longer says `{block}`: change its copy here");
        }
    }

    const DAYLIGHT_H: &str = include_str!("../../../../client/src/daylight.h");
    const DAYLIGHT_C: &str = include_str!("../../../../client/src/daylight.c");
    /// The one rule the trial's shade is packed and unpacked by (`daylight.h`), its two numbers put in.
    const SHADE_PACKED_GLSL: [&str; 3] = [
        "#else\nconst float SHADE_BASE = SHADE_FLOOR, SHADE_STEPS = .0;\n#endif\n",
        "uint shade_packed(vec3 n) {\n  \
             vec4 steps = (vec4(shade_open(n), shade_shut(n)) - SHADE_BASE) / (1.0 - SHADE_BASE) * SHADE_STEPS;\n  \
             uvec4 s = uvec4(clamp(floor(steps + 0.5), 0.0, .0));\n  \
             return s.x | s.y << 7 | s.z << 14 | s.w << 21;\n}\n",
        "vec3 shade_unpacked(uint packed_shade, float raw) {\n  \
             vec4 steps = vec4(uvec4(packed_shade, packed_shade >> 7, packed_shade >> 14, packed_shade >> 21) & 127u);\n  \
             vec4 s = SHADE_BASE + (1.0 - SHADE_BASE) * (steps / SHADE_STEPS);\n  \
             return shade_between(s.rgb, s.w, raw);\n}\n",
    ];

    /// The number a line of `daylight.h` defines `name` to.
    fn shade_number(name: &str) -> f32 {
        let (_, after) = DAYLIGHT_H.split_once(&format!("#define {name} ")).unwrap_or_else(|| panic!("no {name}"));
        after.lines().next().expect("its value").parse().expect("a number")
    }

    /// The trial's shade as `terrain.c` hands it on in `v_face`, over the facing, and takes it out again.
    #[test]
    fn the_trial_s_shade_is_packed_over_the_facing_by_its_rule() {
        let text = shader_text(DAYLIGHT_H);
        for block in SHADE_PACKED_GLSL {
            assert!(text.contains(block), "client/src/daylight.h no longer says `{block}`: change its copy here");
        }
        let floor = shade_number("SHADE_FLOOR_SHOWN").powf(2.2);
        let [steps, most] = [shade_number("SHADE_STEPS"), shade_number("SHADE_MOST")];
        let pack = |shade: f32| ((shade - floor) / (1.0 - floor) * steps + 0.5).floor().clamp(0.0, most) as u32;
        let unpack = |step: u32| floor + (1.0 - floor) * (step as f32 / steps);
        assert_eq!([pack(floor), pack(1.0)], [0, steps as u32]);
        assert_eq!([unpack(0), unpack(steps as u32)], [floor, 1.0]);
        for step in 0..=most as u32 {
            assert_eq!(pack(unpack(step)), step, "a step is packed to itself");
        }
        // The four numbers and the facing keep off each other, the highest bit left over.
        for (place, face) in (0..4).flat_map(|place| (0..6).map(move |face| (place, face))) {
            let steps: [u32; 4] = std::array::from_fn(|k| if k == place { most as u32 } else { 0 });
            let packed = steps[0] | steps[1] << 7 | steps[2] << 14 | steps[3] << 21;
            let v_face = packed << 3 | face;
            assert_eq!((v_face & FACE_BITS, v_face >> 31), (face, 0));
            assert_eq!([0, 7, 14, 21].map(|shift| v_face >> 3 >> shift & 127), steps);
        }
    }

    /// The ready shades are of the six ways a face looks and of the ways the four slants' slopes look, by the numbers
    /// the fragment stage asks for them by.
    #[test]
    fn the_trial_s_ready_shades_are_of_the_faces_and_slants_they_are_asked_for() {
        let (_, table) = DAYLIGHT_C.split_once("FACINGS[SHADE_READY][3] = {").expect("the ready shades' directions");
        let (table, _) = table.split_once("};").expect("its end");
        let slant = std::f32::consts::FRAC_1_SQRT_2;
        let number = |word: &str| match word.trim() {
            "SLANT" => slant,
            "-SLANT" => -slant,
            word => word.trim_end_matches('f').parse().expect("a number"),
        };
        let ways: Vec<Vec<f32>> = table
            .split('{')
            .skip(1)
            .map(|row| row.split_once('}').expect("a row").0.split(',').map(number).collect())
            .collect();
        assert_eq!(ways.len(), 10);
        for (face, way) in ways.iter().enumerate().take(6) {
            let looks: [f32; 3] = std::array::from_fn(|c| {
                if c != face >> 1 {
                    0.0
                } else if face & 1 == 1 {
                    1.0
                } else {
                    -1.0
                }
            });
            assert_eq!(*way, looks, "face {face}");
        }
        for turns in 0..4 {
            let uphill = uphill_of(turns << 23);
            let looks: [f32; 3] = std::array::from_fn(|c| (if c == 1 { 1.0 } else { 0.0 } - uphill[c] as f32) * slant);
            assert_eq!(ways[6 + turns as usize], looks, "a slant that rises {uphill:?}");
        }
    }

    #[test]
    fn the_sources_are_gathered_channel_by_channel_and_a_dimmer_one_adds_nothing() {
        let white = [1.0; 3];
        let glowstick = [98.0 / 255.0, 1.0, 129.0 / 255.0];
        let moon = [0.55, 0.65, 1.0];
        for curve in [2.2, 1.5, 1.0, 3.0] {
            let encoded = |level| brightness(curve, level).powf(1.0 / 2.2);
            for (sky, block, carried) in
                [(15.0, 0.0, 8.0), (4.0, 0.0, 8.0), (4.9, 3.0, 2.5), (0.0, 0.0, 8.0), (10.6, 12.0, 14.0)]
            {
                let sources = [(sky, moon), (block, white), (carried, glowstick)];
                let drawn = gathered(curve, &sources);
                // Each source is drawn no darker in any channel than it alone would be.
                for (level, colour) in sources {
                    for c in 0..3 {
                        assert!(drawn[c] >= colour[c] * encoded(level) - 1e-6, "{curve:?} {sources:?} channel {c}");
                    }
                }
                // A carried light no brighter than white light that is there changes nothing.
                let unlit = gathered(curve, &[(sky, white), (block, white)]);
                let lit = gathered(curve, &[(sky, white), (block, white), (carried, glowstick)]);
                if carried <= sky.max(block) {
                    assert_eq!(lit, unlit, "{curve:?} {sources:?}");
                } else {
                    let brighter = encoded(carried) > encoded(sky.max(block));
                    assert_eq!(lit[1] > unlit[1], brighter, "a brighter one shows: {curve:?} {sources:?}");
                }
            }
        }
        // No light at all draws black, whatever the hue.
        assert_eq!(gathered(2.2, &[(0.0, white), (0.0, glowstick)]), [0.0; 3]);
        // A run of lights of one colour, gathered once at its brightest level as the shaders
        // gather it, draws what gathering each light draws.
        for curve in [2.2, 1.5, 3.0] {
            for levels in [[3.0, 7.0, 5.0], [0.0, 2.0, 0.0], [8.0, 8.0, 1.0], [0.0, 0.0, 0.0]] {
                let mut each = vec![(4.0, moon)];
                each.extend(levels.map(|level| (level, glowstick)));
                let brightest = levels.into_iter().fold(0.0, f32::max);
                let once = gathered(curve, &[(4.0, moon), (brightest, glowstick)]);
                assert_eq!(gathered(curve, &each), once, "{curve:?} {levels:?}");
            }
        }
    }

    /// A carried light passed over because the most it can give shows in no channel, as `carried_shows` says, leaves
    /// the picture as gathering it does, whatever it gives and by whatever other lights.
    #[test]
    fn a_carried_light_that_cannot_show_is_passed_over_unseen() {
        let colours = [[1.0; 3], [98.0 / 255.0, 1.0, 129.0 / 255.0], [0.55, 0.65, 1.0], [1.0, 0.95, 0.85]];
        let levels = [0.0, 0.4, 1.0, 3.0, 4.0, 4.1, 8.0, 15.0];
        let (mut passed, mut read) = (0, 0);
        for curve in [2.2, 1.5, 3.0] {
            let encoded = |level| brightness(curve, level).powf(1.0 / 2.2);
            let of = |k: usize| (levels[k % 8], colours[k / 8]);
            for (other, light) in (0..32).flat_map(|other| (0..32).map(move |light| (of(other), of(light)))) {
                let there = [(4.0, colours[2]), other];
                let shows = (0..3).any(|c| {
                    light.1[c] * encoded(light.0) > there.iter().map(|s| s.1[c] * encoded(s.0)).fold(0.0, f32::max)
                });
                read += usize::from(shows);
                for given in levels.into_iter().filter(|&given| !shows && given <= light.0) {
                    let all = [there[0], there[1], (given, light.1)];
                    assert_eq!(gathered(curve, &all), gathered(curve, &there), "{curve:?} {there:?} {light:?} {given}");
                    passed += 1;
                }
            }
        }
        assert!(passed > 1000 && read > 1000, "{passed} passed over, {read} read");
    }

    struct FacetCase {
        cell: [usize; 3],
        verts: [[u16; 3]; 3],
        block: MorkBlockId,
        face: usize,
        lights: [u8; 3],
        cut: bool,
        facings: u32,
    }

    const FACET_CASES: [FacetCase; 6] = [
        // Sloped hillside (+y, -x, -z)
        FacetCase {
            cell: [0, 0, 0],
            verts: [[0, 0, 0], [0, 64, 256], [256, 128, 0]],
            block: 1,
            face: 3,
            lights: [0xf0, 0xa5, 0x3c],
            cut: false,
            facings: 1 << 0 | 1 << 3 | 1 << 4,
        },
        // Downward-facing tunnel roof (-y only)
        FacetCase {
            cell: [3, 2, 1],
            verts: [[0, 256, 0], [256, 256, 0], [0, 256, 256]],
            block: 63,
            face: 2,
            lights: [0x12, 0x34, 0x56],
            cut: false,
            facings: 1 << 2,
        },
        // Slanted overhang facing -y and +x
        FacetCase {
            cell: [1, 3, 2],
            verts: [[0, 0, 0], [128, 256, 0], [0, 0, 256]],
            block: 45,
            face: 2,
            lights: [0x70, 0x80, 0x90],
            cut: false,
            facings: 1 << 1 | 1 << 2,
        },
        // Cut face on +x boundary
        FacetCase {
            cell: [2, 1, 3],
            verts: [[256, 0, 0], [256, 64, 0], [256, 64, 64]],
            block: 32,
            face: 1,
            lights: [0xff, 0xee, 0xdd],
            cut: true,
            facings: 1 << 1,
        },
        // Cut face on -z boundary
        FacetCase {
            cell: [0, 3, 0],
            verts: [[0, 0, 0], [0, 128, 0], [192, 0, 0]],
            block: 31,
            face: 4,
            lights: [0x00, 0x0f, 0xf0],
            cut: true,
            facings: 1 << 4,
        },
        // Boundary coordinates (0 and 256) and max block id
        FacetCase {
            cell: [3, 3, 3],
            verts: [[256, 256, 256], [0, 256, 256], [256, 0, 256]],
            block: 63,
            face: 5,
            lights: [0xab, 0xcd, 0xef],
            cut: true,
            facings: 1 << 5,
        },
    ];

    /// `Quad::facet` packs cell, three 9-bit vertices, 11-bit block, face, 3×8-bit lights and cut
    /// into 123 bits; `draw_facet` unpacks exact cell-border-matching coordinates, 6-direction
    /// normal shading (including downward tunnel roofs), and carried light without parity snaps.
    #[test]
    fn a_facet_quad_round_trips_and_unpacks_as_drawn() {
        for FacetCase { cell, verts, block, face, lights, cut, facings: expected_facings } in FACET_CASES {
            let quad = Quad::facet(cell, verts, block, face, lights, cut);
            assert!(quad.is_facet(), "{quad:?}");
            assert!(!quad.is_sloped(), "a facet is not an old slope: {quad:?}");
            assert!(!quad.is_ladder(), "a facet is not a ladder: {quad:?}");
            assert_eq!(quad.rungs_along(), None);
            assert_eq!(quad.level(), 0);
            assert_eq!(quad.face(), face, "{quad:?}");
            assert_eq!(quad.block(), block, "{quad:?}");
            assert_eq!(quad.facings(), expected_facings, "facings for {verts:?}");
            let drawn = [0, 1, 2, 3].map(|id| facet_vertex(quad, id));
            for (vi, v) in drawn.iter().enumerate() {
                let k = vi.min(2);
                let expected_place = [0, 1, 2].map(|a| (cell[a] * 4) as f32 + f32::from(verts[k][a]) / 64.0);
                assert_eq!(v.place, expected_place, "vertex {vi}");
                assert_eq!(v.light, [u32::from(lights[k] >> 4), u32::from(lights[k] & 15), 3], "light {vi}");
                assert_eq!(v.block & 63, u32::from(block), "block {vi}");
                assert_eq!(v.block >> 6 & 31, 0, "unfinished facet keeps tone and dirt zero {vi}");
                assert_eq!(v.face & FACE_BITS, face as u32, "face {vi}");
                if cut {
                    assert_eq!(v.block & (INTERIOR | FACET_SURFACE), FACET_SURFACE, "cut face uses cardinal shade");
                    assert_eq!(v.face, face as u32, "cut face keeps plain face word");
                } else {
                    assert_eq!(v.block & (INTERIOR | FACET_SURFACE), INTERIOR | FACET_SURFACE);
                }
            }
            assert_eq!(drawn[2].place, drawn[3].place, "strip's second triangle is degenerate");
            if !cut {
                let share = f32::from_bits(drawn[2].face & !FACE_BITS);
                if face == 2 && expected_facings == (1 << 2) {
                    assert!((share - FACES[0][2]).abs() < 1e-5, "downward tunnel roof uses -y shade: {share}");
                }
                // Asymmetric hillside: normal proportional to (-2, 4, -1), weights (4, 16, 1) / 21.
                if expected_facings == (1 << 0 | 1 << 3 | 1 << 4) {
                    let expected = (4.0 * FACES[0][0] + 16.0 * FACES[0][3] + FACES[1][0]) / 21.0;
                    assert!((share - expected).abs() < 1e-5, "asymmetric shade: got {share}, want {expected}");
                    assert!((share - FACES[0][3]).abs() > 1e-3, "tilted shade differs from cardinal +y");
                }
            }
        }
        // Adjacent cells sharing a border vertex (256 in cell 0 vs 0 in cell 1) decode bit-identically.
        let left = Quad::facet([0, 1, 2], [[256, 64, 128], [256, 128, 128], [256, 64, 192]], 1, 1, [0; 3], false);
        let right = Quad::facet([1, 1, 2], [[0, 64, 128], [0, 128, 128], [0, 64, 192]], 1, 1, [0; 3], false);
        for id in 0..3 {
            assert_eq!(facet_vertex(left, id).place, facet_vertex(right, id).place, "cell border exact");
        }
        // Carried light across a 4-voxel natural facet never snaps by parity and stays >= the open voxel.
        let corner = VoxelPos::new(-4, -4, -4);
        let at = [corner.x, corner.y, corner.z];
        let bytes = rough_grid(corner, 41, WHOLE);
        let (reach, words) = (reach_of(&bytes, at), words(&bytes));
        let quad = Quad::facet([0, 0, 0], [[0, 128, 0], [0, 128, 256], [256, 128, 0]], 1, 3, [0; 3], false);
        let block = facet_vertex(quad, 2).block;
        for x in 0..4 {
            for z in 0..4 {
                let p = [x as f32 + 0.5, 2.0, z as f32 + 0.5];
                let drawn = pictured_carried(&words, &reach, at, 3, 0, block, p);
                let sim = voxel_level(&words, at, [x, 2, z]);
                assert!(drawn >= sim - 1e-4, "at {p:?}: {drawn} < {sim}");
            }
        }
    }

    /// Facet crack coordinates land inside the exact voxel on clipped cut faces (all 6 facings,
    /// chunk borders, negative chunks) and inside the solid side of flat and sloped natural facets,
    /// while `v_block`'s grid bits never collide with `FACET_SURFACE` or `INTERIOR`.
    #[test]
    fn facet_cracks_map_cut_faces_and_natural_facets_to_their_voxels_without_bit_collisions() {
        for chunk in [[0, 0, 0], [-1, -2, -3]] {
            let cuts_low = [
                (0usize, [[0, 0, 0], [0, 0, 64], [0, 32, 0]]),
                (2usize, [[0, 0, 0], [64, 0, 0], [0, 0, 32]]),
                (4usize, [[0, 0, 0], [0, 64, 0], [32, 0, 0]]),
            ];
            for (face, verts) in cuts_low {
                let q = Quad::facet([0, 0, 0], verts, 3, face, [0xf0; 3], true);
                for id in 0..3 {
                    let (vc, vb) = facet_crack(q, chunk, id, 128);
                    let local = vc.map(|c| (c.floor() as u32) & 15);
                    assert_eq!(local, [0, 0, 0], "low cut face {face} chunk {chunk:?} v{id}");
                    let grid = (vb >> 11 & 31) | ((vb >> 18 & 7) << 5);
                    assert_eq!(grid, 128, "max crack grid 128 unpacks intact");
                    assert_eq!(vb & (INTERIOR | FACET_SURFACE), FACET_SURFACE);
                }
            }
            let cuts_high = [
                (1usize, [[256, 192, 192], [256, 256, 192], [256, 192, 224]]),
                (3usize, [[192, 256, 192], [192, 256, 256], [224, 256, 192]]),
                (5usize, [[192, 192, 256], [224, 192, 256], [192, 256, 256]]),
            ];
            for (face, verts) in cuts_high {
                let q = Quad::facet([3, 3, 3], verts, 3, face, [0xf0; 3], true);
                for id in 0..3 {
                    let (vc, vb) = facet_crack(q, chunk, id, 97);
                    let local = vc.map(|c| (c.floor() as u32) & 15);
                    assert_eq!(local, [15, 15, 15], "high cut face {face} chunk {chunk:?} v{id}");
                    let grid = (vb >> 11 & 31) | ((vb >> 18 & 7) << 5);
                    assert_eq!(grid, 97);
                }
            }
        }
        let flat_top = Quad::facet([0, 0, 0], [[0, 256, 0], [0, 256, 64], [64, 256, 0]], 1, 3, [0xf0; 3], false);
        let (vc, vb) = facet_crack(flat_top, [-1, 0, 0], 1, 128);
        assert_eq!((vc[1].floor() as u32) & 15, 3, "flat top at y=4 reads voxel y=3");
        assert_eq!((vb >> 11 & 31) | ((vb >> 18 & 7) << 5), 128, "natural facet grid 128 intact");
        assert_eq!(vb & (INTERIOR | FACET_SURFACE), INTERIOR | FACET_SURFACE, "natural flags intact");

        let roof = Quad::facet([0, 1, 0], [[0, 0, 0], [64, 0, 0], [0, 0, 64]], 2, 2, [0x00; 3], false);
        let (vc, _) = facet_crack(roof, [0, 0, 0], 0, 5);
        assert_eq!((vc[1].floor() as u32) & 15, 4, "tunnel roof at y=4 reads voxel y=4");
    }

    #[test]
    fn tone_dirt_and_slides_round_trip_separately_on_ordinary_quads_and_cut_facets() {
        let corners = [
            Corner { light: 0xf3, ao: 3 },
            Corner { light: 0x01, ao: 0 },
            Corner { light: 0x7a, ao: 2 },
            Corner { light: 0x55, ao: 1 },
        ];
        // Separate tone and dirt round-trips across fine and coarse ordinary quads.
        for level in 0..=COARSE_LEVELS {
            for block in [1u16, 31, 32, 45, 63] {
                for tone in 0..=7u8 {
                    let mut q = Quad::new(Grid::coarse(level), [12, 4, 8], 5, block, corners);
                    q.with_finish(tone, 0, None);
                    assert_eq!((q.block(), q.tone(), q.dirt(), q.is_slid(), q.level()), (block, tone, 0, false, level));
                    let v = vertex(q, 0, false);
                    assert_eq!(
                        (v.block & 63, v.block >> 6 & 7, v.block >> 9 & 3),
                        (u32::from(block), u32::from(tone), 0)
                    );
                    assert_eq!(coarse_of(v.block), level as u32);
                }
                for dirt in 0..=3u8 {
                    let mut q = Quad::new(Grid::coarse(level), [12, 4, 8], 5, block, corners);
                    q.with_finish(0, dirt, None);
                    assert_eq!((q.block(), q.tone(), q.dirt(), q.is_slid(), q.level()), (block, 0, dirt, false, level));
                    let v = vertex(q, 0, false);
                    assert_eq!(
                        (v.block & 63, v.block >> 6 & 7, v.block >> 9 & 3),
                        (u32::from(block), 0, u32::from(dirt))
                    );
                }
            }
        }
        // Slides across all 6 faces, full signed range -3..=3, keeping tone/dirt/corners intact.
        let slides = [[-3, 3], [2, -2], [-1, 0], [0, 1]];
        for face in 0..6 {
            let (axis, ua, va) = AXES[face / 2];
            let mut q = Quad::new(Grid::FINE, [5, 6, 7], face, 63, corners);
            q.with_finish(6, 3, Some(slides));
            assert!(q.is_slid(), "face {face}");
            assert_eq!((q.block(), q.tone(), q.dirt(), q.face(), q.level()), (63, 6, 3, face, 0));
            for k in 0..4 {
                assert_eq!(q.slide(k), slides[k], "face {face} corner {k}");
                assert_eq!(q.corner(k), corners[k], "face {face} corner {k}");
            }
            for id in 0..4 {
                let mut k = [1, 2, 0, 3][id];
                if face & 1 == 0 && k & 1 == 1 {
                    k = 4 - k;
                }
                let v = vertex(q, id, false);
                let mut expected = [0i8; 3];
                expected[ua] = slides[k][0];
                expected[va] = slides[k][1];
                assert_eq!(v.slide, expected, "face {face} vertex {id}");
                assert_eq!(v.slide[axis], 0, "never slides off its plane");
                assert_eq!((v.block & 63, v.block >> 6 & 7, v.block >> 9 & 3), (63, 6, 3));
            }
            // Clearing slides resets SLID_BIT while keeping tone and dirt.
            q.with_finish(5, 2, None);
            assert!(!q.is_slid());
            assert_eq!((q.tone(), q.dirt(), q.slide(0)), (5, 2, [0, 0]));
        }
        // Cut built facets store tone and dirt in w2[25..29] and land in the same v_block bits.
        for block in [1u16, 31, 32, 45, 63] {
            for tone in 0..=7u8 {
                let mut q = Quad::facet(
                    [2, 1, 3],
                    [[256, 0, 0], [256, 64, 0], [256, 64, 64]],
                    block,
                    1,
                    [0xab, 0xcd, 0xef],
                    true,
                );
                q.with_facet_finish(tone, 0);
                assert_eq!(
                    (q.block(), q.tone(), q.dirt(), q.facet_cell(), q.facet_lights()),
                    (block, tone, 0, [2, 1, 3], [0xab, 0xcd, 0xef])
                );
                let (_, vb) = facet_crack(q, [-1, 0, 2], 0, 128);
                assert_eq!((vb & 63, vb >> 6 & 7, vb >> 9 & 3), (u32::from(block), u32::from(tone), 0));
                assert_eq!((vb >> 11 & 31) | ((vb >> 18 & 7) << 5), 128, "crack grid intact");
            }
            for dirt in 0..=3u8 {
                let mut q = Quad::facet(
                    [2, 1, 3],
                    [[256, 0, 0], [256, 64, 0], [256, 64, 64]],
                    block,
                    1,
                    [0xab, 0xcd, 0xef],
                    true,
                );
                q.with_facet_finish(0, dirt);
                assert_eq!((q.block(), q.tone(), q.dirt()), (block, 0, dirt));
                let v = facet_vertex(q, 1);
                assert_eq!((v.block & 63, v.block >> 6 & 7, v.block >> 9 & 3), (u32::from(block), 0, u32::from(dirt)));
            }
        }
    }

    #[test]
    fn finished_fragment_applies_dirt_and_tone_only_when_tone_is_nonzero() {
        // Fragment `finished()` leaves tone == 0 untouched, applies dirt mix 0.55/0.725/0.90, and scales by tone.
        let mut dirts = [[0.0f32; 4]; MORK_BLOCK_KINDS];
        dirts[5] = [0.2, 0.1, 0.05, 0.30];
        let base = [0.6, 0.5, 0.4];
        assert_eq!(finished_colour(base, 5 | (3 << 9), &dirts), base, "tone 0 ignores dirt");
        assert_eq!(finished_colour(base, 5 | (4 << 6), &dirts), base, "neutral tone 4 without dirt");
        let dark = finished_colour(base, 5 | (1 << 6), &dirts);
        let light = finished_colour(base, 5 | (7 << 6), &dirts);
        for c in 0..3 {
            assert!((dark[c] - base[c] * 0.7).abs() < 1e-6);
            assert!((light[c] - base[c] * 1.3).abs() < 1e-6);
        }
        for (dirt, weight) in [(1u32, 0.55f32), (2, 0.725), (3, 0.90)] {
            let soiled = finished_colour(base, 5 | (4 << 6) | (dirt << 9), &dirts);
            for c in 0..3 {
                let expected = mix_of(base[c], dirts[5][c], weight);
                assert!((soiled[c] - expected).abs() < 1e-6, "dirt {dirt} channel {c}");
            }
        }
    }

    #[test]
    fn slope_bit_27_natural_facets_and_ladders_never_trigger_slid_or_finished() {
        let corners = [Corner { light: 0xf0, ao: 3 }; 4];
        // Rise 64 on quad corner 3 sits at bits 21..28, setting bit 27 (SLID_BIT) in w1.
        let slope = Quad::top([4, 5, 6], 45, Slope { rises: [0, 0, 64, 0], diagonal: Diagonal::Main }, corners);
        assert_ne!(slope.0[1] & SLID_BIT, 0, "slope actually sets bit 27");
        assert!(slope.is_sloped() && !slope.is_slid());
        assert_eq!((slope.tone(), slope.dirt(), slope.slide(0)), (0, 0, [0, 0]));
        let mut dirts = [[0.2, 0.1, 0.05, 0.5]; MORK_BLOCK_KINDS];
        dirts[0] = [0.0; 4];
        let base = [0.5, 0.4, 0.3];
        for id in 0..4 {
            let v = vertex(slope, id, false);
            assert_eq!(v.slide, [0, 0, 0], "slope vertex {id} never slides");
            assert_eq!(v.block >> 6 & 31, 0, "slope vertex {id} never carries tone/dirt");
            assert_eq!(finished_colour(base, v.block, &dirts), base);
        }
        // Natural facet (cut = false) with max 6-bit block id keeps tone/dirt zero.
        let natural = Quad::facet([1, 2, 3], [[0, 64, 0], [0, 64, 256], [256, 128, 0]], 63, 3, [0xf0; 3], false);
        assert!(natural.is_facet() && !natural.is_slid());
        assert_eq!((natural.tone(), natural.dirt()), (0, 0));
        for id in 0..3 {
            let v = facet_vertex(natural, id);
            assert_eq!(v.block & 63, 63);
            assert_eq!(v.block >> 6 & 31, 0, "natural facet vertex {id} never triggers finished()");
            assert_eq!(finished_colour(base, v.block, &dirts), base);
        }
        // Ladder with join and rung bits set never slides or triggers finished().
        let ladder = Quad::new(Grid::FINE, [4, 5, 6], 4, 45, corners)
            .of_ladder(Facing::of_shape(MORK_SHAPE_LADDER_FIRST + 1).expect("facing"), [true, true]);
        assert!(ladder.is_ladder() && !ladder.is_slid());
        assert_eq!((ladder.tone(), ladder.dirt()), (0, 0));
        for id in 0..4 {
            let v = vertex(ladder, id, true);
            assert_eq!(v.slide, [0, 0, 0]);
            assert_eq!(v.block >> 6 & 31, 0);
            assert_eq!(finished_colour(base, v.block, &dirts), base);
        }
    }

    #[test]
    fn slid_crack_point_stays_seamless_and_inside_chunk_at_borders() {
        let corners = [Corner { light: 0xf0, ao: 3 }; 4];
        let crack_point = |corner: [f32; 3], voxel: [usize; 3]| -> [f32; 3] {
            std::array::from_fn(|a| mix_of(corner[a], voxel[a] as f32 + 0.5, 1.0 / 1024.0))
        };
        // Two adjacent slid faces on every facing agree to the bit along their shared slid edge
        // (while the old centre-pulling crack_point would split them apart).
        for face in 0..6 {
            let (_, ua, va) = AXES[face / 2];
            let v_a = [4, 5, 6];
            let mut v_b = v_a;
            v_b[ua] += 1;
            let mut qa = Quad::new(Grid::FINE, v_a, face, 10, corners);
            let mut qb = Quad::new(Grid::FINE, v_b, face, 10, corners);
            // Shared edge: qa corners 1,2 == qb corners 0,3; give them nonzero slides.
            qa.with_finish(3, 1, Some([[0, 0], [3, -2], [-2, 3], [0, 0]]));
            qb.with_finish(4, 2, Some([[3, -2], [0, 0], [0, 0], [-2, 3]]));
            for (ka, kb) in [(1usize, 0usize), (2, 3)] {
                let find = |q: Quad, target_k: usize| {
                    let id = (0..4)
                        .find(|&id| {
                            let mut k = [1, 2, 0, 3][id];
                            if face & 1 == 0 && k & 1 == 1 {
                                k = 4 - k;
                            }
                            k == target_k
                        })
                        .expect("corner in strip");
                    place(&vertex(q, id, false))
                };
                let (pa, pb) = (find(qa, ka), find(qb, kb));
                assert_eq!(pa, pb, "face {face} shared corner ({ka},{kb})");
                assert_eq!(crack_slid(pa, face), crack_slid(pb, face), "face {face} slid crack seamless");
                assert_ne!(crack_point(pa, v_a), crack_point(pb, v_b), "unslid pull would split shared edge");
            }
            // Also verify midpoint along the shared edge stays identical.
            let mid_a = crack_slid(
                std::array::from_fn(|a| {
                    let mut p = v_a.map(|c| c as f32);
                    p[face / 2] += f32::from(face as u8 & 1);
                    p[ua] += 1.0 + 3.0 * SLIDE_STEP;
                    p[va] += 0.5;
                    p[a]
                }),
                face,
            );
            assert!(mid_a[ua] > v_a[ua] as f32 + 1.0, "slid point stays past the lattice line without recentering");
        }
        // Chunk border cells 0 and 15 on all 6 faces and negative/positive chunks never wrap across
        // the chunk's 16-voxel grid (unclamped place == 16.0 would wrap local to 0).
        for chunk in [[0, 0, 0], [-1, -2, -3], [3, -1, 2]] {
            let chunk_off = chunk.map(|c| ((c & 3) * EDGE as i32) as f32);
            for face in 0..6 {
                let (axis, _, _) = AXES[face / 2];
                for &edge_voxel in &[0usize, EDGE - 1] {
                    let voxel = [edge_voxel; 3];
                    let mut q = Quad::new(Grid::FINE, voxel, face, 10, corners);
                    // Only interior corners (not on 0 or 16) slide, as Finisher enforces.
                    let slides = if edge_voxel == 0 {
                        [[0, 0], [0, 0], [2, -2], [0, 0]]
                    } else {
                        [[-2, 2], [0, 0], [0, 0], [0, 0]]
                    };
                    q.with_finish(4, 1, Some(slides));
                    for id in 0..4 {
                        let p = place(&vertex(q, id, false));
                        let c = crack_slid(p, face);
                        for a in 0..3 {
                            assert!(
                                c[a] >= 1.0 / 1024.0 && c[a] <= EDGE as f32 - 1.0 / 1024.0,
                                "chunk {chunk:?} face {face} voxel {edge_voxel} v{id} axis {a}: {c:?}"
                            );
                        }
                        let vc = std::array::from_fn::<f32, 3, _>(|a| c[a] + chunk_off[a]);
                        let local = vc.map(|x| (x.floor() as u32) & 15);
                        assert_eq!(local[axis], edge_voxel as u32, "face {face} stays in border layer {edge_voxel}");
                        for (a, &cell) in local.iter().enumerate() {
                            let low = if edge_voxel == 0 { 0 } else { 14 };
                            let high = if edge_voxel == 0 { 1 } else { 15 };
                            assert!(
                                (low..=high).contains(&cell),
                                "chunk {chunk:?} face {face} voxel {edge_voxel} axis {a} wrapped to {cell}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// `Quad::joined` and `Quad::joined_slope` pack four corners of one plane, each with its light, from one border of the
    /// chunk to the other; `draw_joined` unpacks the same, finished or not.
    #[test]
    fn a_joined_quad_round_trips_and_unpacks_as_drawn() {
        use crate::world::block::Facing;
        const LIGHTS: [u8; 4] = [0xf0, 0x0f, 0x5a, 0xa5];
        let judge = |quad: Quad, at: [[usize; 3]; 4], face: usize| {
            let mut finished = quad;
            finished.with_finish(4, 1, None);
            assert_eq!((finished.tone(), finished.dirt()), (4, 1), "{quad:?}");
            for quad in [quad, finished] {
                assert!(quad.is_joined() && quad.is_built(), "{quad:?}");
                assert!(!quad.is_sloped() && !quad.is_facet() && !quad.is_ladder() && !quad.is_face(), "{quad:?}");
                assert_eq!((quad.block(), quad.face(), quad.level(), quad.is_slid()), (63, face, 0, false), "{quad:?}");
                assert_eq!(quad.joined_corners(), at, "{quad:?}");
                for k in 0..4 {
                    let drawn = joined_corner(quad, k);
                    assert_eq!(drawn.place, at[k].map(|c| c as f32), "{quad:?}");
                    let light = [u32::from(LIGHTS[k] >> 4), u32::from(LIGHTS[k] & 15), 3];
                    assert_eq!((drawn.light, drawn.block & 63), (light, 63), "{quad:?}");
                    assert_eq!(drawn.block >> 6 & 31, quad.0[0] >> 18 & 31, "its tone and dirt");
                }
            }
        };
        let of = |places: [[usize; 2]; 4]| std::array::from_fn(|k| JoinedCorner { at: places[k], light: LIGHTS[k] });
        let places = [[0, 0], [EDGE, 0], [EDGE, EDGE], [3, EDGE]];
        for (face, plane) in (0..6).flat_map(|face| [0, 7, EDGE].map(|plane| (face, plane))) {
            let (axis, ua, va) = AXES[face / 2];
            let at = places.map(|[u, v]| {
                let mut at = [0; 3];
                [at[axis], at[ua], at[va]] = [plane, u, v];
                at
            });
            judge(Quad::joined(face, plane, 63, of(places)), at, face);
        }
        for (turns, reached) in (0..4).flat_map(|turns| [0, 0x5a5, 0xfff].map(|reached| (turns, reached))) {
            let way = Facing::of_turns(turns).expect("a quarter");
            let (axis, positive) = way.direction();
            for (y, n) in (0..EDGE).flat_map(|y| (0..EDGE).map(move |n| (y, n))) {
                let places = [[0, y], [EDGE, y], [EDGE, y + 1], [3, y + 1]];
                let at = places.map(|[along, height]| {
                    let mut at = [0, height, 0];
                    at[2 - axis] = along;
                    at[axis] = if positive { n + height - y } else { n + 1 - (height - y) };
                    at
                });
                let quad = Quad::joined_slope([y, n + usize::from(!positive)], 63, (way, reached), of(places));
                judge(quad, at, 3);
                let said = joined_vertex(quad, 0).face >> 3;
                assert_eq!(said & 0xfff, reached, "{quad:?}: what lights it");
                assert_eq!(said >> 12, (EDGE as u32) << 5, "{quad:?}: from the chunk's edge over all of it");
            }
        }
    }

    mod slants {
        //! What the picture's stages make of a slant's slope: which way it says it rises, what it is lit by, and where a beam
        //! to it ends.

        use super::*;
        use crate::world::block::Facing;

        /// Every way a slant rises, with its step.
        fn ways() -> impl Iterator<Item = (Facing, [i32; 3])> {
            (0..4).map(|turns| {
                let facing = Facing::of_turns(turns).expect("a quarter");
                let (axis, positive) = facing.direction();
                let mut step = [0; 3];
                step[axis] = if positive { 1 } else { -1 };
                (facing, step)
            })
        }

        /// Every voxel a slope can be lit from.
        const ALL: u32 = 0xfff;

        /// The slope of a slant of block 1 in the voxel `at` of its chunk, which rises toward `way` and is lit from the
        /// voxels `reached`, whole.
        fn whole(at: [usize; 3], way: Facing, reached: u32) -> Quad {
            Quad::slope(at, 1, way, reached, [Corner { light: 0, ao: 3 }; 4])
        }

        /// The same slope as the two triangles of a cut one.
        fn cut(at: [usize; 3], way: Facing, reached: u32) -> [Quad; 2] {
            let of = triangles(whole(at, way, reached));
            let cell = at.map(|c| c / 4);
            of.map(|triangle| {
                let place = |v: &Vertex| {
                    let at = [v.at[0] * 4, v.at[1] * 4 + v.rise, v.at[2] * 4];
                    std::array::from_fn(|k| at[k] as u16 - cell[k] as u16 * 256)
                };
                let [a, b, c] = triangle.each_ref().map(place);
                // The strip's second triangle runs the other way round.
                let up = |a: [u16; 3], b: [u16; 3], c: [u16; 3]| {
                    let of = [a, b, c].map(|p| p.map(f32::from));
                    normal_across(of[0], of[1], of[2])[1] > 0.0
                };
                let verts = if up(a, b, c) { [a, b, c] } else { [a, c, b] };
                let piece = Quad::slope_piece(cell, verts, 1, (way, reached), [0; 3]);
                assert_eq!(piece.facet_verts(), verts);
                assert_eq!(piece.facings(), whole(at, way, reached).facings() & !(1 << 3) | 1 << 3);
                piece
            })
        }

        /// Drawn whole and cut, a slope says that it is a slant's, which way it rises and what voxel it is in, has the shade
        /// of its own normal, and takes its crack from its own voxel; a flat top cut by the ground says none of it.
        #[test]
        fn a_slope_says_which_way_its_slant_rises() {
            for (n, (way, step)) in (0..VOLUME).step_by(5).flat_map(|n| ways().map(move |way| (n, way))) {
                let reached = (n as u32).wrapping_mul(0x9e37_79b1) >> 20;
                let (x, y, z) = local_xyz(n);
                let at = [x, y, z];
                let normal = [-step[0], 1, -step[2]].map(|c| c as f32);
                let judge = |block: u32, face: u32, p: [f32; 3]| {
                    assert_eq!(block & (INTERIOR | SLANT | FACET_SURFACE), INTERIOR | SLANT, "{at:?} {step:?}");
                    assert_eq!(uphill_of(block), step, "{at:?}");
                    assert_eq!(held_inside(p, block).map(|c| c.floor() as usize), at, "{step:?} at {p:?}");
                    assert_eq!(face & FACE_BITS, 3);
                    assert_eq!(face >> 3, reached, "{at:?} {step:?}: what lights it");
                    let down = ((4 - (block >> 21 & 4)) | block >> 24 & 1) as usize;
                    let shade = 0.5 * (FACES[0][3] + FACES[down >> 2][down & 3]);
                    assert!((shade - share_of(normal)).abs() < 1e-5, "{step:?}: {shade}");
                    assert_eq!(block & 0xffff, 1, "its block, and room for a crack");
                };
                for triangle in triangles(whole(at, way, reached)) {
                    for weight in weights() {
                        judge(triangle[2].block, triangle[2].face, within(&triangle, weight));
                    }
                }
                for quad in cut(at, way, reached) {
                    let of = [0, 1, 2].map(|id| facet_vertex(quad, id));
                    for v in &of {
                        judge(v.block, v.face, v.place);
                    }
                    let (crack, _) = facet_crack(quad, [0; 3], 0, 0);
                    assert_eq!(crack.map(|c| c.floor() as usize), at, "{step:?}: its crack");
                }
                let [a, b, c] = [[0, 64, 0], [0, 64, 64], [64, 64, 0]];
                let flat = facet_vertex(Quad::facet([0; 3], [a, b, c], 1, 3, [0; 3], true), 0);
                assert_eq!((flat.block, flat.face), (1 | FACET_SURFACE, 3), "a cut top");
            }
        }

        /// What a slope is lit by: no darker than the brighter of the voxels it opens to, over it and before it, and without a
        /// step where it meets the next course or the slope beside it.
        #[test]
        fn a_carried_light_lights_a_slope_from_over_and_before_it_without_a_step() {
            const ACROSS: [f32; 5] = [0.0, 0.2, 0.5, 0.85, 1.0];
            let corner = VoxelPos::new(-6, -6, -6);
            let at = [corner.x, corner.y, corner.z];
            let bytes = rough_grid(corner, 31, WHOLE);
            let (reach, words) = (reach_of(&bytes, at), words(&bytes));
            let level = |v: [i32; 3]| voxel_level(&words, at, v);
            let moved = |v: [i32; 3], by: [i32; 3], n: i32| [0, 1, 2].map(|k| v[k] + n * by[k]);
            let mut brighter = [0; 2];
            for (n, (way, step)) in (0..VOLUME).step_by(3).flat_map(|n| ways().map(move |way| (n, way))) {
                let (x, y, z) = local_xyz(n);
                let voxel = [x, y, z].map(|c| c as i32);
                let block = triangles(whole([x, y, z], way, ALL))[0][2].block;
                let side = [step[2].abs(), 0, step[0].abs()];
                // The point `up` of the way up the slope of `voxel` and `across` it.
                let point = |voxel: [i32; 3], up: f32, across: f32| -> [f32; 3] {
                    std::array::from_fn(|k| {
                        let within = match (k, step[k]) {
                            (1, _) | (_, 1) => up,
                            (_, 0) => across,
                            _ => 1.0 - up,
                        };
                        voxel[k] as f32 + within
                    })
                };
                let drawn = |voxel: [i32; 3], up: f32, across: f32| {
                    let odd = (0..3).fold(0, |bits, k| bits | (voxel[k] as u32 & 1) << k);
                    let block = block & !(7 << 29) | odd << 29;
                    pictured_carried(&words, &reach, at, ALL << 3 | 3, 0, block, point(voxel, up, across))
                };
                let (over, before) = (level(moved(voxel, [0, 1, 0], 1)), level(moved(voxel, step, -1)));
                brighter[usize::from(over > before)] += 1;
                for (up, across) in ACROSS.into_iter().flat_map(|up| ACROSS.map(|across| (up, across))) {
                    let lit = drawn(voxel, up, across);
                    assert!(
                        lit >= over.max(before) - 0.02,
                        "{step:?} {voxel:?} at {up} {across}: {lit} under {over}, {before}"
                    );
                }
                for part in ACROSS {
                    let next = [step[0], 1, step[2]];
                    let (a, b) = (drawn(voxel, 1.0, part), drawn(moved(voxel, next, 1), 0.0, part));
                    assert!((a - b).abs() < 0.02, "{step:?} {voxel:?}: {a} then {b} up the slope");
                    let (a, b) = (drawn(voxel, part, 1.0), drawn(moved(voxel, side, 1), part, 0.0));
                    assert!((a - b).abs() < 0.02, "{step:?} {voxel:?}: {a} then {b} along it");
                }
            }
            assert!(brighter.iter().all(|&n| n > 1000), "{brighter:?}");
        }

        /// The slopes of the course of slants from `at` on over `long` voxels, which the voxels `reached` light, joined to
        /// one quad, with its corners in the order they are seen in.
        fn course(at: [usize; 3], way: Facing, long: usize, reached: u32) -> Quad {
            let (axis, positive) = way.direction();
            let along = 2 - axis;
            let foot = [at[1], at[axis] + usize::from(!positive)];
            let corner = |[x, y]: [usize; 2]| JoinedCorner { at: [at[along] + x * long, at[1] + y], light: 0x31 };
            let [a, b, c, d] = [[0, 0], [1, 0], [1, 1], [0, 1]].map(corner);
            let seen = if (axis == 0) == positive { [a, b, c, d] } else { [a, d, c, b] };
            Quad::joined_slope(foot, 1, (way, reached), seen)
        }

        /// A course joined to one quad covers its slants' slopes, is seen from where they are, and is lit by a carried light
        /// as each of them is.
        #[test]
        fn a_joined_course_is_lit_as_its_slopes_are() {
            const LONG: usize = 5;
            let corner = VoxelPos::new(-6, -6, -6);
            let at = [corner.x, corner.y, corner.z];
            let bytes = rough_grid(corner, 31, WHOLE);
            let (reach, words) = (reach_of(&bytes, at), words(&bytes));
            let mut lit = 0;
            for (way, step) in ways() {
                let (axis, _) = way.direction();
                let along = 2 - axis;
                for (x, y, z) in (0..VOLUME).map(local_xyz).filter(|&(x, _, z)| [x, 0, z][along] + LONG <= EDGE) {
                    let first = [x, y, z];
                    let quad = course(first, way, LONG, ALL);
                    let vertices = [0, 1, 2, 3].map(|id| joined_vertex(quad, id));
                    let places = vertices.each_ref().map(|v| v.place);
                    assert!(quad.is_joined() && quad.is_built() && !quad.is_sloped() && !quad.is_ladder(), "{first:?}");
                    assert_eq!(quad.facings(), whole(first, way, ALL).facings(), "{step:?}");
                    let normal = normal_across(places[0], places[1], places[2]);
                    let outward = [-step[0], 1, -step[2]].map(|c| c as f32);
                    assert!((0..3).all(|k| normal[k] * outward[k] >= 0.0), "{step:?}: turned away, {normal:?}");
                    for nth in 0..LONG {
                        let mut voxel = first;
                        voxel[along] += nth;
                        for triangle in triangles(whole(voxel, way, ALL)) {
                            let p = within(&triangle, [0.2, 0.3, 0.5]);
                            let off: f32 = (0..3).map(|k| (p[k] - places[0][k]) * outward[k]).sum();
                            assert!(off.abs() < 1e-4, "{step:?} {voxel:?}: {off} off the plane");
                            let drawn = |block: u32, face: u32| {
                                pictured_carried(&words, &reach, at, face, (block >> 16 & 3) as usize, block, p)
                            };
                            let own = drawn(triangle[2].block, triangle[2].face);
                            let joined = drawn(vertices[0].block, vertices[0].face);
                            assert!((own - joined).abs() < 0.01, "{step:?} {voxel:?}: {own} alone, {joined} joined");
                            lit += usize::from(own > 1.0);
                        }
                    }
                }
            }
            assert!(lit > 10_000, "{lit}");
        }

        /// A point at a course's end that rounding puts on the end or past it is lit as the slope it is on is, and not
        /// as one in the voxel past it, whose own word would say what lights it: from any place to any other, in
        /// chunks odd and even and before the eye's.
        #[test]
        fn a_joined_course_is_lit_as_its_slopes_are_up_to_its_ends() {
            // What a point counted from the eye's chunk may be off by.
            const OFF: f32 = 1.0 / 8192.0;
            let mut told = 0;
            for (n, (way, step)) in (0..).zip(ways()) {
                let along = 2 - way.direction().0;
                for chunk in [-2, -1, 0, 1] {
                    let mut from_eye = [0; 3];
                    from_eye[along] = chunk;
                    let mut corner = [-6; 3];
                    corner[along] += chunk * EDGE as i32;
                    let bytes = rough_grid(VoxelPos::new(corner[0], corner[1], corner[2]), 31 + n, WHOLE);
                    let (reach, words) = (reach_of(&bytes, corner), words(&bytes));
                    for (from, to) in (0..EDGE).flat_map(|from| (from + 1..=EDGE).map(move |to| (from, to))) {
                        let mut first = [(3 * from + to) % EDGE, (from + 5 * to) % EDGE, (7 * from + to) % EDGE];
                        first[along] = from;
                        // Lit from over it and before it, and past one of its sides or neither.
                        let reached = [0x060, 0x066, 0x660][(from + to) % 3];
                        let joined = joined_corner_in(from_eye, course(first, way, to - from, reached), 0);
                        for (nth, off) in
                            [(from, 0.0), (from, -OFF), (to - 1, 1.0 + OFF), (to - 1, 1.0), ((from + to) / 2, 0.5)]
                        {
                            let mut voxel = first;
                            voxel[along] = nth;
                            let own = &triangles(whole(voxel, way, reached))[0][2];
                            let mut p = voxel.map(|c| c as f32 + 0.5);
                            p[along] = (nth as i32 + chunk * EDGE as i32) as f32 + off;
                            let drawn = |face, block| pictured_carried(&words, &reach, corner, face, 0, block, p);
                            let (own, joined) = (drawn(own.face, own.block), drawn(joined.face, joined.block));
                            assert!(
                                (own - joined).abs() < 0.02,
                                "{step:?}, {from} to {to} in chunk {chunk}, at {p:?}: {own} alone, {joined} joined"
                            );
                            told += usize::from(own > 1.0);
                        }
                    }
                }
            }
            assert!(told > 5000, "{told}");
        }

        /// The point a beam's walk to a slope ends at, a 256th out along its normal, is over the solid, wherever on it.
        #[test]
        fn a_beam_ends_over_the_slope() {
            for (way, step) in ways() {
                let quad = whole([5, 6, 7], way, ALL);
                for triangle in triangles(quad) {
                    let uphill = uphill_of(triangle[2].block);
                    let normal = [-uphill[0] as f32, 1.0, -uphill[2] as f32].map(|c| c * 0.5_f32.sqrt());
                    for weight in weights() {
                        let p = within(&triangle, weight);
                        let out: [f32; 3] = std::array::from_fn(|k| p[k] + normal[k] / 256.0);
                        let axis = if step[0] == 0 { 2 } else { 0 };
                        let far = (out[axis] - [5.0, 6.0, 7.0][axis] - 0.5) * step[axis] as f32 + 0.5;
                        let over = out[1] - 6.0 - far;
                        assert!((over - 2.0_f32.sqrt() / 256.0).abs() < 1e-4, "{step:?} at {p:?}: {over}");
                    }
                }
            }
        }
    }
}

/// A volume under open sky, each voxel as `fill` says by its place in the volume.
fn laid(fill: impl Fn([usize; 3]) -> MorkBlockId) -> LightVolume {
    let table = test_shared().table();
    let mut volume = LightVolume::new();
    volume.begin(ChunkPos::new(0, 0, 0), [&[NO_TOP; AREA]; NEIGHBOUR_COLUMNS]);
    for n in 0..NEIGHBOURS {
        let corner = neighbour_offset(n).map(|d| (d + 1) as usize * EDGE);
        let blocks = (0..VOLUME).map(|i| {
            let (x, y, z) = local_xyz(i);
            fill([corner[0] + x, corner[1] + y, corner[2] + z])
        });
        volume.lay(n, blocks, &table);
    }
    volume.flood(&table);
    volume
}

/// The facings, each with the axis it lies along and whether it points that axis's positive way.
const FACINGS: [(usize, usize, bool); 4] = [(0, 2, true), (1, 0, true), (2, 2, false), (3, 0, false)];

/// Chunk-local, where `run_against_a_wall` lays its wall along the facing's axis, and its run of
/// ladders across that axis and up.
const WALL: usize = 8;
const RUN_COLUMN: usize = 5;
const RUN_FOOT: usize = 4;
const RUN_TOP: usize = 6;

/// The horizontal axis across a ladder facing along `axis`.
fn across(axis: usize) -> usize {
    if axis == 2 { 0 } else { 2 }
}

/// A volume of a wall through it across the axis of a facing of `FACINGS`, a run of ladders of
/// that facing against it, a lamp on their side, so the wall's two sides are lit unequally, and a
/// stone beside the run's foot, which shades its panel on that side only.
fn run_against_a_wall((facing, axis, toward_wall): (usize, usize, bool)) -> LightVolume {
    let (stone, lamp, ladder) = (test_block("stone"), test_block("lamp"), test_ladder(facing));
    let away = |by: usize| if toward_wall { WALL - by } else { WALL + by };
    let across = across(axis);
    laid(|at| {
        let local = at.map(|c| c.wrapping_sub(CENTRE));
        let in_run = local[axis] == away(1) && local[across] == RUN_COLUMN;
        if at[axis] == CENTRE + WALL {
            stone
        } else if in_run && (RUN_FOOT..=RUN_TOP).contains(&local[1]) {
            ladder
        } else if local[axis] == away(1) && local[across] == RUN_COLUMN + 1 && local[1] == RUN_FOOT {
            stone
        } else if local[axis] == away(4) && local[across] == RUN_COLUMN && local[1] == RUN_FOOT {
            lamp
        } else {
            AIR
        }
    })
}

#[test]
fn a_ladder_s_panel_is_its_wall_s_face_lit_from_the_ladder_s_side() {
    let (wall, column, bottom, top) = (WALL, RUN_COLUMN, RUN_FOOT, RUN_TOP);
    for (facing, axis, toward_wall) in FACINGS {
        let ladder = test_ladder(facing);
        let across = across(axis);
        let volume = run_against_a_wall((facing, axis, toward_wall));
        let quads = meshed(&volume, 0);
        let ladders: Vec<_> = quads.iter().filter(|quad| quad.block() == ladder).collect();
        assert_eq!(ladders.len(), 4, "facing {facing}: three panels and the run's top, no cube face");
        let (near, far) = (2 * axis + usize::from(!toward_wall), 2 * axis + usize::from(toward_wall));
        let plane = |face: usize| wall + face % 2;
        for y in bottom..=top {
            let mut origin = [0; 3];
            origin[axis] = plane(near);
            origin[across] = column;
            origin[1] = y;
            let on = |face: usize, ladder_s: bool| {
                let mut at = origin;
                at[axis] = plane(face);
                quads
                    .iter()
                    .find(|quad| quad.face() == face && quad.origin() == at && quad.rungs_along().is_some() == ladder_s)
                    .copied()
                    .unwrap_or_else(|| panic!("facing {facing}: a face {face} at {at:?}"))
            };
            let (panel, wall_s, behind) = (on(near, true), on(near, false), on(far, false));
            assert_eq!(panel.block(), ladder, "facing {facing}");
            assert_eq!(panel.rungs_along(), Some(across), "facing {facing}: rungs lie across the ladder");
            let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
            assert_eq!(corners(panel), corners(wall_s), "facing {facing} y {y}: lit and shaded as its wall's face");
            if y == bottom {
                let shaded = corners(panel).iter().filter(|c| c.ao < 3).count();
                assert_eq!(shaded, 2, "facing {facing}: the foot's panel is shaded on the stone's side only");
            }
            assert!(
                corners(panel).iter().all(|c| block(c.light) > 0)
                    && corners(behind).iter().all(|c| block(c.light) == 0),
                "facing {facing} y {y}: lit from the ladder's side, not the wall's other"
            );
        }
    }
}

#[test]
fn a_run_s_top_draws_its_top_face_where_nothing_covers_it() {
    let (stone, lamp) = (test_block("stone"), test_block("lamp"));
    // Chunk-local columns against a wall at z 8: a run of facing 0 under one of facing 1, which
    // ends the first run there; and a run under stone, which covers its top. A lamp above them
    // lights each top's voxel above brighter than the top's own, so a top lit from the wrong one
    // shows. `stone_at` puts stone in place of a ladder, whose top face is the top's twin.
    let (under_another, covered) = (3, 6);
    let scene = |stone_at: Option<usize>| {
        laid(move |at| {
            let [x, y, z] = at.map(|c| c.wrapping_sub(CENTRE));
            match (x, y, z) {
                (_, _, 8) => stone,
                (x, y, 7) if x == under_another && Some(y) == stone_at => stone,
                (x, 2..=4, 7) if x == under_another || x == covered => test_ladder(0),
                (x, 5, 7) if x == under_another => test_ladder(1),
                (x, 5, 7) if x == covered => stone,
                (x, 7, 5) if x == under_another => lamp,
                _ => AIR,
            }
        })
    };
    let volume = scene(None);
    let quads = meshed(&volume, 0);
    let tops: Vec<_> = quads.iter().filter(|quad| quad.rungs_along().is_some() && quad.face() == 3).collect();
    let at = |x: usize, y: usize| tops.iter().find(|quad| quad.origin() == [x, y, 7]).copied().copied();
    let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
    for (y, facing, along) in [(5, 0, 0), (6, 1, 2)] {
        let top = at(under_another, y).unwrap_or_else(|| panic!("the run of facing {facing} ends with its top"));
        assert_eq!((top.block(), top.rungs_along()), (test_ladder(facing), Some(along)));
        let [own, above] =
            [y - 1, y].map(|y| volume.light(volume_index(CENTRE + under_another, CENTRE + y, CENTRE + 7)));
        assert_ne!(own, above, "the top's voxel and the one above it are lit unequally");
        let twin = meshed(&scene(Some(y - 1)), 0);
        let stone_s = twin
            .iter()
            .find(|quad| quad.face() == 3 && quad.origin() == [under_another, y, 7] && quad.block() == stone)
            .copied()
            .unwrap_or_else(|| panic!("the stone in place of the top's voxel shows its top at y {y}"));
        assert_eq!(corners(top), corners(stone_s), "y {y}: lit and shaded as a cube's top from the voxel above");
    }
    assert!(at(covered, 5).is_none(), "a top under stone is hidden");
    assert_eq!(tops.len(), 2, "no top inside a run: {tops:?}");
}

#[test]
fn a_ladder_across_a_chunk_s_side_is_drawn_as_one_within_a_chunk() {
    let (stone, lamp) = (test_block("stone"), test_block("lamp"));
    // In the chunk at the origin's coordinates: a run of facing 0 against a wall at z 8 from y 14
    // to the chunk above's y 1, one that ends at the chunk's top, its voxel above lit by a lamp
    // in the chunk above, and a ladder of facing 1 whose wall is the chunk at +x's.
    let (crossing, ending) = (5, 9);
    let world = |[x, y, z]: [usize; 3]| match (x, y, z) {
        (_, _, 8) | (16, _, 3) => stone,
        (x, 14..=17, 7) if x == crossing => test_ladder(0),
        (x, 12..=15, 7) if x == ending => test_ladder(0),
        (x, 18, 5) if x == ending => lamp,
        (15, 10, 3) => test_ladder(1),
        _ => AIR,
    };
    let chunk =
        |offset: [usize; 3]| laid(move |at| world(std::array::from_fn(|k| (at[k] + offset[k]).wrapping_sub(CENTRE))));
    let volume = chunk([0; 3]);
    let quads = meshed(&volume, 0);
    let ladder_s = |quads: &[Quad], face: usize, origin: [usize; 3]| {
        quads
            .iter()
            .find(|quad| quad.rungs_along().is_some() && quad.face() == face && quad.origin() == origin)
            .copied()
    };
    assert!(ladder_s(&quads, 4, [crossing, 15, 8]).is_some(), "the crossing run's panel up to the chunk's top");
    assert!(ladder_s(&quads, 3, [crossing, 16, 7]).is_none(), "and no top where it goes on above");
    let top = ladder_s(&quads, 3, [ending, EDGE, 7]).expect("the run ending at the chunk's top has its top");
    let [own, above] = [15, 16].map(|y| volume.light(volume_index(CENTRE + ending, CENTRE + y, CENTRE + 7)));
    assert!(block(above) > block(own), "the voxel above, in the chunk above, is the brighter");
    assert!((0..4).all(|k| block(top.corner(k).light) >= block(above)), "the top is lit from the voxel above");
    let above_s = meshed(&chunk([0, EDGE, 0]), 0);
    assert!(ladder_s(&above_s, 4, [crossing, 1, 8]).is_some(), "the chunk above draws the run on");
    assert!(ladder_s(&above_s, 3, [crossing, 2, 7]).is_some(), "up to its top");
    assert!(above_s.iter().all(|quad| quad.origin()[0] != ending || quad.rungs_along().is_none()), "{above_s:?}");
    // The panel on a wall in the chunk at +x stands on the chunk's side, as that wall's face.
    let panel = ladder_s(&quads, 0, [EDGE, 10, 3]).expect("a panel on the chunk's side");
    let beside = meshed(&chunk([EDGE, 0, 0]), 0);
    let wall_s = beside.iter().find(|quad| quad.face() == 0 && quad.origin() == [0, 10, 3]).copied();
    let corners = |quad: Quad| (0..4).map(|k| quad.corner(k)).collect::<Vec<_>>();
    assert_eq!(wall_s.map(corners), Some(corners(panel)), "lit and shaded as its wall's face");
}

#[test]
fn a_lone_ladder_has_faces_and_a_coarse_mesh_takes_it_as_air() {
    let stone = test_block("stone");
    let ladder_at = [CENTRE + 5, CENTRE + 1, CENTRE + 5];
    let lone = laid(|at| if at == ladder_at { test_ladder(0) } else { AIR });
    assert!(Mesher::has_faces(&lone, &Slopes::default()), "its panel and its top");
    assert_eq!(meshed(&lone, 0).len(), 2);
    for level in 1..=COARSE_LEVELS {
        assert!(meshed(&lone, level).is_empty(), "level {level}: no cell is drawn for a ladder");
    }
    // Stone below the ladder in its cell at every coarse level: the cell is drawn as the stone,
    // though the ladder is its topmost block.
    let on_stone = laid(|at| match at {
        _ if at == ladder_at => test_ladder(0),
        [x, y, z] if [x, y + 1, z] == ladder_at => stone,
        _ => AIR,
    });
    for level in 1..=COARSE_LEVELS {
        let quads = meshed(&on_stone, level);
        assert!(!quads.is_empty() && quads.iter().all(|quad| quad.block() == stone), "level {level}: {quads:?}");
    }
}

#[test]
fn a_mesh_s_ladders_come_after_its_other_quads_and_page_apart() {
    for facing in FACINGS {
        let quads = meshed(&run_against_a_wall(facing), 0);
        let first = quads.iter().position(|quad| quad.is_ladder()).expect("the run's faces");
        assert!(first > 0 && quads[first..].iter().all(|quad| quad.is_ladder()), "facing {}: ladders last", facing.0);
        for page in paged(&quads) {
            let ladders =
                page_header(ChunkPos::new(0, 0, 0), PageKind::of(page), page)[3].cast_unsigned() & PAGE_LADDERS != 0;
            assert!(page.iter().all(|quad| quad.is_ladder() == ladders), "facing {}: {page:?}", facing.0);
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
    // A round trip alone would let both Rust sides move while the shader still reads the old
    // layout: the words are pinned, and read back through the vertex stage's copy too.
    let read =
        |quad: Quad, ladders: bool| (0..4).map(|id| carried_picture::vertex(quad, id, ladders)).collect::<Vec<_>>();
    // A face of every voxel and coarse ones, of +z: its strip's vertices are corners 1, 2, 0, 3.
    for level in 0..=COARSE_LEVELS {
        let edge = 1 << level;
        let quad = Quad::new(Grid::coarse(level), [12, 4, 8], 5, 44, corners);
        assert_eq!(quad.0, [0x3182_c84c, 0x5000_0000 | level as u32, 0x007a_01f3, 0]);
        let made = (quad.origin(), quad.face(), quad.size(), quad.block(), quad.level());
        assert_eq!(made, ([12, 4, 8 + edge], 5, (edge, edge), 44, level));
        assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
        assert_eq!(quad.rungs_along(), None);
        for (vertex, k) in read(quad, false).into_iter().zip([1, 2, 0, 3]) {
            let mut at = quad.origin();
            at[0] += if k == 1 || k == 2 { edge } else { 0 };
            at[1] += if k >= 2 { edge } else { 0 };
            let corner = corners[k];
            assert_eq!(vertex.at, at.map(|c| c as u32 * 16), "level {level} corner {k}");
            let light = [sky(corner.light), block(corner.light), corner.ao].map(u32::from);
            assert_eq!(vertex.light, light, "level {level} corner {k}");
            let said = (vertex.face, vertex.block & 63, carried_picture::coarse_of(vertex.block));
            assert_eq!(said, (5, 44, level as u32));
        }
    }
    // A sloped top and two risers over the voxel (12, 4, 8). Their vertices are the corners their
    // strip takes, turned by one for `Anti`, each on the lattice at its corner, its rise apart.
    let voxel = [12, 4, 8];
    let model = |diagonal| Slope { rises: [0, 16, 32, 64], diagonal };
    let sloped = [
        (Quad::top(voxel, 44, model(Diagonal::Main), corners), [0x3182_c84c, 0xb410_0800], 3, [1, 2, 0, 3]),
        (Quad::top(voxel, 44, model(Diagonal::Anti), corners), [0xb182_c84c, 0xb410_0800], 3, [2, 3, 1, 0]),
        (Quad::riser(voxel, 1, 44, [16, 64], corners), [0x3182_c84c, 0x9010_0800], 1, [1, 2, 0, 3]),
        (Quad::riser(voxel, 4, 44, [16, 64], corners), [0x3182_c84c, 0xc210_0000], 4, [3, 2, 0, 1]),
    ];
    // Each corner's offset across and its rise, in the quad's corner order.
    let across = |face, k: usize| {
        let (u, v) = ([0, 1, 1, 0][k], [0, 0, 1, 1][k]);
        match face {
            3 => ([v, 0, u], [0, 16, 64, 32][k]),
            1 => ([1, 0, v], [0, 16, 64, 0][k]),
            _ => ([u, 0, 0], [0, 0, 64, 16][k]),
        }
    };
    for (quad, [shape, field], face, strip) in sloped {
        assert_eq!(quad.0, [shape, field, 0x007a_01f3, 0], "{quad:?}");
        assert_eq!((quad.face(), quad.size(), quad.block(), quad.level()), (face, (1, 1), 44, 0), "{quad:?}");
        assert_eq!((0..4).map(|k| quad.corner(k)).collect::<Vec<_>>(), corners);
        for (vertex, k) in read(quad, false).into_iter().zip(strip) {
            let (offset, rise) = across(face, k);
            let at: [u32; 3] = std::array::from_fn(|axis| (voxel[axis] + offset[axis]) as u32 * 16);
            let corner = corners[k];
            assert_eq!((vertex.at, vertex.rise), (at, rise), "face {face} corner {k}");
            let light = [sky(corner.light), block(corner.light), corner.ao].map(u32::from);
            // Above the facing an interior's face holds its shade.
            assert_eq!((vertex.light, vertex.face & 7), (light, face as u32), "face {face} corner {k}");
        }
    }
    // A riser is seen from the side it faces, a top from above and from where it tilts.
    assert_eq!(sloped[2].0.facings(), 1 << 1);
    assert_eq!(sloped[3].0.facings(), 1 << 4);
    // Falling toward -x and -z.
    assert_eq!(sloped[0].0.facings(), 1 << 3 | 1 << 0 | 1 << 4);
    // A ladder's face keeps the rest as it was, and says the axis its rungs lie along and the
    // sides it is joined on. A panel, of -z or +z, lies on the side of its voxel opposite its
    // face; a top, of +y, on its face's.
    let voxel = [13, 4, 9];
    for (face, origin) in [(4, [13, 4, 10]), (5, [13, 4, 9]), (3, [13, 5, 9])] {
        let plain = Quad::new(Grid::FINE, voxel, face, 44, corners);
        for (shape, along, bits) in [(MORK_SHAPE_LADDER_FIRST, 0, 0b0100), (MORK_SHAPE_LADDER_FIRST + 1, 2, 0b1100)] {
            let facing = Facing::of_shape(shape).expect("a ladder's shape");
            for (joined, joined_bits) in [([false, false], 0), ([true, false], 0x10), ([false, true], 0x20)] {
                let ladder = plain.of_ladder(facing, joined);
                assert_eq!(ladder.0, [plain.0[0], plain.0[1] | bits | joined_bits, plain.0[2], 0]);
                assert_eq!(ladder.rungs_along(), Some(along));
                let made = (ladder.origin(), ladder.face(), ladder.size(), ladder.block(), ladder.level());
                assert_eq!(made, (origin, face, (1, 1), 44, 0));
                for vertex in read(ladder, true) {
                    let axis = face / 2;
                    let gap = match (axis, face % 2) {
                        (1, _) => 0,
                        (_, 1) => 1,
                        _ => -1,
                    };
                    assert_eq!(vertex.at[axis], (origin[axis] as u32 * 16).wrapping_add_signed(gap), "{ladder:?}");
                    // Rungs along z, joined low, joined high, and the voxel's parity across.
                    let told = [along == 2, joined[0], joined[1], true].map(u32::from);
                    assert_eq!([24, 25, 26, 27].map(|bit| vertex.block >> bit & 1), told, "{ladder:?}");
                    assert_eq!(carried_picture::coarse_of(vertex.block), 0);
                }
            }
        }
    }
}
