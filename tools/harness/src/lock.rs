//! The measurement lock (D-4DCUEZRCVRYPM5K4): a run is measured only while it holds the lock named by
//! `MORK_MEASURE_LOCK` exclusively; builds hold it shared. A script holds it on descriptor 9, which the
//! harness inherits from it, so a lock the harness takes there stays the script's once the harness
//! exits (sys.rs).

use std::fmt;
use std::fs;
use std::io::Write;
use std::os::fd::RawFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use crate::wait::Host;
use crate::{Done, Exit, sys, verdict};

/// The descriptor a script holds the measurement lock on, and opens on it (`exec 9>> <lock file>`)
/// before it asks the harness to take the lock there (budget.sh).
pub const FD: RawFd = 9;

/// How a run holds the lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Exclusive,
    Shared,
    None,
}

impl fmt::Display for Held {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::Exclusive => "exclusive",
            Self::Shared => "shared",
            Self::None => "none",
        })
    }
}

/// The file as the kernel's lock lines name it: the device of its file system, as major and minor in
/// hex, and its inode. That device is the one `stat` reports on ext4, where the build host keeps the
/// lock, but not on a btrfs subvolume, where every lock would read as none.
fn lock_name(file: &Path) -> Option<String> {
    let metadata = fs::metadata(file).ok()?;
    let device = metadata.dev();
    let (major, minor) = (libc::major(device), libc::minor(device));
    Some(format!("{major:02x}:{minor:02x}:{}", metadata.ino()))
}

/// How the run holds the lock: exclusive, shared or none. The run holds it on a descriptor of this
/// process's or of one of its ancestors': the flock(1) whose command the run is, as a build under
/// `flock -s` holds it, or the script that took it on a descriptor of its own, every measured run among
/// them (wait.rs). Each descriptor's `/proc` fdinfo lists the locks held through it, and a waiting
/// request holds nothing and is not listed.
pub fn held(file: &Path) -> Held {
    let Some(name) = lock_name(file) else { return Held::None };
    let mut held = Held::None;
    let mut pid = std::process::id();
    while pid > 1 {
        // A descriptor closed while it is read, or an ancestor of another user's, says nothing.
        let infos = fs::read_dir(format!("/proc/{pid}/fdinfo"))
            .map(|entries| entries.filter_map(Result::ok).collect::<Vec<_>>());
        for info in infos.unwrap_or_default() {
            for line in fs::read_to_string(info.path()).unwrap_or_default().lines() {
                let fields: Vec<&str> = line.split_whitespace().collect();
                if let ["lock:", _, "FLOCK", _, mode, _, file, ..] = fields.as_slice()
                    && *file == name
                {
                    held = if *mode == "WRITE" || held == Held::Exclusive { Held::Exclusive } else { Held::Shared };
                }
            }
        }
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        // The fields after the command name, which may hold spaces, are the state and the parent.
        pid = stat.rsplit_once(") ").and_then(|(_, rest)| rest.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0);
    }
    held
}

/// Whether the run is measured, which it is only while it holds the lock exclusively; with no lock
/// named, no run is.
pub fn measured(file: &str) -> bool {
    !file.is_empty() && held(Path::new(file)) == Held::Exclusive
}

/// Fails unless the script opened descriptor 9 on the lock file, the one the harness takes it on.
pub fn check_descriptor(file: &Path) -> Done {
    let open = fs::metadata(format!("/proc/self/fd/{FD}")).ok();
    let named = fs::metadata(file).ok();
    match (open, named) {
        (Some(open), Some(named)) if open.dev() == named.dev() && open.ino() == named.ino() => Ok(()),
        _ => Err(Exit::fail(format!(
            "harness: descriptor {FD} is not open on {}: the script opens it there first (budget.sh)",
            file.display()
        ))),
    }
}

/// The wait for the lock, exclusive and on `fd`: it waits for the builds and runs that hold it to let
/// go of it, and says so, for no longer than the seconds left of the run's longest wait on the host's
/// clock; a lock not free by then leaves the run void.
pub fn take(what: &str, seconds_left: i64, file: &Path, fd: RawFd, host: &mut dyn Host, out: &mut dyn Write) -> Done {
    if sys::try_lock_exclusive(fd)? {
        return Ok(());
    }
    writeln!(
        out,
        "{what} waits for the builds and runs that hold {} to let go of it, for up to {seconds_left} s",
        file.display()
    )?;
    let not_free = |out: &mut dyn Write| {
        verdict::void(out, what, &format!("{} was not free within its longest wait to start", file.display()))
    };
    let Ok(seconds) = u64::try_from(seconds_left) else { return Err(not_free(out)) };
    if seconds == 0 {
        return Err(not_free(out));
    }
    // The wait asks again and again without blocking, so that nothing can take the lock once the
    // time is up and the run is void.
    let deadline = host.clock() + Duration::from_secs(seconds);
    while host.clock() < deadline {
        host.pause(TAKE_EVERY);
        if sys::try_lock_exclusive(fd)? {
            return Ok(());
        }
    }
    Err(not_free(out))
}

/// Takes the lock exclusively on `fd` with no wait for a quiet host and no time limit, for a run
/// that measures nothing and must still not share the machine with a measured run
/// (D-4DCUEZRCVRYPM5K4, L-FXIA5XY2XRURSIEF): it waits until the runs that hold it let go, and is
/// never void.
pub fn take_exclusive(what: &str, file: &Path, fd: RawFd, host: &mut dyn Host, out: &mut dyn Write) -> Done {
    if sys::try_lock_exclusive(fd)? {
        return Ok(());
    }
    writeln!(out, "{what}: waiting for the runs that hold {} to let go of it", file.display())?;
    loop {
        host.pause(TAKE_EVERY);
        if sys::try_lock_exclusive(fd)? {
            return Ok(());
        }
    }
}

/// How often a run that waits for the lock asks for it again.
const TAKE_EVERY: Duration = Duration::from_millis(100);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::tests::work;
    use crate::wait::tests::made;
    use std::os::fd::AsRawFd;

    #[test]
    fn the_lock_reads_as_this_process_holds_it() {
        let folder = work("held");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        assert_eq!(held(&lock), Held::None);
        let file = fs::File::options().append(true).open(&lock).unwrap();
        file.lock_shared().unwrap();
        assert_eq!(held(&lock), Held::Shared);
        assert!(!measured(lock.to_str().unwrap()));
        file.unlock().unwrap();
        file.lock().unwrap();
        assert_eq!(held(&lock), Held::Exclusive);
        assert!(measured(lock.to_str().unwrap()));
        assert!(!measured(""));
        let empty = work("held-absent");
        assert_eq!(held(&empty.join("absent.lock")), Held::None);
    }

    #[test]
    fn a_lock_others_hold_is_waited_for_no_longer_than_the_time_left() {
        let folder = work("take");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let others = fs::File::options().append(true).open(&lock).unwrap();
        others.lock_shared().unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        let (mut said, mut host) = (Vec::new(), made("performance", &[0.0]));
        let exit = take("the run", 1, &lock, mine.as_raw_fd(), &mut host, &mut said).unwrap_err();
        assert_eq!(host.clock, Duration::from_secs(1), "the lock is asked for until the time left is up");
        assert_eq!(exit.status, verdict::VOID);
        let said = String::from_utf8(said).unwrap();
        assert!(said.contains("the run waits for the builds and runs that hold "));
        assert!(said.ends_with(" was not free within its longest wait to start; run it again\n"), "{said}");
        others.unlock().unwrap();
        take("the run", 0, &lock, mine.as_raw_fd(), &mut host, &mut Vec::new()).unwrap();
        assert_eq!(held(&lock), Held::Exclusive);
    }

    #[test]
    fn a_non_measuring_run_takes_the_lock_exclusively_without_a_time_limit() {
        struct Releasing {
            others: Option<fs::File>,
            pauses: usize,
        }
        impl Host for Releasing {
            fn governor(&mut self) -> String {
                unreachable!()
            }
            fn share_over(&mut self, _: Duration) -> Result<f64, Exit> {
                unreachable!()
            }
            fn clock(&mut self) -> Duration {
                Duration::ZERO
            }
            fn pause(&mut self, _: Duration) {
                self.pauses += 1;
                if self.pauses == 2
                    && let Some(file) = self.others.take()
                {
                    file.unlock().unwrap();
                }
            }
        }

        let folder = work("take-exclusive");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        let mut said = Vec::new();
        take_exclusive("the run", &lock, mine.as_raw_fd(), &mut made("performance", &[0.0]), &mut said).unwrap();
        assert_eq!(held(&lock), Held::Exclusive);
        assert!(said.is_empty(), "an unheld lock says nothing: {}", String::from_utf8_lossy(&said));
        sys::unlock(mine.as_raw_fd()).unwrap();

        let others = fs::File::options().append(true).open(&lock).unwrap();
        others.lock_shared().unwrap();
        let mut host = Releasing { others: Some(others), pauses: 0 };
        let mut said = Vec::new();
        take_exclusive("the run", &lock, mine.as_raw_fd(), &mut host, &mut said).unwrap();
        assert_eq!(host.pauses, 2);
        assert_eq!(held(&lock), Held::Exclusive);
        let said = String::from_utf8(said).unwrap();
        assert!(said.contains("the run: waiting for the runs that hold "), "{said}");
    }
}
