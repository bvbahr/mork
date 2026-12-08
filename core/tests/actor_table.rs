//! The actor table with the shipped kinds, the real mobs and the player doll: its blocks hold exactly what was
//! measured, its f32 palette is the f64 composer's, its placements follow the chunk arithmetic, and a pump allocates
//! nothing.

mod fixtures;

use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::Scratch;
use mork_core::actors::manifest::{KindFiles, Manifest, MobFiles};
use mork_core::actors::motion::Motion;
use mork_core::actors::pose::BoneXform;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rig::Humanoid;
use mork_core::actors::rigs::{Figure, Rigs};
use mork_core::actors::table::{ActorError, MorkActorHandle, Table};
use mork_core::content::{ActorsContent, AssetsContent, Content, FiguresContent};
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

/// The shipped kinds: the mobs as the fixtures hold them, the composer's palette being checked against their
/// conformance, and the player doll from the release.
fn files() -> Vec<KindFiles> {
    let (assets, content) = (mork_test_support::assets::unpacked(), mork_test_support::content::compiled("base"));
    let actors = ActorsContent::load(&content).expect("the shipped actors content loads");
    let packs = AssetsContent::load(&content).expect("the shipped assets content loads");
    let manifest = Manifest::load(&assets).expect("the placed manifest loads");
    let figures = FiguresContent::load(&content).expect("shipped figures");
    let files = manifest.kind_files(&assets, &actors, &packs, &figures).expect("every shipped kind is in the release");
    files
        .into_iter()
        .map(|files| match files {
            KindFiles::Mob(mob) => KindFiles::Mob(MobFiles::flat(&fixtures::mobs(), &mob.name)),
            doll @ KindFiles::Doll { .. } => doll,
        })
        .collect()
}

/// The number of the shipped kind drawn as a doll.
fn doll_kind(rigs: &Rigs<'_>) -> u32 {
    let at = rigs.kinds.iter().position(|kind| matches!(kind.figure, Figure::Doll(_))).expect("the player doll");
    u32::try_from(at).expect("a kind number")
}

/// The first shipped kind drawn as a mob, and its humanoid.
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
        let rigs_bytes = Rigs::footprint(&files).expect("the kinds load");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let arena = rigs_block.arena();
        let rigs = Rigs::load(&arena, &files).expect("the kinds fit what was measured");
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
        let rigs = Rigs::load(&self.rigs_block.arena(), &files()).expect("the kinds load");
        let arena = self.table_block.arena();
        let table = Table::new(&arena, capacity, &rigs, first_generation).expect("the table fits what was measured");
        (rigs, table)
    }
}

/// A crowd in every state the table drives: standing, walking, chasing, attacking, flinching, looking.
#[allow(clippy::cast_precision_loss)] // small counts
fn crowd(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32) -> Vec<MorkActorHandle> {
    (0..count)
        .map(|n| {
            let at = FAR.moved([n as f32 * 1.5, 0.0, -(n as f32)]).expect("a short move");
            let handle = table.spawn(rigs, n % 3, 1000 + n, at, n as f32 * 0.4).expect("room");
            let speed = [0.0, 0.2, 1.1, 2.0][n as usize % 4];
            let motion = Motion::walking(speed, n as f32, n % 5 == 0).expect("valid crowd input");
            table.set_motion(handle, motion).expect("a live actor");
            if n % 3 == 0 {
                table.start_attack(handle, 0.4).expect("a live actor");
            }
            if n % 4 == 1 {
                table.start_flinch(handle).expect("a live actor");
            }
            table.set_head_yaw(handle, (n as f32 - 15.0) * 0.1).expect("a live actor");
            handle
        })
        .collect()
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
        table.pump(&rigs, 1.0 / 30.0, FAR).expect("pumped");
        for (kind, range) in table.kind_ranges().iter().enumerate() {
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

#[test]
#[allow(clippy::cast_precision_loss)] // small counts
fn rows_are_grouped_by_kind_and_placed_from_the_camera() {
    let mut loaded = Loaded::new(64);
    let (rigs, mut table) = loaded.open(64);
    let handles = crowd(&mut table, &rigs, 30);
    let camera = FAR.moved([-3.0, 1.7, -40.0]).expect("a short move");
    table.pump(&rigs, 0.0, camera).expect("pumped");
    assert_eq!(table.rows(), 30);
    assert_eq!(table.kind_ranges().iter().map(|r| r.rows).sum::<u32>(), 30);
    for (kind, range) in table.kind_ranges().iter().enumerate() {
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
    let invalid = Motion { velocity: [f32::NAN, 0.0, 0.0], ..motion };
    assert_eq!(table.set_motion(handle, invalid), Err(ActorError::BadArgument));
    assert_eq!(table.set_motion(MorkActorHandle::default(), motion), Err(ActorError::StaleHandle));
    table.pump(&rigs, 0.25, FAR).expect("pumped");
    assert_eq!(FAR.to(&table.position_of(handle).expect("live actor")), [0.5, 0.75, -1.0]);
    assert_eq!(table.placements()[0].yaw, 0.0);
}

#[test]
#[allow(clippy::cast_possible_truncation)] // authored test speed crosses the f32 movement boundary
fn a_dolls_gait_phase_follows_distance_and_stops_advancing_airborne() {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let kind = doll_kind(&rigs);
    let Figure::Doll(doll) = rigs.kinds[kind as usize].figure else { panic!("doll kind") };
    let speed = doll.clips.gaits.last().expect("gaits").speed_metres_per_second as f32;
    let stride = doll.clips.gait_blend(f64::from(speed)).stride_metres();
    let handle = table.spawn(&rigs, kind, 9, FAR, 0.0).expect("room");
    let motion = Motion::walking(speed, 0.0, false).expect("walking");
    table.set_motion(handle, motion).expect("live actor");
    let dt = 0.125;
    table.pump(&rigs, dt, FAR).expect("pumped");
    let phase = table.input_of(&rigs, handle).expect("input").gait_phase;
    let expected =
        (f64::from(speed) * f64::from(dt) / stride * std::f64::consts::TAU).rem_euclid(std::f64::consts::TAU);
    assert!((phase - expected).abs() < 1e-12);
    let held_palette = table.palette_row(0).to_vec();
    table.set_motion(handle, Motion { grounded: false, velocity: [0.0, 3.0, speed], ..motion }).expect("airborne");
    table.pump(&rigs, dt, FAR).expect("pumped");
    assert_eq!(table.input_of(&rigs, handle).expect("input").gait_phase, phase);
    assert_eq!(table.palette_row(0), held_palette, "airborne phase stays held before its blend layer exists");
    table.set_motion(handle, motion).expect("landed");
    table.pump(&rigs, dt, FAR).expect("pumped");
    let landed = (2.0 * phase).rem_euclid(std::f64::consts::TAU);
    assert!((table.input_of(&rigs, handle).expect("input").gait_phase - landed).abs() < 1e-12);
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
    table.pump(&rigs, 0.1, FAR).expect("pumped");
    let turned = table.input_of(&rigs, handle).expect("a live actor").head_yaw;
    assert!(look.yaw_limit > 0.5 && look.turn_rate > 1.0, "the body looks around: {look:?}");
    assert!((turned - look.turn_rate * f64::from(0.1f32)).abs() < 1e-9, "turns at the body's rate");
    for _ in 0..30 {
        table.pump(&rigs, 0.1, FAR).expect("pumped");
    }
    let held = table.input_of(&rigs, handle).expect("a live actor").head_yaw;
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
        table.pump(&rigs, 1.0 / 60.0, FAR).expect("pumped");
        if table.input_of(&rigs, handle).expect("a live actor").attack_cooldown.is_some() {
            attacking += 1;
        }
    }
    let attack = humanoid.attack;
    let hit_at = attack.hit_at.expect("an attack hits");
    // The clip starts at hit_at - windup and runs to its end.
    let expected = ((attack.duration - (hit_at - 0.3)) * 60.0).round() as i32;
    assert!((attacking - expected).abs() <= 1, "attacked {attacking} frames, expected {expected}");
}

/// A doll stands in its idle until its layers come (slice/avatar tasks 3 to 6): a mob's attack and flinch, which
/// the C API takes for every kind (B-TMKXP2T44GQ4IJ27), are dropped at the next pump, and a head yaw is not turned
/// toward, so its palette moves only by the idle: a twin of the same seed that was told nothing poses alike.
#[test]
fn a_doll_lets_a_mobs_attack_and_flinch_go_and_stands() {
    let mut loaded = Loaded::new(2);
    let (rigs, mut table) = loaded.open(2);
    let doll = doll_kind(&rigs);
    let told = table.spawn(&rigs, doll, 9, FAR, 0.0).expect("room");
    let twin = table.spawn(&rigs, doll, 9, FAR.moved([3.0, 0.0, 0.0]).expect("a short move"), 0.0).expect("room");
    table.start_attack(told, 0.3).expect("a live actor");
    table.start_flinch(told).expect("a live actor");
    table.set_head_yaw(told, 1.0).expect("a live actor");
    let before = table.input_of(&rigs, told).expect("a live actor");
    assert!(before.attack_windup > 0.0 && before.hit_flinch_time.is_some(), "told: {before:?}");
    let row_of = |table: &Table<'_>, handle| table.row_handles().iter().position(|h| *h == handle).expect("a row");
    let mut first = None;
    for _ in 0..30 {
        table.pump(&rigs, 1.0 / 60.0, FAR).expect("pumped");
        let input = table.input_of(&rigs, told).expect("a live actor");
        assert!(input.attack_windup_seconds == 0.0 && input.attack_cooldown.is_none(), "{input:?}");
        assert!(input.hit_flinch_time.is_none() && input.head_yaw == 0.0, "{input:?}");
        let (told_row, twin_row) = (row_of(&table, told), row_of(&table, twin));
        assert_eq!(table.palette_row(told_row), table.palette_row(twin_row), "the told doll poses as its twin");
        first.get_or_insert_with(|| table.palette_row(told_row).to_vec());
    }
    let last = table.palette_row(row_of(&table, told));
    assert_ne!(first.as_deref(), Some(last), "the idle moves the doll");
}

/// A content load parses on the heap and keeps only what it placed in the block (D-VJ4AJBXXRDPTBKNA).
#[test]
fn loading_the_kinds_leaves_the_heap_as_it_found_it() {
    let files = files();
    let mut block = OwnedBlock::new(fixtures::BLOCK_BYTES);
    let before = thread_live_bytes();
    let arena = block.arena();
    Rigs::load(&arena, &files).expect("the kinds load");
    drop(arena);
    assert_eq!(thread_live_bytes() - before, 0, "bytes a content load left on the heap");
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
            table.pump(&rigs, 1.0 / 60.0, FAR).expect("pumped");
            std::hint::black_box(table.view());
        }
    });
    assert_eq!(allocations, 0, "the actor calls allocated");
}
