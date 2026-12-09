//! The calls std does not offer, made through the system's C interface: a flock on a descriptor the
//! harness inherits from the script that runs it, three of the system's configuration values, and what
//! ending a trial's rung run takes (trial/rung.rs): the signals, adopting the processes a run leaves,
//! and reaping them.
//! std's own file locks take a `File` the harness opened, and a lock on a description of its own
//! would end with the harness; the measurement lock must outlive it, held by the script (lock.rs).

// Each call is a foreign function, which Rust cannot check; each block says why it is sound.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::RawFd;

use crate::Exit;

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

/// Lets go of the lock on `fd`, for every process that shares the description, as closing the
/// script's descriptor would.
pub fn unlock(fd: RawFd) -> io::Result<()> {
    flock(fd, libc::LOCK_UN).map(|_| ())
}

/// A configuration value of the system; `sysconf` fails only for a name it does not know.
fn sysconf(name: libc::c_int, what: &str) -> Result<u64, Exit> {
    // SAFETY: sysconf reads a constant name and touches no memory of this process's.
    let value = unsafe { libc::sysconf(name) };
    u64::try_from(value)
        .ok()
        .filter(|&value| value > 0)
        .ok_or_else(|| Exit::fail(format!("harness: the system does not say its {what}")))
}

/// The clock ticks a second that `/proc`'s CPU times count in (`getconf CLK_TCK`).
pub fn ticks_per_second() -> Result<u64, Exit> {
    sysconf(libc::_SC_CLK_TCK, "clock ticks a second")
}

/// The online threads, which `/proc/stat`'s machine-wide CPU time counts (`getconf _NPROCESSORS_ONLN`).
pub fn online_threads() -> Result<u64, Exit> {
    sysconf(libc::_SC_NPROCESSORS_ONLN, "online threads")
}

/// The bytes of a page, which `/proc`'s resident sizes count in (`getconf PAGESIZE`).
pub fn page_size() -> Result<u64, Exit> {
    sysconf(libc::_SC_PAGESIZE, "page size")
}

/// How a process is ended: asked (SIGTERM), or made to (SIGKILL).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Terminate,
    Kill,
}

/// Sends the signal to `target` as kill(2) reads it: a process, or a process group negated.
fn kill(target: libc::pid_t, signal: Signal) {
    let signal = match signal {
        Signal::Terminate => libc::SIGTERM,
        Signal::Kill => libc::SIGKILL,
    };
    // SAFETY: kill reads a process number and a signal and touches no memory of this process's; a
    // process or group that is gone fails with ESRCH, which is what ending it wanted.
    unsafe { libc::kill(target, signal) };
}

/// Sends the signal to the process; one that has already ended is not an error.
pub fn signal(pid: u32, signal: Signal) {
    if let Ok(pid) = libc::pid_t::try_from(pid)
        && pid > 0
    {
        kill(pid, signal);
    }
}

/// Sends the signal to every process of the group; a group that has emptied is not an error.
pub fn signal_group(group: u32, signal: Signal) {
    if let Ok(group) = libc::pid_t::try_from(group)
        && group > 1
    {
        kill(-group, signal);
    }
}

/// Makes this process the one the processes below it are given to when their parent ends
/// (`PR_SET_CHILD_SUBREAPER`), so what a rung run leaves stays where the driver can end and reap it.
pub fn adopt_orphans() -> Result<(), Exit> {
    // SAFETY: prctl with PR_SET_CHILD_SUBREAPER reads one integer and touches no memory of this
    // process's.
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } == 0 {
        Ok(())
    } else {
        Err(Exit::fail(format!("harness: cannot adopt a run's orphans: {}", io::Error::last_os_error())))
    }
}

/// Reaps the process if it has ended and is this one's child; one that is not is left as it is.
pub fn reap(pid: u32) {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return };
    let mut status = 0;
    // SAFETY: waitpid writes the status to the integer it is given, which lives through the call, and
    // does not wait with WNOHANG; a process that is no child of this one's fails with ECHILD.
    unsafe { libc::waitpid(pid, &raw mut status, libc::WNOHANG) };
}
