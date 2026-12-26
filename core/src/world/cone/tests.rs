use super::*;
use crate::content::tests_support::{test_block, test_shared};
use crate::world::block::AIR;
use crate::world::coords::AREA;
use crate::world::light::NO_TOP;

fn mix(x: i32, y: i32, z: i32) -> u32 {
    let h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
    let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h ^ h >> 12
}

/// A cone of the longest range and widest angle, so every point of the box is in it.
pub(crate) const WIDEST: ConeContent =
    ConeContent { half_angle_degrees: MAX_CONE_HALF_ANGLE_DEGREES, range_m: MAX_CONE_RANGE_M };

/// A beam of `cone` from the eye `eye` voxels from frame `frame`'s corner, looking along +z.
fn beam(cone: ConeContent, frame: ChunkPos, eye: [f32; 3]) -> Beam {
    let at = MorkPosition { chunk: [frame.x, frame.y, frame.z], offset: eye.map(|at| at / VOXELS_PER_METRE as f32) };
    Beam::new(cone, MAX_LIGHT_LEVEL, &at, 0, 0)
}

const MAX_LIGHT_LEVEL: u8 = crate::world::light::MAX_LIGHT;

#[test]
fn a_cone_lights_inside_its_angle_and_range_falling_to_nothing_at_the_range() {
    let cone = ConeContent { half_angle_degrees: 30, range_m: 10 };
    let lit = beam(cone, ChunkPos::new(0, 0, 0), [8.5, 8.5, 8.5]);
    let open = |_: VoxelPos| false;
    assert_eq!(lit.light_at([8.5, 8.5, 8.5], open), 15, "at the eye");
    // Along the look, 10 of the 20 voxels it reaches: half the level, rounded down.
    assert_eq!(lit.light_at([8.5, 8.5, 18.5], open), 7);
    assert_eq!(lit.light_at([8.5, 8.5, 28.0], open), 0, "past the last whole level");
    assert_eq!(lit.light_at([8.5, 8.5, 29.0], open), 0, "at the range");
    // 5 voxels to the side at 10 along is 26.6 degrees off the look, 6 is 31.
    assert!(lit.light_at([13.5, 8.5, 18.5], open) > 0, "inside the angle");
    assert_eq!(lit.light_at([14.5, 8.5, 18.5], open), 0, "outside the angle");
    assert_eq!(lit.light_at([8.5, 8.5, 0.5], open), 0, "behind the eye");
}

#[test]
fn the_look_turns_with_yaw_and_pitch_as_an_actors_does() {
    let at = MorkPosition { chunk: [0, 0, 0], offset: [4.0; 3] };
    let quarter = crate::movement::YAW_STEPS / 4;
    let turned = Beam::new(WIDEST, 15, &at, u16::try_from(quarter).expect("a yaw"), 0);
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(close(turned.look, [1.0, 0.0, 0.0]), "a quarter turn faces +x: {:?}", turned.look);
    let up = Beam::new(WIDEST, 15, &at, 0, i16::try_from(quarter).expect("a pitch"));
    assert!(close(up.look, [0.0, 1.0, 0.0]), "straight up: {:?}", up.look);
    assert_eq!(turned.eye, [8.0; 3], "the eye in voxels of its chunk");
}

#[test]
fn a_voxel_in_the_way_shadows_what_lies_behind_it_and_a_face_toward_the_eye_is_lit() {
    let lit = beam(WIDEST, ChunkPos::new(-1, 0, 0), [8.5, 8.5, 8.5]);
    // A wall at z = 12, in the world's voxels of the frame starting at x = -16.
    let wall = |v: VoxelPos| v.z == 12;
    assert_eq!(lit.light_at([8.5, 8.5, 13.5], wall), 0, "behind the wall");
    assert!(lit.light_at([8.5, 8.5, 12.0], wall) > 0, "the wall's face toward the eye");
    assert!(lit.light_at([3.2, 6.0, 12.0], wall) > 0, "the face, off the look");
    // From the other side, looking back along -z at its face at z = 13.
    let from = MorkPosition { chunk: [-1, 0, 0], offset: [4.25, 4.25, 9.25] };
    let half_turn = u16::try_from(crate::movement::YAW_STEPS / 2).expect("a yaw");
    let back = Beam::new(WIDEST, MAX_LIGHT_LEVEL, &from, half_turn, 0);
    assert!(back.light_at([8.5, 8.5, 13.0], wall) > 0, "the far face, from beyond");
    assert_eq!(back.light_at([8.5, 8.5, 11.5], wall), 0);
    let buried = |v: VoxelPos| v == VoxelPos::new(-8, 8, 8);
    assert_eq!(lit.light_at([8.5, 8.5, 10.5], buried), 0, "an eye in an opaque voxel lights nothing");
}

/// A world of open regions and rocky ones, a quarter of a rocky region's voxels opaque, so that
/// walks cross both clear blocks and occupied ones and are both lit and shadowed; and a box of it
/// centred on `centre`, laid from every chunk it meets.
pub(crate) fn world_opaque(v: VoxelPos) -> bool {
    mix(v.x >> 3, v.y >> 3, v.z >> 3).is_multiple_of(3) && mix(v.x, v.y, v.z).is_multiple_of(4)
}

pub(crate) fn built(centre: VoxelPos) -> Vec<u32> {
    built_of(centre, world_opaque)
}

/// A box centred on `centre` of the world where `opaque` says so.
pub(crate) fn built_of(centre: VoxelPos, world_opaque: impl Fn(VoxelPos) -> bool) -> Vec<u32> {
    let table = test_shared().table();
    let stone = test_block("stone");
    let mut words = vec![0xdead_beef; BEAM_BOX_WORDS];
    let tops = [NO_TOP; AREA];
    let mut writer = OpacityBoxWriter::begin(&mut words, centre, [&tops; BEAM_BOX_COLUMNS]);
    let first = beam_box_origin(centre).chunk();
    for n in 0..BEAM_BOX_CHUNKS {
        let [dx, dy, dz] = beam_box_chunk_offset(n).map(|d| i32::try_from(d).expect("a few chunks"));
        let chunk = ChunkPos::new(first.x + dx, first.y + dy, first.z + dz);
        writer.lay(n, |i| if world_opaque(chunk.voxel(i)) { stone } else { AIR }, &table);
    }
    writer.finish();
    words
}

#[test]
fn the_box_holds_the_world_around_its_centre_and_a_block_is_marked_where_any_of_it_is_opaque() {
    let centre = VoxelPos::new(-20, 37, 5);
    let words = built(centre);
    let origin = beam_box_origin(centre);
    let lit = OpacityBox { words: &words, centre };
    for y in 0..BEAM_BOX_SIDE {
        for z in 0..BEAM_BOX_SIDE {
            for x in 0..BEAM_BOX_SIDE {
                let v = [x, y, z].map(|at| i32::try_from(at).expect("a box"));
                let world = VoxelPos::new(origin.x + v[0], origin.y + v[1], origin.z + v[2]);
                assert_eq!(lit.opaque([x, y, z]), world_opaque(world), "at {world:?}");
            }
        }
    }
    for by in 0..BEAM_BLOCKS_A_SIDE {
        for bz in 0..BEAM_BLOCKS_A_SIDE {
            for bx in 0..BEAM_BLOCKS_A_SIDE {
                let any = (0..BLOCK_VOXELS).any(|i| {
                    let (x, y, z) = (i % BEAM_BLOCK, i / (BEAM_BLOCK * BEAM_BLOCK), i / BEAM_BLOCK % BEAM_BLOCK);
                    lit.opaque([bx * BEAM_BLOCK + x, by * BEAM_BLOCK + y, bz * BEAM_BLOCK + z])
                });
                assert_eq!(lit.block_opaque([bx, by, bz]), any, "block {bx} {by} {bz}");
            }
        }
    }
}

/// Read the writer's words in shader order, not through the core's own addressing functions.
/// `the_shaders_declarations_are_the_copy_here` and `the_shaders_walk_is_the_copy_here` pin the
/// GLSL for these reads in `shader_clear`, including the boundary between the two levels.
/// Unlike a ray, visit every voxel, even in blocks the shader would skip.
#[test]
fn the_shader_finds_each_voxel_and_block_in_the_published_words() {
    let centre = VoxelPos::new(-20, 37, 5);
    let words = built(centre);
    let lit = OpacityBox { words: &words, centre };
    for y in 0..BEAM_BOX_SIDE {
        for z in 0..BEAM_BOX_SIDE {
            for x in 0..BEAM_BOX_SIDE {
                let voxel = [x, y, z];
                let at = voxel.map(|axis| i32::try_from(axis).expect("a box"));
                let (block, coarse) = shader_block(&words, 0, at);
                assert_eq!(coarse, lit.block_opaque(voxel.map(|axis| axis / BEAM_BLOCK)), "block at {voxel:?}");
                let sub_bits = shader_sub_bits(&words, 0, block, at);
                assert_eq!(shader_opaque(sub_bits, at), lit.opaque(voxel), "voxel {voxel:?}");
            }
        }
    }
}

#[test]
fn a_chunk_not_laid_is_what_its_column_tops_make_it() {
    let table = test_shared().table();
    let centre = VoxelPos::new(0, 0, 0);
    let mut words = vec![0; BEAM_BOX_WORDS];
    let mut tops = [NO_TOP; AREA];
    tops[3] = -2;
    let open = [NO_TOP; AREA];
    let first = beam_box_origin(centre).chunk();
    // The column of chunk column (0, 0) has one voxel column whose top is -2; the rest are open.
    let columns = std::array::from_fn(|c| {
        let (dx, dz) = (c % BEAM_BOX_CHUNKS_A_SIDE, c / BEAM_BOX_CHUNKS_A_SIDE);
        if (first.x + dx as i32, first.z + dz as i32) == (0, 0) { &tops } else { &open }
    });
    let mut writer = OpacityBoxWriter::begin(&mut words, centre, columns);
    // The chunk at the centre is laid: open, whatever its tops say.
    let n = beam_box_chunk((0 - first.x) as usize, (0 - first.y) as usize, (0 - first.z) as usize);
    writer.lay(n, |_| AIR, &table);
    writer.finish();
    let lit = OpacityBox { words: &words, centre };
    let at = |v: VoxelPos| {
        let origin = beam_box_origin(centre);
        [v.x - origin.x, v.y - origin.y, v.z - origin.z].map(|at| usize::try_from(at).expect("in the box"))
    };
    assert!(lit.opaque(at(VoxelPos::new(3, -2, 0))), "under the top, in a chunk not laid");
    assert!(lit.opaque(at(VoxelPos::new(3, -40, 0))));
    assert!(!lit.opaque(at(VoxelPos::new(3, -1, 0))), "over it");
    assert!(!lit.opaque(at(VoxelPos::new(3, 0, 0))), "in the chunk laid");
    assert!(!lit.opaque(at(VoxelPos::new(4, -2, 0))), "another column");
}

#[test]
fn walking_the_box_gives_what_walking_the_world_does_from_any_eye_in_its_centre_voxel() {
    let mut seed = 1u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 7, 11);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let (mut lit, mut shadowed) = (0, 0);
    for (frame, centre) in [
        (ChunkPos::new(0, 0, 0), [5, 9, 2]),
        (ChunkPos::new(-3, 2, 7), [15, 0, 8]),
        (ChunkPos::new(1, -1, -1), [0, 15, 15]),
    ] {
        let world = VoxelPos::new(frame.x * 16 + centre[0], frame.y * 16 + centre[1], frame.z * 16 + centre[2]);
        let words = built(world);
        let held = OpacityBox { words: &words, centre: world };
        for _ in 0..40 {
            let eye: [f32; 3] = std::array::from_fn(|axis| centre[axis] as f32 + next());
            let lighted = beam(WIDEST, frame, eye);
            let reach = BEAM_REACH as f32 - 1.0;
            // Voxel centres, and points on a voxel's faces and corners, every way from the eye.
            for _ in 0..400 {
                let snap = (next() * 3.0) as u8;
                let point: [f32; 3] = std::array::from_fn(|axis| {
                    let at = eye[axis] + (next() * 2.0 - 1.0) * reach;
                    match snap {
                        0 => at.floor() + 0.5,
                        1 if axis == 0 => at.round(),
                        _ => at,
                    }
                });
                let sim = lighted.light_at(point, world_opaque);
                assert_eq!(held.light_at(&lighted, point), sim, "eye {eye:?} point {point:?}");
                if lighted.reach(point).is_some_and(|level| level >= 1.0) {
                    if sim > 0 { lit += 1 } else { shadowed += 1 }
                }
            }
            // Along the axes and the diagonals, where steps tie.
            for d in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]] {
                for length in [3.0, 11.0, 27.0] {
                    let point = std::array::from_fn(|axis| centre[axis] as f32 + 0.5 + d[axis] * length);
                    let tied = beam(WIDEST, frame, centre.map(|at| at as f32 + 0.5));
                    assert_eq!(held.light_at(&tied, point), tied.light_at(point, world_opaque), "to {point:?}");
                }
            }
        }
    }
    assert!(lit > 100 && shadowed > 100, "both lit and shadowed points were tried: {lit} lit, {shadowed} shadowed");
}

#[test]
fn a_walk_through_open_air_crosses_it_a_block_at_a_time() {
    let centre = VoxelPos::new(0, 0, 0);
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    OpacityBoxWriter::begin(&mut words, centre, [&open; BEAM_BOX_COLUMNS]).finish();
    let held = OpacityBox { words: &words, centre };
    let lighted = beam(WIDEST, ChunkPos::new(0, 0, 0), [0.5, 0.5, 0.5]);
    assert_eq!(held.light_at(&lighted, [0.5, 0.5, 30.5]), lighted.light_at([0.5, 0.5, 30.5], |_| false));
    // One opaque voxel at the far end of the line, in a block the walk then steps through.
    let at = voxel_bit(BEAM_REACH, BEAM_REACH, BEAM_REACH + 30);
    words[at / 32] |= 1 << (at % 32);
    OpacityBoxWriter { words: &mut words, origin: beam_box_origin(centre) }.finish();
    let held = OpacityBox { words: &words, centre };
    let wall = |v: VoxelPos| v == VoxelPos::new(0, 0, 30);
    assert_eq!(held.light_at(&lighted, [0.5, 0.5, 31.5]), 0);
    assert_eq!(lighted.light_at([0.5, 0.5, 31.5], wall), 0);
    assert!(held.light_at(&lighted, [0.5, 0.5, 29.5]) > 0);
}

/// A diagonal from a voxel's middle crosses x and y faces at once, where the walk steps y first:
/// leaving a clear block at its corner, the box's walk takes the same voxel, which shadows here.
#[test]
fn a_tie_at_a_blocks_corner_is_stepped_as_the_world_walk_steps_it() {
    let centre = VoxelPos::new(0, 0, 0);
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    let writer = OpacityBoxWriter::begin(&mut words, centre, [&open; BEAM_BOX_COLUMNS]);
    // The voxel y-first enters as it leaves the eye's block, which x-first would pass by.
    let tied = VoxelPos::new(2, 3, 0);
    let origin = beam_box_origin(centre);
    let at = voxel_bit(
        usize::try_from(tied.x - origin.x).expect("in the box"),
        usize::try_from(tied.y - origin.y).expect("in the box"),
        usize::try_from(tied.z - origin.z).expect("in the box"),
    );
    writer.words[at / 32] |= 1 << (at % 32);
    writer.finish();
    let held = OpacityBox { words: &words, centre };
    // Looking along +x, so the diagonal is inside the cone.
    let eye = MorkPosition { chunk: [0, 0, 0], offset: [0.25; 3] };
    let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
    let lighted = Beam::new(WIDEST, MAX_LIGHT_LEVEL, &eye, quarter, 0);
    let point = [5.5, 5.5, 0.5];
    assert_eq!(lighted.light_at(point, |v| v == tied), 0, "the world's walk enters it");
    assert_eq!(held.light_at(&lighted, point), 0);
    assert!(lighted.light_at(point, |v| v == VoxelPos::new(3, 2, 0)) > 0, "and passes the voxel x-first enters");
}

/// An occupied 4-voxel block whose 2-voxel sub-block along the walk is empty is crossed by the
/// 2-voxel middle level, and a diagonal tie leaving that sub-block takes the highest axis first.
#[test]
fn a_tie_at_a_sub_blocks_corner_inside_an_occupied_block_matches_the_world_walk() {
    let centre = VoxelPos::new(0, 0, 0);
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    let writer = OpacityBoxWriter::begin(&mut words, centre, [&open; BEAM_BOX_COLUMNS]);
    let origin = beam_box_origin(centre);
    let mut set = |v: VoxelPos| {
        let at = voxel_bit(
            usize::try_from(v.x - origin.x).expect("in the box"),
            usize::try_from(v.y - origin.y).expect("in the box"),
            usize::try_from(v.z - origin.z).expect("in the box"),
        );
        writer.words[at / 32] |= 1 << (at % 32);
    };
    // `centre` is at box (41, 41, 41) in 4-block (10, 10, 10) [40..44)^3, 2-sub-block [40..42)^3.
    // Put an opaque voxel in another 2-sub-block of the same 4-block so the 4-block is occupied
    // while the eye's 2-sub-block stays empty, and put a tied blocker at the y-first exit of that
    // 2-sub-block: voxel (0, 1, 0) -> box (41, 42, 41).
    let sibling = VoxelPos::new(2, 0, 2);
    let tied = VoxelPos::new(0, 1, 0);
    set(sibling);
    set(tied);
    writer.finish();
    let held = OpacityBox { words: &words, centre };
    assert!(held.block_opaque([BEAM_REACH / BEAM_BLOCK; 3]), "the eye's 4-block is occupied");
    assert_eq!(held.sub_bits([BEAM_REACH; 3]), 0, "the eye's 2-sub-block is empty");
    let eye = MorkPosition { chunk: [0, 0, 0], offset: [0.25; 3] };
    let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
    let lighted = Beam::new(WIDEST, MAX_LIGHT_LEVEL, &eye, quarter, 0);
    let point = [5.5, 5.5, 0.5];
    let opaque = |v: VoxelPos| v == sibling || v == tied;
    assert_eq!(lighted.light_at(point, opaque), 0, "the world's walk enters the y-first exit");
    assert_eq!(held.light_at(&lighted, point), 0);
    // Without the y-first blocker, the walk crosses the empty 2-sub-block and stays clear.
    let mut words_clear = vec![0; BEAM_BOX_WORDS];
    let w2 = OpacityBoxWriter::begin(&mut words_clear, centre, [&open; BEAM_BOX_COLUMNS]);
    let at = voxel_bit(
        usize::try_from(sibling.x - origin.x).expect("in the box"),
        usize::try_from(sibling.y - origin.y).expect("in the box"),
        usize::try_from(sibling.z - origin.z).expect("in the box"),
    );
    w2.words[at / 32] |= 1 << (at % 32);
    w2.finish();
    let held_clear = OpacityBox { words: &words_clear, centre };
    assert_eq!(held_clear.light_at(&lighted, point), lighted.light_at(point, |v| v == sibling));
    assert!(held_clear.light_at(&lighted, point) > 0);
}

#[test]
fn line_of_sight_clear_agrees_with_beam_light_at_on_cases_ends_and_ties() {
    // Wall and face cases.
    let frame = ChunkPos::new(-1, 0, 0);
    let eye = [8.5, 8.5, 8.5];
    let lit = beam(WIDEST, frame, eye);
    let wall = |v: VoxelPos| v.z == 12;
    for point in [[8.5, 8.5, 13.5], [8.5, 8.5, 12.0], [3.2, 6.0, 12.0], [8.5, 8.5, 8.5]] {
        assert_eq!(
            line_of_sight_clear(frame, eye, point, wall),
            lit.light_at(point, wall) > 0,
            "wall case at {point:?}"
        );
    }

    // Segment ends: same point, opaque start, opaque end, face toward eye.
    let origin = ChunkPos::new(0, 0, 0);
    assert!(line_of_sight_clear(origin, [2.5, 2.5, 2.5], [2.5, 2.5, 2.5], |_| false));
    assert!(!line_of_sight_clear(origin, [2.5, 2.5, 2.5], [2.5, 2.5, 2.5], |v| v == VoxelPos::new(2, 2, 2)));
    assert!(!line_of_sight_clear(origin, [2.5, 2.5, 2.5], [2.5, 2.5, 5.5], |v| v == VoxelPos::new(2, 2, 2)));
    assert!(!line_of_sight_clear(origin, [2.5, 2.5, 2.5], [2.5, 2.5, 5.5], |v| v == VoxelPos::new(2, 2, 5)));
    assert!(line_of_sight_clear(origin, [2.5, 2.5, 2.5], [2.5, 2.5, 5.0], |v| v == VoxelPos::new(2, 2, 5)));

    // Axis tie: highest axis (y) stepped first, agreeing with Beam::light_at.
    let tied = VoxelPos::new(2, 3, 0);
    let bypassed = VoxelPos::new(3, 2, 0);
    let eye_tie = [0.5, 0.5, 0.5];
    let end_tie = [5.5, 5.5, 0.5];
    let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("a yaw");
    let beam_tie =
        Beam::new(WIDEST, MAX_LIGHT_LEVEL, &MorkPosition { chunk: [0, 0, 0], offset: [0.25; 3] }, quarter, 0);
    assert!(!line_of_sight_clear(origin, eye_tie, end_tie, |v| v == tied));
    assert_eq!(
        line_of_sight_clear(origin, eye_tie, end_tie, |v| v == tied),
        beam_tie.light_at(end_tie, |v| v == tied) > 0
    );
    assert!(line_of_sight_clear(origin, eye_tie, end_tie, |v| v == bypassed));
    assert_eq!(
        line_of_sight_clear(origin, eye_tie, end_tie, |v| v == bypassed),
        beam_tie.light_at(end_tie, |v| v == bypassed) > 0
    );

    // Random segments in the rocky world: agrees with Beam::light_at wherever the cone reaches >= 1.
    let mut seed = 42u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 7, 11);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let (mut clear_count, mut blocked_count) = (0, 0);
    for (sample_frame, centre) in [
        (ChunkPos::new(0, 0, 0), [5, 9, 2]),
        (ChunkPos::new(-3, 2, 7), [15, 0, 8]),
        (ChunkPos::new(1, -1, -1), [0, 15, 15]),
    ] {
        let sample_eye: [f32; 3] = std::array::from_fn(|axis| centre[axis] as f32 + 0.5);
        let sample_lit = beam(WIDEST, sample_frame, sample_eye);
        for _ in 0..200 {
            let point: [f32; 3] = std::array::from_fn(|axis| sample_eye[axis] + (next() * 2.0 - 1.0) * 12.0);
            if sample_lit.reach(point).is_some_and(|level| level >= 1.0) {
                let clear = line_of_sight_clear(sample_frame, sample_eye, point, world_opaque);
                assert_eq!(clear, sample_lit.light_at(point, world_opaque) > 0, "point {point:?}");
                if clear { clear_count += 1 } else { blocked_count += 1 }
            }
        }
    }
    assert!(clear_count > 10 && blocked_count > 10, "{clear_count} clear, {blocked_count} blocked");
}

/// A box with the given voxels opaque, its coarse level set from them.
fn box_of(opaque: &[[usize; 3]]) -> Vec<u32> {
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    let writer = OpacityBoxWriter::begin(&mut words, VoxelPos::new(0, 0, 0), [&open; BEAM_BOX_COLUMNS]);
    for &[x, y, z] in opaque {
        let at = voxel_bit(x, y, z);
        writer.words[at / 32] |= 1 << (at % 32);
    }
    writer.finish();
    words
}

/// A walk crosses a clear block whole, a clear 2-voxel sub-block of an occupied block in two, and
/// every other voxel one at a time; each of the block's eight sub-blocks is found in its own byte.
#[test]
fn the_cell_a_walk_crosses_in_one_move_is_the_largest_clear_one_around_the_voxel() {
    let block = [40, 40, 40];
    let at = |sub: usize, vox: usize| {
        [0, 1, 2].map(|axis| block[axis] + 2 * (sub >> [0, 2, 1][axis] & 1) + (vox >> [0, 2, 1][axis] & 1))
    };
    let far = [4, 4, 4];
    for sub in 0..8 {
        for vox in 0..8 {
            let words = box_of(&[at(sub, vox)]);
            let held = OpacityBox { words: &words, centre: VoxelPos::new(0, 0, 0) };
            assert_eq!(held.cell(far), Cell::Clear(BEAM_BLOCK as i32), "a block with no opaque voxel");
            assert_eq!(held.cell(at(sub, vox)), Cell::Opaque, "sub-block {sub} voxel {vox}");
            for other in (0..8).filter(|&other| other != vox) {
                assert_eq!(held.cell(at(sub, other)), Cell::Clear(1), "sub-block {sub} beside voxel {vox}");
            }
            for other in (0..8).filter(|&other| other != sub) {
                for any in 0..8 {
                    assert_eq!(held.cell(at(other, any)), Cell::Clear(2), "sub-block {other}, {sub} occupied");
                }
            }
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]
fn shader_block(beams: &[u32], base: u32, [ax, ay, az]: [i32; 3]) -> (u32, bool) {
    let beam_bit = |at: u32| beams[(at >> 5) as usize] >> (at & 31) & 1 != 0;
    let blocks = BEAM_BLOCKS_A_SIDE as i32;
    let block = ((ax >> 2) + blocks * ((az >> 2) + blocks * (ay >> 2))) as u32;
    (block, beam_bit((base + BEAM_VOXEL_WORDS as u32) * 32 + block))
}

#[allow(clippy::cast_sign_loss)]
fn shader_sub_bits(beams: &[u32], base: u32, block: u32, [ax, ay, az]: [i32; 3]) -> u32 {
    let word = beams[(base + (block << 1) + ((ay >> 1) & 1) as u32) as usize];
    (word >> ((((ax >> 1) & 1) | (az & 2)) << 3) as u32) & 0xff
}

fn shader_opaque(sub_bits: u32, [ax, ay, az]: [i32; 3]) -> bool {
    let vox = (ax & 1) | ((az & 1) << 1) | ((ay & 1) << 2);
    (sub_bits >> vox) & 1 != 0
}

/// The shader's walk (`beam_clear`, client/src/beams.h) as the GPU runs it, statement for statement, in
/// `f32` with no multiply and add fused: the position and the steps left packed a byte an axis in two
/// words, the box read from slot `slot` of `beams`, whose boxes lie one after another, the box's
/// lowest voxel `orig` voxels from the frame's. It is the nearest to running the GLSL that the suite
/// has, which has no GL context: `the_shaders_walk_is_the_copy_here` ties it to the source, and what a
/// GPU does with the arithmetic (division that is not correctly rounded, say) is for the frame runs.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]
#[allow(clippy::float_cmp, clippy::too_many_lines)] // a tie of two times is exact equality, as in the shader
fn shader_clear(beams: &[u32], slot: u32, orig: [i32; 3], eye: [f32; 3], point: [f32; 3]) -> bool {
    let exit_time = |a: i32, orig: i32, e: f32, inv: f32, to: i32| {
        let face = (a + orig + if inv > 0.0 { to } else { 1 - to }) as f32;
        (face - e) * inv
    };
    let advance = |a: &mut i32, l: &mut i32, orig: i32, e: f32, inv: f32, when: f32, tie_wins: bool| {
        let (sgn, off) = if inv > 0.0 { (1, 1) } else { (-1, 0) };
        while *l > 0 {
            let t = ((*a + orig + off) as f32 - e) * inv;
            if !(t < when || (tie_wins && t == when)) {
                break;
            }
            *a += sgn;
            *l -= 1;
        }
    };
    let voxel = eye.map(|at| at.floor() as i32);
    let delta: [f32; 3] = std::array::from_fn(|k| point[k] - eye[k]);
    let per_unit = delta.map(|d| 1.0 / d);
    let mut left = [0; 3];
    for k in 0..3 {
        if delta[k] > 0.0 {
            left[k] = (point[k].ceil() as i32 - 1 - voxel[k]).max(0);
        } else if delta[k] < 0.0 {
            left[k] = (voxel[k] - point[k].floor() as i32).max(0);
        }
    }
    let at0: [i32; 3] = std::array::from_fn(|k| voxel[k] - orig[k]);
    let end_at: [i32; 3] = std::array::from_fn(|k| at0[k] + if delta[k] > 0.0 { left[k] } else { -left[k] });
    let side = BEAM_BOX_SIDE as i32;
    if at0.iter().chain(&end_at).any(|c| !(0..side).contains(c)) {
        return false;
    }
    let pack = |v: [i32; 3]| v[0] as u32 | (v[1] as u32) << 8 | (v[2] as u32) << 16;
    let unpack = |p: u32| [(p & 0xff) as i32, ((p >> 8) & 0xff) as i32, ((p >> 16) & 0xff) as i32];
    let (mut p_at, mut p_left) = (pack(at0), pack(left));
    let base = slot * BEAM_BOX_WORDS as u32;
    for _ in 0..3 * side {
        let at = unpack(p_at);
        let [mut ax, mut ay, mut az] = at;
        let (block, coarse) = shader_block(beams, base, at);
        let mut cell = 4;
        if coarse {
            let sub_bits = shader_sub_bits(beams, base, block, at);
            if sub_bits == 0 {
                cell = 2;
            } else {
                if shader_opaque(sub_bits, at) {
                    return false;
                }
                cell = 1;
            }
        }
        let [mut lx, mut ly, mut lz] = unpack(p_left);
        let m = cell - 1;
        let (mut exit_axis, mut to_exit, mut when) = (-1, 0, 0.0);
        let mut to = if per_unit[0] > 0.0 { cell - (ax & m) } else { (ax & m) + 1 };
        if to <= lx {
            (exit_axis, to_exit) = (0, to);
            when = exit_time(ax, orig[0], eye[0], per_unit[0], to);
        }
        to = if per_unit[1] > 0.0 { cell - (ay & m) } else { (ay & m) + 1 };
        if to <= ly {
            let ty = exit_time(ay, orig[1], eye[1], per_unit[1], to);
            if exit_axis < 0 || ty <= when {
                (exit_axis, to_exit, when) = (1, to, ty);
            }
        }
        to = if per_unit[2] > 0.0 { cell - (az & m) } else { (az & m) + 1 };
        if to <= lz {
            let tz = exit_time(az, orig[2], eye[2], per_unit[2], to);
            if exit_axis < 0 || tz <= when {
                (exit_axis, to_exit, when) = (2, to, tz);
            }
        }
        if exit_axis < 0 {
            return true;
        }
        if exit_axis == 0 {
            if cell > 1 {
                advance(&mut ay, &mut ly, orig[1], eye[1], per_unit[1], when, true);
                advance(&mut az, &mut lz, orig[2], eye[2], per_unit[2], when, true);
            }
            ax += if per_unit[0] > 0.0 { to_exit } else { -to_exit };
            lx -= to_exit;
        } else if exit_axis == 1 {
            if cell > 1 {
                advance(&mut ax, &mut lx, orig[0], eye[0], per_unit[0], when, false);
                advance(&mut az, &mut lz, orig[2], eye[2], per_unit[2], when, true);
            }
            ay += if per_unit[1] > 0.0 { to_exit } else { -to_exit };
            ly -= to_exit;
        } else {
            if cell > 1 {
                advance(&mut ax, &mut lx, orig[0], eye[0], per_unit[0], when, false);
                advance(&mut ay, &mut ly, orig[1], eye[1], per_unit[1], when, false);
            }
            az += if per_unit[2] > 0.0 { to_exit } else { -to_exit };
            lz -= to_exit;
        }
        p_at = pack([ax, ay, az]);
        p_left = pack([lx, ly, lz]);
    }
    true
}

/// The shader's walk as client/src/beams.h holds it, from `BEAMS_GLSL_HELPERS` to the end of
/// `BEAMS_GLSL_CLEAR`: each string literal's text, in order, as the GPU's compiler sees its line.
const BEAMS_H: &str = include_str!("../../../../client/src/beams.h");

fn shader_walk_in_beams_h() -> Vec<String> {
    let from = BEAMS_H.find("#define BEAMS_GLSL_HELPERS").expect("the shader's helpers");
    let to = BEAMS_H.find("#define BEAMS_GLSL_LIGHT").expect("the shader's light");
    BEAMS_H[from..to]
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"'))
        .map(|text| {
            let text = text.trim_end_matches(|c: char| c == '\\' || c.is_whitespace());
            text.strip_suffix("\\n\"").expect("a literal ends in a newline").to_string()
        })
        .collect()
}

/// The declarations the walk reads, `BEAMS_GLSL_DECLS`, as the source writes them: each line of C, its
/// constants' values still macros that name the Rust constants `shader_clear` uses (`BEAM_BOX_SIDE`,
/// `BEAM_BLOCK`, `BEAM_BLOCKS_A_SIDE`, `BEAM_BOX_WORDS` for `BEAM_WORDS`, `BEAM_VOXEL_WORDS` for
/// `BEAM_COARSE_AT`), and `beam_bit`, whose body `shader_block`'s `beam_bit` repeats.
fn shader_decls_in_beams_h() -> Vec<String> {
    let from = BEAMS_H.find("#define BEAMS_GLSL_DECLS").expect("the shader's declarations");
    let to = BEAMS_H.find("#define BEAMS_GLSL_HELPERS").expect("the shader's helpers");
    BEAMS_H[from..to]
        .lines()
        .skip(1)
        .map(|line| line.trim_end_matches(|c: char| c == '\\' || c.is_whitespace()).trim_start().to_string())
        .collect()
}

const SHADER_DECLS_C: &[&str] = &[
    r#""const int BEAM_SIDE = " BEAMS_VALUE(MORK_BEAM_BOX_SIDE) ";\n""#,
    r#""const int BEAM_BLOCK = " BEAMS_VALUE(MORK_BEAM_BLOCK) ";\n""#,
    r#""const int BEAM_BLOCKS = " BEAMS_VALUE(MORK_BEAM_BLOCKS_A_SIDE) ";\n""#,
    r#""const uint BEAM_WORDS = " BEAMS_VALUE(MORK_BEAM_BOX_WORDS) "u;\n""#,
    r#""const uint BEAM_COARSE_AT = " BEAMS_VALUE(MORK_BEAM_VOXEL_WORDS) "u;\n""#,
    r#""layout(std430, binding = " BEAMS_VALUE(BEAMS_BINDING) ") readonly buffer Beams { uint beams[]; };\n""#,
    r#""uniform ivec4 beam_count;\n""#,
    r#""uniform vec4 beam_eye[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n""#,
    r#""uniform vec4 beam_look[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n""#,
    r#""uniform ivec4 beam_frame[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n""#,
    r#""uniform ivec4 beam_origin[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n""#,
    r#""uniform vec4 beam_colour[" BEAMS_VALUE(MORK_LIGHT_SLOTS) "];\n""#,
    r#""bool beam_bit(uint at) {\n""#,
    r#""  return (beams[at >> 5] >> (at & 31u) & 1u) != 0u;\n""#,
    r#""}\n""#,
];

/// The text `shader_clear` is a transcription of: a change to the shader's walk, in any statement or
/// its order, fails `the_shaders_walk_is_the_copy_here` until this copy and `shader_clear` follow.
const SHADER_WALK_GLSL: &[&str] = &[
    "float beam_exit_time(int a, int orig, float e, float inv, int to) {",
    "  precise float face = float(a + orig + (inv > 0.0 ? to : 1 - to));",
    "  precise float time = (face - e) * inv;",
    "  return time;",
    "}",
    "void beam_advance(inout int a, inout int l, int orig, float e, float inv, float when, bool tie_wins) {",
    "  int sgn = inv > 0.0 ? 1 : -1;",
    "  int off = inv > 0.0 ? 1 : 0;",
    "  while (l > 0) {",
    "    precise float face = float(a + orig + off);",
    "    precise float t = (face - e) * inv;",
    "    if (!(t < when || (tie_wins && t == when))) {",
    "      break;",
    "    }",
    "    a += sgn;",
    "    l -= 1;",
    "  }",
    "}",
    "bool beam_clear(int i, vec3 point) {",
    "  vec3 eye = beam_eye[i].xyz;",
    "  ivec3 orig = beam_origin[i].xyz;",
    "  ivec3 voxel = ivec3(floor(eye));",
    "  precise vec3 delta = point - eye;",
    "  precise vec3 per_unit = 1.0 / delta;",
    "  ivec3 left = ivec3(0);",
    "  if (delta.x > 0.0) { left.x = max(0, int(ceil(point.x)) - 1 - voxel.x); }",
    "  else if (delta.x < 0.0) { left.x = max(0, voxel.x - int(floor(point.x))); }",
    "  if (delta.y > 0.0) { left.y = max(0, int(ceil(point.y)) - 1 - voxel.y); }",
    "  else if (delta.y < 0.0) { left.y = max(0, voxel.y - int(floor(point.y))); }",
    "  if (delta.z > 0.0) { left.z = max(0, int(ceil(point.z)) - 1 - voxel.z); }",
    "  else if (delta.z < 0.0) { left.z = max(0, voxel.z - int(floor(point.z))); }",
    "  ivec3 at0 = voxel - orig;",
    "  ivec3 end_at = at0 + ivec3(delta.x > 0.0 ? left.x : -left.x,",
    "                             delta.y > 0.0 ? left.y : -left.y,",
    "                             delta.z > 0.0 ? left.z : -left.z);",
    "  if (any(lessThan(at0, ivec3(0))) || any(greaterThanEqual(at0, ivec3(BEAM_SIDE)))",
    "      || any(lessThan(end_at, ivec3(0))) || any(greaterThanEqual(end_at, ivec3(BEAM_SIDE)))) {",
    "    return false;",
    "  }",
    "  uint p_at = uint(at0.x) | (uint(at0.y) << 8) | (uint(at0.z) << 16);",
    "  uint p_left = uint(left.x) | (uint(left.y) << 8) | (uint(left.z) << 16);",
    "  uint base = uint(beam_frame[i].w) * BEAM_WORDS;",
    "  for (int moves = 0; moves < 3 * BEAM_SIDE; moves++) {",
    "    int ax = int(p_at & 0xffu), ay = int((p_at >> 8) & 0xffu), az = int((p_at >> 16) & 0xffu);",
    "    uint block = uint((ax >> 2) + BEAM_BLOCKS * ((az >> 2) + BEAM_BLOCKS * (ay >> 2)));",
    "    int cell = 4;",
    "    if (beam_bit((base + BEAM_COARSE_AT) * 32u + block)) {",
    "      uint word = beams[base + (block << 1) + uint((ay >> 1) & 1)];",
    "      uint sub_bits = (word >> uint((((ax >> 1) & 1) | (az & 2)) << 3)) & 0xffu;",
    "      if (sub_bits == 0u) {",
    "        cell = 2;",
    "      } else {",
    "        uint vox = uint((ax & 1) | ((az & 1) << 1) | ((ay & 1) << 2));",
    "        if (((sub_bits >> vox) & 1u) != 0u) {",
    "          return false;",
    "        }",
    "        cell = 1;",
    "      }",
    "    }",
    "    int lx = int(p_left & 0xffu), ly = int((p_left >> 8) & 0xffu), lz = int((p_left >> 16) & 0xffu);",
    "    int m = cell - 1, exit_axis = -1, to_exit = 0;",
    "    float when = 0.0;",
    "    int to = per_unit.x > 0.0 ? cell - (ax & m) : (ax & m) + 1;",
    "    if (to <= lx) {",
    "      exit_axis = 0; to_exit = to; when = beam_exit_time(ax, orig.x, eye.x, per_unit.x, to);",
    "    }",
    "    to = per_unit.y > 0.0 ? cell - (ay & m) : (ay & m) + 1;",
    "    if (to <= ly) {",
    "      float ty = beam_exit_time(ay, orig.y, eye.y, per_unit.y, to);",
    "      if (exit_axis < 0 || ty <= when) { exit_axis = 1; to_exit = to; when = ty; }",
    "    }",
    "    to = per_unit.z > 0.0 ? cell - (az & m) : (az & m) + 1;",
    "    if (to <= lz) {",
    "      float tz = beam_exit_time(az, orig.z, eye.z, per_unit.z, to);",
    "      if (exit_axis < 0 || tz <= when) { exit_axis = 2; to_exit = to; when = tz; }",
    "    }",
    "    if (exit_axis < 0) { return true; }",
    "    if (exit_axis == 0) {",
    "      if (cell > 1) {",
    "        beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, true);",
    "        beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);",
    "      }",
    "      ax += per_unit.x > 0.0 ? to_exit : -to_exit; lx -= to_exit;",
    "    } else if (exit_axis == 1) {",
    "      if (cell > 1) {",
    "        beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);",
    "        beam_advance(az, lz, orig.z, eye.z, per_unit.z, when, true);",
    "      }",
    "      ay += per_unit.y > 0.0 ? to_exit : -to_exit; ly -= to_exit;",
    "    } else {",
    "      if (cell > 1) {",
    "        beam_advance(ax, lx, orig.x, eye.x, per_unit.x, when, false);",
    "        beam_advance(ay, ly, orig.y, eye.y, per_unit.y, when, false);",
    "      }",
    "      az += per_unit.z > 0.0 ? to_exit : -to_exit; lz -= to_exit;",
    "    }",
    "    p_at = uint(ax) | (uint(ay) << 8) | (uint(az) << 16);",
    "    p_left = uint(lx) | (uint(ly) << 8) | (uint(lz) << 16);",
    "  }",
    "  return true;",
    "}",
];

#[test]
fn the_shaders_declarations_are_the_copy_here() {
    let held = shader_decls_in_beams_h();
    for (n, (said, copy)) in held.iter().zip(SHADER_DECLS_C).enumerate() {
        assert_eq!(said, copy, "line {n} of the shader's declarations in client/src/beams.h: change `shader_clear`");
    }
    assert_eq!(held.len(), SHADER_DECLS_C.len(), "the shader's declarations have another length in beams.h");
}

#[test]
fn the_shaders_walk_is_the_copy_here() {
    let held = shader_walk_in_beams_h();
    for (n, (said, copy)) in held.iter().zip(SHADER_WALK_GLSL).enumerate() {
        assert_eq!(said, copy, "line {n} of the shader's walk in client/src/beams.h: change `shader_clear` to match");
    }
    assert_eq!(held.len(), SHADER_WALK_GLSL.len(), "the shader's walk has another length in client/src/beams.h");
}

#[test]
fn the_shaders_walk_gives_what_the_sims_walk_gives_through_the_same_box() {
    let mut seed = 5u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 3, 13);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let (mut clear, mut blocked) = (0, 0);
    for (frame, centre) in [
        (ChunkPos::new(0, 0, 0), [5, 9, 2]),
        (ChunkPos::new(-3, 2, 7), [15, 0, 8]),
        (ChunkPos::new(1, -1, -1), [0, 15, 15]),
    ] {
        let world = VoxelPos::new(frame.x * 16 + centre[0], frame.y * 16 + centre[1], frame.z * 16 + centre[2]);
        let words = built(world);
        let held = OpacityBox { words: &words, centre: world };
        // The box in the second of three slots, the others solid, so that a walk read from the wrong
        // slot is blocked.
        let mut slots = vec![u32::MAX; 3 * BEAM_BOX_WORDS];
        slots[BEAM_BOX_WORDS..2 * BEAM_BOX_WORDS].copy_from_slice(&words);
        let origin = beam_box_origin(world);
        let orig = [origin.x - (frame.x << SHIFT), origin.y - (frame.y << SHIFT), origin.z - (frame.z << SHIFT)];
        let reach = BEAM_REACH as f32 - 1.0;
        let mut agree = |eye: [f32; 3], point: [f32; 3]| {
            let sim = held.walk(frame, Walk::new(eye, point));
            assert_eq!(shader_clear(&slots, 1, orig, eye, point), sim, "eye {eye:?} point {point:?}");
            if sim { clear += 1 } else { blocked += 1 }
        };
        for _ in 0..40 {
            let eye: [f32; 3] = std::array::from_fn(|axis| centre[axis] as f32 + next());
            // Voxel centres, and points on a voxel's faces and corners, every way from the eye.
            for _ in 0..400 {
                let snap = (next() * 3.0) as u8;
                let point: [f32; 3] = std::array::from_fn(|axis| {
                    let at = eye[axis] + (next() * 2.0 - 1.0) * reach;
                    match snap {
                        0 => at.floor() + 0.5,
                        1 if axis == 0 => at.round(),
                        _ => at,
                    }
                });
                agree(eye, point);
            }
            // Along the axes and the diagonals from a voxel's middle, where steps tie.
            let middle = centre.map(|at| at as f32 + 0.5);
            for d in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]] {
                for length in [3.0, 11.0, 27.0] {
                    agree(middle, std::array::from_fn(|axis| middle[axis] + d[axis] * length));
                }
            }
        }
    }
    assert!(
        clear > 1000 && blocked > 1000,
        "both clear and blocked walks were tried: {clear} clear, {blocked} blocked"
    );
}

/// The shader's `beam_at` and `beam_light` (client/src/beams.h), on `shader_clear`: the level the shader
/// draws a face at `p` of normal `normal` from the beam in slot 0 of `slots`, unrounded, a coarse face
/// from the brighter of its two sides. The beam's frame is the points' own.
pub(crate) fn shader_beam_light(
    slots: &[u32],
    orig: [i32; 3],
    beam: &Beam,
    coarse: bool,
    p: [f32; 3],
    normal: [f32; 3],
) -> f32 {
    let at = |point: [f32; 3]| {
        let level = shader_strength(beam, point);
        if level > 0.0 && shader_clear(slots, 0, orig, beam.eye, point) { level } else { 0.0 }
    };
    let nudged: [f32; 3] = std::array::from_fn(|k| p[k] + normal[k] * (1.0 / 256.0));
    let behind: [f32; 3] = std::array::from_fn(|k| p[k] - normal[k] * (1.0 / 256.0));
    let level = at(nudged);
    if coarse { level.max(at(behind)) } else { level }
}

fn shader_strength(beam: &Beam, point: [f32; 3]) -> f32 {
    let to: [f32; 3] = std::array::from_fn(|k| point[k] - beam.eye[k]);
    let apart = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
    let along = to[0] * beam.look[0] + to[1] * beam.look[1] + to[2] * beam.look[2];
    let short_of = apart * beam.cos_half_angle - along;
    if apart >= beam.range || short_of > apart * BEAM_EDGE_COSINE {
        return 0.0;
    }
    let fade = if short_of <= 0.0 { 1.0 } else { 1.0 - short_of / (apart * BEAM_EDGE_COSINE) };
    f32::from(beam.level) * (1.0 - apart / beam.range) * fade
}

/// The text of the shader's `BEAMS_GLSL_LIGHT`, which `shader_beam_light` transcribes.
const SHADER_LIGHT_GLSL: &[&str] = &[
    r#"const float BEAM_EDGE = " BEAM_EDGE_COSINE ";"#,
    "float beam_at(int i, vec3 point) {",
    "  vec3 to = point - beam_eye[i].xyz;",
    "  float apart = length(to);",
    "  float range = beam_colour[i].w;",
    "  float short_of = apart * beam_look[i].w - dot(to, beam_look[i].xyz);",
    "  if (apart >= range || short_of > apart * BEAM_EDGE) {",
    "    return 0.0;",
    "  }",
    "  float fade = short_of <= 0.0 ? 1.0 : 1.0 - short_of / (apart * BEAM_EDGE);",
    "  float level = beam_eye[i].w * (1.0 - apart / range) * fade;",
    "  return level > 0.0 && beam_clear(i, point) ? level : 0.0;",
    "}",
    "float beam_light(vec3 p, vec3 normal, bool coarse, vec4 curve, inout vec3 tint, inout float most) {",
    "  precise vec3 nudged = p + normal * (1.0 / 256.0);",
    "  precise vec3 behind = p - normal * (1.0 / 256.0);",
    "  float brightest = 0.0;",
    "  for (int i = 0; i < beam_count.x; i++) {",
    "    precise vec3 frame = vec3(beam_frame[i].xyz);",
    "    float level = beam_at(i, nudged - frame);",
    "    if (coarse) {",
    "      level = max(level, beam_at(i, behind - frame));",
    "    }",
    "    if (level > 0.0) {",
    "      carried_tint(tint, most, curve, level, beam_colour[i].rgb);",
    "      brightest = max(brightest, level);",
    "    }",
    "  }",
    "  return brightest;",
    "}",
];

#[test]
fn the_shaders_light_is_the_copy_here() {
    let from = BEAMS_H.find("#define BEAMS_GLSL_LIGHT").expect("the shader's light");
    let to = BEAMS_H.find("typedef struct BeamLights").expect("the lights after it");
    let held: Vec<String> = BEAMS_H[from..to]
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"'))
        .map(|text| {
            let text = text.trim_end_matches(|c: char| c == '\\' || c.is_whitespace());
            text.strip_suffix("\\n\"").expect("a literal ends in a newline").to_string()
        })
        .collect();
    for (n, (said, copy)) in held.iter().zip(SHADER_LIGHT_GLSL).enumerate() {
        assert_eq!(said, copy, "line {n} of the shader's light in client/src/beams.h: change `shader_beam_light`");
    }
    assert_eq!(held.len(), SHADER_LIGHT_GLSL.len(), "the shader's light has another length in beams.h");
    assert!(
        BEAMS_H.contains(r#"#define BEAM_EDGE_COSINE "(" BEAMS_VALUE(MORK_BEAM_EDGE_PER_MILLE) ".0 / 1000.0)""#),
        "the shader's edge comes from MORK_BEAM_EDGE_PER_MILLE"
    );
}

/// Across the cone's angle, a coarse face with its front point outside the cone and its behind point
/// inside has the behind point's own strength, at the full level, not the front's faded one.
#[test]
fn a_coarse_face_across_the_cones_edge_has_the_strength_of_the_side_inside() {
    let centre = VoxelPos::new(8, 8, 8);
    let lit = beam(ConeContent { half_angle_degrees: 30, range_m: 20 }, ChunkPos::new(0, 0, 0), [8.5, 8.5, 8.5]);
    let words = built_of(centre, |_| false);
    let origin = beam_box_origin(centre);
    let orig = [origin.x, origin.y, origin.z];
    // On the edge of the angle, 10 voxels ahead: along the x axis the face's normal is, the front point
    // a nudge further out, the behind point a nudge in.
    let ahead = 10.0_f32;
    let edge = ahead * lit.cos_half_angle.acos().tan();
    let p = [8.5 + edge, 8.5, 8.5 + ahead];
    let nudge = 1.0 / 256.0;
    let (front, behind) = ([p[0] + nudge, p[1], p[2]], [p[0] - nudge, p[1], p[2]]);
    assert!(lit.reach(front).is_none(), "the front is outside the cone");
    let inside = lit.reach(behind).expect("the behind point is inside it");
    let normal = [1.0, 0.0, 0.0];
    let coarse = shader_beam_light(&words, orig, &lit, true, p, normal);
    assert!((coarse - inside).abs() < 1e-5, "the face has the inside point's strength: {coarse} against {inside}");
    let fine = shader_beam_light(&words, orig, &lit, false, p, normal);
    assert!(fine < inside - 1e-3, "a fine face has only the front's faded one: {fine}");
}

/// A coarse face is as bright as the brightest of the cells on both sides of it (`Mesher::mesh_coarse`),
/// the shader's walk from each side judged by its own point, as the sim does: never darker than either
/// side's light, where a fine face is as bright as the voxel in front of it.
#[test]
fn a_coarse_face_is_lit_by_the_brighter_of_its_sides_and_a_fine_one_by_its_front() {
    let centre = VoxelPos::new(8, 8, 8);
    let frame = ChunkPos::new(0, 0, 0);
    let lit = beam(WIDEST, frame, [8.5, 8.5, 8.5]);
    // A wall of one voxel at z = 12, the face towards the eye at z = 12 and the far one at z = 13.
    let words = built_of(centre, |v| v.z == 12);
    let held = OpacityBox { words: &words, centre };
    let origin = beam_box_origin(centre);
    let orig = [origin.x, origin.y, origin.z];
    let sim = |point: [f32; 3]| f32::from(held.light_at(&lit, point));
    let nudge = 1.0 / 256.0;
    let (near_face, far_face) = ([8.5, 8.5, 12.0], [8.5, 8.5, 13.0]);
    // A face of the wall turned away from the eye, its front voxel the wall's: shadowed in front, the
    // voxel behind it (the open one before the wall) lit.
    let away = [0.0, 0.0, 1.0];
    assert_eq!(sim([8.5, 8.5, 12.0 + nudge]), 0.0, "the wall's voxel is dark");
    assert!(sim([8.5, 8.5, 12.0 - nudge]) > 0.0, "the voxel before it is lit");
    assert_eq!(shader_beam_light(&words, orig, &lit, false, near_face, away), 0.0, "a fine face reads its front");
    let coarse = shader_beam_light(&words, orig, &lit, true, near_face, away);
    // The lit side's strength, found independently and unrounded: the sides' strengths differ by more
    // than the tolerance, so a face that borrowed the front's would not match it.
    let (lit_side, dark_side) = (lit.reach([8.5, 8.5, 12.0 - nudge]), lit.reach([8.5, 8.5, 12.0 + nudge]));
    let (lit_side, dark_side) = (lit_side.expect("in the cone"), dark_side.expect("in the cone"));
    assert!((lit_side - dark_side).abs() > 1e-3, "the sides differ: {lit_side} against {dark_side}");
    assert!((coarse - lit_side).abs() < 1e-5, "a coarse face has the lit side's own strength: {coarse}");
    // A face towards the eye is lit from the front either way; the far one is dark both ways.
    let toward = [0.0, 0.0, -1.0];
    assert!(shader_beam_light(&words, orig, &lit, false, near_face, toward) > 0.0);
    assert_eq!(shader_beam_light(&words, orig, &lit, true, far_face, away), 0.0, "the wall hides what is behind it");
    // Across the world's rocks, whatever the sides: never darker than either side, a fine face than its front.
    let (world, mut tried) = (built(centre), 0);
    let held = OpacityBox { words: &world, centre };
    let mut next = 1u32;
    let mut roll = || {
        next = mix(i32::try_from(next % 1_000_000).expect("small"), 5, 11);
        f32::from(u16::try_from(next % 65_536).expect("16 bits")) / 65_536.0
    };
    for _ in 0..20_000 {
        let p: [f32; 3] = std::array::from_fn(|k| 8.5 + (roll() - 0.5) * if k == 2 { 36.0 } else { 20.0 });
        let p = [p[0].round(), p[1].floor() + 0.5, p[2].floor() + 0.5];
        let normal = [if roll() < 0.5 { 1.0 } else { -1.0 }, 0.0, 0.0];
        let side = |sign: f32| held.light_at(&lit, [p[0] + sign * normal[0] * nudge, p[1], p[2]]);
        let (front, behind) = (f32::from(side(1.0)), f32::from(side(-1.0)));
        assert!(shader_beam_light(&world, orig, &lit, false, p, normal) >= front, "a fine face at {p:?}");
        assert!(shader_beam_light(&world, orig, &lit, true, p, normal) >= front.max(behind), "a coarse face at {p:?}");
        tried += u32::from((front - behind).abs() > 0.5);
    }
    assert!(tried > 100, "sides that differ were tried: {tried}");
}

/// Whether every walk to the box from `low` to `high`, in voxels of the beam's frame, is proved clear.
fn proved(held: &OpacityBox, beam: &Beam, low: [f32; 3], high: [f32; 3]) -> bool {
    beam.looks_into(low, high) && held.clear_to(beam, low, high)
}

/// A beam from the middle of voxel (8, 8, 8) looking along +z, and the box around it with `opaque` set, its voxels
/// named in the frame.
fn lit_scene(opaque: impl IntoIterator<Item = [i32; 3]>) -> (Beam, Vec<u32>, VoxelPos) {
    let centre = VoxelPos::new(8, 8, 8);
    let lit = beam(WIDEST, ChunkPos::new(0, 0, 0), [8.5, 8.5, 8.5]);
    let origin = beam_box_origin(centre);
    let at: Vec<[usize; 3]> = opaque
        .into_iter()
        .map(|[x, y, z]| [x - origin.x, y - origin.y, z - origin.z].map(|at| usize::try_from(at).expect("in the box")))
        .collect();
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    let writer = OpacityBoxWriter::begin(&mut words, centre, [&open; BEAM_BOX_COLUMNS]);
    for [x, y, z] in at {
        let at = voxel_bit(x, y, z);
        writer.words[at / 32] |= 1 << (at % 32);
    }
    writer.finish();
    (lit, words, centre)
}

#[test]
fn bounds_behind_a_wall_are_not_proved_and_a_wall_beside_the_way_does_not_matter() {
    let wall = |z: i32, x: std::ops::Range<i32>| x.flat_map(move |x| (0..16).map(move |y| [x, y, z]));
    let (low, high) = ([7.0, 7.0, 20.0], [10.0, 10.0, 22.0]);
    for (opaque, open) in [
        (wall(14, 0..16).collect::<Vec<_>>(), false),
        (wall(14, 14..20).collect(), true),
        // One voxel on the way to a corner is enough.
        (vec![[7, 7, 17]], false),
        // Behind the bounds, no walk reaches it.
        (wall(23, 0..16).collect(), true),
    ] {
        let (lit, words, centre) = lit_scene(opaque.iter().copied());
        assert_eq!(proved(&OpacityBox { words: &words, centre }, &lit, low, high), open, "{:?}", opaque.first());
    }
}

#[test]
fn bounds_a_voxel_over_the_ground_are_proved_where_bounds_that_touch_it_are_not() {
    let floor = (-4..24).flat_map(|x| (0..36).map(move |z| [x, 3, z]));
    let (lit, words, centre) = lit_scene(floor);
    let held = OpacityBox { words: &words, centre };
    assert!(proved(&held, &lit, [7.0, 5.0, 20.0], [10.0, 9.0, 22.0]), "a voxel over the floor");
    assert!(!proved(&held, &lit, [7.0, 4.0, 20.0], [10.0, 9.0, 22.0]), "standing on it, within the margin");
}

#[test]
fn bounds_the_walk_would_leave_the_box_for_are_not_proved() {
    let (lit, words, centre) = lit_scene([]);
    let held = OpacityBox { words: &words, centre };
    let edge = (beam_box_origin(centre).z + BEAM_BOX_SIDE as i32) as f32;
    assert!(proved(&held, &lit, [8.0, 8.0, 30.0], [9.0, 9.0, edge - 1.0]), "inside the box");
    assert!(!proved(&held, &lit, [8.0, 8.0, 30.0], [9.0, 9.0, edge]), "across its edge");
    assert!(!proved(&held, &lit, [8.0, 8.0, 8.0], [9.0, 9.0, 9.0]), "around the eye");
    assert!(!proved(&held, &lit, [8.0, 8.0, -30.0], [9.0, 9.0, -20.0]), "behind the eye nothing is asked");
    let narrow =
        beam(ConeContent { half_angle_degrees: 20, range_m: MAX_CONE_RANGE_M }, ChunkPos::new(0, 0, 0), lit.eye);
    assert!(!proved(&held, &narrow, [20.0, 8.0, 18.0], [21.0, 9.0, 19.0]), "outside the cone nothing is asked");
    assert!(proved(&held, &narrow, [11.0, 8.0, 18.0], [14.0, 9.0, 19.0]), "across its side it is");
    assert!(!proved(&held, &lit, [8.0, 8.0, 20.0], [9.0, f32::NAN, 22.0]), "a corner that is no number");
}

/// The box's edge is at x = -26, and these bounds reach it to within a rounding: a slab's span, computed afresh,
/// falls a voxel outside, which must not be read as a span with no voxel in it.
#[test]
fn a_slab_that_rounds_out_of_the_box_proves_nothing() {
    let centre = VoxelPos::new(15, 8, 8);
    let lit = beam(WIDEST, ChunkPos::new(0, 0, 0), [15.999_998, 8.5, 8.5]);
    let origin = beam_box_origin(centre);
    let [x, y, z] = [15 - origin.x, 8 - origin.y, 20 - origin.z].map(|at| usize::try_from(at).expect("in the box"));
    let mut words = vec![0; BEAM_BOX_WORDS];
    let open = [NO_TOP; AREA];
    let writer = OpacityBoxWriter::begin(&mut words, centre, [&open; BEAM_BOX_COLUMNS]);
    let at = voxel_bit(x, y, z);
    writer.words[at / 32] |= 1 << (at % 32);
    writer.finish();
    let held = OpacityBox { words: &words, centre };
    assert!(!proved(&held, &lit, [-25.9375, 8.5, 20.5], [16.0, 8.5, 20.5]));
}

#[test]
#[allow(clippy::cast_precision_loss)] // whole chunks of the reach
fn a_place_past_the_proofs_reach_shades_nothing_whatever_its_chunk() {
    let (lit, words, centre) = lit_scene([]);
    let held = OpacityBox { words: &words, centre };
    let chunk_metres = EDGE as f32 / VOXELS_PER_METRE as f32;
    let shaded = |chunks: i32, offset: f32| {
        let origin = MorkPosition { chunk: [chunks, 0, 0], offset: [offset, 0.0, 0.0] };
        let back = -(chunks as f32 * chunk_metres + offset);
        let actors = [ShadeActorPose {
            handle: crate::actors::table::MorkActorHandle { slot: 0, generation: 1 },
            bones: 1,
            bounds: MorkBounds { low: [back + 3.5, 3.5, 10.0], high: [back + 5.0, 5.0, 11.0] },
        }];
        let middles = [[back + 4.25, 4.25, 10.5]];
        let snapshot = ShadeSnapshot { origin, actors: &actors, middles: &middles, max_bones: 1 };
        let (mut gens, mut out) = ([0], [0]);
        shade_beam_snapshot(&held, &lit, &snapshot, &mut gens, &mut out);
        gens[0] == 1 && out[0] == 1
    };
    let edge = PROOF_REACH as i32 / EDGE as i32;
    assert!(shaded(edge, 0.0) && shaded(-edge, 0.0), "at the reach's edge");
    assert!(!shaded(edge, 0.5) && !shaded(-edge - 1, 0.0), "past it");
    for chunks in [1 << 21, i32::MIN, i32::MAX] {
        assert!(!shaded(chunks, 0.875), "chunk {chunks}");
    }
}

#[test]
fn shade_actor_lights_limbs_by_wall_beside_wall_open_and_vertexless_bones() {
    let metres = |at: [f32; 3]| at.map(|at| at / VOXELS_PER_METRE as f32);
    let bounds = MorkBounds { low: metres([6.0, 7.0, 20.0]), high: metres([11.0, 11.0, 22.0]) };
    // Four bones: 0 on the left (x=6.5, low), 1 on the right (x=10.5, low), 2 high on the left (x=6.5, high),
    // 3 vertexless (NaN).
    let middles = [metres([6.5, 7.5, 21.0]), metres([10.5, 7.5, 21.0]), metres([6.5, 10.5, 21.0]), [f32::NAN; 3]];
    let (lit, open, centre) = lit_scene([]);
    // A full wall in front of the actor at z = 14.
    let (_, walled, _) = lit_scene((0..16).flat_map(|x| (0..16).map(move |y| [x, y, 14])));
    // A wall covering x <= 8 at z = 14: left bones (0, 2) are behind it, right bone (1) stands beside it in view.
    let (_, beside, _) = lit_scene((0..=8).flat_map(|x| (0..16).map(move |y| [x, y, 14])));
    // A low wall up to y = 7 at z = 14: low bones (0, 1) are shadowed, high bone (2) is in the proved upper span.
    let (_, low_wall, _) = lit_scene((0..16).flat_map(|x| (0..=7).map(move |y| [x, y, 14])));

    let mut out = [0xdead_beef];
    assert!(OpacityBox { words: &open, centre }.shade_actor(&lit, [0.0; 3], &bounds, &middles, &mut out));
    assert_eq!(out, [0b0111], "in the open: every vertex-bearing bone lit, vertexless bone stays 0");

    assert!(OpacityBox { words: &walled, centre }.shade_actor(&lit, [0.0; 3], &bounds, &middles, &mut out));
    assert_eq!(out, [0b0000], "behind a wall: every bone dark");

    assert!(OpacityBox { words: &beside, centre }.shade_actor(&lit, [0.0; 3], &bounds, &middles, &mut out));
    assert_eq!(out, [0b0010], "beside a wall: only the bone peering past the edge is lit");

    assert!(OpacityBox { words: &low_wall, centre }.shade_actor(&lit, [0.0; 3], &bounds, &middles, &mut out));
    assert_eq!(out, [0b0100], "over a low bar: upper bone lit by proof or walk, lower bones dark");

    // A narrow beam widened by BEAM_EDGE_COSINE still shades an actor in its soft edge, and skips one past it.
    let narrow =
        beam(ConeContent { half_angle_degrees: 20, range_m: MAX_CONE_RANGE_M }, ChunkPos::new(0, 0, 0), lit.eye);
    let edge_cos = narrow.cos_half_angle - BEAM_EDGE_COSINE / 2.0;
    let ahead = 12.0_f32;
    let across = ahead * (1.0 - edge_cos * edge_cos).sqrt() / edge_cos;
    let soft_bounds = MorkBounds {
        low: metres([8.5 + across - 0.1, 8.0, 8.5 + ahead - 0.1]),
        high: metres([8.5 + across + 0.1, 9.0, 8.5 + ahead + 0.1]),
    };
    let soft_middles = [metres([8.5 + across, 8.5, 8.5 + ahead])];
    assert!(
        !narrow.looks_into([8.5 + across - 0.1, 8.0, 8.5 + ahead - 0.1], [8.5 + across + 0.1, 9.0, 8.5 + ahead + 0.1]),
        "strictly outside the hard cone"
    );
    assert!(OpacityBox { words: &open, centre }.shade_actor(&narrow, [0.0; 3], &soft_bounds, &soft_middles, &mut out));
    assert_eq!(out, [1], "soft edge still gets a record");

    let outside = MorkBounds { low: metres([24.0, 8.0, 12.0]), high: metres([25.0, 9.0, 13.0]) };
    let mut untouched = [0x1234_5678];
    assert!(!OpacityBox { words: &open, centre }.shade_actor(
        &narrow,
        [0.0; 3],
        &outside,
        &soft_middles,
        &mut untouched
    ));
    assert_eq!(untouched, [0x1234_5678], "outside the widened cone writes nothing");

    // A bone past the opacity box's edge never panics; it stays dark.
    let edge_z = (beam_box_origin(centre).z + BEAM_BOX_SIDE as i32 + 5) as f32;
    let straddling = MorkBounds { low: metres([8.0, 8.0, 20.0]), high: metres([9.0, 9.0, edge_z]) };
    let straddling_middles = [metres([8.5, 8.5, 21.0]), metres([8.5, 8.5, edge_z])];
    assert!(OpacityBox { words: &open, centre }.shade_actor(
        &lit,
        [0.0; 3],
        &straddling,
        &straddling_middles,
        &mut out,
    ));
    assert_eq!(out, [0b01], "in-box bone lit, out-of-box bone dark");

    // Multi-word record (non-64 rig, e.g. 50 bones -> 2 words) writes bits past 31 cleanly.
    let many_middles = [metres([8.5, 8.5, 21.0]); 50];
    let mut two_words = [0u32; 2];
    assert_eq!(shade_words_for(50), 2);
    assert_eq!(shade_words_for(5), 1);
    assert!(OpacityBox { words: &open, centre }.shade_actor(&lit, [0.0; 3], &bounds, &many_middles, &mut two_words));
    assert_eq!(two_words, [u32::MAX, (1 << 18) - 1], "all 50 bone bits set across two words");

    // Vertexless NaN compares unchanged; any finite shift is a change.
    assert!(middle_same([f32::NAN; 3], [f32::NAN; 3]));
    assert!(!middle_same([f32::NAN; 3], [0.0, 0.0, 0.0]));
    assert!(middle_same([1.0, 2.0, 3.0], [1.0, 2.0, 3.0]));
    assert!(!middle_same([1.0, 2.0, 3.0], [1.0, 2.0 + f32::EPSILON * 2.0, 3.0]));
}

/// Figures standing on stepped ground, on a ledge above the beam and beside a wall, lit from over them, from high
/// over them and from below: every bone `shade_actor` marks clear agrees with `sees` (except feet proved from
/// `PROOF_FLOORS[0]` on flat ground, which match the open proof), and shading allocates nothing.
#[test]
fn shade_actor_agrees_with_walks_and_allocates_nothing() {
    let step = |x: i32, z: i32| mix(x >> 2, 0, z >> 2).is_multiple_of(3);
    let stepped = |v: VoxelPos| v.y <= 3 || (v.y == 4 && step(v.x, v.z));
    let ledge = |v: VoxelPos| stepped(v) || (v.z >= 20 && v.y <= 8);
    let wall = |v: VoxelPos| stepped(v) || (v.x == 12 && v.z >= 14 && v.y <= 16);
    let mut seed = 11u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 17, 31);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let scenes: [(&dyn Fn(VoxelPos) -> bool, f32); 4] =
        [(&stepped, 8.5), (&stepped, 16.5), (&ledge, 6.5), (&wall, 8.5)];
    for (scene, (opaque, eye_height)) in scenes.into_iter().enumerate() {
        let mut lit_bones = 0u32;
        let mut dark_bones = 0u32;
        let eye = [8.5, eye_height, 8.5];
        let centre = VoxelPos::new(8, eye_height.floor() as i32, 8);
        let words = built_of(centre, opaque);
        let held = OpacityBox { words: &words, centre };
        let lit = beam(WIDEST, ChunkPos::new(0, 0, 0), eye);
        for _ in 0..800 {
            let (x, z) = (next() * 24.0 - 4.0, 12.0 + next() * 24.0);
            let top = (0..16).rev().find(|&y| opaque(VoxelPos::new(x.floor() as i32, y, z.floor() as i32)));
            let feet = top.map_or(0, |top| top + 1) as f32;
            let half = 0.25 + next();
            let height = 1.0 + next() * 3.0;
            let (low, high) = ([x - half, feet, z - half], [x + half, feet + height, z + half]);
            let metres = |at: [f32; 3]| at.map(|at| at / VOXELS_PER_METRE as f32);
            let bounds = MorkBounds { low: metres(low), high: metres(high) };
            let middles: [[f32; 3]; 8] = std::array::from_fn(|b| {
                let fy = feet + PROOF_FLOORS[0] + (b as f32 / 7.0) * (height - PROOF_FLOORS[0]).max(0.0);
                metres([low[0] + next() * (high[0] - low[0]), fy.min(high[1]), low[2] + next() * (high[2] - low[2])])
            });
            let mut out = [0u32; 1];
            let before = mork_test_support::thread_allocations();
            let hit = held.shade_actor(&lit, [0.0; 3], &bounds, &middles, &mut out);
            assert_eq!(mork_test_support::thread_allocations(), before, "shading allocated");
            assert!(hit, "scene {scene}: wide beam covers the test figure");
            for (b, middle) in middles.iter().enumerate() {
                let point = middle.map(|m| m * VOXELS_PER_METRE as f32);
                let bit = (out[0] >> b) & 1 != 0;
                assert_eq!(
                    bit,
                    held.sees(&lit, point),
                    "scene {scene}: bone {b} at {point:?} from {eye:?} disagrees with walk"
                );
                if bit {
                    lit_bones += 1;
                } else {
                    dark_bones += 1;
                }
            }
        }
        assert!(lit_bones > 100 && dark_bones > 20, "scene {scene}: {lit_bones} lit, {dark_bones} dark");
    }
}

#[test]
fn every_walk_to_bounds_proved_clear_is_clear_and_proving_allocates_nothing() {
    let mut seed = 7u32;
    let mut next = || {
        seed = mix(i32::try_from(seed % 1_000_000).expect("small"), 13, 29);
        f32::from(u16::try_from(seed % 65_536).expect("16 bits")) / 65_536.0
    };
    let (mut clear, mut unproved) = (0, 0);
    for _ in 0..300 {
        // Scattered voxels around the eye, thin enough that many ways are open.
        let scattered: Vec<[i32; 3]> =
            (0..600).map(|_| std::array::from_fn(|_| 8 + (next() * 40.0 - 20.0).floor() as i32)).collect();
        let (_, words, centre) = lit_scene(scattered);
        let held = OpacityBox { words: &words, centre };
        let eye: [f32; 3] = std::array::from_fn(|axis| {
            [centre.x, centre.y, centre.z][axis] as f32 + if next() < 0.2 { 0.0 } else { next() }
        });
        let lit = beam(WIDEST, ChunkPos::new(0, 0, 0), eye);
        let low: [f32; 3] = std::array::from_fn(|_| {
            let at = 8.0 + next() * 40.0 - 20.0;
            if next() < 0.3 { at.floor() } else { at }
        });
        let high: [f32; 3] = std::array::from_fn(|axis| low[axis] + next() * 4.0);
        let before = mork_test_support::thread_allocations();
        let said = held.clear_to(&lit, low, high);
        assert_eq!(mork_test_support::thread_allocations(), before, "proving allocated");
        if !said {
            unproved += 1;
            continue;
        }
        clear += 1;
        for sample in 0..600 {
            // Its corners, then points on its faces and inside it.
            let point: [f32; 3] = std::array::from_fn(|axis| {
                let way = if sample < 8 {
                    f32::from(u8::from(sample >> axis & 1 != 0))
                } else {
                    let way = next() * 1.4 - 0.2;
                    way.clamp(0.0, 1.0)
                };
                low[axis] + (high[axis] - low[axis]) * way
            });
            assert!(
                held.walk(lit.frame, Walk::new(lit.eye, point)),
                "eye {eye:?} to {point:?} in {low:?}..{high:?} of a box proved clear"
            );
        }
    }
    assert!(clear > 40 && unproved > 40, "both were tried: {clear} clear, {unproved} unproved");
}

#[test]
#[allow(clippy::too_many_lines)]
fn faceted_box_clears_slope_protrusions_keeps_marks_rooms_roofs_wall_foot_and_allocates_nothing() {
    use crate::movement::facets::{CELL_VOXELS, CELLS, CHUNK_CELLS, ChunkGround, Mark, NODES, NODES_A_SIDE};
    use crate::world::chunk::{SLOT_BYTES, air, store};
    use crate::world::voxel::Voxel;

    let table = test_shared().table();
    let (stone, glass) = (test_block("stone"), test_block("glass"));
    assert!(table.opaque(stone) && !table.opaque(glass));
    let stone_vox = Voxel::bare(stone).expect("stone fits");
    let glass_vox = Voxel::bare(glass).expect("glass fits");

    let make_chunk = |chunk_y: i32, chunk_z: i32, surface_q: &dyn Fn(i32) -> i32| -> (Vec<u8>, ChunkGround) {
        let mut nodes = [0_i16; NODES];
        for iy in 0..NODES_A_SIDE {
            for iz in 0..NODES_A_SIDE {
                for ix in 0..NODES_A_SIDE {
                    let wy = (chunk_y << SHIFT) + (iy * CELL_VOXELS) as i32;
                    let wz = (chunk_z << SHIFT) + (iz * CELL_VOXELS) as i32;
                    let d = (surface_q(wz) - wy * 256).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                    nodes[ix + NODES_A_SIDE * (iz + NODES_A_SIDE * iy)] = d;
                }
            }
        }
        let ground = ChunkGround::new(nodes);
        let mut blocks = air();
        for y in 0..EDGE {
            for z in 0..EDGE {
                for x in 0..EDGE {
                    if ground.filled([x, y, z]) {
                        blocks[local_index(x, y, z)] = stone_vox;
                    }
                }
            }
        }
        let mut bytes = vec![0_u8; SLOT_BYTES];
        store(&blocks, &mut bytes);
        (bytes, ground)
    };
    let pack = |blocks: &chunk::Blocks| -> Vec<u8> {
        let mut bytes = vec![0_u8; SLOT_BYTES];
        store(blocks, &mut bytes);
        bytes
    };

    // 45-degree slope: y_surf(z) = 4.3 + (z - 8).
    let (slope_bytes, mut ground) = make_chunk(0, 0, &|z| 4 * 256 + 77 + (z - 8) * 256);
    for cell in 0..CELLS {
        let corners = ground.cell_corners(cell);
        let (cx, cz, cy) = (cell % CHUNK_CELLS, cell / CHUNK_CELLS % CHUNK_CELLS, cell / CHUNK_CELLS / CHUNK_CELLS);
        for ly in 0..CELL_VOXELS {
            for lz in 0..CELL_VOXELS {
                for lx in 0..CELL_VOXELS {
                    let v = [cx * CELL_VOXELS + lx, cy * CELL_VOXELS + ly, cz * CELL_VOXELS + lz];
                    assert_eq!(corners.wholly_ground([lx, ly, lz]), ground.wholly_ground(v), "mismatch at {v:?}");
                }
            }
        }
    }

    let mut blocks = air();
    chunk::load(&slope_bytes, &mut blocks);
    // Voxel [3, 5, 9] straddles the 45-degree slope (filled, not wholly_ground) over solid earth.
    assert!(ground.filled([3, 5, 9]) && !ground.wholly_ground([3, 5, 9]));
    assert!(ground.wholly_ground([3, 4, 9]) && ground.wholly_ground([3, 3, 9]));

    // Marks: solid block on slope surface, solid block in open sky, glass in open sky, dug underground.
    blocks[local_index(6, 5, 9)] = stone_vox;
    ground.set_mark([6, 5, 9], Some(Mark::Whole));
    blocks[local_index(6, 13, 2)] = stone_vox;
    ground.set_mark([6, 13, 2], Some(Mark::Whole));
    blocks[local_index(7, 13, 2)] = glass_vox;
    ground.set_mark([7, 13, 2], Some(Mark::Whole));
    blocks[local_index(3, 3, 9)] = Voxel::bare(AIR).expect("air");
    ground.set_mark([3, 3, 9], Some(Mark::Nothing));

    let centre = VoxelPos::new(8, 8, 8);
    let origin = beam_box_origin(centre);
    let first = origin.chunk();
    let slot_of =
        |c: ChunkPos| beam_box_chunk((c.x - first.x) as usize, (c.y - first.y) as usize, (c.z - first.z) as usize);
    let at = |v: [i32; 3]| -> [usize; 3] {
        [(v[0] - origin.x) as usize, (v[1] - origin.y) as usize, (v[2] - origin.z) as usize]
    };
    let open = [NO_TOP; AREA];
    let mut words = vec![0_u32; BEAM_BOX_WORDS];
    let build =
        |words: &mut [u32], tops: [&ColumnTops; BEAM_BOX_COLUMNS], entries: &[(ChunkPos, &[u8], &ChunkGround)]| {
            let mut chunks = [None; BEAM_BOX_CHUNKS];
            for &(pos, bytes, ground) in entries {
                chunks[slot_of(pos)] = Some(BeamChunk { bytes, ground: Some(ground) });
            }
            let before = mork_test_support::thread_allocations();
            OpacityBoxWriter::build(words, centre, tops, &chunks, true, &table);
            assert_eq!(mork_test_support::thread_allocations(), before, "OpacityBoxWriter::build allocated");
        };

    let packed = pack(&blocks);
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &packed, &ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(!held.opaque(at([3, 5, 9])), "straddling natural slope voxel over solid earth clears");
    assert!(held.opaque(at([3, 4, 9])), "wholly_ground voxel stays opaque");
    assert!(held.opaque(at([6, 5, 9])), "Mark::Whole on slope surface stays opaque");
    assert!(held.opaque(at([6, 13, 2])), "Mark::Whole in open sky stays opaque");
    assert!(!held.opaque(at([7, 13, 2])), "transparent Mark::Whole glass stays open");
    assert!(!held.opaque(at([3, 3, 9])), "dug Mark::Nothing underground stays open");

    // 1. Hillside room side wall (inside one chunk): on 45-degree slope, dig [3, 5, 10] and leave
    //    [3, 5, 9] intact; horizontal beam at y = 5.5 from downhill must not light the room.
    let mut room_blocks = blocks.clone();
    let mut room_ground = ground.clone();
    room_blocks[local_index(3, 5, 10)] = Voxel::bare(AIR).expect("air");
    room_ground.set_mark([3, 5, 10], Some(Mark::Nothing));
    let packed = pack(&room_blocks);
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &packed, &room_ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(held.opaque(at([3, 5, 9])), "thin outer side wall of dug hillside room stays opaque");
    assert!(!held.opaque(at([4, 5, 9])), "undug adjacent slope voxel still clears");
    let horiz = beam(WIDEST, ChunkPos::new(0, 0, 0), [3.5, 5.5, 5.5]);
    assert_eq!(held.light_at(&horiz, [3.5, 5.5, 10.5]), 0, "horizontal beam at y=5.5 blocked from hillside room");

    // 2. Hillside room side wall across the border of two chunks: thin wall at [3, 5, 15] of
    //    (0, 0, 0), room at [3, 5, 0] of (0, 0, 1) (world [3, 5, 16]).
    let border_slope = |z: i32| 4 * 256 + 77 + (z - 14) * 256;
    let (c0_bytes, c0_ground) = make_chunk(0, 0, &border_slope);
    let (c1_bytes, mut c1_ground) = make_chunk(0, 1, &border_slope);
    assert!(c0_ground.filled([3, 5, 15]) && !c0_ground.wholly_ground([3, 5, 15]));
    // With solid (0, 0, 1) held: [3, 5, 15] clears.
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &c0_bytes, &c0_ground), (ChunkPos::new(0, 0, 1), &c1_bytes, &c1_ground)],
    );
    assert!(!OpacityBox { words: &words, centre }.opaque(at([3, 5, 15])), "solid neighbour across z border clears");
    // With [3, 5, 0] dug in (0, 0, 1): [3, 5, 15] stays opaque and horizontal beam at y=5.5 is blocked.
    let mut c1_blocks = air();
    chunk::load(&c1_bytes, &mut c1_blocks);
    c1_blocks[local_index(3, 5, 0)] = Voxel::bare(AIR).expect("air");
    c1_ground.set_mark([3, 5, 0], Some(Mark::Nothing));
    let c1_dug = pack(&c1_blocks);
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &c0_bytes, &c0_ground), (ChunkPos::new(0, 0, 1), &c1_dug, &c1_ground)],
    );
    let held = OpacityBox { words: &words, centre };
    assert!(held.opaque(at([3, 5, 15])), "cross-chunk hillside room outer wall stays opaque");
    let border_horiz = beam(WIDEST, ChunkPos::new(0, 0, 0), [3.5, 5.5, 11.5]);
    assert_eq!(held.light_at(&border_horiz, [3.5, 5.5, 16.5]), 0, "horizontal beam blocked across chunk border");
    // With (0, 0, 1) not held: [3, 5, 15] stays opaque (no column-top guesswork).
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &c0_bytes, &c0_ground)]);
    assert!(OpacityBox { words: &words, centre }.opaque(at([3, 5, 15])), "missing neighbour chunk stays opaque");

    // 3. Thin slanted roof over a dug tunnel inside the chunk (ly > 0): clearing [3, 4, 9] keeps [3, 5, 9] opaque.
    blocks[local_index(3, 4, 9)] = Voxel::bare(AIR).expect("air");
    ground.set_mark([3, 4, 9], Some(Mark::Nothing));
    let packed = pack(&blocks);
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &packed, &ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(held.opaque(at([3, 5, 9])), "one-voxel slanted roof over dug tunnel stays opaque");
    assert!(!held.opaque(at([4, 5, 9])), "adjacent slope voxel over solid earth stays cleared");

    // 4. Flat integer ground (y_surf = 4.0): top corners depth == 0, bottom > 0 -> wholly_ground stays opaque.
    let (flat_bytes, flat_ground) = make_chunk(0, 0, &|_| 4 * 256);
    assert!(flat_ground.wholly_ground([4, 3, 4]) && !flat_ground.wholly_ground([4, 4, 4]));
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &flat_bytes, &flat_ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(held.opaque(at([4, 3, 4])), "flat integer ground top layer stays opaque");
    assert!(!held.opaque(at([4, 4, 4])), "air above flat ground stays open");

    // 5. Cross-chunk thin roof (ly == 0): y_surf(z) = 0.3 + (z - 4); [5, 0, 4] in (0, 0, 0) over (0, -1, 0).
    let low_slope = |z: i32| 77 + (z - 4) * 256;
    let (low_bytes, low_ground) = make_chunk(0, 0, &low_slope);
    let (under_bytes, mut under_ground) = make_chunk(-1, 0, &low_slope);
    assert!(low_ground.filled([5, 0, 4]) && !low_ground.wholly_ground([5, 0, 4]));
    // Solid chunk below held -> clears.
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &low_bytes, &low_ground), (ChunkPos::new(0, -1, 0), &under_bytes, &under_ground)],
    );
    assert!(!OpacityBox { words: &words, centre }.opaque(at([5, 0, 4])), "ly==0 over solid below clears");
    // Dug tunnel at (5, 15, 4) in chunk below -> stays opaque.
    let mut under_blocks = air();
    chunk::load(&under_bytes, &mut under_blocks);
    under_blocks[local_index(5, 15, 4)] = Voxel::bare(AIR).expect("air");
    under_ground.set_mark([5, 15, 4], Some(Mark::Nothing));
    let under_dug = pack(&under_blocks);
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &low_bytes, &low_ground), (ChunkPos::new(0, -1, 0), &under_dug, &under_ground)],
    );
    assert!(OpacityBox { words: &words, centre }.opaque(at([5, 0, 4])), "ly==0 over dug chunk below stays opaque");
    // Chunk below missing (None), even with column tops >= 0 -> stays opaque (no column-top guess).
    let high_tops = [10_i32; AREA];
    build(&mut words, [&high_tops; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &low_bytes, &low_ground)]);
    assert!(OpacityBox { words: &words, centre }.opaque(at([5, 0, 4])), "ly==0 with chunk below unheld stays opaque");

    // 6. Foot of a wall on a slope (`Mark::Whole` opaque above) and steep (>45 deg) stacked natural voxels.
    let (steep_bytes, steep_ground) = make_chunk(0, 0, &|z| 4 * 256 + 192 + (z - 8) * 512);
    assert!(
        steep_ground.filled([4, 4, 8])
            && !steep_ground.wholly_ground([4, 4, 8])
            && steep_ground.filled([4, 5, 8])
            && !steep_ground.wholly_ground([4, 5, 8]),
        "steep >45 deg slope has two unmarked partially filled voxels stacked in one column"
    );
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &steep_bytes, &steep_ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(!held.opaque(at([4, 4, 8])), "unmarked natural opaque voxel above does NOT seal lower steep voxel");
    assert!(!held.opaque(at([4, 5, 8])), "upper steep natural voxel also clears");

    // Mark::Whole glass above does NOT seal, while Mark::Whole stone above DOES seal (in-chunk and cross-chunk).
    let mut foot_blocks = air();
    chunk::load(&slope_bytes, &mut foot_blocks);
    let mut foot_ground = ground.clone();
    foot_blocks[local_index(4, 6, 9)] = glass_vox;
    foot_ground.set_mark([4, 6, 9], Some(Mark::Whole));
    foot_blocks[local_index(5, 6, 9)] = stone_vox;
    foot_ground.set_mark([5, 6, 9], Some(Mark::Whole));
    let foot_packed = pack(&foot_blocks);
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &foot_packed, &foot_ground)]);
    let held = OpacityBox { words: &words, centre };
    assert!(!held.opaque(at([4, 5, 9])), "transparent Mark::Whole glass above does not seal wall foot");
    assert!(held.opaque(at([5, 5, 9])), "opaque Mark::Whole block above seals wall foot");

    // Top chunk border (ly == 15): chunk above missing -> stays opaque; open chunk above -> clears;
    // Mark::Whole stone at (5, 0, 9) in chunk above -> stays opaque.
    let ceil_slope = |z: i32| 14 * 256 + 77 + (z - 8) * 256;
    let (ceil_bytes, ceil_ground) = make_chunk(0, 0, &ceil_slope);
    let (above_bytes, mut above_ground) = make_chunk(1, 0, &ceil_slope);
    assert!(ceil_ground.filled([5, 15, 9]) && !ceil_ground.wholly_ground([5, 15, 9]));
    build(&mut words, [&open; BEAM_BOX_COLUMNS], &[(ChunkPos::new(0, 0, 0), &ceil_bytes, &ceil_ground)]);
    assert!(OpacityBox { words: &words, centre }.opaque(at([5, 15, 9])), "ly==15 with chunk above unheld stays opaque");
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &ceil_bytes, &ceil_ground), (ChunkPos::new(0, 1, 0), &above_bytes, &above_ground)],
    );
    assert!(!OpacityBox { words: &words, centre }.opaque(at([5, 15, 9])), "ly==15 with open chunk above clears");
    let mut above_blocks = air();
    chunk::load(&above_bytes, &mut above_blocks);
    above_blocks[local_index(5, 0, 9)] = stone_vox;
    above_ground.set_mark([5, 0, 9], Some(Mark::Whole));
    let above_wall = pack(&above_blocks);
    build(
        &mut words,
        [&open; BEAM_BOX_COLUMNS],
        &[(ChunkPos::new(0, 0, 0), &ceil_bytes, &ceil_ground), (ChunkPos::new(0, 1, 0), &above_wall, &above_ground)],
    );
    assert!(
        OpacityBox { words: &words, centre }.opaque(at([5, 15, 9])),
        "ly==15 under Mark::Whole stone in chunk above stays opaque"
    );
}
