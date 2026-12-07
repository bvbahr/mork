//! Scripted clients against a real server, in one test binary so that its scenarios run beside each
//! other rather than one binary after another. The scenarios that measure the whole process, its
//! allocations or its world, keep binaries of their own.

#[path = "../support/mod.rs"]
mod support;

mod handshake;
mod identity;
mod inputs;
mod link;
mod terrain;
mod walk;
