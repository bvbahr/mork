//! The authoritative server (D-GB2UEMPM6DXPL7LQ): sessions over the core's transport and a tick
//! loop that keeps the rate the content names. Safe Rust only; the unsafe boundary is the core's.

#![forbid(unsafe_code)]

mod server;
pub mod stats;
mod world;

pub use server::{Server, ServerOptions};
