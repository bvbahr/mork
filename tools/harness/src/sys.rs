//! The calls std does not offer, made through the system's C interface: a flock on a descriptor the
//! harness inherits from the script that runs it, three of the system's configuration values, and what
//! every supervised run takes (`process.rs`, `trial/rung.rs`): signals, child process-group
//! isolation, non-blocking pipes and descriptor inheritance, adopting the processes a run leaves,
//! and reaping them.
//! std's own file locks take a `File` the harness opened, and a lock on a description of its own
//! would end with the harness; the measurement lock must outlive it, held by the script (lock.rs).

// Each call is a foreign function, which Rust cannot check; each block says why it is sound.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};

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

/// Sends the signal to the process group `pgid`; one that has already ended is not an error.
pub fn signal_group(pgid: u32, signal: Signal) {
    if let Ok(pgid) = libc::pid_t::try_from(pgid)
        && pgid > 0
    {
        kill(-pgid, signal);
    }
}

/// Whether any process in process group `pgid` still exists (including zombies) and belongs to
/// this user. `EPERM` means another user reused the pgid, not that our group is still alive.
pub fn group_alive(pgid: u32) -> bool {
    let Ok(pgid) = libc::pid_t::try_from(pgid) else { return false };
    if pgid <= 0 {
        return false;
    }
    // SAFETY: `kill(-pgid, 0)` checks group existence without sending a signal or touching memory.
    unsafe { libc::kill(-pgid, 0) == 0 }
}

static CAUGHT_SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn record_signal(sig: libc::c_int) {
    let _ = CAUGHT_SIGNAL.compare_exchange(0, sig, Ordering::SeqCst, Ordering::Relaxed);
}

/// Installs handlers for HUP, INT and TERM that record the first caught signal so wait loops stop
/// and unwind supervised process groups before exiting `128 + n`.
pub fn catch_signals() -> Result<(), Exit> {
    // SAFETY: `libc::sigaction` is a C POD struct; zeroing initializes all padding and fields
    // before we set `sa_sigaction`, `sa_mask` and `sa_flags`.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = record_signal as *const () as libc::sighandler_t;
    // SAFETY: `sigemptyset` initializes `sa_mask` before `sigaction` reads it.
    if unsafe { libc::sigemptyset(&raw mut action.sa_mask) } != 0 {
        return Err(Exit::fail(format!("harness: sigemptyset failed: {}", io::Error::last_os_error())));
    }
    action.sa_flags = 0;
    for sig in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
        // SAFETY: `action` is a valid `sigaction` with an async-signal-safe handler that only
        // writes to `CAUGHT_SIGNAL`; `oldact` is null.
        if unsafe { libc::sigaction(sig, &raw const action, std::ptr::null_mut()) } != 0 {
            return Err(Exit::fail(format!("harness: cannot catch signal {sig}: {}", io::Error::last_os_error())));
        }
    }
    Ok(())
}

/// The first HUP, INT or TERM signal caught after `catch_signals`, if any.
pub fn caught_signal() -> Option<i32> {
    let sig = CAUGHT_SIGNAL.load(Ordering::SeqCst);
    (sig != 0).then_some(sig)
}

/// Exit status for a run ended by signal `sig` (`128 + n`, unjudged, nothing on stderr).
pub fn signal_exit(sig: i32) -> Exit {
    Exit::status(u8::try_from(128 + sig).unwrap_or(128))
}

/// Places the child in a process group of its own (`process_group(0)`) and asks the kernel to
/// send it `SIGTERM` if the spawning thread exits (`PR_SET_PDEATHSIG`). Must be called from the
/// main thread, as `PR_SET_PDEATHSIG` fires when the spawning thread ends.
pub fn isolate_child(command: &mut Command) {
    // SAFETY: `getpid` is always safe and reads no memory of this process's.
    let parent = unsafe { libc::getpid() };
    command.process_group(0);
    // SAFETY: the `pre_exec` closure runs between `fork` and `exec` and calls only
    // async-signal-safe syscalls (`prctl`, `getppid`, `_exit`) without allocating or locking.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM, 0, 0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(128 + libc::SIGTERM);
            }
            Ok(())
        });
    }
}

/// Creates a `CLOEXEC` pipe whose read end is non-blocking, so a supervisor can poll for data
/// (such as Xvfb's `-displayfd` number) alongside deadlines and caught signals.
pub fn pipe_nonblocking_read() -> Result<(OwnedFd, OwnedFd), Exit> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: `pipe2` writes two valid file descriptors into `fds` on success.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(Exit::fail(format!("harness: pipe2 failed: {}", io::Error::last_os_error())));
    }
    // SAFETY: both descriptors were just created by `pipe2` and have no other owner.
    let (read_fd, write_fd) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    // SAFETY: `fcntl(F_GETFL)` on a valid descriptor we own touches no memory.
    let flags = unsafe { libc::fcntl(fds[0], libc::F_GETFL) };
    if flags < 0 {
        return Err(Exit::fail(format!("harness: cannot read pipe flags: {}", io::Error::last_os_error())));
    }
    // SAFETY: `fcntl(F_SETFL)` on a valid descriptor we own touches no memory.
    if unsafe { libc::fcntl(fds[0], libc::F_SETFL, flags | libc::O_NONBLOCK) } != 0 {
        return Err(Exit::fail(format!("harness: cannot set O_NONBLOCK on pipe: {}", io::Error::last_os_error())));
    }
    Ok((read_fd, write_fd))
}

/// Makes `src` open in the child at descriptor number `dst` (without `FD_CLOEXEC`) after `fork`,
/// while keeping `src` `O_CLOEXEC` in the parent so unrelated children never inherit it.
///
/// The caller must keep `src` open until `command.spawn()` returns, and ensure descriptors
/// `3..=dst` are already allocated before `spawn()` so `std`'s internal error pipe cannot land on
/// `dst`.
pub fn inherit_fd(command: &mut Command, src: RawFd, dst: RawFd) {
    assert!(src > 2 && dst > 2, "inherit_fd refuses stdio descriptors (src={src}, dst={dst})");
    // SAFETY: the `pre_exec` closure runs between `fork` and `exec` and calls only
    // async-signal-safe syscalls (`dup2`, `fcntl`) without allocating or locking.
    unsafe {
        command.pre_exec(move || {
            if src == dst {
                if libc::fcntl(dst, libc::F_SETFD, 0) != 0 {
                    return Err(io::Error::last_os_error());
                }
            } else if libc::dup2(src, dst) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// Makes this process the one the processes below it are given to when their parent ends
/// (`PR_SET_CHILD_SUBREAPER`), serving every supervised run (`process.rs`, `trial/rung.rs`) so
/// what a run leaves stays below its supervisor, which reaps it.
pub fn adopt_orphans() -> Result<(), Exit> {
    // SAFETY: prctl with PR_SET_CHILD_SUBREAPER reads one integer and touches no memory of this
    // process's.
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } == 0 {
        Ok(())
    } else {
        Err(Exit::fail(format!("harness: cannot adopt a run's orphans: {}", io::Error::last_os_error())))
    }
}

/// How a process ended: its exit code, or the signal that ended it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Exit(i32),
    Signal(i32),
}

/// Waits for any child of this process to end and reaps it: its pid and how it ended; `None` once it
/// has no child left.
pub fn wait_any() -> Option<(u32, Ended)> {
    loop {
        let mut status = 0;
        // SAFETY: waitpid writes the status to the integer it is given, which lives through the call.
        let pid = unsafe { libc::waitpid(-1, &raw mut status, 0) };
        if pid > 0 {
            let how = if libc::WIFEXITED(status) {
                Ended::Exit(libc::WEXITSTATUS(status))
            } else {
                Ended::Signal(libc::WTERMSIG(status))
            };
            return Some((pid.unsigned_abs(), how));
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return None;
        }
    }
}

fn try_wait_target(target: libc::pid_t) -> Option<(u32, Ended)> {
    loop {
        let mut status = 0;
        // SAFETY: waitpid writes the status to the integer it is given, which lives through the call.
        let pid = unsafe { libc::waitpid(target, &raw mut status, libc::WNOHANG) };
        if pid > 0 {
            let how = if libc::WIFEXITED(status) {
                Ended::Exit(libc::WEXITSTATUS(status))
            } else {
                Ended::Signal(libc::WTERMSIG(status))
            };
            return Some((pid.unsigned_abs(), how));
        }
        if pid == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return None;
        }
    }
}

/// Reaps one ended child without blocking; `None` when no child has ended or none remains.
pub fn try_wait_any() -> Option<(u32, Ended)> {
    try_wait_target(-1)
}

/// Reaps one ended child in process group `pgid` without blocking; `None` when none has ended or
/// none remains.
pub fn try_wait_group(pgid: u32) -> Option<(u32, Ended)> {
    let pgid = libc::pid_t::try_from(pgid).ok()?;
    if pgid <= 0 {
        return None;
    }
    try_wait_target(-pgid)
}

/// Whether the effective user id is root (`geteuid() == 0`), which bypasses directory write modes.
pub fn is_root() -> bool {
    // SAFETY: `geteuid` takes no arguments, cannot fail, and touches no memory of this process's.
    unsafe { libc::geteuid() == 0 }
}

/// The CPU time the calling thread has used (`CLOCK_THREAD_CPUTIME_ID`); zero where it cannot be read.
pub fn thread_cpu() -> std::time::Duration {
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes the time to the timespec it is given, which lives through the call.
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut now) } != 0 {
        return std::time::Duration::ZERO;
    }
    std::time::Duration::new(now.tv_sec.unsigned_abs(), u32::try_from(now.tv_nsec).unwrap_or(0))
}
