//! The actor table with the real mobs: its blocks hold exactly what was measured, its f32 palette
//! is the f64 composer's, its placements follow the chunk arithmetic, and a pump allocates nothing.

// The counting allocator implements `GlobalAlloc`, which is unsafe to implement.
#![allow(unsafe_code)]

mod fixtures;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use mork_core::actors::arena::OwnedBlock;
use mork_core::actors::compose::Scratch;
use mork_core::actors::pose::BoneXform;
use mork_core::actors::position::MorkPosition;
use mork_core::actors::rigs::{KindFiles, Rigs};
use mork_core::actors::table::{ActorError, MorkActorHandle, MorkLocomotion, Table};

/// Counts the allocations of the thread that switched counting on, so the other tests running
/// meanwhile do not show up in what one test measures.
struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static COUNTING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static COUNTED_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn note_allocation() {
    if COUNTING.load(Relaxed) && COUNTED_THREAD.try_with(std::cell::Cell::get).unwrap_or(false) {
        ALLOCATIONS.fetch_add(1, Relaxed);
    }
}

// SAFETY: every call is passed to the system allocator unchanged; counting touches no memory it hands out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_allocation();
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_allocation();
        // SAFETY: the caller's contract, passed on.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// How many allocations `run` makes on this thread.
fn allocations_in(run: impl FnOnce()) -> usize {
    COUNTED_THREAD.with(|counted| counted.set(true));
    let before = ALLOCATIONS.load(Relaxed);
    COUNTING.store(true, Relaxed);
    run();
    let after = ALLOCATIONS.load(Relaxed);
    COUNTED_THREAD.with(|counted| counted.set(false));
    after - before
}

/// The f32 palette against the f64 bone transforms it is converted from.
const F32_TOLERANCE: f64 = 1e-6;
const MOBS: [&str; 3] = ["shambler", "bogling", "gorehorn"];

fn files() -> Vec<KindFiles> {
    MOBS.iter().map(|name| KindFiles::flat(&fixtures::mobs(), name)).collect()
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
        let rigs_bytes = Rigs::footprint(&files).expect("the mobs load");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let arena = rigs_block.arena();
        let rigs = Rigs::load(&arena, &files).expect("the mobs fit what was measured");
        assert_eq!(arena.used(), rigs_bytes, "the rigs fill exactly what was measured");
        let table_bytes = Table::footprint(capacity, &rigs).expect("measured");
        drop(arena);
        Self { rigs_block, table_block: OwnedBlock::new(table_bytes) }
    }

    /// The rigs and an empty table, borrowing the blocks.
    fn open(&mut self, capacity: u32) -> (Rigs<'_>, Table<'_>) {
        let rigs = Rigs::load(&self.rigs_block.arena(), &files()).expect("the mobs load");
        let arena = self.table_block.arena();
        let table = Table::new(&arena, capacity, &rigs).expect("the table fits what was measured");
        (rigs, table)
    }
}

/// A crowd in every state the table drives: standing, walking, chasing, attacking, flinching, looking.
#[allow(clippy::cast_precision_loss)] // small counts
fn crowd(table: &mut Table<'_>, rigs: &Rigs<'_>, count: u32) -> Vec<MorkActorHandle> {
    (0..count)
        .map(|n| {
            let at = FAR.moved([n as f32 * 1.5, 0.0, -(n as f32)]);
            let handle = table.spawn(rigs, n % 3, 1000 + n, at, n as f32 * 0.4).expect("room");
            let speed = [0.0, 0.2, 1.1, 2.0][n as usize % 4];
            let locomotion = MorkLocomotion { speed, heading: n as f32, chasing: n % 5 == 0 };
            table.set_locomotion(handle, locomotion).expect("a live actor");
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
                let mut out = vec![BoneXform::IDENTITY; figure.body.bones.len()];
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
    let camera = FAR.moved([-3.0, 1.7, -40.0]);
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
fn the_head_turns_toward_its_target_within_the_body_limit() {
    let mut loaded = Loaded::new(1);
    let (rigs, mut table) = loaded.open(1);
    let handle = table.spawn(&rigs, 0, 9, FAR, 0.0).expect("room");
    let look = rigs.kinds[0].figure.body.look;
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
    let handle = table.spawn(&rigs, 0, 9, FAR, 0.0).expect("room");
    table.start_attack(handle, 0.3).expect("a live actor");
    let mut attacking = 0;
    for _ in 0..120 {
        table.pump(&rigs, 1.0 / 60.0, FAR).expect("pumped");
        if table.input_of(&rigs, handle).expect("a live actor").attack_cooldown.is_some() {
            attacking += 1;
        }
    }
    let attack = rigs.kinds[0].figure.attack;
    let hit_at = attack.hit_at.expect("an attack hits");
    // The clip starts at hit_at - windup and runs to its end.
    let expected = ((attack.duration - (hit_at - 0.3)) * 60.0).round() as i32;
    assert!((attacking - expected).abs() <= 1, "attacked {attacking} frames, expected {expected}");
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
