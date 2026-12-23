//! The look study's ground (`mork_core::look_ground`) for its client: a stage on a branch that is never merged, apart
//! from the core's handle and its rules. One thread calls it, and what it hands out lives until the next call.
#![allow(clippy::pedantic, reason = "a study's stage, never merged")]

use core::ffi::{CStr, c_char};
use core::ptr::null;
use std::sync::Mutex;

use mork_core::look_ground::drawn::Drawn;

/// The stage as drawn. The columns lie in the ground map's order, 512 a side.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MorkLookGround {
    /// 16 floats a corner, three corners a triangle.
    pub corners: *const f32,
    pub corner_count: u32,
    /// Each column's drawn top, in voxels.
    pub heights: *const f32,
    /// What each column's ground is made of: 0 turf, 1 earth, 2 rock, 255 where something was dug or built.
    pub grown: *const u8,
    /// Four words a column: how the top's corners lie from its low corner.
    pub moved: *const u32,
}

static DRAWN: Mutex<Option<Drawn>> = Mutex::new(None);

/// Builds the stage by `options` (`Drawn::new`) and lends it until the next call.
///
/// # Safety
/// `options` must be null or a string that ends.
#[must_use = "it is what there is to draw"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mork_look_ground(options: *const c_char) -> MorkLookGround {
    // SAFETY: the caller guarantees the string.
    let options = if options.is_null() { c"" } else { unsafe { CStr::from_ptr(options) } };
    let mut held = DRAWN.lock().expect("one thread draws");
    let drawn = held.insert(Drawn::new(options.to_str().unwrap_or("")));
    MorkLookGround {
        corners: drawn.corners.as_ptr(),
        corner_count: (drawn.corners.len() / 16) as u32,
        heights: drawn.heights.as_ptr(),
        grown: drawn.grown.as_ptr(),
        moved: drawn.moved.first().map_or(null(), |m| m.as_ptr()),
    }
}

/// The highest drawn floor at a place, none above `from`: in voxels, below -1000000 where there is none.
#[must_use = "it is where a figure stands"]
#[unsafe(no_mangle)]
pub extern "C" fn mork_look_floor(x: f64, z: f64, from: f64) -> f64 {
    let held = DRAWN.lock().expect("one thread draws");
    held.as_ref().map_or(f64::NEG_INFINITY, |d| d.floor(x, z, from))
}

/// The sky's light in the air at a place in voxels, 0 to 15.
#[must_use = "it is what lights a figure"]
#[unsafe(no_mangle)]
pub extern "C" fn mork_look_sky(x: f64, y: f64, z: f64) -> f32 {
    let held = DRAWN.lock().expect("one thread draws");
    held.as_ref().map_or(15.0, |d| d.sky([x, y, z]))
}
