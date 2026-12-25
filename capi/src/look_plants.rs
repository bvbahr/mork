//! The trees and rocks of the map trial (task/woods-and-rocks, on a branch that is never merged) for the client:
//! one column of chunks at a time, by the rule of `mork_core::world::map::plants`, from the seed `MORK_LOOK_SEED`
//! names. `MORK_LOOK_WOOD` moves the wooded hills' numbers: `third` for a third under wood in place of half,
//! `sparse` for a tree every 7.5 m in place of 5.5 m. One thread calls it.
#![allow(clippy::pedantic, clippy::disallowed_methods, reason = "a trial on a branch that is never merged")]

use std::sync::LazyLock;

use mork_core::look_map;
use mork_core::world::map::SQUARE;
use mork_core::world::map::plants::{GROW, Grow};

/// A plant for the client.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MorkLookPlant {
    /// Where its foot stands, in voxels: on the facet of the ground it lies on, as the rule reads it.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// `PlantKind`'s number.
    pub kind: u8,
    /// The cell's draw for its turn and size.
    pub look: u16,
}

/// The place of the wooded hills in `GROW`.
const HILLS: usize = 4;

static NUMBERS: LazyLock<[Grow; 5]> = LazyLock::new(|| {
    let mut numbers = GROW;
    match std::env::var("MORK_LOOK_WOOD").as_deref() {
        Ok("third") => numbers[HILLS].edge = 139,
        Ok("sparse") => numbers[HILLS].thick = 110,
        _ => {}
    }
    numbers
});

static SEED: LazyLock<u64> = LazyLock::new(|| {
    std::env::var("MORK_LOOK_SEED").ok().and_then(|seed| seed.parse().ok()).unwrap_or(1_618_033_988_749)
});

/// The plants of the column of chunks `x`, `z` into `out`, and how many they are; 0 where the map is not installed.
///
/// # Safety
/// `out` must have room for four.
#[must_use = "it is how many were written"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_look_plants(x: i32, z: i32, out: *mut MorkLookPlant) -> u32 {
    let Some(map) = look_map::map() else { return 0 };
    let column = [i64::from(x), i64::from(z)];
    let square = column.map(|c| c.div_euclid(SQUARE / 16));
    let built = look_map::square(*SEED, square);
    let mut count = 0;
    for plant in built.list.column_plants(map, *SEED, &NUMBERS, column).into_iter().flatten() {
        let of = |n: i64| n as f64 / 256.0;
        let plant = MorkLookPlant {
            x: of(plant.at[0]),
            y: of(plant.height),
            z: of(plant.at[1]),
            kind: plant.kind as u8,
            look: plant.look,
        };
        // SAFETY: the caller's room is for four, the most a column has.
        unsafe { out.add(count).write(plant) };
        count += 1;
    }
    count as u32
}
