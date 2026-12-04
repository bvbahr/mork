//! The live actor composer: skelly-assets' humanoid poses from game inputs, ported to plain Rust with no
//! graphics and no allocation per frame (D-RU4GBQ3TL5VLVQQ4). Held to fixtures that skelly-assets' own
//! JavaScript generates.

pub mod compose;
pub mod figure;
pub mod layers;
pub mod math;
pub mod pose;
mod raw;

pub use compose::{ActorInput, Scratch};
pub use figure::{Humanoid, LoadError, Pose};
pub use pose::BoneXform;
