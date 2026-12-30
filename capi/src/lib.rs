//! The C API of mork: what the C client links, the one Rust staticlib of its binary
//! (D-25NNWIRHCCKJBMSL). `ffi` is the exported surface; `state` is the core's process state behind
//! it, which Rust tests drive through the same calls the client makes. The header lists only what
//! this crate exports.

pub mod actors;
pub mod beams;
pub mod cracks;
mod crowd;
mod ffi;
pub mod lights;
mod own;
pub mod plan;
pub mod profile;
mod remotes;
pub mod settings;
pub mod sky;
pub mod state;
#[cfg(test)]
mod tests_support;
pub mod timings;
pub mod told;
pub mod walk_report;
pub mod walking;

pub use ffi::*;

/// The build this library tells of (`mork_core_build_id`, the profile), read here and nowhere else in it, so that
/// a new commit compiles this library and not the core below it (`identity::BuildId`).
pub(crate) const BUILD: mork_core::identity::BuildId =
    mork_core::identity::BuildId::stamped(option_env!("MORK_BUILD_ID"));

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
