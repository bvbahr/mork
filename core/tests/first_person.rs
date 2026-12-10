//! The player doll seen from its own eyes: over the pitch range, the gaits, the lower body's turn, a jump and the
//! strikes, every face the first-person collapse leaves drawn stays farther from the eye than
//! `FIRST_PERSON_CLEARANCE_METRES`, which view content's near plane is held inside at load, so no part of the body is
//! cut open by it; the posed eye stays on the camera's vertical, and the soles on the ground.
//!
//! A strike aimed up past `STRIKES_CLEAR_UP_TO_DEGREES` brings the striking arm across the eye, which no near plane
//! clears: those frames are swept and their nearest reported, not held to the clearance, until the owner settles
//! how a strike aimed steeply up is seen from the eyes (capping its upward aim in content, say). Where they start is
//! pinned: the next pitch swept fails the clearance.

mod fixtures;

use std::f32::consts::FRAC_PI_2;

use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::{Action, Scratch};
use mork_core::actors::manifest::{KindFiles, Manifest, MobFiles};
use mork_core::actors::motion::Motion;
use mork_core::actors::pose::BoneXform;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::{Figure, Rigs};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::actors::table::{FirstPerson, MorkActorHandle, MorkFirstPersonEye, Table};
use mork_core::build::BuildKind;
use mork_core::content::{FIRST_PERSON_CLEARANCE_METRES, SharedContent};

/// The base kinds, and the eye height of the one drawn as a doll.
fn files() -> (Vec<KindFiles>, f64) {
    let (assets, content) =
        (mork_test_support::assets::unpacked(STAMP_FILE), mork_test_support::content::compiled("base"));
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let files: Vec<_> = manifest
        .kind_files(&assets, &shared)
        .expect("every base kind is in the release")
        .into_iter()
        .map(|files| match files {
            KindFiles::Mob(mob) => KindFiles::Mob(MobFiles::flat(&fixtures::mobs(), &mob.name)),
            doll @ KindFiles::Doll { .. } => doll,
        })
        .collect();
    let eye_height = files
        .iter()
        .find_map(|files| match files {
            KindFiles::Doll { eye_height, .. } => Some(*eye_height),
            KindFiles::Mob(_) => None,
        })
        .expect("the player doll");
    (files, eye_height)
}

const FEET: MorkPosition = MorkPosition { chunk: [3, 1, -2], offset: [4.0, 0.0, 4.0] };
/// A frame of the client's, by which the gaits and strikes are stepped through.
const FRAME: f32 = 1.0 / 60.0;
/// How far apart the pitches swept lie, in degrees.
const PITCH_STEP_DEGREES: i32 = 5;
/// How near the posed eye stays to the camera's vertical, in metres: the f32 palette's error.
const ANCHOR_TOLERANCE: f32 = 1e-4;
/// How far the grounded body's lowest point may lie from the ground, in metres: the ground fit's slack.
const SOLE_TOLERANCE: f32 = 0.03;
/// The steepest upward look, in degrees, at which a strike is held to the clearance: the steepest swept at which
/// it clears, so that a strike which comes nearer, or clears more steeply, fails the sweep until this moves.
const STRIKES_CLEAR_UP_TO_DEGREES: i32 = 25;

/// A way the player moves while it looks: its velocity in the frame of its facing (x left, z ahead), and
/// whether it stands on the ground.
#[derive(Clone, Copy, Debug)]
struct Gait {
    name: &'static str,
    left: f32,
    ahead: f32,
    rising: f32,
    grounded: bool,
}

const GAITS: [Gait; 8] = [
    Gait { name: "idle", left: 0.0, ahead: 0.0, rising: 0.0, grounded: true },
    Gait { name: "walk", left: 0.0, ahead: 1.5, rising: 0.0, grounded: true },
    Gait { name: "run", left: 0.0, ahead: 4.0, rising: 0.0, grounded: true },
    Gait { name: "sprint", left: 0.0, ahead: 5.0, rising: 0.0, grounded: true },
    Gait { name: "strafe", left: 4.0, ahead: 0.0, rising: 0.0, grounded: true },
    Gait { name: "diagonal", left: -3.0, ahead: 3.0, rising: 0.0, grounded: true },
    Gait { name: "backward", left: 0.0, ahead: -3.0, rising: 0.0, grounded: true },
    Gait { name: "jump", left: 0.0, ahead: 4.0, rising: 3.0, grounded: false },
];

/// What one row shows from the eye: its drawn faces' nearest distance, in metres, the posed eye's distance
/// from the camera's vertical, and its lowest vertex above the feet.
struct Seen {
    nearest: f32,
    off_vertical: f32,
    lowest: f32,
}

/// How far the origin lies from triangle `abc`, at its nearest point (Ericson, Real-Time Collision Detection, 5.1.5).
fn origin_to_triangle([a, b, c]: [[f32; 3]; 3]) -> f32 {
    let sub = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let length = |p: [f32; 3]| dot(p, p).sqrt();
    let along = |p: [f32; 3], d: [f32; 3], t: f32| [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t];
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub([0.0; 3], a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return length(a);
    }
    let bp = sub([0.0; 3], b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return length(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return length(along(a, ab, d1 / (d1 - d3)));
    }
    let cp = sub([0.0; 3], c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return length(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return length(along(a, ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return length(along(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denominator = 1.0 / (va + vb + vc);
    length(along(along(a, ab, vb * denominator), ac, vc * denominator))
}

/// The own row as the eye sees it, each vertex placed as the actor shader places it (`client/src/actors_render.c`):
/// by its bone's palette transform, then the row's yaw and offset from the camera.
fn seen(
    rigs: &Rigs<'_>,
    table: &Table<'_>,
    scratch: &mut Scratch<'_>,
    bones: &mut [BoneXform],
    (kind, handle): (u32, MorkActorHandle),
    eye_height: f32,
) -> Seen {
    let row = table.row_handles().iter().position(|row| *row == handle).expect("drawn");
    let Figure::Doll(doll) = &rigs.kinds[kind as usize].figure else { panic!("a doll") };
    let palette = table.palette_row(row);
    let placement = table.placements()[row];
    let (sin, cos) = placement.yaw.sin_cos();
    let placed_point = |[px, py, pz]: [f32; 3]| -> [f32; 3] {
        [
            cos * px + sin * pz + placement.offset[0],
            py + placement.offset[1],
            -sin * px + cos * pz + placement.offset[2],
        ]
    };
    let placed = |bone: usize, [x, y, z]: [f32; 3]| -> [f32; 3] {
        let m = &palette[bone * 12..][..12];
        placed_point([
            m[0] * x + m[1] * y + m[2] * z + m[3],
            m[4] * x + m[5] * y + m[6] * z + m[7],
            m[8] * x + m[9] * y + m[10] * z + m[11],
        ])
    };
    let mut seen = Seen { nearest: f32::MAX, off_vertical: 0.0, lowest: f32::MAX };
    let mesh = &rigs.kinds[kind as usize].mesh;
    let placed_vertices: Vec<([f32; 3], bool)> = mesh
        .vertices
        .iter()
        .map(|vertex| {
            let bone = vertex.bone as usize;
            (placed(bone, vertex.position), doll.first_person.hidden[bone])
        })
        .collect();
    for ([_, y, _], hidden) in &placed_vertices {
        if !hidden {
            seen.lowest = seen.lowest.min(y + eye_height);
        }
    }
    // The near plane clips faces, not vertices: a face's inside may come nearer the eye than its corners. A face
    // with a corner left drawn is drawn, stretched to the joints of its hidden corners; one with every corner
    // hidden has collapsed onto the joints of at most the two hidden bones, a line no rasteriser fills. A face whose
    // bounding box lies farther than the nearest face yet cannot be nearer, and is passed over.
    for face in mesh.indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|corner| placed_vertices[face[corner] as usize]);
        if corners.iter().all(|(_, hidden)| *hidden) {
            continue;
        }
        let points = corners.map(|(point, _)| point);
        let box_distance_squared: f32 = (0..3)
            .map(|axis| {
                let low = points[0][axis].min(points[1][axis]).min(points[2][axis]);
                let high = points[0][axis].max(points[1][axis]).max(points[2][axis]);
                (low.max(0.0) - high.min(0.0)).powi(2)
            })
            .sum();
        if box_distance_squared < seen.nearest * seen.nearest {
            seen.nearest = seen.nearest.min(origin_to_triangle(points));
        }
    }
    // The eye as the head would pose it, had it not collapsed: composed again in f64 from the row's input.
    let figure = &rigs.kinds[kind as usize].figure;
    figure.compose(&table.input_of(rigs, handle).expect("a live actor"), scratch, bones);
    #[allow(clippy::cast_possible_truncation)]
    let eye = doll.posed_eye(bones).map(|metres| metres as f32);
    let [x, _, z] = placed_point(eye);
    seen.off_vertical = x.hypot(z);
    seen
}

#[test]
fn nothing_the_collapse_leaves_is_drawn_inside_the_near_plane_s_reach_from_the_eye() {
    let (files, eye_height) = files();
    let rigs_bytes = Rigs::footprint(&files).expect("the kinds load");
    let mut rigs_block = OwnedBlock::new(rigs_bytes);
    let rigs_arena = rigs_block.arena();
    let rigs = Rigs::load(&rigs_arena, &files).expect("the kinds fit what was measured");
    let kind =
        u32::try_from(rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("a doll"))
            .expect("a kind number");
    let Figure::Doll(doll) = &rigs.kinds[kind as usize].figure else { unreachable!() };
    let spans = [BuildKind::Break, BuildKind::Place].map(|build| (build, doll.clips.action(build).span));
    let mut table_block = OwnedBlock::new(Table::footprint(1, &rigs).expect("measured"));
    let table_arena = table_block.arena();
    let mut table = Table::new(&table_arena, 1, &rigs, 1).expect("the table fits");
    #[allow(clippy::cast_possible_truncation)] // content's metres, as an f32 camera holds them
    let eye_height = eye_height as f32;
    let camera = FEET.moved([0.0, eye_height, 0.0]).expect("a short move");
    let mut scratch_block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let scratch_arena = scratch_block.arena();
    let mut scratch = Scratch::new(&scratch_arena, rigs.max_bones, rigs.max_extents).expect("room");
    let mut bones = vec![BoneXform::IDENTITY; rigs.kinds[kind as usize].figure.body().bones.len()];

    let mut nearest = (f32::MAX, String::new());
    let mut checked = 0_u32;
    let mut steep = (f32::MAX, String::new());
    // The nearest a strike comes, at each pitch swept.
    let mut strikes: Vec<(i32, f32)> = Vec::new();
    for pitch_degrees in (-90..=90).step_by(PITCH_STEP_DEGREES as usize) {
        #[allow(clippy::cast_precision_loss)]
        let pitch = (pitch_degrees as f32).to_radians().clamp(-FRAC_PI_2, FRAC_PI_2);
        strikes.push((pitch_degrees, f32::MAX));
        for gait in GAITS {
            for strike in [None, Some(0), Some(1)] {
                let yaw = 0.7;
                let handle = table.spawn(&rigs, kind, 1, FEET, yaw).expect("room");
                let (sin, cos) = yaw.sin_cos();
                let velocity = [gait.ahead * sin + gait.left * cos, gait.rising, gait.ahead * cos - gait.left * sin];
                let motion = Motion { velocity, heading: yaw, pitch, grounded: gait.grounded, chasing: false };
                table.set_motion(handle, motion).expect("a live actor");
                let eye = MorkFirstPersonEye { position: camera, yaw, pitch };
                let first_person = Some(FirstPerson { actor: handle, eye });
                // The lower body turns toward travel over its first frames; a second of them settles it, and
                // the gait plays on through more than a stride.
                let mut frames = 120;
                if let Some(strike) = strike {
                    let (build, span) = spans[strike];
                    table.pump(&rigs, 0.5, camera, first_person).expect("pumped");
                    table.set_action(handle, Some(Action { kind: build, seconds: 0.0 })).expect("a live actor");
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let through = (span / f64::from(FRAME)).ceil() as usize + 2;
                    frames = through;
                }
                for frame in 0..frames {
                    table.pump(&rigs, FRAME, camera, first_person).expect("pumped");
                    let seen = seen(&rigs, &table, &mut scratch, &mut bones, (kind, handle), eye_height);
                    checked += 1;
                    assert!(
                        seen.off_vertical < ANCHOR_TOLERANCE,
                        "the posed eye lies {} m off the camera's vertical: {} at {pitch_degrees} degrees",
                        seen.off_vertical,
                        gait.name
                    );
                    if strike.is_some() {
                        let at_pitch = &mut strikes.last_mut().expect("pushed").1;
                        *at_pitch = at_pitch.min(seen.nearest);
                    }
                    let held = strike.is_none() || pitch_degrees <= STRIKES_CLEAR_UP_TO_DEGREES;
                    let worst = if held { &mut nearest } else { &mut steep };
                    if seen.nearest < worst.0 {
                        let build = strike.map(|strike| spans[strike].0);
                        *worst = (
                            seen.nearest,
                            format!("{} at {pitch_degrees} degrees, strike {build:?}, frame {frame}", gait.name),
                        );
                    }
                    if gait.grounded && gait.ahead == 0.0 && gait.left == 0.0 && strike.is_none() {
                        assert!(
                            seen.lowest.abs() < SOLE_TOLERANCE,
                            "the soles leave the ground by {} m at {pitch_degrees} degrees",
                            seen.lowest
                        );
                    }
                }
                table.despawn(handle).expect("a live actor");
            }
        }
    }
    println!("{checked} frames; nearest drawn face {} m: {}", nearest.0, nearest.1);
    println!("a strike aimed more steeply up comes as near as {} m: {}", steep.0, steep.1);
    for (pitch_degrees, metres) in &strikes {
        println!("strikes at {pitch_degrees} degrees: nearest {metres} m");
    }
    assert!(
        nearest.0 > FIRST_PERSON_CLEARANCE_METRES,
        "a face the collapse leaves drawn comes {} m from the eye, inside {FIRST_PERSON_CLEARANCE_METRES} m: {}",
        nearest.0,
        nearest.1
    );
    strikes_start_failing_past_the_held_ones(&strikes);
}

/// The exempt strikes are pinned where they start: the next pitch swept above the held ones comes inside the
/// clearance, so the exemption is no wider than the strike needs. `strikes` holds the nearest a strike comes at
/// each pitch swept, in degrees.
fn strikes_start_failing_past_the_held_ones(strikes: &[(i32, f32)]) {
    let (_, first_exempt) = strikes
        .iter()
        .find(|(pitch_degrees, _)| *pitch_degrees > STRIKES_CLEAR_UP_TO_DEGREES)
        .expect("a pitch above the held strikes is swept");
    assert!(
        *first_exempt <= FIRST_PERSON_CLEARANCE_METRES,
        "a strike {PITCH_STEP_DEGREES} degrees steeper than STRIKES_CLEAR_UP_TO_DEGREES clears the eye by \
         {first_exempt} m: hold it to the clearance by raising STRIKES_CLEAR_UP_TO_DEGREES"
    );
}
