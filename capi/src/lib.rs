//! The C API of mork: what the C client links, the one Rust staticlib of its binary
//! (D-25NNWIRHCCKJBMSL). `ffi` is the exported surface; `state` is the core's process state behind
//! it, which Rust tests drive through the same calls the client makes. The header lists only what
//! this crate exports.

pub mod actors;
pub mod beams;
mod crowd;
mod ffi;
pub mod lights;
#[allow(unsafe_code, reason = "the look study's stage, never merged")]
pub mod look_ground;
#[allow(unsafe_code, reason = "a trial's plants, never merged")]
pub mod look_plants;
mod own;
pub mod profile;
mod remotes;
pub mod settings;
pub mod sky;
pub mod state;
pub mod timings;
pub mod told;
pub mod walk_report;
pub mod walking;

pub use ffi::*;
pub use look_ground::*;
pub use look_plants::*;

// The Rust heap of the client's process, counted into the frames' rows (`timings`): the C client has
// no Rust allocator of its own to install, so the library it links installs it. The C side's own
// allocations go to the C library's allocator and are not counted.
#[cfg(all(feature = "heap-counts", not(test)))]
#[global_allocator]
static HEAP: mork_heap::CountingAllocator = mork_heap::CountingAllocator;

// The lib tests count through the tests' allocator, which counts the same process totals.
#[cfg(test)]
#[global_allocator]
static COUNTING: mork_test_support::CountingAllocator = mork_test_support::CountingAllocator;
