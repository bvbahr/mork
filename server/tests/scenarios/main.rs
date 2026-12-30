//! Scripted clients against a real server, in one test binary so that the scenarios are built and
//! linked once. Those that need a binary of their own keep one: the scenarios that count allocations
//! install a counting allocator, which is the binary's, and the world scenarios are what `scripts/world.sh`
//! runs optimised on the reference machine.

#[path = "../support/mod.rs"]
mod support;

mod cache;
mod dig_together;
mod handshake;
mod inputs;
mod keys;
mod link;
mod walk;
