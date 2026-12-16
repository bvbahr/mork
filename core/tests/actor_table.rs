//! The actor table with the base kinds, the real mobs and the player doll: its blocks hold exactly what was
//! measured, its f32 palette is the f64 composer's, its placements follow the chunk arithmetic, and a pump allocates
//! nothing.

mod fixtures;

use mork_core::actors::arena::OwnedBlock;
use std::f64::consts::{FRAC_PI_2, TAU};

use mork_core::actors::compose::{Action, CommonInput, DollInput, FigureInput, MobInput, Scratch};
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
use mork_core::actors::table::{ActorError, FirstPerson, MorkActorHandle, MorkActorLight, MorkFirstPersonEye, Table};
use mork_core::build::BuildKind;
use mork_core::content::{ActorLodLevel, SharedContent};
use mork_core::thread_cpu;
use mork_test_support::wall::percentile;
use mork_test_support::{CountingAllocator, thread_allocations, thread_live_bytes};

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
            doll @ KindFiles::Doll { .. } => doll,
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
}

/// A crowd in every state the table drives: standing, walking, chasing, attacking, flinching, looking.
fn crowd(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32) -> Vec<MorkActorHandle> {
    (0..count).map(|n| crowd_member(table, rigs, n)).collect()
}

/// The crowd's `n`th actor, of the kind `n % 3`, in the state the crowd gives its `n`th.
#[allow(clippy::cast_precision_loss)] // small counts
fn crowd_member(table: &mut Table<'_>, rigs: &Rigs<'_>, n: u32) -> MorkActorHandle {
    let at = FAR.moved([n as f32 * 1.5, 0.0, -(n as f32)]).expect("a short move");
    let handle = table.spawn(rigs, n % 3, 1000 + n, at, n as f32 * 0.4).expect("room");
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

/// A pump's rows are those of a walk over every slot, kind by kind: on a full table, a sparse one, one whose gaps were
/// spawned into again, and a full one again.
#[test]
fn a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table() {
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
/// the rows against a walk over every slot, kind by kind: each live actor of the kind in slot order, posed exactly as
/// the composer poses its input, placed from the camera, wielding and lit as it was told.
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
    let mut walked = live.to_vec();
    walked.sort_by_key(|&(handle, kind)| (kind, handle.slot));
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
                Motion { velocity: [2.0, 0.0, 0.0], heading: 0.0, pitch: 0.0, grounded: true, chasing: false },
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
                Motion { velocity: [-1.0, 0.0, 2.0], heading: 0.0, pitch: 0.0, grounded: true, chasing: false },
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

#[test]
#[allow(clippy::cast_possible_truncation)] // authored test speed crosses the f32 movement boundary
fn a_doll_backing_away_plays_its_gait_backwards_with_its_legs_under_the_facing() {
    with_one_doll(|rigs, table, handle, doll| {
        let speed = doll.clips.gaits[0].speed_metres_per_second as f32;
        let dt = 0.125f32;
        // Facing +z, backing toward -z, a little to the right: the legs turn that little the other way.
        let back =
            Motion { velocity: [0.2 * speed, 0.0, -speed], heading: 0.0, pitch: 0.0, grounded: true, chasing: false };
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
    for kind in rigs.kinds {
        let triangles: Vec<_> =
            (0..level_count).map(|level| kind.mesh_view(level).expect("a level").index_count).collect();
        assert!(
            triangles.windows(2).all(|pair| pair[1] < pair[0]),
            "{}: each level is coarser: {triangles:?}",
            kind.name
        );
        assert!(kind.mesh_view(level_count).is_none(), "{}: no level past the last", kind.name);
    }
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

#[test]
fn a_pump_and_the_calls_between_pumps_allocate_nothing() {
    let mut loaded = Loaded::new(300);
    let (rigs, mut table) = loaded.open(300);
    let handles = crowd(&mut table, &rigs, 300);
    let allocations = allocations_in(|| {
        for frame in 0..60 {
            let handle = handles[frame % handles.len()];
            table.despawn(handle).expect("a live actor");
            let again = table.spawn(&rigs, 1, 7, FAR, 0.5).expect("room");
            table.start_attack(again, 0.2).expect("a live actor");
            table.start_flinch(again).expect("a live actor");
            table.pump(&rigs, 1.0 / 60.0, FAR, None).expect("pumped");
            std::hint::black_box(table.view());
        }
    });
    assert_eq!(allocations, 0, "the actor calls allocated");
}

/// What a pump costs the thread's CPU, of one crowd in a table of its own size and spread over a large table, so the
/// two figures differ by the pump's walk over every slot: about 2 us at 1024 slots on the build host, too little to
/// keep a list of the live for, as the client sizes its table to its crowd. A local figure, judged nowhere:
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
