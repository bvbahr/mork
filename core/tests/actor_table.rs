//! The actor table with the base kinds, the real mobs and the player doll: its blocks hold exactly what was
//! measured, its f32 palette is the f64 composer's, its placements follow the chunk arithmetic, and a pump allocates
//! nothing.

mod fixtures;

use mork_core::actors::arena::OwnedBlock;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, TAU};

use mork_core::actors::compose::{
    Action, CommonInput, DollInput, FigureInput, MobInput, Scratch, attack_clip_time, target_stance_weight,
};
use mork_core::actors::doll::Doll;
use mork_core::actors::layers::{FitScratch, GROUND_SMOOTHING, ground_offset};
use mork_core::actors::manifest::{KindFiles, Manifest, MobFiles};
use mork_core::actors::math::IDENTITY;
use mork_core::actors::motion::{Motion, Support};
use mork_core::actors::pose::{BoneXform, forward_kinematics, sample_clip};
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rig::{Humanoid, Pose};
use mork_core::actors::rigs::{Figure, MAX_BONES, Rigs};
use mork_core::actors::stamp::STAMP_FILE;
use mork_core::actors::table::{
    ActorError, FirstPerson, MORK_MAX_WINDUP_SECONDS, MorkActorHandle, MorkActorLight, MorkFirstPersonEye, Table,
};
use mork_core::build::BuildKind;
use mork_core::content::{ActorLodLevel, ActorPoseRate, SharedContent};
use mork_core::protocol::LONGEST_DEED_CLIP_SECONDS;
use mork_core::thread_cpu;
use mork_test_support::wall::percentile;
use mork_test_support::{CountingAllocator, Scratch as Folder, thread_allocations, thread_live_bytes};

#[global_allocator]
static COUNTING: CountingAllocator = CountingAllocator;

/// How many allocations `run` makes on this thread; the other tests running meanwhile do not show.
fn allocations_in(run: impl FnOnce()) -> u64 {
    let before = thread_allocations();
    run();
    thread_allocations() - before
}

/// The f32 palette against the f64 bone transforms it is converted from.
const F32_TOLERANCE: f64 = 1e-6;

/// The base kinds: the mobs as the fixtures hold them, the composer's palette being checked against their
/// conformance, and the player doll from the release.
fn files() -> Vec<KindFiles> {
    let (assets, content) =
        (mork_test_support::assets::unpacked(STAMP_FILE), mork_test_support::content::compiled("base"));
    let shared = SharedContent::load(&content).expect("the base shared content loads");
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let files = manifest.kind_files(&assets, &shared).expect("every base kind is in the release");
    files
        .into_iter()
        .map(|files| match files {
            KindFiles::Mob(mob) => KindFiles::Mob(MobFiles::flat(&fixtures::mobs(), &mob.name)),
            other @ (KindFiles::Figure(_) | KindFiles::Doll { .. }) => other,
        })
        .collect()
}

/// The number of the base kind drawn as a doll.
fn doll_kind(rigs: &Rigs<'_>) -> u32 {
    let at = rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("the player doll");
    u32::try_from(at).expect("a kind number")
}

/// The first base kind drawn as a mob, and its humanoid.
fn first_mob<'a>(rigs: &Rigs<'a>) -> (u32, Humanoid<'a>) {
    rigs.kinds
        .iter()
        .enumerate()
        .find_map(|(at, kind)| match kind.figure {
            Figure::Mob { humanoid, .. } => Some((u32::try_from(at).expect("a kind number"), humanoid)),
            Figure::Doll(_) => None,
        })
        .expect("a mob")
}

const FAR: MorkPosition = MorkPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };

/// The rigs and a table of `capacity`, each in a block of exactly its measured footprint.
struct Loaded {
    rigs_block: OwnedBlock,
    table_block: OwnedBlock,
}

impl Loaded {
    fn new(capacity: u32) -> Self {
        let files = files();
        let rigs_bytes = Rigs::footprint(&files, &[]).expect("the kinds load");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let arena = rigs_block.arena();
        let rigs = Rigs::load(&arena, &files, &[]).expect("the kinds fit what was measured");
        assert_eq!(arena.used(), rigs_bytes, "the rigs fill exactly what was measured");
        let table_bytes = Table::footprint(capacity, &rigs).expect("measured");
        drop(arena);
        Self { rigs_block, table_block: OwnedBlock::new(table_bytes) }
    }

    /// The rigs and an empty table, borrowing the blocks.
    fn open(&mut self, capacity: u32) -> (Rigs<'_>, Table<'_>) {
        self.open_after(capacity, 1)
    }

    /// The rigs and an empty table whose slots start at `first_generation`, borrowing the blocks.
    fn open_after(&mut self, capacity: u32, first_generation: u32) -> (Rigs<'_>, Table<'_>) {
        let rigs = Rigs::load(&self.rigs_block.arena(), &files(), &[]).expect("the kinds load");
        let arena = self.table_block.arena();
        let table = Table::new(&arena, capacity, &rigs, first_generation).expect("the table fits what was measured");
        (rigs, table)
    }

    /// The rigs, posing the actors far from the camera as `pose` says, and an empty table, borrowing the blocks.
    fn open_posing(&mut self, capacity: u32, pose: ActorPoseRate) -> (Rigs<'_>, Table<'_>) {
        let (rigs, table) = self.open(capacity);
        (rigs.with_far_pose(pose), table)
    }
}

/// A crowd in every state the table drives: standing, walking, chasing, attacking, flinching, looking.
fn crowd(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32) -> Vec<MorkActorHandle> {
    (0..count).map(|n| crowd_member(table, rigs, n)).collect()
}

/// The crowd's `n`th actor, of the kind `n % 3`, in the state the crowd gives its `n`th.
fn crowd_member(table: &mut Table<'_>, rigs: &Rigs<'_>, n: u32) -> MorkActorHandle {
    crowd_member_of(table, rigs, n, n % 3)
}

/// Every loaded kind in turn: the crowd's `n`th actor is of the kind `n` leaves of the kinds there are.
fn crowd_of_every_kind(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32) -> Vec<MorkActorHandle> {
    let kinds = u32::try_from(rigs.kinds.len()).expect("a kind count");
    (0..count).map(|n| crowd_member_of(table, rigs, n, n % kinds)).collect()
}

/// The crowd's `n`th actor, of kind `kind`, in the state the crowd gives its `n`th.
#[allow(clippy::cast_precision_loss)] // small counts
fn crowd_member_of(table: &mut Table<'_>, rigs: &Rigs<'_>, n: u32, kind: u32) -> MorkActorHandle {
    let at = FAR.moved([n as f32 * 1.5, 0.0, -(n as f32)]).expect("a short move");
    let handle = table.spawn(rigs, kind, 1000 + n, at, n as f32 * 0.4).expect("room");
    let speed = [0.0, 0.2, 1.1, 2.0][n as usize % 4];
    let motion = Motion::walking(speed, n as f32, n.is_multiple_of(5)).expect("valid crowd input");
    table.set_motion(handle, motion).expect("a live actor");
    if n.is_multiple_of(3) {
        table.start_attack(handle, 0.4).expect("a live actor");
    }
    if n % 4 == 1 {
        table.start_flinch(handle).expect("a live actor");
    }
    table.set_head_yaw(handle, (n as f32 - 15.0) * 0.1).expect("a live actor");
    handle
}

/// Spawns `count` of the crowd spread over a new table of `capacity`, every `capacity / count`th slot holding one and
/// the slots between left free, which a table fills lowest first.
fn spread_crowd(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32, capacity: u32) {
    let stride = capacity / count;
    let mut between = Vec::new();
    for slot in 0..count * stride {
        if slot.is_multiple_of(stride) {
            crowd_member(table, rigs, slot / stride);
        } else {
            between.push(table.spawn(rigs, 0, slot, FAR, 0.0).expect("room"));
        }
    }
    for handle in between {
        table.despawn(handle).expect("a live actor");
    }
}

#[test]
fn palette_is_the_composer_in_f32() {
    let mut loaded = Loaded::new(64);
    let (rigs, mut table) = loaded.open(64);
    crowd(&mut table, &rigs, 30);
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let mut scratch = Scratch::new(&block.arena(), rigs.max_bones, rigs.max_extents).expect("room");
    let mut worst = 0f64;
    for _ in 0..40 {
        table.pump(&rigs, 1.0 / 30.0, FAR, None).expect("pumped");
        for (kind, range) in table.ranges().iter().enumerate() {
            let figure = &rigs.kinds[kind].figure;
            for row in range.first_row as usize..(range.first_row + range.rows) as usize {
                let input = table.input_of(&rigs, table.row_handles()[row]).expect("a live actor");
                let mut out = vec![BoneXform::IDENTITY; figure.body().bones.len()];
                figure.compose(&input, &mut scratch, &mut out);
                let palette = table.palette_row(row);
                for (bone, xform) in out.iter().enumerate() {
                    for axis in 0..3 {
                        for column in 0..3 {
                            let got = f64::from(palette[bone * 12 + axis * 4 + column]);
                            worst = worst.max((got - xform.r[axis * 3 + column]).abs());
                        }
                        worst = worst.max((f64::from(palette[bone * 12 + axis * 4 + 3]) - xform.t[axis]).abs());
                    }
                }
            }
        }
    }
    println!("palette f32 against f64: max error {worst:e}");
    assert!(worst <= F32_TOLERANCE, "palette off by {worst:e}");
}

/// The idle is blended into a walk by how far its speed is under the walk's idle blend speed, so a mob at that speed
/// is the walk alone and its stance shows only in a slower one.
#[test]
fn a_mob_walking_at_its_idle_blend_speed_is_posed_by_the_walk_whatever_its_stance() {
    let mut loaded = Loaded::new(1);
    let (rigs, _table) = loaded.open(1);
    let (_, humanoid) = first_mob(&rigs);
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let mut scratch = Scratch::new(&block.arena(), rigs.max_bones, rigs.max_extents).expect("room");
    let blend_speed = humanoid.walk.idle_blend_speed.expect("a walk states its idle blend speed");
    let mut posed = |speed: f64, stance_weight: f64| {
        let common = CommonInput { id: Some(7), seed: 7.0, speed, idle_time: Some(1.3) };
        let mob = MobInput { gait_phase: 1.1, stance_weight: Some(stance_weight), ..MobInput::default() };
        let mut out = vec![BoneXform::IDENTITY; humanoid.body.bones.len()];
        humanoid.compose(&common, &mob, &mut scratch, &mut out);
        out
    };
    // The walk alone, sampled and grounded here and not through the composer's blend.
    let walk = {
        let (gait_phase, clip) = (1.1, &humanoid.walk);
        let cursor = ((gait_phase / (TAU * clip.cycles.expect("a walk states its cycles")) % 1.0) + 1.0) % 1.0;
        let mut rot = vec![IDENTITY; humanoid.body.bones.len()];
        let mut pose = Pose { root: [0.0; 3], rot: &mut rot };
        sample_clip(clip, cursor, &mut pose);
        let mut fit_block = OwnedBlock::new(fixtures::BLOCK_BYTES);
        let mut fit = FitScratch::new(&fit_block.arena(), rigs.max_bones, rigs.max_extents).expect("room");
        pose.root[1] = ground_offset(&humanoid.body, pose.rot, GROUND_SMOOTHING, &mut fit);
        let mut out = vec![BoneXform::IDENTITY; humanoid.body.bones.len()];
        forward_kinematics(&humanoid.body, pose.root, pose.rot, &mut out);
        out
    };
    for stance_weight in [0.0, 1.0] {
        assert_eq!(
            posed(blend_speed, stance_weight),
            walk,
            "a walk at full weight is the walk, stance {stance_weight}"
        );
    }
    // Primed with the idles of slower walks of both stances, the scratch's leftovers are not read either.
    posed(blend_speed / 2.0, 1.0);
    posed(blend_speed / 2.0, 0.0);
    for stance_weight in [0.0, 1.0] {
        assert_eq!(posed(blend_speed * 1.01, stance_weight), walk, "just above it too, stance {stance_weight}");
    }
    assert_ne!(posed(blend_speed / 2.0, 0.0), posed(blend_speed / 2.0, 1.0), "a slower one shows its stance");
}

#[test]
#[allow(clippy::cast_precision_loss)] // small counts
fn rows_are_grouped_by_kind_and_placed_from_the_camera() {
    let mut loaded = Loaded::new(64);
    let (rigs, mut table) = loaded.open(64);
    let handles = crowd(&mut table, &rigs, 30);
    let camera = FAR.moved([-3.0, 1.7, -40.0]).expect("a short move");
    table.pump(&rigs, 0.0, camera, None).expect("pumped");
    assert_eq!(table.rows(), 30);
    assert_eq!(table.ranges().iter().map(|r| r.rows).sum::<u32>(), 30);
    for (kind, range) in table.ranges().iter().enumerate() {
        for row in range.first_row as usize..(range.first_row + range.rows) as usize {
            let n = handles.iter().position(|h| *h == table.row_handles()[row]).expect("a spawned actor");
            assert_eq!(n % 3, kind);
            let expected = [n as f32 * 1.5 + 3.0, -1.7, -(n as f32) + 40.0];
            for (got, expected) in table.placements()[row].offset.iter().zip(expected) {
                assert!((got - expected).abs() < 1e-4, "row {row}");
            }
        }
    }
}

/// A pump's rows are those of a walk over every live actor, kind by kind and the nearest first: on a full table, a
/// sparse one, one whose gaps were spawned into again, and a full one again.
#[test]
fn a_pump_rows_every_live_actor_by_kind_nearest_first_on_a_full_and_a_sparse_table() {
    const CAPACITY: u32 = 96;
    let mut loaded = Loaded::new(CAPACITY);
    let (rigs, mut table) = loaded.open(CAPACITY);
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let mut scratch = Scratch::new(&block.arena(), rigs.max_bones, rigs.max_extents).expect("room");
    let mut spawned = 0;
    let mut spawn = |table: &mut Table<'_>| {
        let n = spawned;
        spawned += 1;
        (crowd_member(table, &rigs, n), n % 3)
    };
    let mut live: Vec<_> = (0..CAPACITY).map(|_| spawn(&mut table)).collect();
    pumped_as_walked(&mut table, &rigs, &mut scratch, &live, "full");
    live.retain(|&(handle, _)| {
        handle.slot % 7 == 3 || {
            table.despawn(handle).expect("a live actor");
            false
        }
    });
    pumped_as_walked(&mut table, &rigs, &mut scratch, &live, "sparse");
    live.extend((0..10).map(|_| spawn(&mut table)));
    pumped_as_walked(&mut table, &rigs, &mut scratch, &live, "spawned into its gaps");
    live.extend((live.len()..CAPACITY as usize).map(|_| spawn(&mut table)));
    pumped_as_walked(&mut table, &rigs, &mut scratch, &live, "full again");
}

/// Tells each of `live`, an actor and its kind, what it wields and the light it is drawn by, pumps once, and checks
/// the rows against a walk over `live`, kind by kind: each live actor of the kind nearest the camera first, posed exactly
/// as the composer poses its input, placed from the camera, wielding and lit as it was told.
#[allow(clippy::cast_possible_truncation)] // a slot of a small table
fn pumped_as_walked(
    table: &mut Table<'_>,
    rigs: &Rigs<'_>,
    scratch: &mut Scratch<'_>,
    live: &[(MorkActorHandle, u32)],
    case: &str,
) {
    let told = |handle: MorkActorHandle| {
        let slot = handle.slot as u8;
        (slot % 5, MorkActorLight { sky: slot % 16, block: slot / 7 % 16 })
    };
    for &(handle, _) in live {
        let (wielded, light) = told(handle);
        table.set_wielded(handle, wielded).expect("a live actor");
        table.set_light(handle, light).expect("a live actor");
    }
    let camera = FAR.moved([-3.0, 1.7, -40.0]).expect("a short move");
    table.pump(rigs, 1.0 / 30.0, camera, None).expect("pumped");
    let away = |handle| -> f32 {
        let offset = camera.to(&table.position_of(handle).expect("a live actor"));
        offset.iter().map(|metres| metres * metres).sum()
    };
    let mut walked = live.to_vec();
    walked
        .sort_by(|&(a, of_a), &(b, of_b)| of_a.cmp(&of_b).then(away(a).total_cmp(&away(b))).then(a.slot.cmp(&b.slot)));
    let rows: Vec<_> = walked.iter().map(|&(handle, _)| handle).collect();
    assert_eq!(table.row_handles(), rows, "{case}: the rows' actors");
    let mut first_row = 0;
    for (kind, range) in table.ranges().iter().enumerate() {
        let rows = u32::try_from(walked.iter().filter(|&&(_, of)| of as usize == kind).count()).expect("small");
        assert_eq!((range.first_row, range.rows), (first_row, rows), "{case}: kind {kind}'s rows");
        first_row += rows;
    }
    for (row, &(handle, kind)) in walked.iter().enumerate() {
        let figure = &rigs.kinds[kind as usize].figure;
        let mut xforms = vec![BoneXform::IDENTITY; figure.body().bones.len()];
        figure.compose(&table.input_of(rigs, handle).expect("a live actor"), scratch, &mut xforms);
        let palette: Vec<f32> = xforms
            .iter()
            .flat_map(|BoneXform { r, t }| {
                (0..3).flat_map(move |axis| [r[axis * 3], r[axis * 3 + 1], r[axis * 3 + 2], t[axis]])
            })
            .map(|value| value as f32)
            .collect();
        assert_eq!(table.palette_row(row)[..palette.len()], palette, "{case}: row {row}'s pose");
        let offset = camera.to(&table.position_of(handle).expect("a live actor"));
        assert_eq!(table.placements()[row].offset, offset, "{case}: row {row}'s place");
        let (wielded, light) = told(handle);
        assert_eq!((table.row_wielded()[row], table.row_lights()[row]), (wielded, light), "{case}: row {row}");
    }
}

#[test]
fn handles_are_generational_and_the_table_is_fixed() {
    let mut loaded = Loaded::new(2);
    let (rigs, mut table) = loaded.open(2);
    let a = table.spawn(&rigs, 0, 1, FAR, 0.0).expect("room");
    let b = table.spawn(&rigs, 1, 2, FAR, 0.0).expect("room");
    assert_eq!(table.spawn(&rigs, 2, 3, FAR, 0.0), Err(ActorError::Full));
    table.despawn(a).expect("a live actor");
    assert_eq!(table.despawn(a), Err(ActorError::StaleHandle));
    let c = table.spawn(&rigs, 2, 3, FAR, 0.0).expect("room");
    assert_eq!(c.slot, a.slot);
    assert_ne!(c.generation, a.generation);
    assert_eq!(table.start_flinch(a), Err(ActorError::StaleHandle));
    assert_eq!(table.start_flinch(MorkActorHandle::default()), Err(ActorError::StaleHandle));
    assert_eq!(table.start_attack(b, -1.0), Err(ActorError::BadArgument));
    assert_eq!(table.set_head_yaw(b, f32::NAN), Err(ActorError::BadArgument));
    assert_eq!(table.spawn(&rigs, 7, 4, FAR, 0.0), Err(ActorError::UnknownKind));
    // An eye on an actor that is gone is refused, as any other call with its handle is.
    let eye = MorkFirstPersonEye { position: FAR, yaw: 0.0, pitch: 0.0 };
    assert_eq!(
        table.pump(&rigs, 0.1, FAR, Some(FirstPerson { actor: a, eye })),
        Err(ActorError::StaleHandle),
        "a gone actor seen from its eyes"
    );
    table.pump(&rigs, 0.1, FAR, Some(FirstPerson { actor: b, eye })).expect("a live actor seen from its eyes");
}

#[test]
fn replicated_velocity_moves_the_actor_without_changing_its_facing() {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let handle = table.spawn(&rigs, doll_kind(&rigs), 9, FAR, 0.0).expect("room");
    let motion = Motion::from_state(&mork_core::movement::ActorState {
        velocity: [2.0, 3.0, -4.0],
        yaw: 0,
        ..mork_core::movement::ActorState::default()
    });
    table.set_motion(handle, motion).expect("valid motion");
    for invalid in [Motion { velocity: [f32::NAN, 0.0, 0.0], ..motion }, Motion { pitch: 2.0, ..motion }] {
        assert_eq!(table.set_motion(handle, invalid), Err(ActorError::BadArgument));
    }
    assert_eq!(table.set_motion(MorkActorHandle::default(), motion), Err(ActorError::StaleHandle));
    table.pump(&rigs, 0.25, FAR, None).expect("pumped");
    assert_eq!(FAR.to(&table.position_of(handle).expect("live actor")), [0.5, 0.75, -1.0]);
    assert_eq!(table.placements()[0].yaw, 0.0);
}

/// The mob input of a mob's actor.
fn mob_input(table: &Table<'_>, rigs: &Rigs<'_>, handle: MorkActorHandle) -> MobInput {
    match table.input_of(rigs, handle).expect("a live actor").figure {
        FigureInput::Mob(mob) => mob,
        FigureInput::Doll(_) => panic!("a mob"),
    }
}

/// The doll input of a doll's actor, and its gait phase apart, which most checks read alone.
fn doll_input(table: &Table<'_>, rigs: &Rigs<'_>, handle: MorkActorHandle) -> (f64, DollInput) {
    match table.input_of(rigs, handle).expect("a live actor").figure {
        FigureInput::Doll(doll) => (doll.gait_phase, doll),
        FigureInput::Mob(_) => panic!("a doll"),
    }
}

/// A table of one, holding the player doll, and the doll.
fn with_one_doll(run: impl for<'a> FnOnce(&Rigs<'a>, &mut Table<'_>, MorkActorHandle, Doll<'a>)) {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let kind = doll_kind(&rigs);
    let Figure::Doll(doll) = rigs.kinds[kind as usize].figure else { panic!("doll kind") };
    let handle = table.spawn(&rigs, kind, 9, FAR, 0.0).expect("room");
    run(&rigs, &mut table, handle, doll);
}

#[test]
#[allow(clippy::cast_possible_truncation)] // authored test speed crosses the f32 movement boundary
fn a_dolls_gait_phase_follows_distance_and_holds_in_the_air_while_the_pose_fades() {
    with_one_doll(|rigs, table, handle, doll| {
        let speed = doll.clips.gaits.last().expect("gaits").speed_metres_per_second as f32;
        let stride = doll.clips.gait_blend(f64::from(speed)).stride_metres();
        let motion = Motion::walking(speed, 0.0, false).expect("walking");
        table.set_motion(handle, motion).expect("live actor");
        let dt = 0.125;
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (phase, state) = doll_input(table, rigs, handle);
        let expected = (f64::from(speed) * f64::from(dt) / stride * TAU).rem_euclid(TAU);
        assert!((phase - expected).abs() < 1e-12);
        assert_eq!((state.support, state.airborne), (Support::Grounded, 0.0));
        let ground_palette = table.palette_row(0).to_vec();
        // Off the ground: the phase holds, the stage starts and the pose fades over the content's fade.
        table.set_motion(handle, Motion { grounded: false, velocity: [0.0, 3.0, speed], ..motion }).expect("airborne");
        let step = doll.airborne_fade.seconds / 4.0;
        table.pump(rigs, step as f32, FAR, None).expect("pumped");
        let (held, rising) = doll_input(table, rigs, handle);
        assert_eq!(held, phase, "the phase holds in the air");
        assert_eq!((rising.support, rising.stage_seconds), (Support::Rising, 0.0));
        assert!((rising.airborne - f64::from(step as f32) / doll.airborne_fade.seconds).abs() < 1e-6, "{rising:?}");
        assert_ne!(table.palette_row(0), ground_palette, "the pose fades toward the airborne pose");
        for _ in 0..4 {
            table.pump(rigs, step as f32, FAR, None).expect("pumped");
        }
        let (_, risen) = doll_input(table, rigs, handle);
        assert_eq!(risen.airborne, 1.0, "fully airborne after the fade");
        assert!(risen.stage_seconds > 0.0);
        table.set_motion(handle, Motion { grounded: false, velocity: [0.0, -3.0, speed], ..motion }).expect("falling");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        assert_eq!(doll_input(table, rigs, handle).1.support, Support::Falling);
        // Landed: the phase moves again from where it held, and the pose fades back.
        table.set_motion(handle, motion).expect("landed");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (landed_phase, landed) = doll_input(table, rigs, handle);
        assert!((landed_phase - (2.0 * phase).rem_euclid(TAU)).abs() < 1e-12);
        assert_eq!((landed.support, landed.stage_seconds), (Support::Grounded, 0.0));
        assert!(landed.airborne < 1.0 && landed.airborne >= 0.0, "{landed:?}");
        for _ in 0..4 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        assert_eq!(doll_input(table, rigs, handle).1.airborne, 0.0, "back on the ground pose");
    });
}

#[test]
fn a_dolls_lower_body_turns_toward_sideways_travel_within_its_limit_at_its_rate() {
    with_one_doll(|rigs, table, handle, doll| {
        let yaw_limit = doll.lower_body.yaw_limit;
        assert!(yaw_limit > 0.0 && yaw_limit < FRAC_PI_2, "the player's turn is short of a quarter turn: {yaw_limit}");
        // Facing +z, travelling +x: a quarter turn off, which the legs take as far as they may.
        table
            .set_motion(
                handle,
                Motion {
                    velocity: [2.0, 0.0, 0.0],
                    heading: 0.0,
                    body_heading: None,
                    climbing: false,
                    pitch: 0.0,
                    grounded: true,
                    chasing: false,
                },
            )
            .expect("strafing");
        let dt = 0.05f32;
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (_, first) = doll_input(table, rigs, handle);
        let rate_step = doll.lower_body.turn_rate * f64::from(dt);
        assert!((first.lower_body_turn - rate_step.min(yaw_limit)).abs() < 1e-12, "{first:?}");
        for _ in 0..100 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        let (phase, turned) = doll_input(table, rigs, handle);
        assert!((turned.lower_body_turn - yaw_limit).abs() < 1e-12, "held at the limit: {turned:?}");
        // Travel ahead and a little to the left turns the legs that little.
        table
            .set_motion(
                handle,
                Motion {
                    velocity: [-1.0, 0.0, 2.0],
                    heading: 0.0,
                    body_heading: None,
                    climbing: false,
                    pitch: 0.0,
                    grounded: true,
                    chasing: false,
                },
            )
            .expect("veering");
        for _ in 0..100 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        let (ahead, veered) = doll_input(table, rigs, handle);
        assert!((veered.lower_body_turn - (-1f64).atan2(2.0)).abs() < 1e-6, "{veered:?}");
        assert_ne!(ahead, phase, "the gait plays on");
        // Stopped: the legs come back under the facing.
        table.set_motion(handle, Motion::walking(0.0, 0.0, false).expect("standing")).expect("stopped");
        for _ in 0..100 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        assert_eq!(doll_input(table, rigs, handle).1.lower_body_turn, 0.0);
    });
}

/// A climber's body eases to its wall at the lower body's rate, whichever way it looks, and its row turns with it;
/// its head turns by the look less the body, its legs straighten under it, and on letting go the body eases back to
/// the look and from there follows it.
#[test]
#[allow(clippy::float_cmp)] // headings set exactly, and eased onto exactly
fn a_climbers_body_eases_to_its_wall_and_back_while_its_head_follows_the_look() {
    with_one_doll(|rigs, table, handle, doll| {
        let dt = 0.05f32;
        let step = doll.lower_body.turn_rate * f64::from(dt);
        let yaw = |table: &Table<'_>| f64::from(table.placements()[0].yaw);
        // Strafing toward +x, looking along +z: the legs turn toward the travel.
        let strafing = Motion {
            velocity: [2.0, 0.0, 0.0],
            heading: 0.0,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing: false,
        };
        table.set_motion(handle, strafing).expect("strafing");
        for _ in 0..20 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        assert_ne!(doll_input(table, rigs, handle).1.lower_body_turn, 0.0, "the legs turned toward the travel");
        // Takes hold of a wall a quarter turn to its right and climbs, still looking along +z.
        let wall = std::f32::consts::FRAC_PI_2;
        let climbing =
            Motion { velocity: [0.0, 1.0, 0.0], body_heading: Some(wall), climbing: true, grounded: false, ..strafing };
        table.set_motion(handle, climbing).expect("climbing");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (_, first) = doll_input(table, rigs, handle);
        assert!((yaw(table) - step).abs() < 1e-6, "the body turns at the rate: {}", yaw(table));
        assert!((first.head_yaw + step).abs() < 1e-6, "the head stays on the look: {first:?}");
        for _ in 0..20 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        let (_, held) = doll_input(table, rigs, handle);
        assert_eq!(yaw(table), f64::from(wall), "on the wall");
        assert!((held.head_yaw + f64::from(wall)).abs() < 1e-6, "the head turned to the look: {held:?}");
        assert_eq!(held.lower_body_turn, 0.0, "the legs straight under it");
        // Looking the other way round the wall turns the head, not the body.
        table.set_motion(handle, Motion { heading: 2.5, ..climbing }).expect("looking round");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (_, round) = doll_input(table, rigs, handle);
        assert_eq!(yaw(table), f64::from(wall), "still on the wall");
        assert!((round.head_yaw - (2.5 - f64::from(wall))).abs() < 1e-6, "{round:?}");
        // Let go, standing, looking along +z: the body eases back to the look, and then follows it at once.
        let standing = Motion::walking(0.0, 0.0, false).expect("standing");
        table.set_motion(handle, standing).expect("let go");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        assert!((yaw(table) - (f64::from(wall) - step)).abs() < 1e-6, "eases back: {}", yaw(table));
        for _ in 0..20 {
            table.pump(rigs, dt, FAR, None).expect("pumped");
        }
        assert_eq!((yaw(table), doll_input(table, rigs, handle).1.head_yaw), (0.0, 0.0), "back on the look");
        table.set_motion(handle, Motion::walking(0.0, 2.0, false).expect("turned")).expect("turned");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        assert_eq!(yaw(table), 2.0, "a body on the look follows it at once");
    });
}

#[test]
#[allow(clippy::cast_possible_truncation)] // authored test speed crosses the f32 movement boundary
fn a_doll_backing_away_plays_its_gait_backwards_with_its_legs_under_the_facing() {
    with_one_doll(|rigs, table, handle, doll| {
        let speed = doll.clips.gaits[0].speed_metres_per_second as f32;
        let dt = 0.125f32;
        // Facing +z, backing toward -z, a little to the right: the legs turn that little the other way.
        let back = Motion {
            velocity: [0.2 * speed, 0.0, -speed],
            heading: 0.0,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing: false,
        };
        table.set_motion(handle, back).expect("backing");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (phase, state) = doll_input(table, rigs, handle);
        let stride = doll.clips.gait_blend(back.speed()).stride_metres();
        let step = back.speed() * f64::from(dt) / stride * TAU;
        assert!((phase - (TAU - step)).abs() < 1e-9, "the phase runs backwards: {phase} against {}", TAU - step);
        let off = (-0.2f64).atan2(1.0);
        let expected = off.clamp(-doll.lower_body.turn_rate * f64::from(dt), doll.lower_body.turn_rate * f64::from(dt));
        assert!((state.lower_body_turn - expected).abs() < 1e-6, "{state:?} against {expected}");
        // Sideways again, the gait keeps playing backwards within the slack past the quarter turn.
        let slack = Motion { velocity: [speed, 0.0, -0.1 * speed], ..back };
        table.set_motion(handle, slack).expect("sideways");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (near, _) = doll_input(table, rigs, handle);
        assert!(near < phase, "still backwards near the quarter turn");
        // Below the slack the gait plays forward again.
        let ahead = Motion { velocity: [speed, 0.0, 0.25 * speed], ..back };
        table.set_motion(handle, ahead).expect("ahead of the quarter turn");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (forward, _) = doll_input(table, rigs, handle);
        assert!(forward > near, "forward again 14 degrees ahead of the quarter turn");
        // A stop forgets the reverse: travel just behind the quarter turn plays forward from a standstill.
        table.set_motion(handle, back).expect("backing");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        table.set_motion(handle, Motion::walking(0.0, 0.0, false).expect("standing")).expect("stopped");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (stopped, _) = doll_input(table, rigs, handle);
        table.set_motion(handle, slack).expect("sideways");
        table.pump(rigs, dt, FAR, None).expect("pumped");
        let (after, _) = doll_input(table, rigs, handle);
        assert!(after > stopped, "a stopped doll does not stay reversed");
    });
}

#[test]
fn a_handle_from_one_table_names_nothing_in_the_next() {
    let mut loaded = Loaded::new(2);
    let (rigs, mut first) = loaded.open(2);
    let kept = first.spawn(&rigs, 0, 1, FAR, 0.0).expect("room");
    let despawned = first.spawn(&rigs, 1, 2, FAR, 0.0).expect("room");
    first.despawn(despawned).expect("a live actor");
    let next_generation = first.next_generation();
    let (rigs, mut second) = loaded.open_after(2, next_generation);
    let fresh = second.spawn(&rigs, 0, 1, FAR, 0.0).expect("room");
    assert_eq!(fresh.slot, kept.slot);
    assert_eq!(second.start_flinch(kept), Err(ActorError::StaleHandle));
    let fresh_too = second.spawn(&rigs, 0, 1, FAR, 0.0).expect("room");
    assert_eq!(second.start_flinch(despawned), Err(ActorError::StaleHandle));
    assert_ne!(fresh_too, despawned);
}

#[test]
fn the_head_turns_toward_its_target_within_the_body_limit() {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let (kind, humanoid) = first_mob(&rigs);
    let handle = table.spawn(&rigs, kind, 9, FAR, 0.0).expect("room");
    let look = humanoid.body.look;
    table.set_head_yaw(handle, 2.0).expect("a live actor");
    table.pump(&rigs, 0.1, FAR, None).expect("pumped");
    let turned = mob_input(&table, &rigs, handle).head_yaw;
    assert!(look.yaw_limit > 0.5 && look.turn_rate > 1.0, "the body looks around: {look:?}");
    assert!((turned - look.turn_rate * f64::from(0.1f32)).abs() < 1e-9, "turns at the body's rate");
    for _ in 0..30 {
        table.pump(&rigs, 0.1, FAR, None).expect("pumped");
    }
    let held = mob_input(&table, &rigs, handle).head_yaw;
    assert!((held - look.yaw_limit).abs() < 1e-9, "stops at the limit");
}

#[test]
#[allow(clippy::cast_possible_truncation)] // a frame count
fn an_attack_runs_its_clip_and_ends() {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let (kind, humanoid) = first_mob(&rigs);
    let handle = table.spawn(&rigs, kind, 9, FAR, 0.0).expect("room");
    table.start_attack(handle, 0.3).expect("a live actor");
    let mut attacking = 0;
    for _ in 0..120 {
        table.pump(&rigs, 1.0 / 60.0, FAR, None).expect("pumped");
        if mob_input(&table, &rigs, handle).attack_cooldown.is_some() {
            attacking += 1;
        }
    }
    let attack = humanoid.attack;
    let hit_at = attack.hit_at.expect("an attack hits");
    // The clip starts at hit_at - windup and runs to its end.
    let expected = ((attack.duration - (hit_at - 0.3)) * 60.0).round() as i32;
    assert!((attacking - expected).abs() <= 1, "attacked {attacking} frames, expected {expected}");
}

/// An attack played from part way in is as one that has run that long: it ends that much sooner, and one past its
/// clip's end plays nothing. A wind-up longer than the clip's `hit_at` waits on its first pose with aggravated stance
/// until `windup - hit_at` has passed, reaches `hit_at` when the wind-up ends, and ends `duration` after the wait.
#[test]
fn an_attack_played_part_way_in_goes_on_from_there() {
    let mut loaded = Loaded::new(5);
    let (rigs, mut table) = loaded.open(5);
    let (kind, humanoid) = first_mob(&rigs);
    let [told, late, slow, heard_waiting, heard_playing] =
        [0, 1, 2, 3, 4].map(|_| table.spawn(&rigs, kind, 9, FAR, 0.0).expect("room"));
    table.start_attack(told, 0.3).expect("a live actor");
    for _ in 0..30 {
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
    }
    table.play_attack(late, 0.3, 30.0 / 64.0).expect("a live actor");
    for _ in 0..30 {
        assert_eq!(mob_input(&table, &rigs, late).attack_wait, mob_input(&table, &rigs, told).attack_wait);
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
    }
    table.play_attack(late, 0.3, humanoid.attack.duration + 0.3).expect("a live actor");
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    assert_eq!(mob_input(&table, &rigs, late).attack_cooldown, None);
    for elapsed in [-0.1, f64::NAN, f64::INFINITY] {
        assert_eq!(table.play_attack(late, 0.3, elapsed), Err(ActorError::BadArgument));
    }

    // A wind-up longer than `hit_at`: holds pose 0 with aggravated stance through the wait, hits at `windup`, and
    // matches when heard partway before or after the wait ends.
    let attack = humanoid.attack;
    let hit_at = attack.hit_at.expect("an attack hits");
    let windup = 1.0_f32;
    let wait = f64::from(windup) - hit_at;
    let (before_wait, after_wait) = (16, 48);
    assert!(f64::from(before_wait) / 64.0 < wait && wait < f64::from(after_wait) / 64.0);
    table.start_attack(slow, windup).expect("a live actor");
    for _ in 0..before_wait {
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
    }
    let waiting = mob_input(&table, &rigs, slow);
    assert_eq!(attack_clip_time(&waiting, &attack), Some(0.0), "clip waits at 0 during pre-swing wait");
    assert_eq!(target_stance_weight(&waiting, &attack), 1.0, "stance stays aggravated during wait");
    assert!(waiting.stance_weight.expect("driven") > 0.0, "stance rises during wait");
    table.play_attack(heard_waiting, windup, f64::from(before_wait) / 64.0).expect("a live actor");
    assert_eq!(mob_input(&table, &rigs, heard_waiting).attack_wait, waiting.attack_wait);
    assert_eq!(mob_input(&table, &rigs, heard_waiting).attack_windup, waiting.attack_windup);
    for _ in before_wait..after_wait {
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
    }
    let playing = mob_input(&table, &rigs, slow);
    let expected_after = f64::from(after_wait) / 64.0 - wait;
    assert!((attack_clip_time(&playing, &attack).expect("playing") - expected_after).abs() < 1e-12);
    assert_eq!(mob_input(&table, &rigs, heard_waiting).attack_wait, playing.attack_wait);
    table.play_attack(heard_playing, windup, f64::from(after_wait) / 64.0).expect("a live actor");
    assert_eq!(mob_input(&table, &rigs, heard_playing).attack_wait, playing.attack_wait);
    assert_eq!(mob_input(&table, &rigs, heard_playing).attack_windup, playing.attack_windup);
    for _ in after_wait..64 {
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
    }
    for handle in [slow, heard_waiting, heard_playing] {
        let at_hit = mob_input(&table, &rigs, handle);
        assert!((attack_clip_time(&at_hit, &attack).expect("hits at wind-up end") - hit_at).abs() < 1e-12);
        assert_eq!(at_hit.attack_windup, 0.0);
    }
    let mut steps = 64u32;
    while mob_input(&table, &rigs, slow).attack_cooldown.is_some() {
        assert!(mob_input(&table, &rigs, slow).attack_wait.expect("active") > 0.0);
        table.pump(&rigs, 1.0 / 64.0, FAR, None).expect("pumped");
        steps += 1;
        assert!(steps < 512, "attack ends");
    }
    let ended_at = f64::from(steps) / 64.0;
    let clip_end = wait + attack.duration;
    assert!(
        ended_at > clip_end - 1e-12 && ended_at <= clip_end + 1.0 / 64.0 + 1e-12,
        "ended at {ended_at}, expected just after {clip_end}"
    );
    // Heard past `duration` alone but before `wait + duration` still plays; past `wait + duration` plays nothing.
    table.play_attack(heard_playing, windup, clip_end - 0.01).expect("a live actor");
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    let near_end = attack_clip_time(&mob_input(&table, &rigs, heard_playing), &attack).expect("still playing");
    assert!((near_end - (attack.duration - 0.01)).abs() < 1e-12);
    table.play_attack(heard_playing, windup, clip_end + 0.01).expect("a live actor");
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    assert_eq!(mob_input(&table, &rigs, heard_playing).attack_cooldown, None);
    // Longest wind-up keeps `attack_wait > 0` through the clip's end.
    let longest_end = f64::from(MORK_MAX_WINDUP_SECONDS) - hit_at + attack.duration - 1e-9;
    table.play_attack(slow, MORK_MAX_WINDUP_SECONDS, longest_end).expect("a live actor");
    let at_end = mob_input(&table, &rigs, slow);
    assert!(at_end.attack_wait.expect("active") > 0.0);
    assert!((attack_clip_time(&at_end, &attack).expect("at clip end") - attack.duration).abs() < 1e-6);
}

/// A mob's attack clip plays whole at every tick rate a server runs: one as long as a swing's age is told for loads,
/// and one a millisecond longer is refused.
#[test]
fn a_mobs_attack_clip_longer_than_an_age_is_told_for_is_refused() {
    // The shambler, whose clips name one attack.
    let mob = MobFiles::flat(&fixtures::mobs(), "shambler");
    let lasting = |seconds: f64| {
        let scratch = Folder::new("mob-attack-span");
        let text = std::fs::read_to_string(&mob.clips).expect("the clips");
        let mut clips: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let attack = clips["standing"]["attack"].as_object_mut().expect("the attack");
        attack.remove("durationRealSeconds");
        attack.insert("durationSimSeconds".into(), seconds.into());
        let changed = scratch.path().join("changed.clips.json");
        std::fs::write(&changed, clips.to_string()).expect("the copy");
        Rigs::footprint(&[KindFiles::Mob(MobFiles { clips: changed, ..mob.clone() })], &[])
    };
    lasting(LONGEST_DEED_CLIP_SECONDS).expect("as long as the age is told for");
    let error = lasting(LONGEST_DEED_CLIP_SECONDS + 0.001).expect_err("refused").to_string();
    assert!(error.contains("an attack of 65.536 s, longer than the 65.535 s"), "{error}");
}

/// A mob's attack, flinch and head yaw, which the C API takes for every kind (B-TMKXP2T44GQ4IJ27), do not reach a
/// doll: its input and palette stay those of a twin of the same seed that was told nothing.
#[test]
fn a_doll_ignores_a_mobs_attack_flinch_and_head_yaw() {
    let mut loaded = Loaded::new(2);
    let (rigs, mut table) = loaded.open(2);
    let doll = doll_kind(&rigs);
    let told = table.spawn(&rigs, doll, 9, FAR, 0.0).expect("room");
    let twin = table.spawn(&rigs, doll, 9, FAR.moved([3.0, 0.0, 0.0]).expect("a short move"), 0.0).expect("room");
    table.start_attack(told, 0.3).expect("a live actor");
    table.start_flinch(told).expect("a live actor");
    table.set_head_yaw(told, 1.0).expect("a live actor");
    let row_of = |table: &Table<'_>, handle| table.row_handles().iter().position(|h| *h == handle).expect("a row");
    let mut first = None;
    for _ in 0..30 {
        table.pump(&rigs, 1.0 / 60.0, FAR, None).expect("pumped");
        let input = table.input_of(&rigs, told).expect("a live actor");
        assert_eq!(input, table.input_of(&rigs, twin).expect("a live actor"));
        let (told_row, twin_row) = (row_of(&table, told), row_of(&table, twin));
        assert_eq!(table.palette_row(told_row), table.palette_row(twin_row), "the told doll poses as its twin");
        first.get_or_insert_with(|| table.palette_row(told_row).to_vec());
    }
    let last = table.palette_row(row_of(&table, told));
    assert_ne!(first.as_deref(), Some(last), "the idle moves the doll");
}

/// A build a doll is set to play plays on by frame time from where it was set, poses the doll, and ends with its clip;
/// a new one takes its place; none of it allocates. A mob ignores it, and a time that is none is refused.
#[test]
fn a_dolls_build_plays_on_from_where_it_was_set_and_ends_with_its_clip() {
    with_one_doll(|rigs, table, handle, doll| {
        let action = |kind, seconds| Some(Action::playing(kind, seconds));
        let playing = |table: &Table<'_>| doll_input(table, rigs, handle).1.action;
        table.pump(rigs, 0.0, FAR, None).expect("pumped");
        let standing = table.palette_row(0).to_vec();
        let dt = 1.0 / 64.0;
        let allocations = allocations_in(|| {
            table.set_action(handle, action(BuildKind::Break, 0.125)).expect("a live doll");
            table.pump(rigs, dt, FAR, None).expect("pumped");
        });
        assert_eq!(allocations, 0, "a build allocated");
        assert_eq!(playing(table), action(BuildKind::Break, 0.125 + f64::from(dt)), "played on by frame time");
        assert_ne!(table.palette_row(0), standing, "the strike poses the doll");
        table.set_action(handle, action(BuildKind::Place, 0.0)).expect("a live doll");
        assert_eq!(playing(table), action(BuildKind::Place, 0.0), "a new build takes the last one's place");
        // A clip's span is a few seconds at most, which an f32 holds to well under the hundredth this steps by.
        #[allow(clippy::cast_possible_truncation)]
        let place_span = doll.clips.placing.span as f32;
        table.pump(rigs, place_span - 0.01, FAR, None).expect("pumped");
        assert!(playing(table).is_some(), "short of its end");
        table.pump(rigs, 0.02, FAR, None).expect("pumped");
        assert_eq!(playing(table), None, "over with its clip");
        table.set_action(handle, action(BuildKind::Break, doll.clips.breaking.span)).expect("a live doll");
        table.pump(rigs, 0.0, FAR, None).expect("pumped");
        assert_eq!(playing(table), None, "one set past its end plays nothing");
        for seconds in [-0.1, f64::NAN, f64::INFINITY] {
            assert_eq!(table.set_action(handle, action(BuildKind::Break, seconds)), Err(ActorError::BadArgument));
        }
        table.set_action(handle, action(BuildKind::Break, 0.1)).expect("a live doll");
        table.set_action(handle, None).expect("a live doll");
        assert_eq!(playing(table), None, "none stops it");
    });
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let (mob, _) = first_mob(&rigs);
    let handle = table.spawn(&rigs, mob, 3, FAR, 0.0).expect("room");
    let before = table.input_of(&rigs, handle).expect("a live mob");
    table.set_action(handle, Some(Action::playing(BuildKind::Break, 0.1))).expect("a mob takes the call");
    assert_eq!(table.input_of(&rigs, handle).expect("a live mob"), before, "and ignores it");
}

/// A content load parses on the heap and keeps only what it placed in the block (D-VJ4AJBXXRDPTBKNA).
#[test]
fn loading_the_kinds_leaves_the_heap_as_it_found_it() {
    let files = files();
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let before = thread_live_bytes();
    let arena = block.arena();
    let levels = [ActorLodLevel { from_m: 20, keeps: 0.5 }, ActorLodLevel { from_m: 35, keeps: 0.25 }];
    Rigs::load(&arena, &files, &levels).expect("the kinds load");
    drop(arena);
    assert_eq!(thread_live_bytes() - before, 0, "bytes a content load left on the heap");
}

/// An actor is drawn by the level its distance from the camera gives: each of every kind's levels starts at its
/// distance exactly, whichever way the actor lies from the camera, the rows are ordered by kind and then level, and
/// each occupied pair is one range of rows, emptied when its actors move to another level.
#[test]
fn an_actor_is_drawn_by_the_level_its_distance_gives_and_each_pair_is_one_range() {
    // Offsets from the camera and the level each gives: the edges along Z, then along the other axes and between them,
    // which a distance counted along one axis alone would place wrong.
    const BANDS: [([f32; 3], usize); 12] = [
        ([0.0, 0.0, 0.0], 0),
        ([0.0, 0.0, 19.99], 0),
        ([0.0, 0.0, 20.0], 1),
        ([0.0, 0.0, 34.99], 1),
        ([0.0, 0.0, 35.0], 2),
        ([0.0, 0.0, 300.0], 2),
        ([20.0, 0.0, 0.0], 1),
        ([0.0, -35.0, 0.0], 2),
        ([14.1, 14.1, 0.0], 0),
        ([14.15, 14.15, 0.0], 1),
        ([11.5, 11.5, 11.5], 0),
        ([20.0, 20.0, 20.0], 1),
    ];
    let levels = [ActorLodLevel { from_m: 20, keeps: 0.5 }, ActorLodLevel { from_m: 35, keeps: 0.25 }];
    let files = files();
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &levels).expect("the kinds load"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &levels).expect("the kinds fit what was measured");
    let (kinds, level_count) = (rigs.kinds.len(), rigs.levels());
    assert_eq!(level_count, 3, "the whole mesh and the two levels");
    let mut table_block = OwnedBlock::new(Table::footprint(64, &rigs).expect("measured"));
    let mut table = Table::new(&table_block.arena(), 64, &rigs, 1).expect("the table fits what was measured");
    // One actor of each kind in each band, spawned band by band, and what each is drawn as.
    let mut spawned = Vec::new();
    for (offset, level) in BANDS {
        for kind in 0..kinds {
            assert!(!rigs.kinds[kind].lods.mixed_bone_faces, "the base kinds' parts are told apart");
            let at = FAR.moved(offset).expect("a short move");
            let handle = table.spawn(&rigs, u32::try_from(kind).expect("a kind number"), 7, at, 0.0).expect("room");
            spawned.push((handle, kind, level));
        }
    }
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    let view = table.view();
    assert_eq!((view.kind_count as usize, view.level_count as usize), (kinds, level_count));
    assert_eq!(table.ranges().len(), kinds * level_count, "a range for each pair, occupied or not");
    assert_drawn_by_pair(&table, level_count, &spawned);
    // The farthest actors come to the camera: their levels' ranges empty, the nearest level's grow, and the rest of
    // the rows move up to follow.
    for (handle, _, level) in &mut spawned {
        if *level == 2 {
            table.place(*handle, FAR).expect("a live actor");
            *level = 0;
        }
    }
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    assert_drawn_by_pair(&table, level_count, &spawned);
    assert!(
        (0..kinds).all(|kind| table.ranges()[kind * level_count + 2].rows == 0),
        "nothing is left at the farthest level"
    );
    for (at, kind) in rigs.kinds.iter().enumerate() {
        let triangles: Vec<_> =
            (0..level_count).map(|level| rigs.mesh_view(at, level).expect("a level").index_count).collect();
        assert!(
            triangles.windows(2).all(|pair| pair[1] < pair[0]),
            "{}: each level is coarser: {triangles:?}",
            kind.name
        );
        assert!(rigs.mesh_view(at, level_count).is_none(), "{}: no level past the last", kind.name);
        // Depth first goes by the vertices of the kind's own mesh, and its derived ones are never drawn so.
        let vertices = rigs.mesh_view(at, 0).expect("its own mesh").vertex_count;
        let depth_first = |most: u32| -> Vec<u8> {
            let rigs = rigs.with_depth_first(most);
            (0..level_count).map(|level| rigs.mesh_view(at, level).expect("a level").depth_first).collect()
        };
        assert_eq!(depth_first(vertices), [1, 0, 0], "{}: as many vertices as may be", kind.name);
        assert_eq!(depth_first(vertices - 1), [0, 0, 0], "{}: one more than may be", kind.name);
    }
    assert!(rigs.mesh_view(kinds, 0).is_none(), "no kind past the last");
}

/// Checks that the table's ranges are one for each kind and level in that order, each over exactly the rows of the
/// actors `spawned` (handle, kind, level) says are drawn there, the ranges following one another without a gap.
fn assert_drawn_by_pair(table: &Table<'_>, level_count: usize, spawned: &[(MorkActorHandle, usize, usize)]) {
    let mut first_row = 0;
    for (at, range) in table.ranges().iter().enumerate() {
        let (kind, level) = (at / level_count, at % level_count);
        let wanted: Vec<_> = spawned
            .iter()
            .filter(|&&(_, of_kind, of_level)| (of_kind, of_level) == (kind, level))
            .map(|&(handle, ..)| handle)
            .collect();
        assert_eq!(range.rows as usize, wanted.len(), "kind {kind} level {level}: its actors");
        assert_eq!(range.first_row, first_row, "kind {kind} level {level}: ordered by kind, then level");
        let rows = range.first_row as usize..(range.first_row + range.rows) as usize;
        let mut drawn: Vec<_> = rows.map(|row| table.row_handles()[row]).collect();
        drawn.sort_by_key(|handle| wanted.iter().position(|other| other == handle));
        assert_eq!(drawn, wanted, "kind {kind} level {level}");
        first_row += range.rows;
    }
}

/// The rows of each (kind, level) are nearest the camera first, two as near in the order of their slots, and in another
/// order for another camera.
#[test]
fn the_rows_of_each_pair_are_nearest_the_camera_first_and_two_as_near_by_their_slots() {
    const COUNT: u32 = 60;
    let levels = [ActorLodLevel { from_m: 20, keeps: 0.5 }, ActorLodLevel { from_m: 35, keeps: 0.25 }];
    let files = files();
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &levels).expect("the kinds load"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &levels).expect("the kinds fit what was measured");
    let mut table_block = OwnedBlock::new(Table::footprint(COUNT, &rigs).expect("measured"));
    let mut table = Table::new(&table_block.arena(), COUNT, &rigs, 1).expect("the table fits what was measured");
    // The last six, two of each kind, stand on one spot, as near as one another.
    let spot = FAR.moved([22.0, 0.0, -12.0]).expect("a short move");
    for handle in crowd(&mut table, &rigs, COUNT) {
        if handle.slot >= COUNT - 6 {
            table.set_motion(handle, Motion::walking(0.0, 0.0, false).expect("standing")).expect("a live actor");
            table.place(handle, spot).expect("a live actor");
        }
    }
    // Among the crowd, and off its far end, where the slots' order is not the distance's.
    let orders = [[20.0, 1.7, -12.0], [90.0, 1.7, -60.0]].map(|offset| {
        table.pump(&rigs, 0.0, FAR.moved(offset).expect("a short move"), None).expect("pumped");
        assert_eq!(table.rows(), COUNT as usize);
        assert_nearest_first(&table);
        let several = table.ranges().iter().filter(|range| range.rows > 1).count();
        assert!(several > rigs.kinds.len(), "{several} pairs of several rows, not at several levels");
        table.row_handles().to_vec()
    });
    assert_ne!(orders[0], orders[1], "the two cameras have the crowd in two orders");
}

/// Checks that the table's last pump wrote the rows of each kind and level nearest the camera first, and two as near by
/// their slots, of which there is a pair of each of a `crowd`'s three kinds at the least.
fn assert_nearest_first(table: &Table<'_>) {
    let key = |row: usize| {
        let away: f32 = table.placements()[row].offset.iter().map(|metres| metres * metres).sum();
        (away, table.row_handles()[row].slot)
    };
    let mut as_near = 0;
    for range in table.ranges() {
        let rows = range.first_row as usize..(range.first_row + range.rows) as usize;
        for (row, next) in rows.clone().zip(rows.skip(1)) {
            assert!(key(row) < key(next), "rows {row} and {next}: {:?} then {:?}", key(row), key(next));
            as_near += u32::from(key(row).0.total_cmp(&key(next).0).is_eq());
        }
    }
    assert!(as_near >= 3, "{as_near} as near as the one before, not a pair of each kind at the least");
}

#[test]
fn a_pump_and_the_calls_between_pumps_allocate_nothing() {
    let mut loaded = Loaded::new(300);
    let (rigs, mut table) = loaded.open(300);
    let handles = crowd(&mut table, &rigs, 300);
    let ends = [FAR, FAR.moved([450.0, 0.0, -300.0]).expect("in the world")];
    let allocations = allocations_in(|| {
        for frame in 0..60 {
            let handle = handles[frame % handles.len()];
            table.despawn(handle).expect("a live actor");
            let again = table.spawn(&rigs, 1, 7, FAR, 0.5).expect("room");
            table.start_attack(again, 0.2).expect("a live actor");
            table.start_flinch(again).expect("a live actor");
            // From either end of the crowd in turn, so that each pump has its rows to put in order.
            table.pump(&rigs, 1.0 / 60.0, ends[frame % 2], None).expect("pumped");
            std::hint::black_box(table.view());
        }
    });
    assert_eq!(allocations, 0, "the actor calls allocated");
}

/// What a pump costs the thread's CPU, of one crowd in a table of its own size and spread over a large table, so the
/// two figures differ by the pump's walk over every slot, too little to keep a list of the live from one pump to the
/// next for, as the client sizes its table to its crowd. A local figure, judged nowhere:
/// `cargo test --release -p mork-core --test actor_table -- --ignored --exact pump_cost`.
#[test]
#[ignore = "a measurement, run by name"]
fn pump_cost() {
    const CROWD: u32 = 32;
    const LARGE: u32 = 1024;
    const PUMPS: usize = 2000;
    for capacity in [CROWD, LARGE] {
        let mut loaded = Loaded::new(capacity);
        let (rigs, mut table) = loaded.open(capacity);
        spread_crowd(&mut table, &rigs, CROWD, capacity);
        let mut each: Vec<_> = (0..PUMPS)
            .map(|_| {
                let started = thread_cpu::used();
                table.pump(&rigs, 1.0 / 60.0, FAR, None).expect("pumped");
                thread_cpu::since(started).expect("the system tells the thread's CPU")
            })
            .collect();
        each.sort_unstable();
        println!(
            "pump cost [{}]: {CROWD} actors in a table of {capacity}, {PUMPS} pumps; a pump p50 {} p99 {} ns",
            thread_cpu::CLOCK,
            percentile(&each, 0.5).as_nanos(),
            percentile(&each, 0.99).as_nanos()
        );
    }
}

#[test]
fn a_mob_of_more_bones_than_a_pose_holds_is_refused() {
    let manifest = fixtures::read("manifest.json");
    let name = manifest["mobs"][0].as_str().expect("a fixture mob");
    let scratch = mork_test_support::Scratch::new("mob-bones");
    let (from, files) = (MobFiles::flat(&fixtures::mobs(), name), MobFiles::flat(scratch.path(), name));
    for (from, to) in [(&from.clips, &files.clips), (&from.mesh, &files.mesh)] {
        std::fs::copy(from, to).expect("the fixture's copy");
    }
    let mut body: serde_json::Value = serde_json::from_str(&fixtures::mob_text(name, "body")).expect("JSON");
    let bones = body["bones"].as_array_mut().expect("bones");
    let leaf = bones.last().expect("a bone").clone();
    for extra in bones.len()..=MAX_BONES {
        let mut bone = leaf.clone();
        bone["id"] = serde_json::json!(format!("extra{extra}"));
        bones.push(bone);
    }
    std::fs::write(&files.body, body.to_string()).expect("the body's copy");
    let refused = Rigs::footprint(&[KindFiles::Mob(files)], &[]).expect_err("the mob is refused").to_string();
    assert_eq!(refused, format!("{name}: bones {} is outside 1..={MAX_BONES}", MAX_BONES + 1));
}

/// Far actors past 35 m posed once in three pumps, which the stagger's tests run on.
const FAR_POSES: ActorPoseRate = ActorPoseRate { far_from_m: 35, every: 3 };

/// A camera that every actor of `crowd` stands past `FAR_POSES`' distance from.
fn camera_far_from_the_crowd() -> MorkPosition {
    FAR.moved([-300.0, 0.0, 0.0]).expect("a short move")
}

/// The palette row of the actor `handle` in the last pump.
fn pose_of(table: &Table<'_>, handle: MorkActorHandle) -> Vec<f32> {
    let row = table.row_handles().iter().position(|&drawn| drawn == handle).expect("the actor is drawn");
    table.palette_row(row).to_vec()
}

fn pump(table: &mut Table<'_>, rigs: &Rigs<'_>, camera: MorkPosition, seen: Option<FirstPerson>) {
    table.pump(rigs, 1.0 / 60.0, camera, seen).expect("pumped");
}

/// What a handle is keyed by in a map: its slot and generation.
type Key = (u32, u32);

fn key(handle: MorkActorHandle) -> Key {
    (handle.slot, handle.generation)
}

/// The palette each drawn actor is drawn by in the last pump.
fn drawn(table: &Table<'_>) -> HashMap<Key, Vec<f32>> {
    (0..table.rows()).map(|row| (key(table.row_handles()[row]), table.palette_row(row).to_vec())).collect()
}

/// How many far actors hold each of the `every` phases, among `handles`.
fn phase_counts(table: &Table<'_>, handles: &[MorkActorHandle], every: usize) -> Vec<usize> {
    let mut counts = vec![0; every];
    for &handle in handles {
        if let Some(phase) = table.pose_phase(handle).expect("a live actor") {
            counts[phase] += 1;
        }
    }
    counts
}

/// What the far poses owe, held against a table that poses every actor every pump, the same actors moved the same
/// ways. At each pump, an actor that is near the camera or has no pose held from a pump it was far in is drawn as that
/// table draws it; one that is far with a held pose is drawn as it was last posed, unless its phase is the pump's,
/// and no pose is held for `every` pumps or more. Compared by handle, so that a move between levels, which moves
/// rows, shows nothing.
struct Stagger {
    every: usize,
    /// Each pump's palettes of the table that poses every actor every pump.
    fresh: Vec<HashMap<Key, Vec<f32>>>,
    /// The pump each far actor with a held pose last posed it at.
    held_at: HashMap<Key, usize>,
    /// The held draws that are not what the pump's own pose would be: the stagger is seen.
    stale: usize,
}

impl Stagger {
    fn new(every: usize) -> Self {
        Self { every, fresh: Vec::new(), held_at: HashMap::new(), stale: 0 }
    }

    /// Checks the pump both tables just made, for the actors of `live`, and returns how many were posed afresh.
    fn check(&mut self, table: &Table<'_>, reference: &Table<'_>, live: &[MorkActorHandle]) -> usize {
        let pump = self.fresh.len();
        self.fresh.push(drawn(reference));
        let shown = drawn(table);
        let mut posed = 0;
        for &handle in live {
            let at = key(handle);
            let phase = table.pose_phase(handle).expect("a live actor");
            let Some(pose) = shown.get(&at) else {
                assert_eq!(phase, None, "{at:?}: an actor seen from its own eyes is not far");
                self.held_at.remove(&at);
                continue;
            };
            match (phase, self.held_at.get(&at).copied()) {
                (Some(phase), Some(since)) if phase != pump % self.every => {
                    assert!(pump - since < self.every, "{at:?}: pump {pump}: a pose held since pump {since}");
                    assert_eq!(pose, &self.fresh[since][&at], "{at:?}: pump {pump}: drawn as posed at pump {since}");
                    self.stale += usize::from(pose != &self.fresh[pump][&at]);
                }
                (phase, _) => {
                    assert_eq!(pose, &self.fresh[pump][&at], "{at:?}: pump {pump}: posed in this pump");
                    posed += 1;
                    if phase.is_some() {
                        self.held_at.insert(at, pump);
                    } else {
                        self.held_at.remove(&at);
                    }
                }
            }
        }
        assert_eq!(table.posed(), posed, "pump {pump}: the table's count of the poses it made");
        posed
    }
}

/// Far actors of every kind are posed once in `every` pumps, each in the pump of its phase, the far population shared
/// evenly among the phases whichever slots it stands in; the pumps between draw it as last posed; and every pose made
/// is the one posed every pump makes at that pump, the fixtures' within the f32 palette. The same crowd pumped twice
/// has the same schedule, and a pump allocates nothing.
#[test]
fn far_actors_of_every_kind_are_posed_once_in_k_pumps_an_even_share_a_pump_and_on_the_same_schedule_each_run() {
    const COUNT: u32 = 48;
    const PUMPS: usize = 12;
    let (count, every) = (COUNT as usize, FAR_POSES.every as usize);
    let camera = camera_far_from_the_crowd();
    let (mut loaded, mut every_pump, mut twice) = (Loaded::new(64), Loaded::new(64), Loaded::new(64));
    let (rigs, mut table) = loaded.open_posing(64, FAR_POSES);
    let (every_rigs, mut reference) = every_pump.open(64);
    let (twice_rigs, mut again) = twice.open_posing(64, FAR_POSES);
    let handles = crowd_of_every_kind(&mut table, &rigs, COUNT);
    crowd_of_every_kind(&mut reference, &every_rigs, COUNT);
    crowd_of_every_kind(&mut again, &twice_rigs, COUNT);
    let (mut stagger, mut shares) = (Stagger::new(every), Vec::new());
    for _ in 0..PUMPS {
        pump(&mut reference, &every_rigs, camera, None);
        pump(&mut again, &twice_rigs, camera, None);
        pump(&mut table, &rigs, camera, None);
        shares.push(stagger.check(&table, &reference, &handles));
        assert_eq!(table.rows(), count, "every actor is drawn, held or posed");
        assert_eq!(drawn(&table), drawn(&again), "the same crowd, the same poses");
        assert_eq!(table.posed(), again.posed(), "the same schedule");
    }
    let kinds = rigs.kinds.len();
    // `crowd_of_every_kind` stands the n-th actor as kind n % kinds.
    let mut pairs = vec![vec![0; every]; kinds];
    for (n, &handle) in handles.iter().enumerate() {
        let phase = table.pose_phase(handle).expect("live").expect("far");
        pairs[n % kinds][phase] += 1;
    }
    assert!(pairs.iter().flatten().all(|&actors| actors > 0), "every kind in every phase: {pairs:?}");
    assert!(stagger.stale > 0, "the held poses are not the poses of the pumps they are drawn in: the crowd moves");
    assert_eq!(phase_counts(&table, &handles, every), vec![count / every; every], "an even share of the phases");
    assert_eq!(shares[0], count, "no pose is held before one is made");
    assert!(shares[1..].iter().all(|&share| share == count / every), "an even share a pump: {shares:?}");
    let allocations = allocations_in(|| pump(&mut table, &rigs, camera, None));
    assert_eq!(allocations, 0, "a pump that holds poses");
}

/// The far actors of a table that has holes in it are shared as evenly as those of a full one, and when some leave
/// the rest keep their pumps, the phases they held being the least held for those that come next.
#[test]
fn far_actors_in_every_other_slot_are_shared_evenly_and_the_phases_of_those_that_leave_go_to_those_that_come() {
    let camera = camera_far_from_the_crowd();
    let every = 2;
    let mut loaded = Loaded::new(32);
    let (rigs, mut table) = loaded.open_posing(32, ActorPoseRate { every: 2, ..FAR_POSES });
    spread_crowd(&mut table, &rigs, 16, 32);
    pump(&mut table, &rigs, camera, None);
    let mut handles: Vec<_> = table.row_handles().to_vec();
    assert_eq!(handles.len(), 16);
    assert!(handles.iter().all(|handle| handle.slot % 2 == 0), "a crowd in every other slot");
    assert_eq!(phase_counts(&table, &handles, every), [8, 8], "slots 0, 2, 4 and so on are not all one phase");
    let mut shares = vec![table.posed()];
    for _ in 0..5 {
        pump(&mut table, &rigs, camera, None);
        shares.push(table.posed());
    }
    assert_eq!(shares, [16, 8, 8, 8, 8, 8], "half of them a pump");
    // The actors of the phase the next pump poses leave, and eight others come: each of them takes the phase that
    // is now held by none, the actors that stay keeping theirs, so the next pumps still pose half a pump.
    let leaving: Vec<_> =
        handles.iter().copied().filter(|&handle| table.pose_phase(handle).expect("live") == Some(0)).collect();
    assert_eq!(leaving.len(), 8);
    for &handle in &leaving {
        table.despawn(handle).expect("a live actor");
    }
    handles.retain(|handle| !leaving.contains(handle));
    assert_eq!(phase_counts(&table, &handles, every), [0, 8], "those that stay keep their phases");
    for n in 0..8 {
        handles.push(crowd_member(&mut table, &rigs, 100 + n));
    }
    pump(&mut table, &rigs, camera, None);
    assert_eq!(phase_counts(&table, &handles, every), [8, 8], "the phase that went empty is filled first");
    let mut after = vec![table.posed()];
    for _ in 0..4 {
        pump(&mut table, &rigs, camera, None);
        after.push(table.posed());
    }
    assert_eq!(&after[1..], [8, 8, 8, 8], "none of the 16 skipped or posed twice in a run of two pumps");
}

/// The cadence of any rate holds for as many pumps as run: the schedule is a phase kept modulo the rate, and no
/// function of the count of pumps, whose wrap past 2^64 could break a rate that does not divide it. The count itself
/// wraps in `Table::pump`, but crossing it is out of reach of a test.
#[test]
fn the_cadence_of_any_rate_holds_over_many_pumps() {
    let camera = camera_far_from_the_crowd();
    for every in [2, 3, 5, 7, 16] {
        let mut loaded = Loaded::new(32);
        let (rigs, mut table) = loaded.open_posing(32, ActorPoseRate { every, ..FAR_POSES });
        let handles = crowd(&mut table, &rigs, 32);
        let mut shares = Vec::new();
        for _ in 0..(10 * every + 3) {
            pump(&mut table, &rigs, camera, None);
            shares.push(table.posed());
        }
        let counts = phase_counts(&table, &handles, every as usize);
        let every = every as usize;
        assert_eq!(shares[0], 32);
        assert!(
            shares[1..].windows(every).all(|run| run.iter().sum::<usize>() == 32),
            "every rate {every}: each far actor once in any {every} pumps: {shares:?} over {counts:?}"
        );
        let (most, least) = (counts.iter().max().expect("phases"), counts.iter().min().expect("phases"));
        assert!(most - least <= 1, "{counts:?}");
    }
}

/// An actor near the camera is posed every pump; one that comes near is posed at once, held pose or no, and so is one
/// that goes far again or is new to the table, none waiting for its turn.
#[test]
fn an_actor_that_is_near_or_comes_near_or_is_new_is_posed_without_waiting_for_its_turn() {
    let pose = ActorPoseRate { every: 4, ..FAR_POSES };
    let camera = camera_far_from_the_crowd();
    let by_the_camera = camera.moved([5.0, 0.0, 0.0]).expect("a short move");
    let (mut loaded, mut every_pump) = (Loaded::new(16), Loaded::new(16));
    let (rigs, mut table) = loaded.open_posing(16, pose);
    let (every_rigs, mut reference) = every_pump.open(16);
    // The same actors in both, so the same handles.
    let mut handles = crowd_of_every_kind(&mut table, &rigs, 6);
    crowd_of_every_kind(&mut reference, &every_rigs, 6);
    let (wanderer, mut stagger) = (handles[0], Stagger::new(4));
    let mut pump_both = |table: &mut Table<'_>, reference: &mut Table<'_>, handles: &[MorkActorHandle]| {
        pump(reference, &every_rigs, camera, None);
        pump(table, &rigs, camera, None);
        stagger.check(table, reference, handles)
    };
    assert_eq!(pump_both(&mut table, &mut reference, &handles), 6, "nothing is held before the first pump");

    // A new actor and the wanderer, come near, are posed whatever their turns.
    let new = table.spawn(&rigs, 1, 77, FAR, 0.3).expect("room");
    assert_eq!(new, reference.spawn(&every_rigs, 1, 77, FAR, 0.3).expect("room"));
    handles.push(new);
    for table in [&mut table, &mut reference] {
        table.place_at_once(wanderer, by_the_camera).expect("a live actor");
    }
    let posed = pump_both(&mut table, &mut reference, &handles);
    assert!(posed >= 2 && posed < handles.len(), "the new actor, the one near and those whose turn it is: {posed}");
    assert_eq!(table.pose_phase(wanderer), Ok(None), "near the camera");
    // It stays near, posed each pump, and the far ones keep to their turns.
    assert!(pump_both(&mut table, &mut reference, &handles) >= 1);

    // Back far, in a pump that is not its phase's: its held pose was cleared by the pumps it was near in, so it is
    // posed at once and not drawn as it stood before it came near.
    for table in [&mut table, &mut reference] {
        table.place_at_once(wanderer, FAR).expect("a live actor");
    }
    let posed = pump_both(&mut table, &mut reference, &handles);
    let phase = table.pose_phase(wanderer).expect("live").expect("far again");
    assert_ne!(phase, 3, "not its phase's turn: pump 3");
    assert!(posed >= 1);
    assert_eq!(pose_of(&table, wanderer), pose_of(&reference, wanderer), "posed at once");
    // And holds that pose until its turn.
    let held = pose_of(&table, wanderer);
    pump_both(&mut table, &mut reference, &handles);
    assert_ne!(phase, 0, "not its phase's turn: pump 4");
    assert_eq!(pose_of(&table, wanderer), held);
    assert_ne!(pose_of(&table, wanderer), pose_of(&reference, wanderer), "which is no longer the pump's own pose");
    assert!(stagger.stale > 0);
}

/// An actor that goes far in the pump another goes near in, in a slot before it, takes the phase that one leaves, not
/// the phase the crowd already holds twice: the phases of those that leave are free before any is given.
#[test]
fn an_actor_that_goes_far_as_another_goes_near_takes_the_phase_it_leaves() {
    let camera = camera_far_from_the_crowd();
    let by_the_camera = camera.moved([5.0, 0.0, 0.0]).expect("a short move");
    let mut loaded = Loaded::new(16);
    let (rigs, mut table) = loaded.open_posing(16, ActorPoseRate { every: 2, ..FAR_POSES });
    let handles = crowd(&mut table, &rigs, 3);
    let [coming, staying, leaving] = [handles[0], handles[1], handles[2]];
    table.place_at_once(coming, by_the_camera).expect("a live actor");
    pump(&mut table, &rigs, camera, None);
    assert_eq!(table.pose_phase(coming), Ok(None));
    let kept = table.pose_phase(staying).expect("live");
    assert_eq!(kept, Some(0));
    assert_eq!(table.pose_phase(leaving).expect("live"), Some(1));
    // Slot 0 goes far and slot 2 near in one pump: slot 0 takes the phase slot 2 left.
    table.place_at_once(coming, FAR).expect("a live actor");
    table.place_at_once(leaving, by_the_camera).expect("a live actor");
    pump(&mut table, &rigs, camera, None);
    assert_eq!(table.pose_phase(staying).expect("live"), kept, "the one that stays far keeps its phase");
    assert_eq!(table.pose_phase(coming).expect("live"), Some(1), "the phase the one gone near left");
    assert_eq!(table.pose_phase(leaving), Ok(None));
    assert_eq!(phase_counts(&table, &handles, 2), [1, 1]);
    // Then one far actor a pump, and the one near every pump.
    for _ in 0..4 {
        pump(&mut table, &rigs, camera, None);
        assert_eq!(table.posed(), 2, "the near actor and one of the two far");
    }
}

/// A far mob seen from its own eyes has no row, and no pose held: seen again from outside in a pump that is not its
/// phase's, it is posed at once, not drawn as it was posed before it was seen from, many pumps ago.
#[test]
fn a_far_mob_seen_from_its_own_eyes_and_back_is_posed_at_once_not_drawn_as_it_was_before() {
    let every = FAR_POSES.every as usize;
    let camera = camera_far_from_the_crowd();
    let (mut loaded, mut every_pump) = (Loaded::new(16), Loaded::new(16));
    let (rigs, mut table) = loaded.open_posing(16, FAR_POSES);
    let (every_rigs, mut reference) = every_pump.open(16);
    let handles = crowd_of_every_kind(&mut table, &rigs, 12);
    crowd_of_every_kind(&mut reference, &every_rigs, 12);
    let (mob_kind, _) = first_mob(&rigs);
    let mob = handles[mob_kind as usize];
    let seen = Some(FirstPerson { actor: mob, eye: MorkFirstPersonEye { position: camera, yaw: 0.0, pitch: 0.0 } });
    let mut stagger = Stagger::new(every);
    for _ in 0..2 {
        pump(&mut reference, &every_rigs, camera, None);
        pump(&mut table, &rigs, camera, None);
        stagger.check(&table, &reference, &handles);
    }
    let phase = table.pose_phase(mob).expect("live").expect("a far mob");
    let held = pose_of(&table, mob);
    // Seen for several turns of its phase, and let go in a pump that is none of them.
    let back = (6..6 + every).find(|pump| pump % every != phase).expect("a pump");
    for _ in 2..back {
        pump(&mut reference, &every_rigs, camera, seen);
        pump(&mut table, &rigs, camera, seen);
        stagger.check(&table, &reference, &handles);
        assert!(table.row_handles().iter().all(|&drawn| drawn != mob), "no row of its own");
    }
    pump(&mut reference, &every_rigs, camera, None);
    pump(&mut table, &rigs, camera, None);
    stagger.check(&table, &reference, &handles);
    assert_ne!(table.pose_phase(mob).expect("live"), None);
    assert_eq!(
        pose_of(&table, mob),
        pose_of(&reference, mob),
        "posed at once, in a pump {back} that is not its phase's"
    );
    assert_ne!(pose_of(&table, mob), held, "and not the pose it was drawn as before it was seen from");
}

/// A held pose belongs to its actor, not to its row or its slot's last tenant: it is the same drawn at another level
/// of its mesh, and a slot stood again as another kind is posed at once as that kind.
#[test]
fn a_held_actor_that_changes_level_and_a_slot_stood_again_as_another_kind_are_drawn_by_their_own_poses() {
    let levels = [ActorLodLevel { from_m: 20, keeps: 0.5 }, ActorLodLevel { from_m: 35, keeps: 0.25 }];
    let pose = ActorPoseRate { far_from_m: 10, every: 3 };
    let files = files();
    let (mut rigs_block, mut every_block) = (
        OwnedBlock::new(Rigs::footprint(&files, &levels).expect("the kinds load")),
        OwnedBlock::new(Rigs::footprint(&files, &levels).expect("the kinds load")),
    );
    let rigs = Rigs::load(&rigs_block.arena(), &files, &levels).expect("the kinds fit").with_far_pose(pose);
    let every_rigs = Rigs::load(&every_block.arena(), &files, &levels).expect("the kinds fit");
    let (mut table_block, mut reference_block) = (
        OwnedBlock::new(Table::footprint(16, &rigs).expect("measured")),
        OwnedBlock::new(Table::footprint(16, &every_rigs).expect("measured")),
    );
    let mut table = Table::new(&table_block.arena(), 16, &rigs, 1).expect("the table fits");
    let mut reference = Table::new(&reference_block.arena(), 16, &every_rigs, 1).expect("the table fits");
    let (kinds, level_count) = (rigs.kinds.len(), rigs.levels());
    let stand = |table: &mut Table<'_>, rigs: &Rigs<'_>, kind: usize, at: [f32; 3]| {
        let at = FAR.moved(at).expect("a short move");
        let handle = table.spawn(rigs, u32::try_from(kind).expect("a kind"), 9, at, 0.5).expect("room");
        table.set_motion(handle, Motion::walking(1.2, 0.5, false).expect("valid")).expect("live");
        handle
    };
    // One of each kind 25 m from the camera, which is level 1 of the mesh, and farther than the pose's 10 m.
    let mut handles = Vec::new();
    for kind in 0..kinds {
        let at = [25.0, 0.0, 2.0 * f32::from(u8::try_from(kind).expect("a few kinds"))];
        handles.push(stand(&mut table, &rigs, kind, at));
        assert_eq!(stand(&mut reference, &every_rigs, kind, at), handles[kind]);
    }
    let mut stagger = Stagger::new(3);
    for _ in 0..2 {
        pump(&mut reference, &every_rigs, FAR, None);
        pump(&mut table, &rigs, FAR, None);
        stagger.check(&table, &reference, &handles);
    }
    // Pump 2: a held actor that is not in its turn moves out to 40 m, level 2, and its pose is the one it held.
    let mover =
        *handles.iter().find(|&&handle| table.pose_phase(handle).expect("live") != Some(2)).expect("one off its turn");
    let mover_kind = handles.iter().position(|&handle| handle == mover).expect("a kind");
    assert_eq!(table.ranges()[mover_kind * level_count + 2].rows, 0);
    for table in [&mut table, &mut reference] {
        table.place(mover, FAR.moved([40.0, 0.0, 0.0]).expect("a short move")).expect("live");
    }
    pump(&mut reference, &every_rigs, FAR, None);
    pump(&mut table, &rigs, FAR, None);
    stagger.check(&table, &reference, &handles);
    assert_eq!(table.ranges()[mover_kind * level_count + 2].rows, 1, "it is drawn at the farther level");
    // Pump 3: the slot of another actor is stood again as the next kind, which is posed at once.
    let leaver = handles[(mover_kind + 1) % kinds];
    let restood = (mover_kind + 2) % kinds;
    let mut stood_again = Vec::new();
    for (table, rigs) in [(&mut table, &rigs), (&mut reference, &every_rigs)] {
        table.despawn(leaver).expect("live");
        stood_again.push(stand(table, rigs, restood, [25.0, 0.0, 9.0]));
    }
    assert_eq!(stood_again[0], stood_again[1]);
    assert_eq!(stood_again[0].slot, leaver.slot, "the freed slot is the next one's");
    handles.retain(|&other| other != leaver);
    handles.push(stood_again[0]);
    for _ in 0..4 {
        pump(&mut reference, &every_rigs, FAR, None);
        pump(&mut table, &rigs, FAR, None);
        stagger.check(&table, &reference, &handles);
    }
    assert!(stagger.stale > 0);

    // `place_at_once` clears a far-held pose for mobs only: a far held doll keeps its held pose off its turn.
    let doll_kind =
        rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("content has a doll");
    let doll = stand(&mut table, &rigs, doll_kind, [25.0, 0.0, 15.0]);
    assert_eq!(stand(&mut reference, &every_rigs, doll_kind, [25.0, 0.0, 15.0]), doll);
    pump(&mut reference, &every_rigs, FAR, None);
    pump(&mut table, &rigs, FAR, None);
    let mut held_doll_pose = pose_of(&table, doll);
    let next_schedule = usize::try_from(table.pumps() % u64::from(pose.every)).expect("small phase");
    if table.pose_phase(doll).expect("live") == Some(next_schedule) {
        pump(&mut reference, &every_rigs, FAR, None);
        pump(&mut table, &rigs, FAR, None);
        held_doll_pose = pose_of(&table, doll);
    }
    let moved_doll = FAR.moved([28.0, 0.0, 15.0]).expect("a short move");
    for table in [&mut table, &mut reference] {
        table.place_at_once(doll, moved_doll).expect("live");
    }
    pump(&mut reference, &every_rigs, FAR, None);
    pump(&mut table, &rigs, FAR, None);
    assert_eq!(pose_of(&table, doll), held_doll_pose, "place_at_once must leave a far held doll's pose intact");
    assert_ne!(pose_of(&table, doll), pose_of(&reference, doll), "doll stayed held off its turn");
}

#[test]
fn shade_poses_use_drawn_transform_including_first_person_doll_and_omit_first_person_mob() {
    use mork_core::actors::rigs::Figure;
    use mork_core::actors::table::{FirstPerson, MorkFirstPersonEye};
    use mork_core::world::cone::ShadeActorPose;

    let files = files();
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("measured"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("the kinds fit");
    let doll_kind = rigs.kinds.iter().position(|k| matches!(k.figure, Figure::Doll(_))).expect("content has a doll");
    let mob_kind = rigs.kinds.iter().position(|k| matches!(k.figure, Figure::Mob { .. })).expect("content has a mob");
    let mut table_block = OwnedBlock::new(Table::footprint(4, &rigs).expect("measured"));
    let mut table = Table::new(&table_block.arena(), 4, &rigs, 1).expect("table fits");
    let doll = table.spawn(&rigs, u32::try_from(doll_kind).expect("kind"), 1, FAR, 0.3).expect("room");
    let mob = table.spawn(&rigs, u32::try_from(mob_kind).expect("kind"), 2, FAR, 0.0).expect("room");
    let eye_pos = FAR.moved([0.2, 1.6, 0.3]).expect("short");
    let fp = |actor| Some(FirstPerson { actor, eye: MorkFirstPersonEye { position: eye_pos, yaw: 0.7, pitch: -0.2 } });

    // First-person mob is omitted from drawn rows and therefore from shade poses.
    pump(&mut table, &rigs, FAR, fp(mob));
    let mut actors = vec![ShadeActorPose::default(); 4];
    let mut middles = vec![[0.0f32; 3]; 4 * rigs.max_bones];
    let count = table.write_shade_poses(&rigs, &mut actors, &mut middles);
    assert_eq!(count, 1);
    assert_eq!(actors[0].handle, doll);
    assert!(table.shade_poses_match(&rigs, &actors[..count], &middles));

    // First-person doll uses its shifted placement and collapsed hidden bones (distinct from third-person).
    pump(&mut table, &rigs, FAR, None);
    let third_count = table.write_shade_poses(&rigs, &mut actors, &mut middles);
    assert_eq!(third_count, 2);
    let doll_third_row = (0..third_count).find(|&r| actors[r].handle == doll).expect("doll row");
    let doll_third_bounds = actors[doll_third_row].bounds;
    let doll_third_middles =
        middles[doll_third_row * rigs.max_bones..][..actors[doll_third_row].bones as usize].to_vec();

    pump(&mut table, &rigs, FAR, fp(doll));
    let fp_count = table.write_shade_poses(&rigs, &mut actors, &mut middles);
    assert_eq!(fp_count, 2);
    assert!(table.shade_poses_match(&rigs, &actors[..fp_count], &middles));
    let doll_fp_row = (0..fp_count).find(|&r| actors[r].handle == doll).expect("doll row");
    assert_ne!(actors[doll_fp_row].bounds, doll_third_bounds, "first-person shift changes bounds");
    let doll_fp_middles = &middles[doll_fp_row * rigs.max_bones..][..actors[doll_fp_row].bones as usize];
    assert!(
        doll_fp_middles.iter().zip(&doll_third_middles).any(|(&a, &b)| !mork_core::world::cone::middle_same(a, b)),
        "first-person draw transform moves bone middles"
    );
    // Feet stay at placement.offset[1].
    assert_eq!(actors[doll_fp_row].bounds.low[1].to_bits(), table.placements()[doll_fp_row].offset[1].to_bits());

    // Any bone without vertices carries NaN, and shade_poses_match treats it as unchanged.
    assert!(
        rigs.kinds[doll_kind]
            .bone_spheres
            .iter()
            .enumerate()
            .all(|(b, s)| (s.radius < 0.0) != doll_fp_middles[b][1].is_finite()),
        "vertexless bones have non-finite middles and vertex-bearing bones have finite ones"
    );
    // Changing one finite middle breaks shade_poses_match (no threshold).
    let finite_bone = doll_fp_middles.iter().position(|m| m[1].is_finite()).expect("at least one vertex-bearing bone");
    middles[doll_fp_row * rigs.max_bones + finite_bone][0] += 1e-5;
    assert!(!table.shade_poses_match(&rigs, &actors[..fp_count], &middles));
}

#[test]
fn shade_poses_follow_render_y_offset() {
    use mork_core::world::cone::ShadeActorPose;

    let files = files();
    let mut rigs_block = OwnedBlock::new(Rigs::footprint(&files, &[]).expect("measured"));
    let rigs = Rigs::load(&rigs_block.arena(), &files, &[]).expect("the kinds fit");
    let doll_kind = rigs.kinds.iter().position(|k| matches!(k.figure, Figure::Doll(_))).expect("doll");
    let mob_kind = rigs.kinds.iter().position(|k| matches!(k.figure, Figure::Mob { .. })).expect("mob");
    let mut table_block = OwnedBlock::new(Table::footprint(4, &rigs).expect("measured"));
    let mut table = Table::new(&table_block.arena(), 4, &rigs, 1).expect("table fits");
    let doll = table.spawn(&rigs, u32::try_from(doll_kind).expect("kind"), 1, FAR, 0.0).expect("room");
    let mob = table.spawn(&rigs, u32::try_from(mob_kind).expect("kind"), 2, FAR, 0.0).expect("room");

    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    let mut base_actors = vec![ShadeActorPose::default(); 4];
    let mut base_middles = vec![[f32::NAN; 3]; 4 * rigs.max_bones];
    let base_count = table.write_shade_poses(&rigs, &mut base_actors, &mut base_middles);
    assert_eq!(base_count, 2);

    let (mob_shift, doll_shift) = (-0.35_f32, 0.25_f32);
    table.set_render_y_offset(mob, mob_shift).expect("live");
    table.set_render_y_offset(doll, doll_shift).expect("live");
    table.pump(&rigs, 0.0, FAR, None).expect("pumped");
    let mut actors = vec![ShadeActorPose::default(); 4];
    let mut middles = vec![[f32::NAN; 3]; 4 * rigs.max_bones];
    let count = table.write_shade_poses(&rigs, &mut actors, &mut middles);
    assert_eq!(count, 2);
    assert!(table.shade_poses_match(&rigs, &actors[..count], &middles));
    assert!(!table.shade_poses_match(&rigs, &base_actors[..base_count], &base_middles));

    for (handle, shift) in [(mob, mob_shift), (doll, doll_shift)] {
        let base_row = (0..base_count).find(|&r| base_actors[r].handle == handle).expect("base row");
        let row = (0..count).find(|&r| actors[r].handle == handle).expect("row");
        assert_eq!(actors[row].bounds.low[1].to_bits(), table.placements()[row].offset[1].to_bits());
        assert!((actors[row].bounds.low[1] - (base_actors[base_row].bounds.low[1] + shift)).abs() < 1e-5);
        assert!((actors[row].bounds.high[1] - (base_actors[base_row].bounds.high[1] + shift)).abs() < 1e-5);
        for b in 0..actors[row].bones as usize {
            let before = base_middles[base_row * rigs.max_bones + b];
            let after = middles[row * rigs.max_bones + b];
            if before[1].is_finite() {
                assert!((after[0] - before[0]).abs() < 1e-5);
                assert!((after[1] - (before[1] + shift)).abs() < 1e-5);
                assert!((after[2] - before[2]).abs() < 1e-5);
            } else {
                assert!(!after[1].is_finite());
            }
        }
    }

    // First-person doll ignores render_y_offset, and its shade pose follows its drawn placement.
    let eye = MorkFirstPersonEye { position: FAR.moved([0.0, 1.6, 0.0]).expect("short"), yaw: 0.0, pitch: 0.0 };
    table.pump(&rigs, 0.0, FAR, Some(FirstPerson { actor: doll, eye })).expect("pumped");
    let fp_count = table.write_shade_poses(&rigs, &mut actors, &mut middles);
    let doll_row = (0..fp_count).find(|&r| actors[r].handle == doll).expect("doll row");
    assert_eq!(actors[doll_row].bounds.low[1].to_bits(), table.placements()[doll_row].offset[1].to_bits());
    assert_eq!(actors[doll_row].bounds.low[1].to_bits(), 0.0_f32.to_bits());
}
