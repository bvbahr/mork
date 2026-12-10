//! The C API of mork: what the C client links, the one Rust staticlib of its binary
//! (D-25NNWIRHCCKJBMSL). `ffi` is the exported surface; `state` is the core's process state behind
//! it, which Rust tests drive through the same calls the client makes. The header lists only what
//! this crate exports.

pub mod actors;
mod ffi;
pub mod lights;
pub mod profile;
mod remotes;
pub mod settings;
pub mod sky;
pub mod state;
pub mod timings;

pub use ffi::*;

// The C client's heap, counted into the frames' rows (`timings`): the C client has no allocator of
// its own to install, so the library it links installs it.
#[cfg(all(feature = "heap-counts", not(test)))]
#[global_allocator]
static HEAP: mork_heap::CountingAllocator = mork_heap::CountingAllocator;

// The lib tests count through the tests' allocator, which counts the same process totals.
#[cfg(test)]
#[global_allocator]
static COUNTING: mork_test_support::CountingAllocator = mork_test_support::CountingAllocator;
