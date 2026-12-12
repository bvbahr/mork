//! The CPU cycles and retired instructions the calling thread's own user-space code counts, for the
//! diagnostics that ask why one stretch of work took longer than another of the same code
//! (`actors_pump::counted`, B-Y2USTBOURUFGQ3NX). Read beside the thread's CPU time, cycles tell a
//! clock change from extra cycles and instructions tell extra work from stalls; neither tells a
//! cache stall from work the thread did more slowly for another reason.
//!
//! The counters are the kernel's (`perf_event_open`), which lets a thread count its own user-space
//! events at `perf_event_paranoid` 2 and lower; kernel time is not counted, so a stretch's cycles
//! beside its CPU time, which includes the kernel's share, read a little low where an interrupt
//! was charged to it. A host that does not offer them is an `Unavailable` that says why, never
//! zeros. Nothing here is part of the ordinary suite, and a platform without them has only that.

use std::fmt;

/// What a stretch of one thread's work counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub cycles: u64,
    pub instructions: u64,
}

/// The counters' totals at one moment, read by `Counters::read`; the difference of two is a stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    counts: Counts,
    /// The nanoseconds the counters were switched on, and those they were counting on the processor.
    /// A group the kernel could not keep on the processor all along counted less than the stretch held.
    enabled: u64,
    running: u64,
}

impl Reading {
    /// What was counted between `earlier` and this reading, or `None` when the counters were off the
    /// processor for part of it, so that their counts are of less than the stretch.
    #[must_use]
    pub fn since(&self, earlier: &Reading) -> Option<Counts> {
        let held = self.enabled.checked_sub(earlier.enabled)?;
        let counted = self.running.checked_sub(earlier.running)?;
        (held == counted).then_some(Counts {
            cycles: self.counts.cycles.checked_sub(earlier.counts.cycles)?,
            instructions: self.counts.instructions.checked_sub(earlier.counts.instructions)?,
        })
    }

    /// A group read: the number of counters, the nanoseconds enabled and running, then each counter.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))] // only Linux's counters are read
    fn parse(group: &[u8; GROUP_BYTES]) -> Option<Reading> {
        let word = |at: usize| u64::from_ne_bytes(group[at * 8..at * 8 + 8].try_into().expect("eight bytes"));
        (word(0) == 2).then(|| Reading {
            counts: Counts { cycles: word(3), instructions: word(4) },
            enabled: word(1),
            running: word(2),
        })
    }
}

/// A group read's size: five 64-bit words.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))] // only Linux's counters are read
const GROUP_BYTES: usize = 40;

/// The counters could not be opened or read, and why.
#[derive(Debug)]
pub struct Unavailable(String);

impl fmt::Display for Unavailable {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "the thread's cycle and instruction counters are not available: {}", self.0)
    }
}

impl std::error::Error for Unavailable {}

#[cfg(target_os = "linux")]
mod system {
    use std::fs::File;
    use std::io::Read as _;
    use std::os::fd::{AsRawFd, FromRawFd as _, OwnedFd};

    use super::{GROUP_BYTES, Reading, Unavailable};

    /// `perf_event_attr` up to its first version's fields, 64 bytes, which every kernel accepts.
    #[repr(C)]
    struct Attr {
        kind: u32,
        size: u32,
        config: u64,
        sample_period: u64,
        sample_type: u64,
        read_format: u64,
        flags: u64,
        wakeup_events: u32,
        bp_type: u32,
        config1: u64,
    }

    const TYPE_HARDWARE: u32 = 0;
    const HW_CPU_CYCLES: u64 = 0;
    const HW_INSTRUCTIONS: u64 = 1;
    /// One read of the leader gives every counter of the group, with the times it was enabled and running.
    const FORMAT_GROUP_WITH_TIMES: u64 = 0b1011;
    /// `exclude_kernel` and `exclude_hv`, the flags bits that keep a counter to user space, which
    /// is all that `perf_event_paranoid` 2 allows.
    const USER_SPACE_ONLY: u64 = (1 << 5) | (1 << 6);
    const FD_CLOEXEC: libc::c_long = 1 << 3;
    const PARANOID: &str = "/proc/sys/kernel/perf_event_paranoid";

    /// Counts for the thread that opened them, which must be the thread that reads them.
    pub struct Counters {
        leader: File,
        /// Held open, as the counter it names counts only while it is.
        _instructions: File,
    }

    fn open(event: u64, group: Option<&File>) -> Result<File, Unavailable> {
        let attr = Attr {
            kind: TYPE_HARDWARE,
            size: u32::try_from(size_of::<Attr>()).expect("64 bytes"),
            config: event,
            sample_period: 0,
            sample_type: 0,
            read_format: FORMAT_GROUP_WITH_TIMES,
            flags: USER_SPACE_ONLY,
            wakeup_events: 0,
            bp_type: 0,
            config1: 0,
        };
        let leader = group.map_or(-1, AsRawFd::as_raw_fd);
        // SAFETY: `attr` is a valid perf_event_attr of the size it says, which the call only reads;
        // the thread (0), any processor (-1) and the group leader are plain numbers.
        let made = unsafe {
            libc::syscall(
                libc::SYS_perf_event_open,
                &raw const attr,
                libc::c_long::from(0),
                libc::c_long::from(-1),
                libc::c_long::from(leader),
                FD_CLOEXEC,
            )
        };
        if made < 0 {
            let error = std::io::Error::last_os_error();
            let paranoid = std::fs::read_to_string(PARANOID)
                .map_or_else(|_| "unreadable".to_string(), |text| text.trim().to_string());
            return Err(Unavailable(format!(
                "perf_event_open failed ({error}); kernel.perf_event_paranoid is {paranoid}, and a thread counts its own \
                 user-space events at 2 or lower, on a host whose processor offers its counters (a virtual machine may not)"
            )));
        }
        let made = i32::try_from(made).expect("a file descriptor");
        // SAFETY: the call returned this descriptor, which nothing else owns.
        Ok(File::from(unsafe { OwnedFd::from_raw_fd(made) }))
    }

    impl Counters {
        /// Opens cycles and retired instructions for the calling thread, counting from now.
        pub fn open() -> Result<Counters, Unavailable> {
            let leader = open(HW_CPU_CYCLES, None)?;
            let instructions = open(HW_INSTRUCTIONS, Some(&leader))?;
            let counters = Counters { leader, _instructions: instructions };
            counters.read()?;
            Ok(counters)
        }

        /// The counters now, a system call.
        pub fn read(&self) -> Result<Reading, Unavailable> {
            let mut group = [0_u8; GROUP_BYTES];
            let got = (&self.leader)
                .read(&mut group)
                .map_err(|error| Unavailable(format!("reading them failed: {error}")))?;
            if got != GROUP_BYTES {
                return Err(Unavailable(format!("a read gave {got} bytes, not {GROUP_BYTES}")));
            }
            Reading::parse(&group).ok_or_else(|| Unavailable("a read did not hold the two counters".into()))
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::{Reading, Unavailable};

    pub struct Counters;

    impl Counters {
        pub fn open() -> Result<Counters, Unavailable> {
            Err(Unavailable("only Linux's perf_event_open is read".into()))
        }

        pub fn read(&self) -> Result<Reading, Unavailable> {
            Err(Unavailable("only Linux's perf_event_open is read".into()))
        }
    }
}

pub use system::Counters;

#[cfg(test)]
mod tests {
    use super::*;

    fn group(enabled: u64, running: u64, cycles: u64, instructions: u64) -> [u8; GROUP_BYTES] {
        let mut bytes = [0_u8; GROUP_BYTES];
        for (at, word) in [2, enabled, running, cycles, instructions].into_iter().enumerate() {
            bytes[at * 8..at * 8 + 8].copy_from_slice(&u64::to_ne_bytes(word));
        }
        bytes
    }

    #[test]
    fn a_stretch_is_the_difference_of_two_readings() {
        let first = Reading::parse(&group(100, 100, 1_000, 3_000)).expect("two counters");
        let second = Reading::parse(&group(250, 250, 1_900, 5_500)).expect("two counters");
        assert_eq!(second.since(&first), Some(Counts { cycles: 900, instructions: 2_500 }));
    }

    #[test]
    fn a_stretch_the_counters_were_off_the_processor_for_is_not_counted() {
        let first = Reading::parse(&group(100, 100, 1_000, 3_000)).expect("two counters");
        let second = Reading::parse(&group(250, 200, 1_900, 5_500)).expect("two counters");
        assert_eq!(second.since(&first), None);
    }

    #[test]
    fn a_read_of_another_number_of_counters_is_refused() {
        let mut bytes = group(1, 1, 1, 1);
        bytes[..8].copy_from_slice(&u64::to_ne_bytes(3));
        assert_eq!(Reading::parse(&bytes), None);
    }
}
