//! The actor table behind the C API, with the real mobs: its f32 palette against the f64 composer, and
//! placements against the chunk arithmetic.

use std::path::PathBuf;

use actors_core::position::ActorsPosition;
use actors_core::table::{ActorsHandle, ActorsLocomotion, ActorsResult, Table};
use actors_core::{BoneXform, Scratch};

/// The f32 palette against the f64 bone transforms it is converted from.
const F32_TOLERANCE: f64 = 1e-6;
const MOBS: [&str; 3] = ["shambler", "bogling", "gorehorn"];

fn mobs_dir() -> PathBuf {
    PathBuf::from(std::env::var("ACTORS_FIXTURES").expect("ACTORS_FIXTURES: run the tests through `mise run test`")).join("mobs")
}

fn table_with_mobs(capacity: usize) -> Table {
    let mut table = Table::new(capacity, 4, 32);
    for name in MOBS {
        table.load_kind(&mobs_dir(), name).unwrap_or_else(|(code, error)| panic!("{name}: {code:?} {error:?}"));
    }
    table
}

const FAR: ActorsPosition = ActorsPosition { chunk: [100_000, 0, -50_000], offset: [4.0, 0.0, 4.0] };

/// A crowd in every state the table drives: standing, walking, chasing, attacking, flinching, looking.
fn crowd(table: &mut Table, count: u32) -> Vec<ActorsHandle> {
    (0..count)
        .map(|n| {
            let at = FAR.moved([n as f32 * 1.5, 0.0, -(n as f32)]);
            let handle = table.spawn(n % 3, 1000 + n, at, n as f32 * 0.4).unwrap();
            let locomotion = ActorsLocomotion { speed: [0.0, 0.2, 1.1, 2.0][n as usize % 4], heading: n as f32, chasing: n % 5 == 0 };
            table.set_locomotion(handle, locomotion).unwrap();
            if n % 3 == 0 {
                table.start_attack(handle, 0.4).unwrap();
            }
            if n % 4 == 1 {
                table.start_flinch(handle).unwrap();
            }
            table.set_head_yaw(handle, (n as f32 - 15.0) * 0.1).unwrap();
            handle
        })
        .collect()
}

#[test]
fn palette_is_the_composer_in_f32() {
    let mut table = table_with_mobs(64);
    crowd(&mut table, 30);
    let mut worst = 0f64;
    for _ in 0..40 {
        table.pump(1.0 / 30.0, FAR).unwrap();
        for row in 0..table.rows() {
            let handle = table.row_handle(row);
            let input = table.input_of(handle).unwrap();
            // The row's kind is the one whose range holds it.
            let view = table.view();
            // SAFETY: the view's arrays are valid until the next pump, and `kinds` holds kind_count ranges.
            let ranges = unsafe { std::slice::from_raw_parts(view.kinds, view.kind_count as usize) };
            let kind = ranges.iter().position(|r| (r.first_row..r.first_row + r.rows).contains(&(row as u32))).unwrap();
            let figure = table.figure(kind as u32).unwrap();
            let mut out = vec![BoneXform::IDENTITY; figure.body.bones.len()];
            figure.compose(&input, &mut Scratch::new(figure), &mut out);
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
    println!("palette f32 against f64: max error {worst:e}");
    assert!(worst <= F32_TOLERANCE, "palette off by {worst:e}");
}

#[test]
fn rows_are_grouped_by_kind_and_placed_from_the_camera() {
    let mut table = table_with_mobs(64);
    let handles = crowd(&mut table, 30);
    let camera = FAR.moved([-3.0, 1.7, -40.0]);
    table.pump(0.0, camera).unwrap();
    let view = table.view();
    assert_eq!(view.rows, 30);
    // SAFETY: valid until the next pump.
    let (ranges, placements, rows) = unsafe {
        (
            std::slice::from_raw_parts(view.kinds, view.kind_count as usize),
            std::slice::from_raw_parts(view.placements, view.rows as usize),
            std::slice::from_raw_parts(view.handles, view.rows as usize),
        )
    };
    assert_eq!(ranges.iter().map(|r| r.rows).sum::<u32>(), 30);
    for (kind, range) in ranges.iter().enumerate() {
        for row in range.first_row..range.first_row + range.rows {
            let n = handles.iter().position(|h| *h == rows[row as usize]).unwrap();
            assert_eq!(n % 3, kind);
            let expected = [n as f32 * 1.5 + 3.0, -1.7, -(n as f32) + 40.0];
            for axis in 0..3 {
                assert!((placements[row as usize].offset[axis] - expected[axis]).abs() < 1e-4, "row {row}");
            }
        }
    }
}

#[test]
fn handles_are_generational_and_the_table_is_fixed() {
    let mut table = table_with_mobs(2);
    let a = table.spawn(0, 1, FAR, 0.0).unwrap();
    let b = table.spawn(1, 2, FAR, 0.0).unwrap();
    assert_eq!(table.spawn(2, 3, FAR, 0.0), Err(ActorsResult::TableFull));
    table.despawn(a).unwrap();
    assert_eq!(table.despawn(a), Err(ActorsResult::StaleHandle));
    let c = table.spawn(2, 3, FAR, 0.0).unwrap();
    assert_eq!(c.slot, a.slot);
    assert_ne!(c.generation, a.generation);
    assert_eq!(table.start_flinch(a), Err(ActorsResult::StaleHandle));
    assert_eq!(table.start_flinch(ActorsHandle::default()), Err(ActorsResult::StaleHandle));
    assert_eq!(table.start_attack(b, -1.0), Err(ActorsResult::InvalidArgument));
    assert_eq!(table.set_head_yaw(b, f32::NAN), Err(ActorsResult::InvalidArgument));
    assert_eq!(table.spawn(7, 4, FAR, 0.0), Err(ActorsResult::UnknownKind));
}

#[test]
fn the_head_turns_toward_its_target_within_the_body_limit() {
    let mut table = table_with_mobs(1);
    let handle = table.spawn(0, 9, FAR, 0.0).unwrap();
    let look = table.figure(0).unwrap().body.look;
    table.set_head_yaw(handle, 2.0).unwrap();
    table.pump(0.1, FAR).unwrap();
    let turned = table.input_of(handle).unwrap().head_yaw;
    assert!(look.yaw_limit > 0.5 && look.turn_rate > 1.0, "the body looks around: {look:?}");
    assert!((turned - look.turn_rate * f64::from(0.1f32)).abs() < 1e-9, "turns at the body's rate");
    for _ in 0..30 {
        table.pump(0.1, FAR).unwrap();
    }
    assert!((table.input_of(handle).unwrap().head_yaw - look.yaw_limit).abs() < 1e-9, "stops at the limit");
}

#[test]
fn an_attack_runs_its_clip_and_ends() {
    let mut table = table_with_mobs(1);
    let handle = table.spawn(0, 9, FAR, 0.0).unwrap();
    table.start_attack(handle, 0.3).unwrap();
    let mut attacking = 0;
    for _ in 0..120 {
        table.pump(1.0 / 60.0, FAR).unwrap();
        if table.input_of(handle).unwrap().attack_cooldown.is_some() {
            attacking += 1;
        }
    }
    let duration = table.figure(0).unwrap().attack.duration;
    let hit_at = table.figure(0).unwrap().attack.hit_at.unwrap();
    // The clip starts at hit_at - windup and runs to its end.
    let expected = ((duration - (hit_at - 0.3)) * 60.0).round() as i32;
    assert!((attacking - expected).abs() <= 1, "attacked {attacking} frames, expected {expected}");
}
