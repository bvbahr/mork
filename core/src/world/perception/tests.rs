use super::*;
use crate::content::ConeContent;
use crate::content::tests_support::{test_block, test_shared};
use crate::world::block::AIR;
use crate::world::coords::{AREA, MAX_Y};
use crate::world::day::Phase;
use crate::world::light::{ACTOR_BOX_CHUNKS, ACTOR_BOX_CHUNKS_A_SIDE, ACTOR_BOX_COLUMNS, NO_TOP, box_chunk_offset};

const OPEN_TOPS: ColumnTops = [NO_TOP; AREA];
const PITCH_DARK: SkyLevels = SkyLevels { level: 0, floor: 0 };
const NOON_SKY: SkyLevels = SkyLevels { level: MAX_LIGHT, floor: 0 };
const BASE_NIGHT: SkyLevels = SkyLevels { level: 4, floor: 2 };
const TEST_NIGHT: SkyLevels = SkyLevels { level: 2, floor: 0 };

/// A viewer at world metres `[x, y, z]` facing `yaw` with `fov` degrees and `ranges`.
fn viewer_at(metres: [f32; 3], yaw: u16, fov: f32, ranges: SightRanges) -> Viewer {
    let origin = MorkPosition { chunk: [0, 0, 0], offset: [0.0; 3] };
    Viewer { eye: origin.moved(metres).expect("in world"), yaw, field_of_view_deg: fov, ranges }
}

/// A single-voxel body at `v`.
fn unit_body(v: VoxelPos) -> Body {
    Body { low: v, high: v }
}

/// World-space metres of voxel `v`'s centre.
fn voxel_centre_m(v: VoxelPos) -> [f32; 3] {
    [(v.x as f32 + 0.5) * VOXEL_METRES, (v.y as f32 + 0.5) * VOXEL_METRES, (v.z as f32 + 0.5) * VOXEL_METRES]
}

/// Runs `perceive` in a world where every chunk and column is held, blocks come from `block_at`,
/// and column tops are `tops`.
#[allow(clippy::too_many_arguments)]
fn run_world(
    viewer: &Viewer,
    body: Body,
    sky: SkyLevels,
    point_lights: &[(VoxelPos, u8)],
    beams: &[Beam],
    tops: &ColumnTops,
    block_at: impl Fn(VoxelPos) -> MorkBlockId,
) -> (Verdict, BodyLight) {
    let table = test_shared().table();
    let block_at = &block_at;
    let mut actor_box = ActorBox::new();
    let mut out = BodyLight::empty(body);
    let verdict = perceive(
        viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        sky,
        point_lights,
        beams,
        |_, dst| {
            *dst = *tops;
            true
        },
        |chunk| Some(move |i| block_at(chunk.voxel(i))),
        |v| table.opaque(block_at(v)),
    );
    (verdict, out)
}

#[test]
fn lit_at_threshold_is_seen_within_scaled_range_and_below_threshold_is_never_seen() {
    let ranges = SightRanges::new(12.0, 4, 0.4); // range(4) = 4.8 m
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);

    // At exactly threshold (level 4): seen within s * R (4.7 m), dark just beyond (4.9 m).
    let near = viewer_at([centre[0], centre[1], centre[2] - 4.7], 0, 120.0, ranges);
    let (v, light) = run_world(&near, body, PITCH_DARK, &[(target, 4)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert_eq!(light.level(target), 4);

    let far = viewer_at([centre[0], centre[1], centre[2] - 4.9], 0, 120.0, ranges);
    let (v, light) = run_world(&far, body, PITCH_DARK, &[(target, 4)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Dark);
    assert_eq!(light.lit_count(4), 1);

    // One level below threshold (level 3): not seen at ANY distance, even distance 0.
    for dist in [0.0, 0.5, 2.0] {
        let at = viewer_at([centre[0], centre[1], centre[2] - dist], 0, 360.0, ranges);
        let (v, light) = run_world(&at, body, PITCH_DARK, &[(target, 3)], &[], &OPEN_TOPS, |_| AIR);
        assert_eq!(v, Verdict::Dark, "level 3 at distance {dist} must not be seen");
        assert_eq!(light.level(target), 3);
        assert_eq!(light.lit_count(4), 0);
    }
}

#[test]
fn each_voxel_level_decides_its_own_range() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);

    for level in [4u8, 5, 8, 12, MAX_LIGHT] {
        let r = ranges.range_m(level);
        let inside = viewer_at([centre[0], centre[1], centre[2] - (r - 0.05)], 0, 360.0, ranges);
        let (v, _) = run_world(&inside, body, PITCH_DARK, &[(target, level)], &[], &OPEN_TOPS, |_| AIR);
        assert_eq!(v, Verdict::Seen, "level {level} should be seen inside {r} m");

        let outside = viewer_at([centre[0], centre[1], centre[2] - (r + 0.05)], 0, 360.0, ranges);
        let (v, _) = run_world(&outside, body, PITCH_DARK, &[(target, level)], &[], &OPEN_TOPS, |_| AIR);
        let expected = if level == MAX_LIGHT { Verdict::OutOfSight } else { Verdict::Dark };
        assert_eq!(v, expected, "level {level} should not be seen beyond {r} m");
    }

    // Exact boundary cases (binary-exact distances 5.0 m and 10.0 m): seen at dist == range.
    let exact_ranges = SightRanges::new(10.0, 4, 0.5);
    for (level, exact_r) in [(4u8, 5.0_f32), (MAX_LIGHT, 10.0_f32)] {
        let at_boundary = viewer_at([centre[0], centre[1], centre[2] - exact_r], 0, 360.0, exact_ranges);
        let (v, _) = run_world(&at_boundary, body, PITCH_DARK, &[(target, level)], &[], &OPEN_TOPS, |_| AIR);
        assert_eq!(v, Verdict::Seen, "level {level} must be seen at exact boundary {exact_r} m");
    }

    // Mixed-level body: nearer voxel z=0 is level 4 (range 4.8 m, dist 7.0 m) while farther voxel
    // z=8 is level 12 (range ~10.04 m, dist 11.0 m). Every voxel is beyond its own level's range,
    // whereas applying the body's max level (12) to the nearer voxel would falsely see it at 7.0 m.
    let mixed_body = Body { low: VoxelPos::new(0, 10, 0), high: VoxelPos::new(0, 10, 8) };
    let far = VoxelPos::new(0, 10, 8);
    let viewer_dark = viewer_at([centre[0], centre[1], centre[2] - 7.0], 0, 120.0, ranges);
    let (v, light) = run_world(&viewer_dark, mixed_body, PITCH_DARK, &[(far, 12)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(light.level(target), 4);
    assert_eq!(light.level(far), 12);
    assert_eq!(v, Verdict::Dark, "max body level must not grant range to a nearer dim voxel");

    // Control: stepping 1.0 m closer brings the level-12 far voxel (now 10.0 m) within its range.
    let viewer_seen = viewer_at([centre[0], centre[1], centre[2] - 6.0], 0, 120.0, ranges);
    let (v, _) = run_world(&viewer_seen, mixed_body, PITCH_DARK, &[(far, 12)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
}

#[test]
fn beyond_full_range_or_outside_fov_is_out_of_sight_without_computing_light() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let table = test_shared().table();

    let assert_culls_without_light = |viewer: &Viewer, label: &str| {
        let mut actor_box = ActorBox::new();
        let mut out = BodyLight::empty(body);
        let called = std::cell::Cell::new(false);
        let v = perceive(
            viewer,
            body,
            &mut actor_box,
            &mut out,
            &table,
            NOON_SKY,
            &[],
            &[],
            |_, _| {
                called.set(true);
                false
            },
            |_| -> Option<fn(usize) -> MorkBlockId> {
                called.set(true);
                None
            },
            |_| false,
        );
        assert_eq!(v, Verdict::OutOfSight, "{label}");
        assert!(!called.get(), "{label}: light inputs must not be queried when out of sight");
    };

    // Beyond full range (12.1 m > 12.0 m), facing target.
    let too_far = viewer_at([centre[0], centre[1], centre[2] - 12.1], 0, 120.0, ranges);
    assert_culls_without_light(&too_far, "beyond full range");

    // Within range (5 m), facing directly away (+z when target is at -z).
    let behind = viewer_at([centre[0], centre[1], centre[2] + 5.0], 0, 120.0, ranges);
    assert_culls_without_light(&behind, "behind viewer");

    // Just outside 120° FOV (65° off +z).
    let angle = 65.0_f32.to_radians();
    let off_side =
        viewer_at([centre[0] - 5.0 * angle.sin(), centre[1], centre[2] - 5.0 * angle.cos()], 0, 120.0, ranges);
    assert_culls_without_light(&off_side, "outside 120 deg FOV");
}

#[test]
fn behind_opaque_voxel_is_hidden_with_light_computed() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let stone = test_block("stone");
    let target = VoxelPos::new(0, 10, 10);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - 4.0], 0, 120.0, ranges);

    let (v, light) = run_world(&viewer, body, NOON_SKY, &[], &[], &OPEN_TOPS, |p| {
        if p == VoxelPos::new(0, 10, 6) { stone } else { AIR }
    });
    assert_eq!(v, Verdict::Hidden);
    assert_eq!(light.level(target), MAX_LIGHT, "light was computed before line of sight");
    assert_eq!(light.lit_count(4), 1);
}

#[test]
fn walk_into_unheld_chunk_is_blocked() {
    let ranges = SightRanges::new(32.0, 4, 0.4);
    let target = VoxelPos::new(56, 10, 0); // chunk x = 3; ActorBox spans x = 42..=78 (chunks 2..=4)
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    // Viewer in held chunk (0, 0, 0) at x = 8 voxels (24 m away along -x), looking +x.
    let quarter = u16::try_from(crate::movement::YAW_STEPS / 4).expect("quarter turn");
    let viewer = viewer_at([centre[0] - 24.0, centre[1], centre[2]], quarter, 120.0, ranges);
    let table = test_shared().table();
    let mut actor_box = ActorBox::new();
    let mut out = BodyLight::empty(body);
    // Intermediate chunk (1, 0, 0) is outside target's ActorBox (chunks 2..=4) and not where the
    // viewer starts (chunk 0), so the walk starts in held space and enters unheld space mid-ray.
    let unheld = ChunkPos::new(1, 0, 0);
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, dst| {
            *dst = OPEN_TOPS;
            true
        },
        |chunk| (chunk != unheld).then_some(|_| AIR),
        |p| p.chunk() == unheld,
    );
    assert_eq!(v, Verdict::Hidden, "walk crossing an unheld intermediate chunk is blocked");
    assert_eq!(out.level(target), MAX_LIGHT);

    // Control: with the intermediate chunk held, the walk succeeds.
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, dst| {
            *dst = OPEN_TOPS;
            true
        },
        |_| Some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Seen);
}

#[test]
fn body_light_packs_maximum_9x9x9_body_and_reuses_for_smaller_body() {
    let body = Body { low: VoxelPos::new(-4, 10, -4), high: VoxelPos::new(4, 18, 4) };
    assert!(body.fits());
    assert_eq!(MAX_BODY_VOXELS, 9);
    let mut light = BodyLight::empty(body);

    // Fill all 729 slots with distinct neighboring levels (1, 3, 7 are coprime to 16).
    let expected = |dx: i32, dy: i32, dz: i32| ((dx + 3 * dz + 7 * dy) % (i32::from(MAX_LIGHT) + 1)) as u8;
    let mut by_level = [0u16; 16];
    for dy in 0..9 {
        for dz in 0..9 {
            for dx in 0..9 {
                let level = expected(dx, dy, dz);
                by_level[usize::from(level)] += 1;
                light.set(VoxelPos::new(body.low.x + dx, body.low.y + dy, body.low.z + dz), level);
            }
        }
    }
    for dy in 0..9 {
        for dz in 0..9 {
            for dx in 0..9 {
                let v = VoxelPos::new(body.low.x + dx, body.low.y + dy, body.low.z + dz);
                assert_eq!(light.level(v), expected(dx, dy, dz), "mismatch at ({dx}, {dy}, {dz})");
            }
        }
    }
    // Check final slot (728 -> high corner) explicitly and lit counts through 729.
    assert_eq!(light.level(body.high), expected(8, 8, 8));
    assert_eq!(light.lit_count(0), 729);
    assert_eq!(light.lit_count(MAX_LIGHT + 1), 0);
    for t in 1..=MAX_LIGHT {
        let want: u16 = by_level[usize::from(t)..].iter().sum();
        assert_eq!(light.lit_count(t), want, "lit_count({t})");
    }

    // All 729 voxels lit at MAX_LIGHT.
    for dy in 0..9 {
        for dz in 0..9 {
            for dx in 0..9 {
                light.set(VoxelPos::new(body.low.x + dx, body.low.y + dy, body.low.z + dz), MAX_LIGHT);
            }
        }
    }
    assert_eq!(light.lit_count(MAX_LIGHT), 729);

    // Reusing the same BodyLight via compute for a smaller dark body clears all prior nibbles.
    let small = Body { low: VoxelPos::new(0, 10, 0), high: VoxelPos::new(1, 11, 1) };
    let table = test_shared().table();
    let mut actor_box = ActorBox::new();
    let ok = light.compute(
        &mut actor_box,
        small,
        &table,
        PITCH_DARK,
        &[],
        &[],
        |_, dst| {
            *dst = OPEN_TOPS;
            true
        },
        |_| Some(|_| AIR),
        |_| false,
    );
    assert!(ok);
    assert_eq!(light.body(), small);
    assert_eq!(light.lit_count(1), 0);
    assert_eq!(light.lit_count(0), 8);
}

#[test]
fn unheld_in_world_box_chunk_is_unavailable_and_box_above_world_top_is_lit() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let table = test_shared().table();

    // Missing in-world chunk of the box -> Unavailable.
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - 4.0], 0, 120.0, ranges);
    let mut actor_box = ActorBox::new();
    let mut out = BodyLight::empty(body);
    let missing_chunk = ChunkPos::new(0, 0, 0);
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, dst| {
            *dst = OPEN_TOPS;
            true
        },
        |chunk| (chunk != missing_chunk).then_some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Unavailable);

    // Missing column tops -> Unavailable.
    let missing_col = ColumnPos::new(0, 0);
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |col, dst| {
            if col == missing_col {
                return false;
            }
            *dst = OPEN_TOPS;
            true
        },
        |_| Some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Unavailable);

    // Target near MAX_Y so its ActorBox extends above the world's top: out-of-world chunks are not
    // requested, stay open from tops, and the target is lit and seen.
    let high_target = VoxelPos::new(0, MAX_Y - 2, 0);
    let high_body = unit_body(high_target);
    let high_centre = voxel_centre_m(high_target);
    let high_viewer = viewer_at([high_centre[0], high_centre[1], high_centre[2] - 4.0], 0, 120.0, ranges);
    let mut high_out = BodyLight::empty(high_body);
    let v = perceive(
        &high_viewer,
        high_body,
        &mut actor_box,
        &mut high_out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, dst| {
            *dst = OPEN_TOPS;
            true
        },
        |chunk| {
            assert!(chunk.in_world(), "chunks above MAX_Y must not be requested");
            Some(|_| AIR)
        },
        |_| false,
    );
    assert_eq!(v, Verdict::Seen);
    assert_eq!(high_out.level(high_target), MAX_LIGHT);
}

#[test]
fn aligned_box_only_requests_intersecting_columns_and_chunks() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let table = test_shared().table();

    // Box origin is (0, 0, 0), span 0..=36 on each axis -> only chunks/columns in 0..=2 intersect.
    let target = VoxelPos::new(14, 14, 14);
    let body = unit_body(target);
    assert_eq!(body.box_origin(), VoxelPos::new(0, 0, 0));
    assert_eq!(body.box_chunks(), (ChunkPos::new(0, 0, 0), ChunkPos::new(2, 2, 2)));

    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - 4.0], 0, 120.0, ranges);
    let mut actor_box = ActorBox::new();
    let mut out = BodyLight::empty(body);
    let in_col = |col: ColumnPos| (0..=2).contains(&col.x) && (0..=2).contains(&col.z);
    let in_chunk = |c: ChunkPos| (0..=2).contains(&c.x) && (0..=2).contains(&c.y) && (0..=2).contains(&c.z);

    // Refusing every nonintersecting column and chunk still leaves the aligned box available.
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |col, dst| {
            if !in_col(col) {
                return false;
            }
            *dst = OPEN_TOPS;
            true
        },
        |chunk| in_chunk(chunk).then_some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Seen);
    assert_eq!(out.level(target), MAX_LIGHT);

    // Control: refusing an actually intersecting column makes it unavailable.
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |col, dst| {
            if !in_col(col) || col == ColumnPos::new(2, 2) {
                return false;
            }
            *dst = OPEN_TOPS;
            true
        },
        |chunk| in_chunk(chunk).then_some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Unavailable);

    // Control: refusing an actually intersecting chunk makes it unavailable.
    let v = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut out,
        &table,
        NOON_SKY,
        &[],
        &[],
        |col, dst| {
            if !in_col(col) {
                return false;
            }
            *dst = OPEN_TOPS;
            true
        },
        |chunk| (in_chunk(chunk) && chunk != ChunkPos::new(2, 2, 2)).then_some(|_| AIR),
        |_| false,
    );
    assert_eq!(v, Verdict::Unavailable);
}

#[test]
fn lit_only_by_own_carried_light_or_another_carrier() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - 4.0], 0, 120.0, ranges);

    // Dark with no carried light.
    let (v, _) = run_world(&viewer, body, PITCH_DARK, &[], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Dark);

    // Lit by own carried light (level 8 at target).
    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[(target, 8)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert_eq!(light.level(target), 8);

    // Lit only by another carrier 2 voxels away (8 - 2 = 6 >= 4).
    let other = VoxelPos::new(2, 10, 0);
    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[(other, 8)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert_eq!(light.level(target), 6);

    // Multi-source flood takes the maximum of both carriers.
    let close = VoxelPos::new(-1, 10, 0);
    let (_, both) = run_world(&viewer, body, PITCH_DARK, &[(other, 8), (close, 9)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(both.level(target), 8, "max(8 - 2, 9 - 1) = 8");
}

#[test]
fn lit_by_a_beam_and_dark_when_beam_is_blocked() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let stone = test_block("stone");
    let target = VoxelPos::new(0, 10, 10);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - 4.0], 0, 120.0, ranges);

    // Beam at (0, 10, 2) shining along +z toward target (distance 8 voxels = 4 m out of 10 m).
    let beam_origin = MorkPosition { chunk: [0, 0, 0], offset: [0.0; 3] }
        .moved(voxel_centre_m(VoxelPos::new(0, 10, 2)))
        .expect("in world");
    let cone = ConeContent { half_angle_degrees: 30, range_m: 10 };
    let beam = Beam::new(cone, 12, &beam_origin, 0, 0);

    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[], &[beam], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert!(light.level(target) >= 4, "beam lights target: got {}", light.level(target));

    // A wall at (0, 10, 4) blocks the beam before it reaches the target, leaving the target unlit
    // (Dark rather than Hidden).
    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[], &[beam], &OPEN_TOPS, |p| {
        if p == VoxelPos::new(0, 10, 4) { stone } else { AIR }
    });
    assert_eq!(v, Verdict::Dark);
    assert_eq!(light.level(target), 0);
}

#[test]
fn lit_voxel_hidden_while_visible_voxel_is_dark() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let stone = test_block("stone");
    // Two-voxel body: x = 0 (lit at threshold 4, blocked by a single stone at (0, 10, 8)) and
    // x = 1 (in clear view, but only level 3 from the point light at x = 0, below threshold).
    let body = Body { low: VoxelPos::new(0, 10, 10), high: VoxelPos::new(1, 10, 10) };
    let viewer = viewer_at([0.5, 5.25, 2.25], 0, 120.0, ranges);
    let wall = |p: VoxelPos| if p == VoxelPos::new(0, 10, 8) { stone } else { AIR };
    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[(VoxelPos::new(0, 10, 10), 4)], &[], &OPEN_TOPS, wall);
    assert_eq!(light.level(VoxelPos::new(0, 10, 10)), 4, "hidden voxel is lit");
    assert_eq!(light.level(VoxelPos::new(1, 10, 10)), 3, "visible voxel is below threshold");
    assert_eq!(v, Verdict::Hidden);
}

#[test]
fn target_straddling_fov_edge_dark_inside_and_lit_outside_is_not_seen() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    // Viewer at (0, 5.25, 0) facing +z with 90° FOV (half-angle 45°, so x <= z is inside FOV).
    let viewer = viewer_at([0.0, 5.25, 0.0], 0, 90.0, ranges);
    // Body spans x = 3..=5 at z = 4 (z centre 2.25 m): x = 3 (1.75 m, 37.9°) and x = 4 (2.25 m,
    // 45°) are inside FOV, while x = 5 (2.75 m, 50.7°) is outside it. A level-4 point light at
    // (5, 10, 4) lights only the outside-FOV voxel at threshold 4, falling off to 3 and 2 inside.
    let body = Body { low: VoxelPos::new(3, 10, 4), high: VoxelPos::new(5, 10, 4) };
    let lit_outside = VoxelPos::new(5, 10, 4);
    let (v, light) = run_world(&viewer, body, PITCH_DARK, &[(lit_outside, 4)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(light.level(lit_outside), 4);
    assert_eq!(light.level(VoxelPos::new(4, 10, 4)), 3);
    assert_eq!(light.level(VoxelPos::new(3, 10, 4)), 2);
    assert_eq!(v, Verdict::Dark, "lit voxel is outside FOV while voxels inside FOV are dark");
}

#[test]
fn noon_sky_over_open_ground_is_seen_at_full_range() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);

    let inside = viewer_at([centre[0], centre[1], centre[2] - 11.9], 0, 120.0, ranges);
    let (v, light) = run_world(&inside, body, NOON_SKY, &[], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert_eq!(light.level(target), MAX_LIGHT);

    let outside = viewer_at([centre[0], centre[1], centre[2] - 12.1], 0, 120.0, ranges);
    let (v, _) = run_world(&outside, body, NOON_SKY, &[], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::OutOfSight);
}

#[test]
fn base_night_open_overhang_and_cave() {
    let ranges = SightRanges::new(12.0, 4, 0.4); // at moon level 4: range = 4.8 m
    let stone = test_block("stone");
    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);

    // Open ground: sky 15 -> perceived 4 -> seen within 4.8 m, dark beyond.
    let near = viewer_at([centre[0], centre[1], centre[2] - 4.7], 0, 120.0, ranges);
    let (v, light) = run_world(&near, body, BASE_NIGHT, &[], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Seen);
    assert_eq!(light.level(target), 4);

    let far = viewer_at([centre[0], centre[1], centre[2] - 5.0], 0, 120.0, ranges);
    let (v, _) = run_world(&far, body, BASE_NIGHT, &[], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v, Verdict::Dark);

    // Under an overhang (roof at y = 14 over x = -2..=2, z = -2..=2): sky light reaches indirectly
    // at < 15 -> scaled to <= 3, floored at 2 -> below threshold 4, so dark even at 1 m.
    let roof = |p: VoxelPos| {
        if p.y == 14 && (-2..=2).contains(&p.x) && (-2..=2).contains(&p.z) { stone } else { AIR }
    };
    let roof = &roof;
    let mut roof_tops = OPEN_TOPS;
    for z in -2..=2 {
        for x in -2..=2 {
            let v = VoxelPos::new(x, 14, z);
            if v.chunk().x == 0 && v.chunk().z == 0 {
                roof_tops[v.column_index()] = 14;
            }
        }
    }
    let close = viewer_at([centre[0], centre[1], centre[2] - 1.0], 0, 120.0, ranges);
    let table = test_shared().table();
    let mut actor_box = ActorBox::new();
    let mut out = BodyLight::empty(body);
    let v = perceive(
        &close,
        body,
        &mut actor_box,
        &mut out,
        &table,
        BASE_NIGHT,
        &[],
        &[],
        |col, dst| {
            *dst = if col == ColumnPos::new(0, 0) { roof_tops } else { OPEN_TOPS };
            true
        },
        |chunk| Some(move |i| roof(chunk.voxel(i))),
        |p| table.opaque(roof(p)),
    );
    assert_eq!(v, Verdict::Dark, "under an overhang at base night is below threshold");
    assert!(out.level(target) >= 2 && out.level(target) < 4, "floored at 2, below 4: got {}", out.level(target));

    // Sealed cave (solid roof everywhere at y = 20): no sky light reaches -> perceived 0 -> dark.
    let cave_tops = [20; AREA];
    let (v, light) = run_world(&close, body, BASE_NIGHT, &[], &[], &cave_tops, |p| if p.y == 20 { stone } else { AIR });
    assert_eq!(v, Verdict::Dark);
    assert_eq!(light.level(target), 0);
}

#[test]
fn brighter_carried_light_is_seen_from_further_candle_vs_glowstick() {
    let ranges = SightRanges::new(12.0, 4, 0.4);
    let candle_level = 5;
    let glowstick_level = 8;
    let candle_range = ranges.range_m(candle_level);
    let glowstick_range = ranges.range_m(glowstick_level);
    assert!(candle_range < glowstick_range);
    let mid = (candle_range + glowstick_range) * 0.5;

    let target = VoxelPos::new(0, 10, 0);
    let body = unit_body(target);
    let centre = voxel_centre_m(target);
    let viewer = viewer_at([centre[0], centre[1], centre[2] - mid], 0, 360.0, ranges);

    let (v_candle, light_candle) =
        run_world(&viewer, body, TEST_NIGHT, &[(target, candle_level)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v_candle, Verdict::Dark, "candle at {mid} m is past {candle_range} m");
    assert_eq!(light_candle.level(target), candle_level);
    assert_eq!(light_candle.lit_count(4), 1);

    let (v_glow, light_glow) =
        run_world(&viewer, body, TEST_NIGHT, &[(target, glowstick_level)], &[], &OPEN_TOPS, |_| AIR);
    assert_eq!(v_glow, Verdict::Seen, "glowstick at {mid} m is within {glowstick_range} m");
    assert_eq!(light_glow.level(target), glowstick_level);
}

/// Lights `body` under an overhang from scratch (`compute`) or, when `held` has the world's light of
/// it, again (`relight`), with a world that fails the test if it is read while `held` is given and
/// no point light needs the box.
fn lit_under_roof(held: Option<&mut BodyLight>, sky: SkyLevels, point_lights: &[(VoxelPos, u8)]) -> BodyLight {
    let stone = test_block("stone");
    let body = Body { low: VoxelPos::new(0, 10, 0), high: VoxelPos::new(1, 11, 1) };
    let roof = move |p: VoxelPos| {
        if p.y == 14 && (-2..=2).contains(&p.x) && (-2..=2).contains(&p.z) { stone } else { AIR }
    };
    let mut roof_tops = OPEN_TOPS;
    for z in 0..=2 {
        for x in 0..=2 {
            roof_tops[VoxelPos::new(x, 14, z).column_index()] = 14;
        }
    }
    let table = test_shared().table();
    let mut actor_box = ActorBox::new();
    let reads_world = held.is_none() || !point_lights.is_empty();
    let tops = |col: ColumnPos, dst: &mut ColumnTops| {
        assert!(reads_world, "a relit body's tops are not read");
        *dst = if col == ColumnPos::new(0, 0) { roof_tops } else { OPEN_TOPS };
        true
    };
    let chunks = |chunk: ChunkPos| {
        assert!(reads_world, "a relit body's chunks are not read");
        Some(move |i| roof(chunk.voxel(i)))
    };
    let opaque = |v| table.opaque(roof(v));
    if let Some(light) = held {
        assert!(light.holds_world_of(body));
        assert!(light.relight(&mut actor_box, &table, sky, point_lights, &[], tops, chunks, opaque));
        *light
    } else {
        let mut light = BodyLight::empty(body);
        assert!(light.compute(&mut actor_box, body, &table, sky, point_lights, &[], tops, chunks, opaque));
        light
    }
}

#[test]
fn a_body_relit_from_its_held_world_light_is_lit_as_if_flooded_again() {
    let carried = [(VoxelPos::new(3, 10, 0), 9)];
    let mut held = lit_under_roof(None, NOON_SKY, &[]);
    assert!(held.lit_count(1) > 0, "the roof leaves the body some light");
    for (sky, lights) in
        [(BASE_NIGHT, &[][..]), (PITCH_DARK, &[][..]), (NOON_SKY, &carried[..]), (BASE_NIGHT, &carried[..])]
    {
        let fresh = lit_under_roof(None, sky, lights);
        let relit = lit_under_roof(Some(&mut held), sky, lights);
        for y in 10..=11 {
            for z in 0..=1 {
                for x in 0..=1 {
                    let v = VoxelPos::new(x, y, z);
                    assert_eq!(relit.level(v), fresh.level(v), "{v:?} under {sky:?} with {lights:?}");
                }
            }
        }
    }
}

#[test]
fn a_failed_light_holds_no_world_light() {
    let body = unit_body(VoxelPos::new(0, 10, 0));
    let table = test_shared().table();
    let mut light = BodyLight::empty(body);
    let mut actor_box = ActorBox::new();
    assert!(light.compute(
        &mut actor_box,
        body,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, d| {
            *d = OPEN_TOPS;
            true
        },
        |_| Some(|_| AIR),
        |_| false
    ));
    assert!(light.holds_world_of(body));
    assert!(!light.compute(
        &mut actor_box,
        body,
        &table,
        NOON_SKY,
        &[],
        &[],
        |_, _| false,
        |_| Some(|_| AIR),
        |_| false
    ));
    assert!(!light.holds_world_of(body));
}

#[test]
fn a_record_lit_again_for_a_smaller_body_equals_a_fresh_record() {
    let table = test_shared().table();
    let light_of = |light: &mut BodyLight, body: Body| {
        let mut actor_box = ActorBox::new();
        assert!(light.compute(
            &mut actor_box,
            body,
            &table,
            NOON_SKY,
            &[],
            &[],
            |_, d| {
                *d = OPEN_TOPS;
                true
            },
            |_| Some(|_| AIR),
            |_| false
        ));
    };
    let large = Body { low: VoxelPos::new(0, 10, 0), high: VoxelPos::new(3, 12, 3) };
    let small = unit_body(VoxelPos::new(0, 10, 0));
    let mut reused = BodyLight::empty(large);
    light_of(&mut reused, large);
    light_of(&mut reused, small);
    let mut fresh = BodyLight::empty(small);
    light_of(&mut fresh, small);
    assert!(reused == fresh, "nothing of the larger body's world light stays behind");
}

/// The sight reach under a day whose two phases have these sky floors.
fn reach_under_floors(floors: [u8; 2], seen_from: u8) -> usize {
    let phase =
        |at_ms, sky_floor| Phase { at_ms, sky_level: MAX_LIGHT, sky_floor, sky_colour: [0; 3], light_colour: [255; 3] };
    sight_reach(&Day::new(1, 0, &[phase(0, floors[0]), phase(43_200_000, floors[1])]), seen_from)
}

fn mix(seed: u32, x: i32, y: i32, z: i32) -> u32 {
    let h = seed.wrapping_mul(0x27d4_eb2f)
        ^ (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
    let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h ^ h >> 12
}

#[derive(Clone, Copy, Debug)]
enum Land {
    Open,
    Rooms,
    Tunnels,
}

/// Generated ground about the chunk at the origin's corner: column tops and the blocks under them,
/// with lamps here and there.
#[derive(Clone, Copy, Debug)]
struct Ground {
    land: Land,
    seed: u32,
    stone: MorkBlockId,
    glass: MorkBlockId,
    lamp: MorkBlockId,
}

impl Ground {
    fn new(land: Land, seed: u32) -> Self {
        Self { land, seed, stone: test_block("stone"), glass: test_block("glass"), lamp: test_block("lamp") }
    }

    fn top(&self, x: i32, z: i32) -> i32 {
        let h = mix(self.seed, x, 0, z);
        match self.land {
            Land::Open if h.is_multiple_of(19) => 22 + (h >> 8) as i32 % 9,
            Land::Open => 17 + (h >> 8) as i32 % 3,
            // A roof with a few shafts down to the floor.
            Land::Rooms if h.is_multiple_of(151) => 17,
            Land::Rooms => 30,
            Land::Tunnels if x.rem_euclid(17) == self.seed as i32 % 17 && z.rem_euclid(3) == 0 => 17,
            Land::Tunnels => 34,
        }
    }

    fn block(&self, v: VoxelPos) -> MorkBlockId {
        let top = self.top(v.x, v.z);
        let h = mix(self.seed, v.x, v.y, v.z);
        if v.y > top {
            return if h.is_multiple_of(911) { self.lamp } else { AIR };
        }
        if v.y == top {
            return self.stone;
        }
        let open = v.y > 17
            && match self.land {
                Land::Open => false,
                // Walls every seven voxels, holed.
                Land::Rooms => (v.x.rem_euclid(7) != 0 && v.z.rem_euclid(7) != 0) || h.is_multiple_of(4),
                // Corridors two voxels high and one wide along either axis.
                Land::Tunnels => (20..22).contains(&v.y) && (v.z.rem_euclid(6) == 0 || v.x.rem_euclid(11) == 0),
            };
        if !open {
            self.stone
        } else if h.is_multiple_of(307) {
            self.lamp
        } else if h.is_multiple_of(41) {
            self.glass
        } else {
            AIR
        }
    }

    fn column_tops(&self, column: ColumnPos) -> ColumnTops {
        std::array::from_fn(|c| {
            let (x, z) = column.voxel_column(c);
            self.top(x, z)
        })
    }

    /// The light of `body` as `reach` floods it.
    fn lit(&self, reach: usize, body: Body, sky: SkyLevels, points: &[(VoxelPos, u8)]) -> BodyLight {
        let table = test_shared().table();
        let mut actor_box = ActorBox::new();
        actor_box.set_reach(reach);
        let mut light = BodyLight::empty(body);
        assert!(light.compute(
            &mut actor_box,
            body,
            &table,
            sky,
            points,
            &[],
            |column, tops| {
                *tops = self.column_tops(column);
                true
            },
            |chunk| Some(move |i| self.block(chunk.voxel(i))),
            |v| table.opaque(self.block(v)),
        ));
        light
    }

    /// The light of `body` by the flood of its whole box, begun as a light job begins one.
    fn lit_whole(&self, body: Body, sky: SkyLevels, points: &[(VoxelPos, u8)]) -> BodyLight {
        let table = test_shared().table();
        let first = body.box_origin().chunk();
        let tops: [ColumnTops; ACTOR_BOX_COLUMNS] = std::array::from_fn(|c| {
            let (dx, dz) = (c % ACTOR_BOX_CHUNKS_A_SIDE, c / ACTOR_BOX_CHUNKS_A_SIDE);
            self.column_tops(ColumnPos::new(first.x + dx as i32, first.z + dz as i32))
        });
        let mut actor_box = ActorBox::new();
        actor_box.begin(body, std::array::from_fn(|c| &tops[c]));
        for n in 0..ACTOR_BOX_CHUNKS {
            let [dx, dy, dz] = box_chunk_offset(n);
            let chunk = ChunkPos::new(first.x + dx as i32, first.y + dy as i32, first.z + dz as i32);
            actor_box.lay(n, |i| self.block(chunk.voxel(i)), &table);
        }
        let mut light = BodyLight::empty(body);
        actor_box.flood_world(&table, body);
        for_each_voxel(body, |v| light.set(v, perceived(actor_box.voxel_light(v), sky)));
        actor_box.flood_carried(points);
        for_each_voxel(body, |v| light.set(v, light.level(v).max(block(actor_box.voxel_light(v)))));
        light
    }
}

fn for_each_voxel(body: Body, mut f: impl FnMut(VoxelPos)) {
    for y in body.low.y..=body.high.y {
        for z in body.low.z..=body.high.z {
            for x in body.low.x..=body.high.x {
                f(VoxelPos::new(x, y, z));
            }
        }
    }
}

#[test]
fn every_voxel_mobs_can_see_is_lit_by_the_short_flood_as_by_the_whole_box() {
    let skies =
        [(MAX_LIGHT, 0), (MAX_LIGHT, 1), (4, 2), (9, 3), (0, 0)].map(|(level, floor)| SkyLevels { level, floor });
    // Voxels read at exactly the threshold, and below it lower than in the whole box.
    let (mut at_threshold, mut lower) = (0, 0);
    for land in [Land::Open, Land::Rooms, Land::Tunnels] {
        for seed in 1..=6u32 {
            let ground = Ground::new(land, seed);
            let at = |k: u32, span: u32| (mix(seed, k as i32, 7, 7) % span) as i32;
            let low = VoxelPos::new(at(1, 16), 19 + at(2, 3), at(3, 16));
            let body = Body { low, high: VoxelPos::new(low.x + at(4, 3), low.y + at(5, 4), low.z + at(6, 3)) };
            let points: Vec<_> = (0..seed % 4)
                .map(|k| {
                    let near = |j| at(10 + 4 * k + j, 33) - 16;
                    let eye = VoxelPos::new(low.x + near(0), 20 + at(10 + 4 * k + 1, 2), low.z + near(2));
                    (eye, 1 + at(10 + 4 * k + 3, u32::from(MAX_LIGHT)) as u8)
                })
                .collect();
            for sky in skies {
                let whole = ground.lit_whole(body, sky, &points);
                for seen_from in (sky.floor + 1)..=MAX_LIGHT {
                    let reach = reach_under_floors([sky.floor, sky.floor], seen_from);
                    let short = ground.lit(reach, body, sky, &points);
                    for_each_voxel(body, |v| {
                        let (short, whole) = (short.level(v), whole.level(v));
                        if short.max(whole) >= seen_from {
                            assert_eq!(short, whole, "{land:?} {seed}: {v:?} under {sky:?}, seen from {seen_from}");
                        }
                        at_threshold += usize::from(whole == seen_from);
                        lower += usize::from(short < whole);
                    });
                }
            }
        }
    }
    assert!(at_threshold > 0 && lower > 0, "the ground tells nothing apart: {at_threshold} {lower}");
}

#[test]
fn light_from_the_last_step_of_the_reach_is_seen() {
    let ground = Ground { land: Land::Open, seed: 0, stone: AIR, glass: AIR, lamp: AIR };
    let at = VoxelPos::new(3, 100, 9);
    for seen_from in 1..=MAX_LIGHT {
        let reach = reach_under_floors([0, 0], seen_from);
        let steps = i32::from(MAX_LIGHT - seen_from);
        for [dx, dy, dz] in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let eye = VoxelPos::new(at.x + dx * steps, at.y + dy * steps, at.z + dz * steps);
            let light = ground.lit(reach, unit_body(at), PITCH_DARK, &[(eye, MAX_LIGHT)]);
            assert_eq!(light.level(at), seen_from, "carried from {eye:?}");
        }
    }
}

#[test]
fn a_floor_at_the_threshold_keeps_the_whole_reach_whichever_phase_has_it() {
    assert_eq!(reach_under_floors([1, 2], 4), 11);
    assert_eq!(reach_under_floors([3, 3], 4), 11);
    assert_eq!(reach_under_floors([4, 0], 4), CARRIED_REACH);
    assert_eq!(reach_under_floors([0, 5], 4), CARRIED_REACH);

    // Rock but for a tunnel along x and, 14 steps from the body, a shaft open to the sky.
    let stone = test_block("stone");
    let table = test_shared().table();
    let body = unit_body(VoxelPos::new(0, 10, 0));
    let shaft = VoxelPos::new(14, 10, 0);
    let rock = |v: VoxelPos| {
        let open = v.z == 0 && (v.x == shaft.x && v.y >= 10 || (0..shaft.x).contains(&v.x) && v.y == 10);
        if open { AIR } else { stone }
    };
    let mut actor_box = ActorBox::new();
    actor_box.set_reach(reach_under_floors([0, 4], 4));
    let viewer = viewer_at([0.25, 5.25, 0.25], 0, 360.0, SightRanges::new(12.0, 4, 0.4));
    let mut light = BodyLight::empty(body);
    let verdict = perceive(
        &viewer,
        body,
        &mut actor_box,
        &mut light,
        &table,
        SkyLevels { level: 4, floor: 4 },
        &[],
        &[],
        |column, tops| {
            *tops = std::array::from_fn(|c| {
                let (x, z) = column.voxel_column(c);
                if (x, z) == (shaft.x, shaft.z) { NO_TOP } else { 40 }
            });
            true
        },
        |chunk| Some(move |i| rock(chunk.voxel(i))),
        |v| table.opaque(rock(v)),
    );
    assert_eq!(light.level(body.low), 4, "sky light of 1, lifted to the floor");
    assert_eq!(verdict, Verdict::Seen);
}

#[test]
fn a_body_kept_across_the_phases_of_the_sky_is_lit_as_the_whole_box_lights_it() {
    let skies = [(MAX_LIGHT, 0), (10, 1), (4, 2), (4, 3), (0, 0)].map(|(level, floor)| SkyLevels { level, floor });
    let table = test_shared().table();
    let reach = reach_under_floors([1, 3], 4);
    for land in [Land::Open, Land::Rooms, Land::Tunnels] {
        for seed in 1..=4 {
            let ground = Ground::new(land, seed);
            let body = Body { low: VoxelPos::new(0, 20, 0), high: VoxelPos::new(1, 23, 1) };
            let mut open = None;
            for_each_voxel(body, |v| open = open.or((!table.opaque(ground.block(v))).then_some(v)));
            let eye = open.expect("a body stands in the open");
            let carried = [(eye, MAX_LIGHT)];
            let mut kept = ground.lit(reach, body, skies[0], &[]);
            let mut actor_box = ActorBox::new();
            actor_box.set_reach(reach);
            for points in [&[][..], &carried[..]] {
                for sky in skies {
                    assert!(kept.relight(
                        &mut actor_box,
                        &table,
                        sky,
                        points,
                        &[],
                        |column, tops| {
                            *tops = ground.column_tops(column);
                            true
                        },
                        |chunk| Some(move |i| ground.block(chunk.voxel(i))),
                        |v| table.opaque(ground.block(v)),
                    ));
                    let whole = ground.lit_whole(body, sky, points);
                    for_each_voxel(body, |v| {
                        let (kept, whole) = (kept.level(v), whole.level(v));
                        if kept.max(whole) >= 4 {
                            assert_eq!(kept, whole, "{land:?} {seed}: {v:?} under {sky:?}");
                        }
                    });
                }
            }
            assert_eq!(kept.level(eye), MAX_LIGHT, "{land:?} {seed}: the light carried, under a dark sky");
        }
    }
}

#[test]
fn a_missing_chunk_or_column_of_the_whole_box_is_unavailable_at_every_reach() {
    let table = test_shared().table();
    // The box meets chunks and columns on every side that a reach of 11 stops short of.
    let body = unit_body(VoxelPos::new(12, 28, 12));
    let (first, last) = body.box_chunks();
    let available = |reach, no_column: Option<ColumnPos>, no_chunk: Option<ChunkPos>| {
        let mut actor_box = ActorBox::new();
        actor_box.set_reach(reach);
        BodyLight::empty(body).compute(
            &mut actor_box,
            body,
            &table,
            NOON_SKY,
            &[],
            &[],
            |column, tops| {
                *tops = OPEN_TOPS;
                Some(column) != no_column
            },
            |chunk| (Some(chunk) != no_chunk).then_some(|_| AIR),
            |_| false,
        )
    };
    for reach in [0, 11, CARRIED_REACH] {
        assert!(available(reach, None, None));
        for cz in first.z..=last.z {
            for cx in first.x..=last.x {
                let column = ColumnPos::new(cx, cz);
                assert!(!available(reach, Some(column), None), "reach {reach} without {column:?}");
                for cy in first.y..=last.y {
                    let chunk = ChunkPos::new(cx, cy, cz);
                    assert!(!available(reach, None, Some(chunk)), "reach {reach} without {chunk:?}");
                }
            }
        }
    }
}
