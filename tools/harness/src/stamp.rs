//! The stamp every measurement carries (D-RD4M4XKIL3AKTVZI): which code, which hardware and how busy
//! the machine was, with the CPU governor (D-4DCUEZRCVRYPM5K4, L-B4FDU6J4UGHQGRBS) and a laptop's
//! power profile and supply. A result without a complete stamp is not a measurement, so a script
//! reports its numbers under the stamp `end` leaves, and a run that judges void (verdict.rs) is void
//! when it does not verify; deploy fails a measurement whose logs hold no complete stamp.
//!
//! A stamp is a file of lines, each a part's name and its value. The pid a stamp names is the script
//! that runs the measurement: its CPU time is the run's own.

use std::fmt::{Display, Write as _};
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::machine::{self, ticks_f64};
use crate::{Done, Exit, identity, sys};

/// Every part a complete stamp holds.
const PARTS: [&str; 19] = [
    "commit",
    "changes",
    "name",
    "checkout",
    "profile",
    "host",
    "cpu-model",
    "threads",
    "governor",
    "power",
    "load-before",
    "busiest-before",
    "ticks-before",
    "load-after",
    "busiest-after",
    "ticks-after",
    "others",
    "gpu",
    "render-path",
];

/// The part a stamp holds only where a run has a world: what its set's ground is (`ground`). A stamp
/// without it verifies, as the suite's and a build's have no set.
const GROUND: &str = "ground";

/// A failure of the stamp's, said as the stamp says it.
pub fn die(said: impl Display) -> Exit {
    Exit::fail(format!("stamp: {said}"))
}

/// A stamp's text; `-` reads it from stdin.
pub fn read(file: &Path) -> Result<String, Exit> {
    if file == Path::new("-") {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    fs::read_to_string(file).map_err(|error| die(format!("{} cannot be read: {error}", file.display())))
}

/// The value of the first line that names the part: the line without the part's name.
fn value<'a>(text: &'a str, part: &str) -> Option<&'a str> {
    text.lines().find_map(|line| match line.split_once(' ') {
        Some((name, value)) if name == part => Some(value),
        None if line == part => Some(""),
        _ => None,
    })
}

/// Every part the stamp's text holds, in the stamp's order, each with its value.
pub fn parts(text: &str) -> Vec<(&'static str, &str)> {
    PARTS.iter().chain([&GROUND]).filter_map(|part| Some((*part, value(text, part)?))).collect()
}

/// The first line that names the part, whole.
fn line<'a>(text: &'a str, part: &str) -> &'a str {
    text.lines().find(|line| line.split_once(' ').is_some_and(|(name, _)| name == part)).unwrap_or("")
}

/// The part's value; fails when the stamp has no such part.
pub fn part(file: &str, part: &str) -> Result<String, Exit> {
    let text = read(Path::new(file)).map_err(|_| die(format!("{file} has no '{part}'")))?;
    value(&text, part).map(str::to_owned).ok_or_else(|| die(format!("{file} has no '{part}'")))
}

/// A run that draws must name its GPU; the headless clients say there is none, and it is never guessed.
fn check_gpu(line: &str) -> Done {
    if line.starts_with("gpu none") {
        Ok(())
    } else if line.starts_with("gpu vendor unknown ") || line.contains("| renderer unknown ") {
        Err(die(format!("the GPU that drew is unknown: {line}")))
    } else if line.starts_with("gpu vendor ") {
        Ok(())
    } else {
        Err(die(format!("not a gpu line: {line}")))
    }
}

fn check_governor(line: &str) -> Done {
    if line.starts_with("governor unknown") {
        Err(die(format!("the CPU governor is unknown: {line}")))
    } else if line.len() > "governor ".len() && line.starts_with("governor ") {
        Ok(())
    } else {
        Err(die(format!("not a governor line: {line}")))
    }
}

fn check_power(line: &str) -> Done {
    if line.starts_with("power unknown") {
        Err(die(format!("the power profile or supply is unknown: {line}")))
    } else if line.len() > "power ".len() && line.starts_with("power ") {
        Ok(())
    } else {
        Err(die(format!("not a power line: {line}")))
    }
}

/// Fails unless every part is there and none is unknown.
pub fn verify(file: &Path) -> Done {
    if !file.is_file() {
        return Err(die(format!("{} is missing: a result without a stamp is not a measurement", file.display())));
    }
    let text = read(file)?;
    for part in PARTS {
        if value(&text, part).is_none_or(str::is_empty) {
            return Err(die(format!(
                "{} has no '{part}': a result without a complete stamp is not a measurement",
                file.display()
            )));
        }
    }
    check_gpu(line(&text, "gpu"))?;
    check_governor(line(&text, "governor"))?;
    check_power(line(&text, "power"))
}

/// Verifies every `*.stamp` under the folder but those excused, which count as no measurement
/// (trial/mod.rs `unmeasured`), and fails when none is left to verify.
pub fn verify_folder(folder: &Path, excused: &[std::path::PathBuf]) -> Done {
    fn stamps(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = fs::read_dir(folder) else { return };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stamps(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "stamp") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    stamps(folder, &mut found);
    found.retain(|file| !excused.contains(file));
    if found.is_empty() {
        return Err(die(format!("no stamp under {}: the run's results are not measurements", folder.display())));
    }
    found.sort();
    found.iter().try_for_each(|file| verify(file))
}

/// The ticks line at `when` (before or after): the machine's busy and idle CPU time (clock ticks since
/// boot), the run's own CPU time, the pid it is read from, what this call itself has cost so far
/// (machine.rs's `call_cost`), and the time now.
fn ticks(when: &str, pid: u32) -> Result<String, Exit> {
    let (busy, idle) = machine::machine_ticks();
    let cost = machine::call_cost(pid);
    let own =
        machine::process_ticks(pid).ok_or_else(|| die(format!("no process {pid} to read the run's CPU time from")))?;
    Ok(format!("ticks-{when} {busy} {idle} {own} {pid} {cost} {}", machine::now()))
}

/// The CPU the rest of the machine used while the run went on, unrounded.
#[derive(Debug, PartialEq)]
pub struct Others {
    /// Its CPU-seconds.
    pub seconds: f64,
    /// The wall time of the run.
    pub wall: f64,
    /// The stamp's threads.
    pub threads: f64,
    /// That CPU as a share of the threads' over the wall time, in percent.
    pub share: f64,
    /// The run's own CPU-seconds.
    pub own: f64,
}

/// The others' figures of a stamp. A helper that the run starts outside its own process tree, or
/// leaves unwaited, counts as the rest of the machine. The machine's busy time and the run's are read
/// at different moments, so a quiet machine can read a little below none: it is taken as none.
pub fn others(text: &str) -> Result<Others, Exit> {
    let fields = |part: &str| -> Vec<f64> {
        value(text, part).unwrap_or("").split_whitespace().map(|field| field.parse().unwrap_or(0.0)).collect()
    };
    let field = |fields: &[f64], index: usize| fields.get(index).copied().unwrap_or(0.0);
    let threads = field(&fields("threads"), 0);
    let (before, after) = (fields("ticks-before"), fields("ticks-after"));
    let (time0, time1) = (field(&before, 5), field(&after, 5));
    if threads == 0.0 || time0 == 0.0 || time1 == 0.0 {
        return Err(die("no threads or ticks to tell the others by"));
    }
    let hz = ticks_f64(sys::ticks_per_second()?);
    let own = field(&after, 2) - field(&before, 2) - field(&before, 4);
    let seconds = ((field(&after, 0) - field(&before, 0) - own) / hz).max(0.0);
    let wall = time1 - time0;
    let share = if wall > 0.0 { 100.0 * seconds / (threads * wall) } else { 0.0 };
    Ok(Others { seconds, wall, threads, share, own: own / hz })
}

/// Other processes' share of the machine's CPU during the run, in percent, unrounded.
pub fn share(text: &str) -> Result<f64, Exit> {
    others(text).map(|others| others.share)
}

/// The same share over the next `seconds`, from a stamp of this sample itself, read as `share` reads
/// a run's: what other processes use of the machine now.
pub fn share_over(seconds: f64) -> Result<f64, Exit> {
    let me = std::process::id();
    let mut sample = format!("threads {}\n{}\n", sys::online_threads()?, ticks("before", me)?);
    thread::sleep(Duration::from_secs_f64(seconds.max(0.0)));
    sample.push_str(&ticks("after", me)?);
    share(&sample)
}

/// The profiles a stamp names: test is cargo's test build, suite the whole test suite.
const PROFILES: [&str; 4] = ["test", "release", "asan", "suite"];

/// Starts the stamp. The identity files are what the build wrote beside its binaries; without any,
/// the checkout's own is taken.
pub fn begin(root: &Path, file: &Path, profile: &str, pid: u32, identity_files: &[&Path]) -> Done {
    if !PROFILES.contains(&profile) {
        return Err(die(format!("the profile is test, release, asan or suite, not '{profile}'")));
    }
    // A bundle has no checkout to compare with: it is the build, shipped.
    let now = if identity::in_checkout(root) { Some(identity::identity(root)?) } else { None };
    let recorded = if identity_files.is_empty() { now.clone() } else { Some(identity::built(identity_files)?) };
    let recorded = recorded
        .filter(|recorded| !recorded.is_empty())
        .ok_or_else(|| die("no identity: name the build's identity files, or run in a checkout"))?;
    let checkout = match &now {
        None => "checkout none, this is a bundle",
        Some(now) if *now == recorded => "checkout current",
        Some(_) => "checkout moved on since the build",
    };
    let mut text = format!(
        "{recorded}\n{checkout}\nprofile {profile}\nhost {}\ncpu-model {}\nthreads {}\n{}\n{}\n",
        machine::host(),
        machine::cpu_model(),
        sys::online_threads()?,
        machine::governor(&machine::sys_root()),
        machine::power(&machine::sys_root()),
    );
    // The load is sampled before the start ticks, so that sampling is not part of the run.
    text.push_str(&machine::load("before")?);
    text.push('\n');
    text.push_str(&ticks("before", pid)?);
    text.push('\n');
    Ok(fs::write(file, text)?)
}

/// Adds `ground facets` or `ground blocks` to a begun stamp, as the compiled set in `content` says in
/// its worldgen.json: figures of one ground say nothing of the other's, and a set's name does not say
/// which it has.
pub fn ground(file: &Path, content: &Path) -> Done {
    let path = content.join("worldgen.json");
    let worldgen = fs::read_to_string(&path).map_err(|error| die(format!("{}: {error}", path.display())))?;
    let worldgen: serde_json::Value =
        serde_json::from_str(&worldgen).map_err(|error| die(format!("{}: {error}", path.display())))?;
    let ground = if worldgen["faceted"].as_bool() == Some(true) { "facets" } else { "blocks" };
    let mut text = read(file)?;
    let _ = writeln!(text, "{GROUND} {ground}");
    Ok(fs::write(file, text)?)
}

/// What drew the run's frames, as its end says.
pub enum Drew<'a> {
    /// The headless clients open no graphics context.
    Headless,
    /// A client that drew, its log holding its `gpu` line, and the way its frames reached a screen.
    Window { log: &'a Path, render_path: &'a str },
}

/// Adds the load after the run, the GPU that drew and the way its frames reached a screen, then
/// verifies. A CPU governor or a power line that changed during the run is recorded as unknown, so
/// the stamp is refused.
pub fn end(file: &Path, pid: u32, drew: &Drew) -> Done {
    let mut text = read(file)?;
    let began_by = value(&text, "ticks-before").and_then(|ticks| ticks.split_whitespace().nth(3)).unwrap_or("");
    if began_by != pid.to_string() {
        return Err(die(format!(
            "{} was begun by another script than {pid}, so its CPU figures do not describe this run",
            file.display()
        )));
    }
    let (gpu, render_path) = match drew {
        Drew::Headless => ("gpu none: the headless client opens no graphics context".to_owned(), "none: headless"),
        Drew::Window { log, render_path } => {
            let log = fs::read_to_string(log).unwrap_or_default();
            let gpu = log
                .lines()
                .map(|line| line.replace('\r', ""))
                .find(|line| line.starts_with("gpu "))
                .ok_or_else(|| die("the client logged no 'gpu' line, so the stamp cannot name what drew"))?;
            check_gpu(&gpu)?;
            (gpu, *render_path)
        }
    };
    if !text.ends_with('\n') && !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&ticks("after", pid)?);
    text.push('\n');
    text.push_str(&machine::load("after")?);
    text.push('\n');
    let others = others(&text)?;
    let _ = writeln!(
        text,
        "others {:.1} cpu-seconds over {:.1} s on {} threads, {:.1} % of the machine's CPU, the run itself {:.1}\n\
         {gpu}\nrender-path {render_path}",
        others.seconds, others.wall, others.threads, others.share, others.own
    );
    let text = unchanged(&text, "governor", &machine::governor(&machine::sys_root()));
    let text = unchanged(&text, "power", &machine::power(&machine::sys_root()));
    fs::write(file, text)?;
    verify(file)
}

/// The stamp with its part's line as it reads now: a governor or a power line that changed during the
/// run held it to two settings, and no one names which, so the part is recorded as unknown, which
/// `verify` refuses.
fn unchanged(text: &str, part: &str, now: &str) -> String {
    let began = line(text, part);
    if began == now {
        return text.to_owned();
    }
    let prefix = format!("{part} ");
    let was = began.strip_prefix(&prefix).unwrap_or(began);
    let is = now.strip_prefix(&prefix).unwrap_or(now);
    let changed = format!("{part} unknown: it changed during the run, from '{was}' to '{is}'");
    text.lines()
        .map(|line| if line.split_once(' ').is_some_and(|(name, _)| name == part) { changed.as_str() } else { line })
        .fold(String::new(), |text, line| text + line + "\n")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::scratch::Scratch;
    use std::path::PathBuf;

    /// A folder of the test's own, new and empty, removed when the test lets go of it.
    pub fn work(name: &str) -> Scratch {
        Scratch::new(&format!("harness-{name}"))
    }

    /// A complete stamp, as a headless run on this machine would leave it, with performance for its
    /// governor and a known power line, so that it verifies on any machine.
    pub fn good() -> String {
        let me = std::process::id();
        format!(
            "commit 0123456789abcdef\nchanges clean\nname 0123456789\ncheckout current\nprofile release\n\
             host test\ncpu-model a CPU\nthreads 8\ngovernor performance\npower profile none, on AC\n\
             load-before 0.1 0.2 0.3\nbusiest-before 1.0% a\nticks-before 0 0 0 {me} 0 1000.0\n\
             load-after 0.1 0.2 0.3\nbusiest-after 1.0% a\nticks-after 0 0 0 {me} 0 1050.0\n\
             others 0.0 cpu-seconds over 50.0 s on 8 threads, 0.0 % of the machine's CPU, the run itself 0.0\n\
             gpu none: the headless client opens no graphics context\nrender-path none: headless\n"
        )
    }

    /// The stamp with every line of the part taken out, and the lines given added.
    pub fn with(text: &str, part: &str, lines: &[&str]) -> String {
        let mut kept: String = text
            .lines()
            .filter(|line| line.split_once(' ').map_or(*line, |(name, _)| name) != part)
            .fold(String::new(), |text, line| text + line + "\n");
        for line in lines {
            kept.push_str(line);
            kept.push('\n');
        }
        kept
    }

    #[test]
    fn a_stamp_names_the_ground_of_its_compiled_set() {
        let work = work("stamp-ground");
        for (worldgen, said) in [(r#"{"faceted":true}"#, "facets"), (r#"{"map":{}}"#, "blocks")] {
            fs::write(work.join("worldgen.json"), worldgen).unwrap();
            let file = work.join("world.stamp");
            fs::write(&file, good()).unwrap();
            ground(&file, &work).unwrap();
            let text = read(&file).unwrap();
            assert!(parts(&text).contains(&("ground", said)), "{text}");
            assert!(verify(&file).is_ok());
        }
        fs::remove_file(work.join("worldgen.json")).unwrap();
        assert!(ground(&work.join("world.stamp"), &work).is_err(), "a set that is not there names no ground");
    }

    fn verifies(folder: &Path, name: &str, text: &str) -> bool {
        let file = folder.join(name);
        fs::write(&file, text).unwrap();
        verify(&file).is_ok()
    }

    pub const RADEON: &str = "gpu vendor AMD | renderer VERDE (radeonsi, , ACO, DRM 2.50, 6.12.111+deb13-amd64) | version 4.5 (Core Profile) Mesa 25.0.7-2+deb13u1";

    #[test]
    fn a_stamp_without_any_part_or_with_one_unknown_is_refused() {
        let work = work("verify");
        let good = good();
        assert!(verifies(&work, "good.stamp", &good));
        for part in PARTS {
            assert!(!verifies(&work, "broken.stamp", &with(&good, part, &[])), "a stamp without '{part}' was accepted");
        }
        assert!(!verifies(&work, "empty-cpu.stamp", &with(&good, "cpu-model", &["cpu-model "])));
        let unknown_gpu = with(&good, "gpu", &["gpu vendor unknown | renderer unknown | version unknown"]);
        assert!(!verifies(&work, "unknown-gpu.stamp", &unknown_gpu));
        let unknown_governor = with(&good, "governor", &["governor unknown: 1 of 8 cores name none"]);
        assert!(!verifies(&work, "unknown-governor.stamp", &unknown_governor));
        let no_governor = with(&good, "governor", &["governor none, the kernel scales no core's clock"]);
        assert!(verifies(&work, "no-governor.stamp", &no_governor));
        let unknown_power = with(&good, "power", &["power unknown: a mains supply does not say whether it is online"]);
        assert!(!verifies(&work, "unknown-power.stamp", &unknown_power));
        assert!(verifies(&work, "radeon.stamp", &with(&good, "gpu", &[RADEON])));
        assert!(verify(&work.join("absent.stamp")).is_err());
    }

    #[test]
    fn a_folder_of_results_needs_a_stamp_and_every_one_to_hold() {
        let work = work("folder");
        let folder = work.join("folder");
        fs::create_dir_all(folder.join("deeper")).unwrap();
        assert!(verify_folder(&folder, &[]).is_err(), "an empty folder was accepted");
        fs::write(folder.join("run.stamp"), good()).unwrap();
        assert!(verify_folder(&folder, &[]).is_ok());
        fs::write(folder.join("deeper/broken.stamp"), with(&good(), "gpu", &[])).unwrap();
        assert!(verify_folder(&folder, &[]).is_err(), "a folder with a broken stamp was accepted");
        let broken = folder.join("deeper/broken.stamp");
        assert!(verify_folder(&folder, std::slice::from_ref(&broken)).is_ok(), "an excused stamp is not verified");
        assert!(verify_folder(&folder, &[folder.join("run.stamp"), broken]).is_err(), "none left to verify");
    }

    /// A begun stamp of this process's on this machine, as `begin` leaves one without sampling its load,
    /// with the lines given in place of its own, and the machine's own governor and power unless they
    /// are given.
    pub fn begun(work: &Path, name: &str, change: &[(&str, &str)]) -> PathBuf {
        let me = std::process::id();
        let mut text = good().lines().take_while(|line| !line.starts_with("load-after")).collect::<Vec<_>>().join("\n");
        text = text.replace(&format!("ticks-before 0 0 0 {me} 0 1000.0"), &ticks("before", me).unwrap());
        text.push('\n');
        // The machine's own governor and power, so that the end finds them unchanged.
        text = with(&text, "governor", &[&machine::governor(&machine::sys_root())]);
        text = with(&text, "power", &[&machine::power(&machine::sys_root())]);
        for (part, line) in change {
            text = with(&text, part, &[line]);
        }
        let file = work.join(name);
        fs::write(&file, text).unwrap();
        file
    }

    #[test]
    fn a_run_is_ended_only_as_the_script_that_began_it_and_naming_what_drew() {
        fn window(log: &Path) -> Drew<'_> {
            Drew::Window { log, render_path: "window on X display :0" }
        }
        let work = work("end");
        let me = std::process::id();
        let radeon = work.join("radeon.log");
        fs::write(&radeon, format!("{RADEON}\r\n")).unwrap();

        let file = begun(&work, "headless.stamp", &[]);
        let ended = end(&file, me, &Drew::Headless);
        let governor = machine::governor(&machine::sys_root());
        let power = machine::power(&machine::sys_root());
        // The end verifies, which this machine's own governor or power may refuse.
        if check_governor(&governor).is_ok() && check_power(&power).is_ok() {
            ended.unwrap();
        }
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\ngpu none: the headless client opens no graphics context\n"));
        assert!(text.contains("\nrender-path none: headless\n"));

        let no_gpu = work.join("no-gpu.log");
        fs::write(&no_gpu, "visit-result OK\n").unwrap();
        assert!(end(&begun(&work, "a.stamp", &[]), me, &window(&no_gpu)).is_err(), "a run whose client named no GPU");
        let unknown = work.join("unknown.log");
        fs::write(&unknown, "gpu vendor unknown | renderer unknown (adapter not queried) | version unknown\n").unwrap();
        assert!(end(&begun(&work, "b.stamp", &[]), me, &window(&unknown)).is_err(), "an unknown renderer");
        let d3d = work.join("d3d.log");
        fs::write(&d3d, "gpu vendor 0x1002 | renderer unknown | version Direct3D 11 feature level 0xb100\n").unwrap();
        assert!(end(&begun(&work, "c.stamp", &[]), me, &window(&d3d)).is_err(), "an unknown adapter");
        assert!(end(&begun(&work, "d.stamp", &[]), 1, &window(&radeon)).is_err(), "a stamp ended by another script");
    }

    /// A run begun for real: in a checkout, on the checkout's own identity; in a bundle, on the one
    /// its build recorded; either way with the machine and the ticks of the script that began it.
    #[test]
    fn a_run_begins_on_the_codes_identity_and_the_machine_as_it_is() {
        let work = work("begin");
        let repo = work.join("repo");
        fs::create_dir(&repo).unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git").arg("-C").arg(&repo).args(args).status().unwrap();
            assert!(status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        fs::write(repo.join("file"), "one\n").unwrap();
        git(&["add", "-A"]);
        git(&["-c", "user.name=test", "-c", "user.email=test@test", "commit", "-q", "-m", "first"]);
        let me = std::process::id();

        let file = work.join("checkout.stamp");
        begin(&repo, &file, "test", me, &[]).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        let identity = crate::identity::identity(&repo).unwrap();
        assert!(text.starts_with(&format!("{identity}\ncheckout current\nprofile test\n")), "{text}");
        assert!(identity.contains("\nchanges clean\n"), "{identity}");
        for part in ["host ", "cpu-model ", "threads ", "governor ", "power ", "load-before ", "busiest-before"] {
            assert!(text.lines().any(|line| line.starts_with(part)), "no {part}in {text}");
        }
        let ticks = value(&text, "ticks-before").unwrap();
        assert_eq!(ticks.split_whitespace().nth(3), Some(me.to_string().as_str()), "{ticks}");

        let bundle = work.join("bundle");
        fs::create_dir(&bundle).unwrap();
        let recorded = work.join("identity-recorded");
        fs::write(&recorded, format!("{identity}\n")).unwrap();
        let file = work.join("bundle.stamp");
        begin(&bundle, &file, "release", me, &[&recorded]).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with(&format!("{identity}\ncheckout none, this is a bundle\nprofile release\n")), "{text}");
    }

    #[test]
    fn a_governor_or_a_power_line_that_changed_during_the_run_is_recorded_unknown_and_refused() {
        let work = work("changed");
        let me = std::process::id();
        for (part, line) in
            [("governor", "governor unlike any machine's"), ("power", "power profile unlike any machine's")]
        {
            let file = begun(&work, &format!("{part}.stamp"), &[(part, line)]);
            assert!(end(&file, me, &Drew::Headless).is_err(), "a run whose {part} changed was accepted");
            let now = part_of(&file, part);
            assert!(now.starts_with("unknown: it changed during the run"), "{part} reads '{now}'");
        }
    }

    fn part_of(file: &Path, name: &str) -> String {
        part(file.to_str().unwrap(), name).unwrap()
    }

    #[test]
    fn the_client_prints_its_gpu_line_in_the_one_format_the_stamp_reads() {
        // The line is `gpu ` and the description each backend writes, which starts `vendor `.
        let gpu = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/src/gpu.c")).unwrap();
        let starting = |call: &str| -> Vec<&str> {
            gpu.lines().map(str::trim_start).filter(|line| line.starts_with(call)).collect()
        };
        assert_eq!(starting("printf("), ["printf(\"gpu %s\\n\", description);"], "gpu.c prints its 'gpu' line alone");
        let descriptions = starting("snprintf(out, ");
        assert_ne!(descriptions.len(), 0);
        assert!(
            descriptions.iter().all(|line| line.starts_with("snprintf(out, capacity, \"vendor ")),
            "a backend describes its GPU other than by its vendor first"
        );
    }

    #[test]
    fn others_share_is_their_cpu_over_the_threads_and_the_wall_time() {
        let hz = ticks_f64(sys::ticks_per_second().unwrap());
        // 6.8 CPU-seconds over 50 s on 8 threads.
        let text = with(&good(), "ticks-after", &[&format!("ticks-after {} 0 0 1 0 1050.0", 6.8 * hz)]);
        assert!((share(&text).unwrap() - 1.7).abs() < 1e-9);
        // The run's own CPU time, less what its stamping cost, is not the others'.
        let text = with(&text, "ticks-before", &["ticks-before 0 0 0 1 10 1000.0"]);
        let text = with(&text, "ticks-after", &[&format!("ticks-after {} 0 {} 1 0 1050.0", 6.8 * hz + 110.0, 110)]);
        assert!((share(&text).unwrap() - 1.7 - 10.0 / hz / 4.0).abs() < 1e-9);
        assert!(others(&with(&good(), "threads", &[])).is_err());
    }

    #[test]
    fn a_part_is_its_line_without_its_name() {
        let work = work("part");
        let file = work.join("p.stamp");
        fs::write(&file, good()).unwrap();
        assert_eq!(part_of(&file, "profile"), "release");
        assert_eq!(part_of(&file, "render-path"), "none: headless");
        assert!(part(file.to_str().unwrap(), "absent").is_err());
        assert!(part(work.join("absent").to_str().unwrap(), "name").is_err());
    }
}
