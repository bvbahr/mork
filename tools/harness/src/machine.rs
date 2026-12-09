//! What the machine says of itself: its CPU and governor, its power, its load, and the CPU time of
//! the machine and of its processes, read from `/proc` and `/sys`. Each reader gives the line a stamp
//! holds, or the figures a stamp's lines are made from.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Exit, sys};

/// Where the kernel describes the machine: `/sys`, or the folder `MORK_STAMP_SYS` names, which is
/// for the tests alone: a made-up machine, to prove how each kind is read.
pub fn sys_root() -> PathBuf {
    std::env::var_os("MORK_STAMP_SYS").map_or_else(|| PathBuf::from("/sys"), PathBuf::from)
}

/// A file's text without its trailing newlines, as a shell's `$(cat file)` reads it; `None` when it
/// cannot be read.
fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|text| text.trim_end_matches('\n').to_owned())
}

/// The flag a governor line carries when its CPU timings do not compare with the budgets.
pub const NOT_POWERSAVE: &str = ", not powersave: its CPU timings do not compare with the budgets (L-B4FDU6J4UGHQGRBS)";

/// The CPU frequency governor of the online cores, as a stamp's `governor` line. It roughly doubles
/// CPU timings between powersave and performance (L-B4FDU6J4UGHQGRBS) and budgets are judged on
/// powersave (D-CBCY4M2MH23FPM7A), so a line that is not plain powersave says so. When cores differ,
/// it counts the cores on each. A machine whose kernel scales no core's clock, such as a virtual one,
/// has none; one where some cores name no governor is unknown, and refused.
pub fn governor(sys: &Path) -> String {
    // Each online core's governor: `-` for a core without frequency scaling, `?` for one that names
    // none. Counted by name, in byte order.
    let mut cores: BTreeMap<String, u32> = BTreeMap::new();
    let cpus = sys.join("devices/system/cpu");
    let mut entries: Vec<PathBuf> = fs::read_dir(&cpus)
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).collect())
        .unwrap_or_default();
    entries.sort();
    for core in entries {
        let is_core = core
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("cpu"))
            .is_some_and(|number| number.starts_with(|c: char| c.is_ascii_digit()));
        if !is_core || !core.is_dir() {
            continue;
        }
        // The first core often has no online switch: it cannot be taken offline.
        if read_trimmed(&core.join("online")).is_some_and(|online| online != "1") {
            continue;
        }
        let name = if core.join("cpufreq").is_dir() {
            read_trimmed(&core.join("cpufreq/scaling_governor")).filter(|name| !name.is_empty()).unwrap_or("?".into())
        } else {
            "-".into()
        };
        *cores.entry(name).or_default() += 1;
    }
    let all: u32 = cores.values().sum();
    let nameless = cores.get("-").copied().unwrap_or(0) + cores.get("?").copied().unwrap_or(0);
    if cores.len() == 1 && cores.contains_key("-") {
        format!("governor none, the kernel scales no core's clock{NOT_POWERSAVE}")
    } else if all == 0 {
        "governor unknown: no core is described under the kernel's cpu folder".into()
    } else if nameless > 0 {
        format!("governor unknown: {nameless} of {all} cores name none")
    } else if let [(only, _)] = cores.iter().collect::<Vec<_>>().as_slice() {
        if *only == "powersave" { "governor powersave".into() } else { format!("governor {only}{NOT_POWERSAVE}") }
    } else {
        let named = cores.iter().map(|(name, count)| format!("{count} {name}")).collect::<Vec<_>>().join(", ");
        format!("governor mixed ({named} cores){NOT_POWERSAVE}")
    }
}

/// The firmware's power profile (ACPI's `platform_profile`, which sets how far a laptop's CPU may
/// boost and for how long) and whether the machine runs on its mains supply, as a stamp's `power`
/// line: on a laptop each moves CPU timings as the governor does. A machine whose firmware offers no
/// profile reads `profile none`, and one that describes no mains supply, such as a desktop or a
/// virtual machine, `no mains described`. A mains supply that does not say whether it is online,
/// while none says it is, is unknown, and refused.
pub fn power(sys: &Path) -> String {
    let profile = read_trimmed(&sys.join("firmware/acpi/platform_profile")).filter(|profile| !profile.is_empty());
    let mut supplies: Vec<PathBuf> = fs::read_dir(sys.join("class/power_supply"))
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).collect())
        .unwrap_or_default();
    supplies.sort();
    let mut supply = "no mains described";
    for folder in supplies {
        if read_trimmed(&folder.join("type")).as_deref() != Some("Mains") {
            continue;
        }
        match read_trimmed(&folder.join("online")).as_deref() {
            Some("1") => {
                supply = "on AC";
                break;
            }
            Some("0") if supply == "no mains described" => supply = "on battery",
            Some("0") => {}
            _ => supply = "unknown",
        }
    }
    if supply == "unknown" {
        "power unknown: a mains supply does not say whether it is online".into()
    } else {
        format!("power profile {}, {supply}", profile.as_deref().unwrap_or("none"))
    }
}

/// The CPU's model name, spaces collapsed, as a stamp's `cpu-model` value.
pub fn cpu_model() -> String {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = cpuinfo
        .lines()
        .filter(|line| line.starts_with("model name"))
        .filter_map(|line| line.split_once(": ").map(|(_, model)| model))
        .next_back()
        .unwrap_or("");
    model.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The machine's name, as `uname -n` gives it.
pub fn host() -> String {
    read_trimmed(Path::new("/proc/sys/kernel/hostname")).unwrap_or_default()
}

/// The load average over one, five and fifteen minutes, as `/proc/loadavg` gives them.
pub fn load_average() -> String {
    let loadavg = fs::read_to_string("/proc/loadavg").unwrap_or_default();
    loadavg.split_whitespace().take(3).collect::<Vec<_>>().join(" ")
}

/// How many of the busiest other processes a stamp names.
const BUSIEST: usize = 3;
/// How long the busiest processes are sampled over; the unit tests, which read no stamp's busiest,
/// take no time over it. They run in this binary, so a constant set for them is enough; the process
/// tests (measure-test.sh) run the built harness, and shorten the wait's sample through
/// `MORK_QUIET_SAMPLE` instead (wait.rs), as no constant can reach a binary built without `cfg(test)`.
const BUSIEST_SAMPLE: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 500 });

/// The fields of `/proc/<pid>/stat` after the command name, which may hold spaces and parentheses,
/// and the name itself.
fn process_stat(pid: u32) -> Option<(String, Vec<String>)> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let open = stat.find('(')?;
    let close = stat.rfind(") ")?;
    let fields = stat[close + 2..].split_whitespace().map(str::to_owned).collect();
    Some((stat[open + 1..close].to_owned(), fields))
}

/// A tick count from a `/proc` field; a field that is not one counts none.
fn ticks_field(fields: &[String], index: usize) -> u64 {
    fields.get(index).and_then(|field| field.parse().ok()).unwrap_or(0)
}

/// The CPU time of a process and of the children it has waited for, in clock ticks: utime, stime,
/// cutime and cstime, the 12th to 15th fields after the command name. `None` when there is no such
/// process.
pub fn process_ticks(pid: u32) -> Option<u64> {
    let (_, fields) = process_stat(pid)?;
    Some((11..=14).map(|index| ticks_field(&fields, index)).sum())
}

/// The process's parent, from the field after the state.
pub fn parent(pid: u32) -> Option<u32> {
    process_stat(pid)?.1.get(1)?.parse().ok()
}

/// The process's parent and the process group it is in, from one read of `/proc/<pid>/stat`.
pub fn parent_and_group(pid: u32) -> Option<(u32, u32)> {
    let (_, fields) = process_stat(pid)?;
    Some((fields.get(1)?.parse().ok()?, fields.get(2)?.parse().ok()?))
}

/// What the harness's own call has cost so far, in clock ticks, on behalf of the run `pid` measures:
/// the CPU time of every process from this one up to `pid`, which will count in the run's own once
/// the run has waited for them (cargo's, when the harness runs through `cargo run`, among them).
/// Nothing when `pid` is this process, whose own CPU time already holds it, or not one of its
/// ancestors.
pub fn call_cost(pid: u32) -> u64 {
    let mut chain = 0;
    let mut current = std::process::id();
    while current != pid {
        if current <= 1 {
            return 0;
        }
        chain += process_ticks(current).unwrap_or(0);
        let Some(up) = parent(current) else { return 0 };
        current = up;
    }
    chain
}

/// The machine's busy and idle CPU time since boot, in clock ticks, from `/proc/stat`'s first line:
/// user, nice, system, irq, softirq and steal are busy; idle and iowait are idle.
pub fn machine_ticks() -> (u64, u64) {
    let stat = fs::read_to_string("/proc/stat").unwrap_or_default();
    let fields: Vec<String> = stat
        .lines()
        .find(|line| line.starts_with("cpu "))
        .map(|line| line.split_whitespace().skip(1).map(str::to_owned).collect())
        .unwrap_or_default();
    let busy = [0, 1, 2, 5, 6, 7].iter().map(|&index| ticks_field(&fields, index)).sum();
    let idle = [3, 4].iter().map(|&index| ticks_field(&fields, index)).sum();
    (busy, idle)
}

/// The time now, in seconds since the epoch, to the nanosecond, as `date +%s.%N` gives it.
pub fn now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{}.{:09}", since.as_secs(), since.subsec_nanos())
}

/// The busiest processes other than this one over a short sample, as `<percent of one thread>%
/// <name>`, busiest first, `count` of them.
fn busiest(count: usize) -> Result<Vec<String>, Exit> {
    let me = std::process::id();
    let sample = || -> HashMap<u32, (String, u64)> {
        fs::read_dir("/proc")
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
                    .filter(|&pid| pid != me)
                    .filter_map(|pid| {
                        let (name, fields) = process_stat(pid)?;
                        Some((pid, (name, ticks_field(&fields, 11) + ticks_field(&fields, 12))))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let before = sample();
    let began = Instant::now();
    thread::sleep(BUSIEST_SAMPLE);
    let after = sample();
    let seconds = began.elapsed().as_secs_f64();
    let hz = ticks_f64(sys::ticks_per_second()?);
    let mut used: Vec<(f64, String)> = after
        .into_iter()
        .filter_map(|(pid, (name, ticks))| {
            let (_, earlier) = before.get(&pid)?;
            Some((100.0 * ticks_f64(ticks.saturating_sub(*earlier)) / hz / seconds, name))
        })
        .collect();
    used.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(used.into_iter().take(count).map(|(percent, name)| format!("{percent:.1}% {name}")).collect())
}

/// The lines a stamp holds for the load at `when` (before or after): the load average, and the
/// busiest processes other than the one measuring.
pub fn load(when: &str) -> Result<String, Exit> {
    let mut lines = format!("load-{when} {}\nbusiest-{when}", load_average());
    for (index, process) in busiest(BUSIEST)?.iter().enumerate() {
        let separator = if index > 0 { "," } else { "" };
        let _ = write!(lines, "{separator} {process}");
    }
    Ok(lines)
}

/// A tick count or a thread count as floating point, for shares and seconds. Neither comes near
/// 2^53, past which the conversion would round.
#[allow(clippy::cast_precision_loss)]
pub fn ticks_f64(count: u64) -> f64 {
    count as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up machine's folder, emptied first.
    fn machine(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("mork-harness-machine-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The governor line of made-up cores: each a governor's name, `none` for a core without
    /// frequency scaling, `blank` for one whose governor file is empty, `missing` for one without
    /// it, or `offline`.
    fn governed(name: &str, cores: &[&str]) -> String {
        let sys = machine(&format!("cpus-{name}"));
        let cpus = sys.join("devices/system/cpu");
        fs::create_dir_all(&cpus).unwrap();
        for (number, core) in cores.iter().enumerate() {
            let folder = cpus.join(format!("cpu{number}"));
            fs::create_dir_all(&folder).unwrap();
            match *core {
                "none" => {}
                "offline" => fs::write(folder.join("online"), "0\n").unwrap(),
                "missing" => fs::create_dir_all(folder.join("cpufreq")).unwrap(),
                "blank" => {
                    fs::create_dir_all(folder.join("cpufreq")).unwrap();
                    fs::write(folder.join("cpufreq/scaling_governor"), "").unwrap();
                }
                governor => {
                    fs::create_dir_all(folder.join("cpufreq")).unwrap();
                    fs::write(folder.join("cpufreq/scaling_governor"), format!("{governor}\n")).unwrap();
                }
            }
        }
        // A folder beside the cores that is not one.
        fs::create_dir_all(cpus.join("cpufreq")).unwrap();
        governor(&sys)
    }

    #[test]
    fn each_kind_of_governor_reads_as_the_stamp_says() {
        assert_eq!(governed("powersave", &["powersave", "powersave"]), "governor powersave");
        assert_eq!(
            governed("performance", &["performance", "performance"]),
            format!("governor performance{NOT_POWERSAVE}")
        );
        assert_eq!(
            governed("mixed", &["powersave", "performance", "performance"]),
            format!("governor mixed (2 performance, 1 powersave cores){NOT_POWERSAVE}")
        );
        assert_eq!(
            governed("none", &["none", "none"]),
            format!("governor none, the kernel scales no core's clock{NOT_POWERSAVE}")
        );
        assert_eq!(governed("offline", &["powersave", "offline", "powersave"]), "governor powersave");
        assert_eq!(governed("partly", &["powersave", "none", "powersave"]), "governor unknown: 1 of 3 cores name none");
        assert_eq!(governed("missing", &["powersave", "missing"]), "governor unknown: 1 of 2 cores name none");
        assert_eq!(governed("blank", &["powersave", "blank"]), "governor unknown: 1 of 2 cores name none");
        assert_eq!(governed("empty", &[]), "governor unknown: no core is described under the kernel's cpu folder");
    }

    /// The power line of made-up firmware and supplies: the profile is the firmware's, or `-` for
    /// none; each supply is `ac:<online>` for a mains supply, `ac:-` for one that does not say, or
    /// `battery`.
    fn powered(name: &str, profile: &str, supplies: &[&str]) -> String {
        let sys = machine(&format!("power-{name}"));
        fs::create_dir_all(sys.join("firmware/acpi")).unwrap();
        fs::create_dir_all(sys.join("class/power_supply")).unwrap();
        if profile != "-" {
            fs::write(sys.join("firmware/acpi/platform_profile"), format!("{profile}\n")).unwrap();
        }
        for (number, supply) in supplies.iter().enumerate() {
            let folder = sys.join(format!("class/power_supply/supply{number}"));
            fs::create_dir_all(&folder).unwrap();
            match supply.strip_prefix("ac:") {
                None => fs::write(folder.join("type"), "Battery\n").unwrap(),
                Some("-") => fs::write(folder.join("type"), "Mains\n").unwrap(),
                Some(online) => {
                    fs::write(folder.join("type"), "Mains\n").unwrap();
                    fs::write(folder.join("online"), format!("{online}\n")).unwrap();
                }
            }
        }
        power(&sys)
    }

    #[test]
    fn each_kind_of_power_reads_as_the_stamp_says() {
        assert_eq!(powered("laptop", "balanced", &["battery", "ac:1"]), "power profile balanced, on AC");
        assert_eq!(powered("unplugged", "performance", &["ac:0", "battery"]), "power profile performance, on battery");
        assert_eq!(powered("two-mains", "balanced", &["ac:0", "ac:1"]), "power profile balanced, on AC");
        assert_eq!(powered("desktop", "-", &[]), "power profile none, no mains described");
        assert_eq!(
            powered("unreadable", "balanced", &["ac:-"]),
            "power unknown: a mains supply does not say whether it is online"
        );
    }

    #[test]
    fn a_call_costs_nothing_for_itself_and_nothing_for_a_stranger() {
        assert_eq!(call_cost(std::process::id()), 0);
        // A pid above any the kernel hands out is no ancestor.
        assert_eq!(call_cost(u32::MAX), 0);
        // The parent is an ancestor: the chain up to it is this process alone.
        let me = process_ticks(std::process::id()).unwrap();
        let parent = parent(std::process::id()).unwrap();
        assert!(call_cost(parent) >= me);
    }
}
