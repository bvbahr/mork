//! Pure-Rust readers shared between the `mork-harness` binary and workspace tests (such as `capi`'s
//! report-line agreement tests). Keeps no workspace dependencies (`tools/harness/Cargo.toml`).

pub mod figures;
pub mod frame_gates;
pub mod report;
pub mod timing;
