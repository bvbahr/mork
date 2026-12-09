//! mork's test harness: the measurement law. The stamp every measurement carries (stamp.rs, with the
//! identity of the code in identity.rs and the machine's figures in machine.rs), the measurement
//! lock (lock.rs), the wait for a quiet host (wait.rs) and the verdicts on a run (verdict.rs). The
//! scripts reach it through env.sh's `harness`: in a checkout `cargo run -p mork-harness`, in a
//! bundle the release binary build.sh built for it. `MORK_ROOT`, which that function sets, is the
//! folder the scripts run from: a checkout, or a bundle laid out like one.

mod identity;
mod lock;
mod machine;
mod stamp;
mod sys;
mod verdict;
mod wait;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: harness <command> [arguments]   (<pid> is the script that runs the measurement, normally $$)
  stamp identity               the commit, the tree of the files as they are, a name, which the core's
                               build announces as its build id; fails outside a checkout
  stamp unmoved <identity>     fails unless the checkout's identity is still <identity>, the one a build
                               recorded: what a build or a bundle takes from the checkout must be the
                               code its identity names
  stamp built <file>...        the identity the build wrote beside what it built; fails unless every
                               file holds the same one, so that the client and the server agree
  stamp begin <file> <test|release|asan|suite> <pid> [identity file]...
                               starts the stamp. test is cargo's test build: the dev profile, with what
                               Cargo.toml optimises in it; suite is the whole test suite, which runs that
                               and the release and asan builds. The identity files are what the build
                               wrote beside its binaries; without any, the checkout's own is taken
  stamp end <file> <pid> headless
  stamp end <file> <pid> draws <client log> <render path>
                               adds the load after the run, the GPU that drew and the way its frames
                               reached a screen, then verifies. A CPU governor or a power line that
                               changed during the run is recorded as unknown, so the stamp is refused. A
                               run that draws needs the client's `gpu` line in its log, and names its
                               render path: a window on a real display and one under a virtual X server
                               are not the same measurement
  stamp verify <file>...       fails unless every part is there and none is unknown
  stamp verify-folder <folder> verifies every *.stamp under it, and fails when there is none
  stamp part <file> <part>     the part's value: its line without the part's name; <file> may be -, for
                               an identity on stdin
  stamp share <file>           the share of the machine's CPU, in percent and unrounded, that other
                               processes used during the run
  stamp share-over <seconds>   the same share over the next <seconds>: what other processes use now
  stamp governor               the line the machine's CPU governor gives a stamp now
  stamp power                  the line the machine's power profile and supply give a stamp now
  lock-held <lock file>        how the run holds the lock: exclusive, shared or none
  measured [<lock file>]       fails unless the run holds the lock exclusively, which makes it measured
  wait-quiet <what> <others' limit in percent> <longest wait in seconds> [<lock file>]
                               holds the run back until the host is quiet; given the lock, takes it on
                               descriptor 9, which the caller opened on it
  run-wait <what> [<lock file>]
                               the same for a run that measures apart from the suite, by the limits in
                               TEST_OTHERS_PERCENT and TEST_QUIET_WAIT_SECONDS, unless it holds
                               MORK_MEASURE_LOCK exclusively already
  stamp-end <stamp> <pid> <status> [<client log> <render path>]
                               ends a run's stamp for its verdict, <status> being the one the run would
                               exit with
  run-verdict <run> <stamp> <why> <render path> <measures|nothing>
                               the gate's verdict on a run of bundle-run.sh's once its stamp has ended,
                               given whether it measures: one that measures ends void when it does not
                               count, one that measures nothing is not judged
  run-tell <run> <logs folder> <measures|nothing>
                               writes into the run's logs whether it measures, for deploy to hold them by
  logs-hold <logs folder> <run>
                               fails unless the logs hold a complete stamp, or say the run measures nothing
  judge <what> <limit in seconds> <seconds spent> <stamp> <others' limit in percent> <lock file> <status>
                               the suite's judgement of its run; exits with the verdict
  budget <what> <seconds spent> <limit in seconds>
                               says what a run took of its budget, and fails when it took more";

/// How a command ends when it does not succeed: the status it exits with, and what it says on stderr
/// first. A void run's verdict is said on stdout before (verdict.rs), as a verdict, not an error.
#[derive(Debug)]
pub struct Exit {
    pub status: u8,
    pub said: Option<String>,
}

impl Exit {
    /// A failure that says why.
    pub fn fail(said: impl Into<String>) -> Self {
        Self { status: 1, said: Some(said.into()) }
    }

    /// An exit with a status and nothing more to say.
    pub fn status(status: u8) -> Self {
        Self { status, said: None }
    }

    /// A command used wrongly: the usage, and status 2.
    fn usage() -> Self {
        Self { status: 2, said: Some(USAGE.into()) }
    }
}

impl From<io::Error> for Exit {
    fn from(error: io::Error) -> Self {
        Self::fail(format!("harness: {error}"))
    }
}

/// What a command gives: success, or how it ends.
pub type Done = Result<(), Exit>;

/// A number as awk prints one (its `%.6g`): six significant digits, no trailing zeros, so that a
/// share or a limit reads in a line as the scripts printed it.
pub fn number(value: f64) -> String {
    // %g decides by the exponent the value has once rounded to six significant digits.
    let scientific = format!("{value:.5e}");
    let exponent: i32 = scientific.split_once('e').and_then(|(_, exponent)| exponent.parse().ok()).unwrap_or(0);
    match usize::try_from(5 - exponent) {
        Ok(decimals) if exponent >= -4 => {
            let text = format!("{value:.decimals$}");
            if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
        }
        _ => scientific,
    }
}

/// The folder the scripts run from, which env.sh's `harness` names.
fn root() -> Result<PathBuf, Exit> {
    std::env::var_os("MORK_ROOT")
        .map(PathBuf::from)
        .ok_or_else(|| Exit::fail("harness: MORK_ROOT names the checkout or the bundle it runs in (env.sh's harness)"))
}

/// An argument read as a number of some kind; one that is not one is a usage error.
fn parse<T: std::str::FromStr>(argument: &str) -> Result<T, Exit> {
    argument.parse().map_err(|_| Exit::usage())
}

fn run(arguments: &[String], out: &mut dyn Write) -> Done {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["stamp", rest @ ..] => run_stamp(rest, out),
        ["lock-held", file] => Ok(writeln!(out, "{}", lock::held(Path::new(file)))?),
        ["measured"] => Err(Exit::status(1)),
        ["measured", file] => {
            if lock::measured(file) {
                Ok(())
            } else {
                Err(Exit::status(1))
            }
        }
        ["wait-quiet", what, limit, longest, lock @ ..] if lock.len() <= 1 => {
            let lock = lock.first().filter(|file| !file.is_empty()).map(Path::new);
            wait::wait_quiet(&wait::Wait::new(what, parse(limit)?, parse(longest)?, lock)?, &mut wait::Machine, out)
        }
        ["run-wait", what, lock @ ..] if lock.len() <= 1 => {
            wait::run_wait(what, lock.first().filter(|file| !file.is_empty()).map(Path::new), out)
        }
        ["stamp-end", file, pid, status] => verdict::stamp_end(Path::new(file), parse(pid)?, parse(status)?, None),
        ["stamp-end", file, pid, status, log, render_path] => {
            verdict::stamp_end(Path::new(file), parse(pid)?, parse(status)?, Some((Path::new(log), render_path)))
        }
        ["run-verdict", name, file, why, render_path, measures] => verdict::run_verdict(
            &verdict::Run {
                name,
                stamp: Path::new(file),
                why,
                render_path,
                measures: verdict::Measures::parse(measures)?,
            },
            out,
        ),
        ["run-tell", run, folder, measures] => {
            verdict::run_tell(run, Path::new(folder), verdict::Measures::parse(measures)?)
        }
        ["logs-hold", folder, run] => verdict::logs_hold(Path::new(folder), run),
        ["judge", what, limit, spent, file, others, lock, status] => verdict::judge(
            &verdict::Judge {
                what,
                limit: parse(limit)?,
                spent: parse(spent)?,
                stamp: Path::new(file),
                others: parse(others)?,
                lock,
                status: parse(status)?,
            },
            out,
        ),
        ["budget", what, spent, limit] => verdict::budget(what, parse(spent)?, parse(limit)?, out),
        _ => Err(Exit::usage()),
    }
}

fn run_stamp(words: &[&str], out: &mut dyn Write) -> Done {
    match words {
        ["identity"] => Ok(writeln!(out, "{}", identity::identity(&root()?)?)?),
        ["unmoved", recorded] => identity::unmoved(&root()?, recorded),
        ["built", files @ ..] if !files.is_empty() => {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            Ok(writeln!(out, "{}", identity::built(&files)?)?)
        }
        ["begin", file, profile, pid, files @ ..] => {
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            stamp::begin(&root()?, Path::new(file), profile, parse(pid)?, &files)
        }
        ["end", file, pid, "headless"] => stamp::end(Path::new(file), parse(pid)?, &stamp::Drew::Headless),
        ["end", file, pid, "draws", rest @ ..] if rest.len() <= 2 => {
            let log = rest.first().ok_or_else(|| stamp::die("a run that draws needs the log of the client"))?;
            let render_path = rest.get(1).ok_or_else(|| stamp::die("a run that draws names its render path"))?;
            stamp::end(Path::new(file), parse(pid)?, &stamp::Drew::Window { log: Path::new(log), render_path })
        }
        ["verify", files @ ..] if !files.is_empty() => files.iter().try_for_each(|file| stamp::verify(Path::new(file))),
        ["verify-folder", folder] => stamp::verify_folder(Path::new(folder)),
        ["part", file, part] => Ok(writeln!(out, "{}", stamp::part(file, part)?)?),
        ["share", file] => Ok(writeln!(out, "{}", number(stamp::share(&stamp::read(Path::new(file))?)?))?),
        ["share-over", seconds] => Ok(writeln!(out, "{}", number(stamp::share_over(parse(seconds)?)?))?),
        ["governor"] => Ok(writeln!(out, "{}", machine::governor(&machine::sys_root()))?),
        ["power"] => Ok(writeln!(out, "{}", machine::power(&machine::sys_root()))?),
        _ => Err(Exit::usage()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = io::stdout().lock();
    match run(&arguments, &mut stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(exit) => {
            let _ = stdout.flush();
            if let Some(said) = exit.said {
                eprintln!("{said}");
            }
            ExitCode::from(exit.status)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_read_as_awk_prints_them() {
        assert_eq!(number(1.7), "1.7");
        assert_eq!(number(7.04), "7.04");
        assert_eq!(number(7.0), "7");
        assert_eq!(number(-1.0), "-1");
        assert_eq!(number(1000.0), "1000");
        assert_eq!(number(0.2), "0.2");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(12.345_678), "12.3457");
    }
}
