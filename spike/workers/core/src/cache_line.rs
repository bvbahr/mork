//! Keeps what different threads write on different cache lines, so one thread's store does not
//! take the line from another's loads or stores.

/// A value that starts on its own 64-byte cache line (x86-64 and most Arm cores) and shares it
/// with nothing else.
#[repr(align(64))]
pub struct CacheLine<T>(pub T);
