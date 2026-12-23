//! The wait for a quiet host (D-4DCUEZRCVRYPM5K4): a run is held back until other processes' share of
//! the machine's CPU keeps to the load rule (verdict.rs's `quiet`) over a sample, and a measured run
//! takes the measurement lock (lock.rs) only then.

use std::io::Write;
use std::os::fd::RawFd;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::verdict::{self, Measurement};
use crate::{Done, Exit, lock, machine, number, runs, stamp};

/// How long each sample of the machine's load lasts while a run waits for quiet: 10 s, or the
/// seconds `MORK_QUIET_SAMPLE` gives, which is for measure-test.sh alone, to run the waits it proves
/// quickly.
fn sample() -> Duration {
    let seconds = std::env::var("MORK_QUIET_SAMPLE").ok().and_then(|seconds| seconds.parse().ok()).unwrap_or(10.0_f64);
    Duration::from_secs_f64(seconds.max(0.0))
}

/// How often a run that waits says that it still does.
const SAID_EVERY: u64 = 300;

/// What a wait reads of the machine.
pub trait Host {
    /// The line its CPU governor gives a stamp now.
    fn governor(&mut self) -> String;
    /// Other processes' share of its CPU over the sample, in percent, unrounded.
    fn share_over(&mut self, sample: Duration) -> Result<f64, Exit>;
    /// The time on its monotonic clock, from an origin of its own.
    fn clock(&mut self) -> Duration;
    /// Lets `span` of its clock pass.
    fn pause(&mut self, span: Duration);
}

/// The machine the harness runs on.
pub struct Machine;

impl Host for Machine {
    fn governor(&mut self) -> String {
        machine::governor(&machine::sys_root())
    }

    fn share_over(&mut self, sample: Duration) -> Result<f64, Exit> {
        stamp::share_over(sample.as_secs_f64())
    }

    fn clock(&mut self) -> Duration {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }

    fn pause(&mut self, span: Duration) {
        std::thread::sleep(span);
    }
}

/// A run's wait.
pub struct Wait<'a> {
    what: &'a str,
    /// Others' limit, in percent.
    limit: f64,
    /// The longest wait, in seconds.
    longest: u64,
    /// The measurement lock and the descriptor the run takes it on, for a measured run.
    lock: Option<(&'a Path, RawFd)>,
    /// The kind of run, which decides the governor a measured one needs.
    kind: Measurement,
    sample: Duration,
}

impl<'a> Wait<'a> {
    /// A run's wait on this machine, taking the lock on the script's descriptor 9 when it is given,
    /// which the script must have opened on it.
    pub fn new(
        what: &'a str,
        kind: Measurement,
        limit: f64,
        longest: u64,
        lock: Option<&'a Path>,
    ) -> Result<Self, Exit> {
        if let Some(file) = lock {
            lock::check_descriptor(file)?;
        }
        Ok(Self { what, limit, longest, lock: lock.map(|file| (file, lock::FD)), kind, sample: sample() })
    }

    #[cfg(test)]
    pub(crate) fn for_test(
        what: &'a str,
        kind: Measurement,
        limit: f64,
        longest: u64,
        lock: Option<(&'a Path, RawFd)>,
        sample: Duration,
    ) -> Self {
        Self { what, limit, longest, lock, kind, sample }
    }
}

/// Voids a run that is about to start on a governor its kind does not count on
/// (`Measurement::wrong_governor`): it did not start.
fn check_governor(what: &str, kind: Measurement, host: &mut dyn Host, out: &mut dyn Write) -> Done {
    let governor = host.governor();
    match kind.wrong_governor(governor.strip_prefix("governor ").unwrap_or(&governor)) {
        Some(why) => Err(verdict::void(out, what, &format!("{why}, so it did not start: {governor}"))),
        None => Ok(()),
    }
}

/// Holds a run back until `verdict::quiet` holds for other processes' share over the last sample,
/// and says that share. Given the lock, the run is measured and takes the lock itself, the one way a
/// measured run waits: it waits without it, so that builds, which hold it shared, go on meanwhile,
/// then takes it exclusively on the script's descriptor, which the script keeps and the processes it
/// starts inherit, and judges the load again over a sample under it; load that came back by then
/// lets go of the lock and waits again, within the same longest wait. A machine on a governor the
/// run's kind does not count on would leave a measured run void whatever its load, so it is void at
/// once, without the wait (`check_governor`); the governor may change while it waits, so it is
/// checked again under the lock on a quiet host, just before the run starts, which voids it there
/// and lets go of the lock. Without the lock, the run is not measured, holds no lock however its
/// caller holds one, and is not judged by its governor. Load that comes back once the run has
/// started is judged on its exit. A host not quiet, or a lock not free, within the longest wait
/// leaves the run void, as one that went unquiet during it would be: the run did not count, and says
/// so, rather than failing.
pub fn wait_quiet(wait: &Wait, host: &mut dyn Host, out: &mut dyn Write) -> Done {
    let Wait { what, limit, longest, lock, kind, sample } = *wait;
    if lock.is_some() {
        check_governor(what, kind, host, out)?;
    }
    let seconds = number(sample.as_secs_f64());
    let began = host.clock();
    let waited = |host: &mut dyn Host| host.clock().saturating_sub(began).as_secs();
    let mut last_said: Option<u64> = None;
    loop {
        // What the run has waited is read before each sample, and again once it holds the lock, so
        // that a host quiet at once says it waited 0 s.
        let mut waited_now = waited(host);
        let share = host.share_over(sample)?;
        if verdict::quiet(share, limit) {
            let Some((file, fd)) = lock else {
                let when = format!(
                    "over the {seconds} s before the run started, after it waited {waited_now} s for a quiet host"
                );
                return verdict::share_said(out, share, limit, &when);
            };
            let left = i64::try_from(longest).unwrap_or(i64::MAX) - i64::try_from(waited(host)).unwrap_or(i64::MAX);
            lock::take(what, left, file, fd, host, out)?;
            waited_now = waited(host);
            let share = host.share_over(sample)?;
            let file = file.display();
            if verdict::quiet(share, limit) {
                if let Err(void) = check_governor(what, kind, host, out) {
                    crate::sys::unlock(fd)?;
                    return Err(void);
                }
                let when = format!(
                    "over the {seconds} s under {file} before the run started, after it waited {waited_now} s for a quiet host"
                );
                return verdict::share_said(out, share, limit, &when);
            }
            crate::sys::unlock(fd)?;
            let when = format!(
                "over the {seconds} s under {file}; the run let go of it and waits again, {waited_now} s of up to {longest} s"
            );
            verdict::share_said(out, share, limit, &when)?;
            last_said = Some(waited_now);
        }
        match last_said {
            None => {
                let when =
                    format!("over {seconds} s; the run waits up to {longest} s for a quiet host before it starts");
                verdict::share_said(out, share, limit, &when)?;
                last_said = Some(waited_now);
            }
            Some(said) if waited_now - said >= SAID_EVERY => {
                let when =
                    format!("over the last {seconds} s; the run still waits, {waited_now} s of up to {longest} s");
                verdict::share_said(out, share, limit, &when)?;
                last_said = Some(waited_now);
            }
            Some(_) => {}
        }
        let waited_now = waited(host);
        if waited_now >= longest {
            let why = format!(
                "other processes used more than {} % of the machine's CPU when it last looked, after it waited {waited_now} s to start",
                number(limit),
            );
            return Err(verdict::void(out, what, &why));
        }
    }
}

/// The wait for a run table entry: waits for a quiet host when the entry measures in the display
/// environment given; otherwise does not wait and, given a lock, takes it exclusively at once so no
/// measured run shares the machine with it.
#[cfg(test)]
pub fn run_wait_for(
    run: runs::Run,
    display: &str,
    software_render: bool,
    wait: &Wait,
    host: &mut dyn Host,
    out: &mut dyn Write,
) -> Done {
    if run.measures_in(display, software_render) == verdict::Measures::Nothing {
        if let Some((file, fd)) = wait.lock {
            lock::take_exclusive(wait.what, file, fd, host, out)?;
        }
        return Ok(());
    }
    wait_quiet(wait, host, out)
}

/// The wait before a run that measures apart from the suite, by the limits the environment sets
/// (verdict.rs). A run that measures nothing in this environment does not wait and is never void;
/// given the lock, it takes it exclusively at once on descriptor 9 so no measured run shares the
/// machine with it. Given the lock for a measurement, it takes it, measured, as bundle-run.sh does
/// for a deploy's measurement. Without it, before such a run's stamp begins: a run that holds
/// `MORK_MEASURE_LOCK` exclusively holds it as bundle-run.sh gave it, after its wait, and goes on
/// at once; any other waits without a lock, and is not measured.
pub fn run_wait(what: &str, lock: Option<&Path>, out: &mut dyn Write) -> Done {
    let entry = *runs::lookup(what)?;
    let (display, software) = runs::env_display();
    if entry.measures_in(&display, software) == verdict::Measures::Nothing {
        if let Some(file) = lock {
            lock::check_descriptor(file)?;
            lock::take_exclusive(what, file, lock::FD, &mut Machine, out)?;
        }
        return Ok(());
    }
    if lock.is_none() && lock::measured(&std::env::var("MORK_MEASURE_LOCK").unwrap_or_default()) {
        return Ok(());
    }
    let limit = verdict::setting("TEST_OTHERS_PERCENT")?;
    let longest = verdict::setting("TEST_QUIET_WAIT_SECONDS")?;
    wait_quiet(&Wait::new(what, Measurement::Reference, limit, longest, lock)?, &mut Machine, out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::stamp::tests::work;
    use Measurement::{Reference, Suite};
    use std::fs;
    use std::os::fd::AsRawFd;

    /// A made-up machine: the governors it reads and the shares its samples read, each in turn, the
    /// last one for ever after, each sample moving its clock on by `takes` and a pause by its span; whether a lock
    /// was free at each sample is noted.
    pub(crate) struct Made {
        governors: Vec<String>,
        shares: Vec<f64>,
        takes: Duration,
        pub(crate) clock: Duration,
        lock: Option<std::path::PathBuf>,
        samples: Vec<&'static str>,
    }

    impl Host for Made {
        fn governor(&mut self) -> String {
            if self.governors.len() > 1 { self.governors.remove(0) } else { self.governors[0].clone() }
        }

        fn share_over(&mut self, _: Duration) -> Result<f64, Exit> {
            self.clock += self.takes;
            if let Some(lock) = &self.lock {
                let probe = fs::File::options().append(true).open(lock).unwrap();
                self.samples.push(if probe.try_lock().is_ok() { "free" } else { "held" });
            }
            Ok(if self.shares.len() > 1 { self.shares.remove(0) } else { self.shares[0] })
        }

        fn clock(&mut self) -> Duration {
            self.clock
        }

        fn pause(&mut self, span: Duration) {
            self.clock += span;
        }
    }

    pub(crate) fn made(governor: &str, shares: &[f64]) -> Made {
        Made {
            governors: vec![format!("governor {governor}")],
            shares: shares.to_vec(),
            takes: Duration::ZERO,
            clock: Duration::ZERO,
            lock: None,
            samples: Vec::new(),
        }
    }

    /// The wait's exit and what it said, of a run of the kind given, on the lock's descriptor when there
    /// is one.
    fn waited(
        host: &mut Made,
        kind: Measurement,
        limit: f64,
        longest: u64,
        lock: Option<(&Path, RawFd)>,
    ) -> (u8, String) {
        let wait = Wait { what: "the run", kind, limit, longest, lock, sample: Duration::ZERO };
        let mut said = Vec::new();
        let exited = wait_quiet(&wait, host, &mut said).map_or_else(|exit| exit.status, |()| 0);
        (exited, String::from_utf8(said).unwrap())
    }

    fn void_lines(said: &str, why: &str) -> usize {
        said.lines().filter(|line| line.starts_with(&format!("the run is void, neither pass nor fail: {why}"))).count()
    }

    #[test]
    fn a_run_waits_for_a_quiet_host_and_is_void_when_none_comes_in_time() {
        let (exited, said) = waited(&mut made("powersave", &[0.5]), Reference, 7.0, 0, None);
        assert_eq!((exited, void_lines(&said, "")), (0, 0), "{said}");
        let (exited, said) = waited(&mut made("powersave", &[50.0]), Reference, 7.0, 0, None);
        assert_eq!((exited, void_lines(&said, "other processes used more than 7 % ")), (verdict::VOID, 1), "{said}");
        // A run that is not measured is not judged by its governor.
        for kind in [Reference, Suite] {
            for governor in ["powersave", "performance"] {
                let (exited, _) = waited(&mut made(governor, &[0.5]), kind, 7.0, 0, None);
                assert_eq!(exited, 0, "{kind:?} on {governor}");
            }
        }
        // What it waited is what came before the sample that found the host quiet, not the sample too.
        let mut slow = made("powersave", &[0.5]);
        slow.takes = Duration::from_millis(1100);
        let (exited, said) = waited(&mut slow, Reference, 7.0, 60, None);
        assert_eq!(exited, 0);
        assert!(said.contains(", after it waited 0 s for a quiet host"), "{said}");
    }

    #[test]
    fn a_measured_run_takes_the_lock_once_quiet_and_is_void_off_its_governor_or_when_others_keep_it() {
        let folder = work("wait-lock");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        let fd = mine.as_raw_fd();

        for (kind, needed, other) in [(Reference, "powersave", "performance"), (Suite, "performance", "powersave")] {
            let (exited, said) = waited(&mut made(other, &[0.5]), kind, 7.0, 0, Some((&lock, fd)));
            let why = format!("its CPU governor is not {needed}, so it did not start: governor {other}");
            assert_eq!((exited, void_lines(&said, &why)), (verdict::VOID, 1), "{said}");
            assert_eq!(lock::held(&lock), lock::Held::None, "a run off its governor took the lock");
            let (exited, said) = waited(&mut made(needed, &[0.5]), kind, 7.0, 0, Some((&lock, fd)));
            assert_eq!(exited, 0, "{said}");
            crate::sys::unlock(fd).unwrap();
        }

        let others = fs::File::options().append(true).open(&lock).unwrap();
        others.lock_shared().unwrap();
        let (exited, said) = waited(&mut made("powersave", &[0.5]), Reference, 7.0, 0, Some((&lock, fd)));
        let why = format!("{} was not free within its longest wait to start", lock.display());
        assert_eq!((exited, void_lines(&said, &why)), (verdict::VOID, 1), "{said}");
        others.unlock().unwrap();

        let (exited, _) = waited(&mut made("powersave", &[0.5]), Reference, 7.0, 0, Some((&lock, fd)));
        assert_eq!(exited, 0);
        assert!(others.try_lock_shared().is_err(), "the run started without holding the lock exclusively");
        crate::sys::unlock(fd).unwrap();
    }

    #[test]
    fn a_governor_that_changed_during_the_wait_voids_the_run_and_lets_go_of_the_lock() {
        let folder = work("wait-governor-changed");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        for (kind, needed, other) in [(Reference, "powersave", "performance"), (Suite, "performance", "powersave")] {
            // Busy at first, so the run waits, then quiet, on the other governor by then.
            let mut host = made(needed, &[50.0, 0.0]);
            host.governors.push(format!("governor {other}"));
            let (exited, said) = waited(&mut host, kind, 7.0, 60, Some((&lock, mine.as_raw_fd())));
            let why = format!("its CPU governor is not {needed}, so it did not start: governor {other}");
            assert_eq!((exited, void_lines(&said, &why)), (verdict::VOID, 1), "{said}");
            assert_eq!(lock::held(&lock), lock::Held::None, "a run off its governor kept the lock");
        }
    }

    #[test]
    fn a_run_loaded_again_under_the_lock_lets_go_of_it_and_waits_again() {
        let folder = work("rewait");
        let lock = folder.join("measure.lock");
        fs::write(&lock, "").unwrap();
        let mine = fs::File::options().append(true).open(&lock).unwrap();
        let mut host = made("powersave", &[0.0, 50.0, 0.0, 0.0]);
        host.lock = Some(lock.clone());
        let (exited, said) = waited(&mut host, Reference, 7.0, 60, Some((&lock, mine.as_raw_fd())));
        assert_eq!(exited, 0, "{said}");
        assert!(said.contains("the run let go of it and waits again"), "{said}");
        assert_eq!(host.samples, ["free", "held", "free", "held"]);
        assert_eq!(lock::held(&lock), lock::Held::Exclusive);
    }
}
