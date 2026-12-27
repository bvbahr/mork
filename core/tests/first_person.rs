//! The player doll seen from its own eyes: over the pitch range, the gaits, the lower body's turn, a jump, a climb
//! and the strikes, every face the first-person collapse leaves drawn stays farther from the eye than
//! `FIRST_PERSON_CLEARANCE_METRES`, which view content's near plane is held inside at load, so no part of the body is
//! cut open by it; the posed eye stays on the camera's vertical, and the soles on the ground. A strike follows the look
//! up only as far as its content's `action.aim.up_limit_degrees`, which keeps the striking arm out of the eye at every
//! steeper look, so the strikes are held to the clearance over the whole range.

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
            other @ (KindFiles::Figure(_) | KindFiles::Doll { .. }) => other,
        })
        .collect();
    let eye_height = files
        .iter()
        .find_map(|files| match files {
            KindFiles::Doll { eye_height, .. } => Some(*eye_height),
            KindFiles::Mob(_) | KindFiles::Figure(_) => None,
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

/// What one row shows from the eye: its drawn faces' nearest distance, in metres, exact below `NEAR_MARGIN` and
/// `NEAR_MARGIN` past it; the posed eye's distance from the camera's vertical; and, when asked for, its lowest
/// drawn vertex above the feet.
struct Seen {
    nearest: f32,
    off_vertical: f32,
    lowest: f32,
}

/// How far from the eye a face is measured exactly, in metres: well past the clearance, so a face whose bounds lie
/// farther cannot change what the sweep asserts.
const NEAR_MARGIN: f32 = 0.25;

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

/// Whether triangle `abc`'s bounding box comes within `NEAR_MARGIN` of the origin.
fn box_is_near(points: [[f32; 3]; 3]) -> bool {
    let squared: f32 = (0..3)
        .map(|axis| {
            let low = points[0][axis].min(points[1][axis]).min(points[2][axis]);
            let high = points[0][axis].max(points[1][axis]).max(points[2][axis]);
            (low.max(0.0) - high.min(0.0)).powi(2)
        })
        .sum();
    squared < NEAR_MARGIN * NEAR_MARGIN
}

/// A sphere about some points, in a bone's bind space.
#[derive(Clone, Copy)]
struct Sphere {
    centre: [f32; 3],
    radius: f32,
}

impl Sphere {
    /// The sphere about `points`' bounding box's centre that holds them all.
    fn about(points: impl Iterator<Item = [f32; 3]> + Clone) -> Self {
        let (low, high) = points.clone().fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), point| {
            ([0, 1, 2].map(|axis| low[axis].min(point[axis])), [0, 1, 2].map(|axis| high[axis].max(point[axis])))
        });
        let centre = [0, 1, 2].map(|axis| f32::midpoint(low[axis], high[axis]));
        let radius = points
            .map(|point| (0..3).map(|axis| (point[axis] - centre[axis]).powi(2)).sum::<f32>().sqrt())
            .fold(0.0, f32::max);
        Self { centre, radius }
    }
}

/// How many faces of a bone a patch holds: each patch is passed over when its sphere lies far from the eye.
const PATCH_FACES: usize = 32;

/// Neighbouring faces of one bone, in the mesh's order, and a sphere about their corners.
struct Patch {
    sphere: Sphere,
    faces: std::ops::Range<usize>,
}

/// The vertices one drawn bone carries, the faces all of whose corners it carries in patches, and a sphere about
/// the vertices.
struct BoneGroup {
    bone: usize,
    sphere: Sphere,
    vertices: Vec<u32>,
    faces: Vec<[u32; 3]>,
    patches: Vec<Patch>,
}

/// The doll's mesh sorted once for the sweep: a group per drawn bone, and the faces whose corners lie on more than
/// one bone, a hidden one among them maybe. A face all of whose corners lie on hidden bones has collapsed onto the
/// joints of at most the two hidden bones, a line no rasteriser fills, and is left out.
struct Sight {
    groups: Vec<BoneGroup>,
    spanning: Vec<[u32; 3]>,
    eye_height: f32,
}

impl Sight {
    fn new(rigs: &Rigs<'_>, kind: u32, eye_height: f32) -> Self {
        let Figure::Doll(doll) = &rigs.kinds[kind as usize].figure else { panic!("a doll") };
        let mesh = &rigs.kinds[kind as usize].mesh;
        let hidden = doll.first_person.hidden;
        let bone_of = |vertex: u32| mesh.vertices[vertex as usize].bone as usize;
        let position = |vertex: &u32| mesh.vertices[*vertex as usize].position;
        let mut groups: Vec<BoneGroup> = (0..hidden.len())
            .filter(|bone| !hidden[*bone])
            .map(|bone| BoneGroup {
                bone,
                sphere: Sphere { centre: [0.0; 3], radius: 0.0 },
                vertices: Vec::new(),
                faces: Vec::new(),
                patches: Vec::new(),
            })
            .collect();
        let group_of: Vec<Option<usize>> =
            (0..hidden.len()).map(|bone| groups.iter().position(|group| group.bone == bone)).collect();
        for vertex in 0..u32::try_from(mesh.vertices.len()).expect("a vertex count") {
            if let Some(group) = group_of[bone_of(vertex)] {
                groups[group].vertices.push(vertex);
            }
        }
        let mut spanning = Vec::new();
        for face in mesh.indices.as_chunks::<3>().0 {
            let bones = face.map(bone_of);
            if bones.iter().all(|bone| hidden[*bone]) {
                continue;
            }
            if bones[1] == bones[0] && bones[2] == bones[0] {
                groups[group_of[bones[0]].expect("a drawn bone")].faces.push(*face);
            } else {
                spanning.push(*face);
            }
        }
        for group in &mut groups {
            group.sphere = Sphere::about(group.vertices.iter().map(position));
            group.patches = (0..group.faces.len())
                .step_by(PATCH_FACES)
                .map(|start| {
                    let faces = start..(start + PATCH_FACES).min(group.faces.len());
                    let sphere = Sphere::about(group.faces[faces.clone()].iter().flatten().map(position));
                    Patch { sphere, faces }
                })
                .collect();
        }
        Self { groups, spanning, eye_height }
    }

    /// The own row as the eye sees it, each vertex placed as the actor shader places it
    /// (`client/src/actors_render.c`): by its bone's palette transform, then the row's yaw and offset from the
    /// camera. A sphere of a bone's, so placed and grown by its transform's largest stretch, bounds where its points
    /// lie: only the patches whose sphere comes within `NEAR_MARGIN`, and the faces spanning bones, are measured,
    /// and the lowest vertex is looked for, when `soles` asks for it, only on bones whose sphere reaches below it.
    /// The near plane clips faces, not vertices, so a face is measured at its nearest point, not its corners'.
    fn seen(
        &self,
        rigs: &Rigs<'_>,
        table: &Table<'_>,
        scratch: &mut Scratch<'_>,
        bones: &mut [BoneXform],
        (kind, handle): (u32, MorkActorHandle),
        soles: bool,
    ) -> Seen {
        let row = table.row_handles().iter().position(|row| *row == handle).expect("drawn");
        let Figure::Doll(doll) = &rigs.kinds[kind as usize].figure else { panic!("a doll") };
        let mesh = &rigs.kinds[kind as usize].mesh;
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
        // The largest a bone's transform stretches a length by: the square root of the largest eigenvalue of
        // MᵀM, which no row of it sums past in magnitude (Gershgorin); exact for a rotation, whose MᵀM is I.
        let stretch = |bone: usize| {
            let m = &palette[bone * 12..][..12];
            let column = |j: usize| [m[j], m[4 + j], m[8 + j]];
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            (0..3).map(|i| (0..3).map(|j| dot(column(i), column(j)).abs()).sum::<f32>()).fold(0.0, f32::max).sqrt()
        };
        let vertex_at = |vertex: u32| {
            let vertex = &mesh.vertices[vertex as usize];
            placed(vertex.bone as usize, vertex.position)
        };
        let mut nearest = NEAR_MARGIN;
        let mut measure = |face: &[u32; 3]| {
            let points = face.map(vertex_at);
            if box_is_near(points) {
                nearest = nearest.min(origin_to_triangle(points));
            }
        };
        let mut lowest = f32::MAX;
        for group in &self.groups {
            let stretch = stretch(group.bone);
            let reaches = |sphere: Sphere| {
                let centre = placed(group.bone, sphere.centre);
                (centre, sphere.radius * stretch)
            };
            let (centre, reach) = reaches(group.sphere);
            if soles && centre[1] - reach + self.eye_height < lowest {
                for vertex in &group.vertices {
                    lowest = lowest.min(vertex_at(*vertex)[1] + self.eye_height);
                }
            }
            if centre.iter().map(|axis| axis * axis).sum::<f32>().sqrt() - reach >= NEAR_MARGIN {
                continue;
            }
            for patch in &group.patches {
                let (centre, reach) = reaches(patch.sphere);
                if centre.iter().map(|axis| axis * axis).sum::<f32>().sqrt() - reach < NEAR_MARGIN {
                    group.faces[patch.faces.clone()].iter().for_each(&mut measure);
                }
            }
        }
        self.spanning.iter().for_each(&mut measure);
        // The eye as the head would pose it, had it not collapsed: composed again in f64 from the row's input.
        let figure = &rigs.kinds[kind as usize].figure;
        figure.compose(&table.input_of(rigs, handle).expect("a live actor"), scratch, bones);
        #[allow(clippy::cast_possible_truncation)]
        let eye = doll.posed_eye(bones).map(|metres| metres as f32);
        let [x, _, z] = placed_point(eye);
        Seen { nearest, off_vertical: x.hypot(z), lowest }
    }
}

/// The player doll seen from its eyes over its feet at `FEET`: the kinds, a table of one, the doll's kind and what
/// measures the sight of it, and the camera at its eyes.
struct Seat<'a> {
    rigs: &'a Rigs<'a>,
    table: Table<'a>,
    scratch: Scratch<'a>,
    bones: Vec<BoneXform>,
    sight: Sight,
    kind: u32,
    camera: MorkPosition,
}

impl Seat<'_> {
    /// What the eye sees of the row of `handle` (`Sight::seen`).
    fn seen(&mut self, handle: MorkActorHandle, soles: bool) -> Seen {
        self.sight.seen(self.rigs, &self.table, &mut self.scratch, &mut self.bones, (self.kind, handle), soles)
    }
}

fn with_seat(run: impl FnOnce(&mut Seat<'_>)) {
    let (files, eye_height) = files();
    let rigs_bytes = Rigs::footprint(&files, &[]).expect("the kinds load");
    let mut rigs_block = OwnedBlock::new(rigs_bytes);
    let rigs_arena = rigs_block.arena();
    let rigs = Rigs::load(&rigs_arena, &files, &[]).expect("the kinds fit what was measured");
    let kind =
        u32::try_from(rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("a doll"))
            .expect("a kind number");
    let mut table_block = OwnedBlock::new(Table::footprint(1, &rigs).expect("measured"));
    let table_arena = table_block.arena();
    let table = Table::new(&table_arena, 1, &rigs, 1).expect("the table fits");
    #[allow(clippy::cast_possible_truncation)] // content's metres, as an f32 camera holds them
    let eye_height = eye_height as f32;
    let camera = FEET.moved([0.0, eye_height, 0.0]).expect("a short move");
    let mut scratch_block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let scratch_arena = scratch_block.arena();
    let scratch = Scratch::new(&scratch_arena, rigs.max_bones, rigs.max_extents).expect("room");
    let bones = vec![BoneXform::IDENTITY; rigs.kinds[kind as usize].figure.body().bones.len()];
    let sight = Sight::new(&rigs, kind, eye_height);
    run(&mut Seat { rigs: &rigs, table, scratch, bones, sight, kind, camera });
}

#[test]
fn nothing_the_collapse_leaves_is_drawn_inside_the_near_plane_s_reach_from_the_eye() {
    with_seat(sweep_the_gaits_and_strikes);
}

fn sweep_the_gaits_and_strikes(seat: &mut Seat<'_>) {
    let (rigs, kind, camera) = (seat.rigs, seat.kind, seat.camera);
    let Figure::Doll(doll) = &rigs.kinds[kind as usize].figure else { unreachable!() };
    let spans = [BuildKind::Break, BuildKind::Place].map(|build| (build, doll.clips.action(build).span));
    let mut nearest = (f32::MAX, String::new());
    let mut checked = 0_u32;
    // The nearest a strike comes, at each pitch swept.
    let mut strikes: Vec<(i32, f32)> = Vec::new();
    for pitch_degrees in (-90..=90).step_by(PITCH_STEP_DEGREES as usize) {
        #[allow(clippy::cast_precision_loss)]
        let pitch = (pitch_degrees as f32).to_radians().clamp(-FRAC_PI_2, FRAC_PI_2);
        strikes.push((pitch_degrees, f32::MAX));
        for gait in GAITS {
            for strike in [None, Some(0), Some(1)] {
                let yaw = 0.7;
                let handle = seat.table.spawn(rigs, kind, 1, FEET, yaw).expect("room");
                let (sin, cos) = yaw.sin_cos();
                let velocity = [gait.ahead * sin + gait.left * cos, gait.rising, gait.ahead * cos - gait.left * sin];
                let motion = Motion {
                    velocity,
                    heading: yaw,
                    body_heading: None,
                    climbing: false,
                    pitch,
                    grounded: gait.grounded,
                    chasing: false,
                };
                seat.table.set_motion(handle, motion).expect("a live actor");
                let eye = MorkFirstPersonEye { position: camera, yaw, pitch };
                let first_person = Some(FirstPerson { actor: handle, eye });
                // The lower body turns toward travel over its first frames; a second of them settles it, and
                // the gait plays on through more than a stride.
                let mut frames = 120;
                if let Some(strike) = strike {
                    let (build, span) = spans[strike];
                    seat.table.pump(rigs, 0.5, camera, first_person).expect("pumped");
                    seat.table.set_action(handle, Some(Action::playing(build, 0.0))).expect("a live actor");
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let through = (span / f64::from(FRAME)).ceil() as usize + 2;
                    frames = through;
                }
                for frame in 0..frames {
                    seat.table.pump(rigs, FRAME, camera, first_person).expect("pumped");
                    let soles = gait.grounded && gait.ahead == 0.0 && gait.left == 0.0 && strike.is_none();
                    let seen = seat.seen(handle, soles);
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
                    if seen.nearest < nearest.0 {
                        let build = strike.map(|strike| spans[strike].0);
                        nearest = (
                            seen.nearest,
                            format!("{} at {pitch_degrees} degrees, strike {build:?}, frame {frame}", gait.name),
                        );
                    }
                    if soles {
                        assert!(
                            seen.lowest.abs() < SOLE_TOLERANCE,
                            "the soles leave the ground by {} m at {pitch_degrees} degrees",
                            seen.lowest
                        );
                    }
                }
                seat.table.despawn(handle).expect("a live actor");
            }
        }
    }
    println!("{checked} frames; nearest drawn face {} m: {}", nearest.0, nearest.1);
    for (pitch_degrees, metres) in &strikes {
        println!("strikes at {pitch_degrees} degrees: nearest {metres} m");
    }
    assert!(nearest.0 < NEAR_MARGIN, "the nearest face is measured exactly only within {NEAR_MARGIN} m");
    assert!(
        nearest.0 > FIRST_PERSON_CLEARANCE_METRES,
        "a face the collapse leaves drawn comes {} m from the eye, inside {FIRST_PERSON_CLEARANCE_METRES} m: {}",
        nearest.0,
        nearest.1
    );
}

/// A climber holds the airborne pose with its body turned to its wall, whichever way it looks: its row turns by the
/// wall, not the look, its posed eye stays on the camera's vertical with its head turned toward the look, and what
/// the collapse leaves drawn stays outside the clearance, at every pitch and every look around.
#[test]
fn a_climber_seen_from_its_eyes_faces_its_wall_wherever_it_looks() {
    with_seat(|seat| {
        let (rigs, kind, camera) = (seat.rigs, seat.kind, seat.camera);
        let wall = FRAC_PI_2;
        let mut nearest = (f32::MAX, String::new());
        for pitch_degrees in (-90..=90).step_by(PITCH_STEP_DEGREES as usize) {
            #[allow(clippy::cast_precision_loss)]
            let pitch = (pitch_degrees as f32).to_radians().clamp(-FRAC_PI_2, FRAC_PI_2);
            for look_degrees in [0, 30, 60, 90, 135, 180, -45, -90, -135] {
                #[allow(clippy::cast_precision_loss)]
                let yaw = wall + (look_degrees as f32).to_radians();
                let handle = seat.table.spawn(rigs, kind, 1, FEET, wall).expect("room");
                let motion = Motion {
                    velocity: [0.0, 1.0, 0.0],
                    heading: yaw,
                    body_heading: Some(wall),
                    climbing: true,
                    pitch,
                    grounded: false,
                    chasing: false,
                };
                seat.table.set_motion(handle, motion).expect("a live actor");
                let eye = MorkFirstPersonEye { position: camera, yaw, pitch };
                let first_person = Some(FirstPerson { actor: handle, eye });
                // Half a second turns the body to its wall from wherever it looks; the airborne pose fades in over
                // the frames after.
                seat.table.pump(rigs, 0.5, camera, first_person).expect("pumped");
                for frame in 0..30 {
                    seat.table.pump(rigs, FRAME, camera, first_person).expect("pumped");
                    let seen = seat.seen(handle, false);
                    let at = format!("looking {look_degrees} degrees off the wall at {pitch_degrees} degrees");
                    assert!(
                        seen.off_vertical < ANCHOR_TOLERANCE,
                        "the posed eye lies {} m off the camera's vertical {at}",
                        seen.off_vertical
                    );
                    assert_eq!(seat.table.placements()[0].yaw, wall, "the row turns by the wall {at}");
                    if seen.nearest < nearest.0 {
                        nearest = (seen.nearest, format!("{at}, frame {frame}"));
                    }
                }
                seat.table.despawn(handle).expect("a live actor");
            }
        }
        println!("climbing: nearest drawn face {} m: {}", nearest.0, nearest.1);
        assert!(
            nearest.0 > FIRST_PERSON_CLEARANCE_METRES,
            "a face the collapse leaves drawn comes {} m from the eye, inside {FIRST_PERSON_CLEARANCE_METRES} m: {}",
            nearest.0,
            nearest.1
        );
    });
}
