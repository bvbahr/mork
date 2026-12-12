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
const WIDEST: ConeContent = ConeContent { half_angle_degrees: MAX_CONE_HALF_ANGLE_DEGREES, range_m: MAX_CONE_RANGE_M };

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
fn world_opaque(v: VoxelPos) -> bool {
    mix(v.x >> 3, v.y >> 3, v.z >> 3).is_multiple_of(3) && mix(v.x, v.y, v.z).is_multiple_of(4)
}

fn built(centre: VoxelPos) -> Vec<u32> {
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
