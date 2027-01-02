//! What the port to Blood is held to and only these tests can reach. They assert nothing and write nothing of their own
//! accord, so they are ignored: the port's tests say which of them gave them a figure or a file.

use super::tests::ground_of;
use super::walk_tests::{LIMIT, ahead, kind, lie, player, position};
use super::*;
use crate::content::MorkHabitus;
use crate::movement::{ActorState, MoveInput, heading_sin_cos};
use crate::world::hash::{OFFSET_BASIS, fnv1a_step};

/// One digest of every heading's sine and cosine, for `blood/core/movement/movement_tests.blood`.
#[test]
#[ignore = "prints a figure for the port"]
fn print_the_digest_of_every_heading() {
    let bits = (0..=u16::MAX).map(heading_sin_cos).flat_map(|(sin, cos)| [sin.to_bits(), cos.to_bits()]);
    println!("{:#018x}", bits.flat_map(u32::to_le_bytes).fold(OFFSET_BASIS, fnv1a_step));
}

fn fold_state(digest: u64, state: &ActorState) -> u64 {
    let chunk = state.position.chunk.map(i32::cast_unsigned);
    let floats = state.position.offset.into_iter().chain(state.velocity).map(f32::to_bits);
    let bytes = chunk.into_iter().chain(floats).flat_map(u32::to_le_bytes);
    fnv1a_step(bytes.fold(digest, fnv1a_step), u8::from(state.grounded))
}

/// Of each ground that a tick dear in sweeps is made on, its sweeps without a cap and one digest of where it ends, and
/// with how many, under every cap up to that or to 800, for `blood/core/movement/facets/cap_tests.blood`.
#[test]
#[ignore = "prints figures for the port"]
fn print_the_digests_of_every_cap() {
    let stood = |at| ActorState { position: position(at), grounded: true, ..ActorState::default() };
    let brisk = MorkHabitus { ground_acceleration: 1e5, ..player() };
    let chute = |[x, y, z]: [f64; 3], toward: f64| 7.0 + toward * 1.5 * (x - 4.0) + 1.5 * (z - 4.0).abs() - y;

    let mut ledge = ground_of([-1; 3], [2; 3], |_| -1.0);
    let mut floor = ground_of([-1; 3], [2; 3], |_| -1.0);
    for x in 0..8 {
        for z in 0..8 {
            if x < 4 {
                ledge.set_mark([x, 0, z], Some(Mark::Whole));
            }
            floor.set_mark([x, 0, z], Some(Mark::Whole));
        }
        ledge.set_mark([x, 1, 5], Some(Mark::Whole));
        floor.set_mark([x, 1, 5], Some(Mark::Whole));
        floor.set_mark([x, 2, 5], Some(Mark::Whole));
    }
    let mut down = ground_of([-1; 3], [2; 3], |p| chute(p, -1.0));
    for x in 0..4 {
        for z in 1..7 {
            for y in 7..14 {
                down.set_mark([x, y, z], Some(if y == 7 { Mark::Whole } else { Mark::Nothing }));
            }
        }
    }
    let mut wall = ground_of([-1; 3], [2; 3], |p| chute(p, 1.0));
    for z in 2..6 {
        for y in 8..16 {
            wall.set_mark([5, y, z], Some(Mark::Whole));
        }
    }
    let gully = ground_of([0, -1, -1], [2, 4, 2], |[x, y, z]| (x + (z - 4.0).abs() - y).max(y - (x + 8.0)));
    #[allow(clippy::cast_precision_loss, reason = "a metre's units")]
    let height = 3.25 - 1573.0 / METRE as f32;
    let fast = MorkHabitus {
        walk_speed: 9.0,
        ground_acceleration: 1e5,
        radius: 0.25,
        height,
        terminal_speed: 30.0,
        ..kind("zombie_1")
    };
    let sped = ActorState { velocity: [9.0, 0.0, 0.0], ..stood([1.0, 1.500_01, 2.0]) };
    let slot = ground_of([-1, -2, -1], [2, 3, 2], |[x, y, z]| (1000.0 * ((x - z).abs() - 1.25) - (x + z) - y) / 64.0);
    let slim = MorkHabitus { radius: 5.0 / 16.0, height: 1.0, terminal_speed: 30.0, ..player() };
    let falls = ActorState { grounded: false, velocity: [0.0, -8.0, 0.0], ..stood([-0.9375, 1.875, -0.9375]) };

    for (name, ground, habitus, hz, state, input) in [
        ("ledge", &ledge, brisk, 30, stood([2.25, 0.5, 2.1875]), ahead(8_192)),
        ("floor", &floor, brisk, 30, stood([1.5, 0.5, 2.18]), ahead(8_192)),
        ("chute", &down, brisk, 30, stood([2.25, 4.0, 2.0]), ahead(16_384)),
        ("wall", &wall, brisk, 30, lie(&wall, &brisk, [2.2, 6.0, 2.0]), ahead(16_384)),
        ("wall, slow", &wall, brisk, 10, lie(&wall, &brisk, [2.2, 6.0, 2.0]), ahead(16_384)),
        ("gully", &gully, fast, 30, sped, ahead(16_384)),
        ("slot", &slot, slim, 30, falls, MoveInput::neutral()),
    ] {
        let reach = Reach::of(&habitus, hz, LIMIT);
        let mut cells = Cells::new(LIMIT);
        assert!(!overlaps(&mut cells, &habitus, &state.position, ground), "{name}: clear");
        cells.set_cap(u32::MAX);
        let _ = step(&mut cells, &reach, &state, input, ground, &mut ());
        let (whole, mut digest) = (cells.sweeps(), OFFSET_BASIS);
        for cap in 1..=whole.min(800) {
            cells.set_cap(cap);
            for jumps in [false, true] {
                let next = if jumps {
                    step_jumping(&mut cells, &reach, &state, input, ground, &mut ())
                } else {
                    step(&mut cells, &reach, &state, input, ground, &mut ())
                };
                digest = cells.sweeps().to_le_bytes().into_iter().fold(fold_state(digest, &next), fnv1a_step);
            }
        }
        println!("{name}: {whole} sweeps, {digest:#018x}");
    }
}
