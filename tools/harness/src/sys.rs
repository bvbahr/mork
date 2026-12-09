//! The calls std does not offer, made through the system's C interface: a flock on a descriptor the
//! harness inherits from the script that runs it, and two of the system's configuration values.
//! std's own file locks take a `File` the harness opened, and a lock on a description of its own
//! would end with the harness; the measurement lock must outlive it, held by the script (lock.rs).

// Each call is a foreign function, which Rust cannot check; each block says why it is sound.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::RawFd;

/// One flock call on `fd`; `Ok(false)` when it does not wait and another holds the lock.
fn flock(fd: RawFd, operation: libc::c_int) -> io::Result<bool> {
    // SAFETY: flock reads a descriptor number and flags and touches no memory of this process's; a
    // descriptor that is not open fails with EBADF, which is returned as an error.
    if unsafe { libc::flock(fd, operation) } == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if operation & libc::LOCK_NB != 0 && error.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(false)
    } else {
        Err(error)
    }
}

/// Takes the lock on `fd` exclusively without waiting: `Ok(false)` when another holds it.
pub fn try_lock_exclusive(fd: RawFd) -> io::Result<bool> {
    flock(fd, libc::LOCK_EX | libc::LOCK_NB)
}

/// Takes the lock on `fd` exclusively, waiting for as long as others hold it.
pub fn lock_exclusive(fd: RawFd) -> io::Result<()> {
    flock(fd, libc::LOCK_EX).map(|_| ())
}

/// Lets go of the lock on `fd`, for every process that shares the description, as closing the
/// script's descriptor would.
pub fn unlock(fd: RawFd) -> io::Result<()> {
    flock(fd, libc::LOCK_UN).map(|_| ())
}

/// A configuration value of the system; `sysconf` fails only for a name it does not know.
fn sysconf(name: libc::c_int, what: &str) -> u64 {
    // SAFETY: sysconf reads a constant name and touches no memory of this process's.
    let value = unsafe { libc::sysconf(name) };
    u64::try_from(value).ok().filter(|&value| value > 0).unwrap_or_else(|| panic!("the system does not say its {what}"))
}

/// The clock ticks a second that `/proc`'s CPU times count in (`getconf CLK_TCK`).
pub fn ticks_per_second() -> u64 {
    sysconf(libc::_SC_CLK_TCK, "clock ticks a second")
}

/// The online threads, which `/proc/stat`'s machine-wide CPU time counts (`getconf _NPROCESSORS_ONLN`).
pub fn online_threads() -> u64 {
    sysconf(libc::_SC_NPROCESSORS_ONLN, "online threads")
}
