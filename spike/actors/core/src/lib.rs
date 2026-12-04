//! The live actor composer: skelly-assets' humanoid poses from game inputs, ported to plain Rust with no
//! graphics and no allocation per frame (D-RU4GBQ3TL5VLVQQ4). Held to fixtures that skelly-assets' own
//! JavaScript generates. Behind a C API (`ffi`), a table of actors pumps into palette and mesh views.

pub mod compose;
pub mod ffi;
pub mod figure;
pub mod glb;
pub mod layers;
pub mod math;
mod panic_hook;
pub mod pose;
pub mod position;
mod raw;
pub mod table;

pub use compose::{ActorInput, Scratch};
pub use figure::{Humanoid, LoadError, Pose};
pub use pose::BoneXform;
