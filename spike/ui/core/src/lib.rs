//! The UI spike's shared core: the inventory rules a client previews with and a server would
//! decide with, behind a C ABI the spike's C host links as a static library.

pub mod content;
pub mod ffi;
pub mod grid;
pub mod handling;
pub mod stack;
