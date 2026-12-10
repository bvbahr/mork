//! The machine a program runs on, as a play profile names it: which host, CPU and how many threads,
//! so that a number sent back from play is read beside the hardware it ran on. Read as the harness
//! reads them for a stamp (`tools/harness/src/machine.rs`), which links nothing of the workspace and
//! so reads them itself. `None` where the system does not say.

/// The machine's name, as `uname -n` gives it.
#[must_use]
pub fn host() -> Option<String> {
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname").ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// The CPU's model name, spaces collapsed.
#[must_use]
pub fn cpu_model() -> Option<String> {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    let model = cpuinfo
        .lines()
        .filter(|line| line.starts_with("model name"))
        .filter_map(|line| line.split_once(": ").map(|(_, model)| model))
        .next_back()?;
    Some(model.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|model| !model.is_empty())
}

/// The threads the machine runs at once.
#[must_use]
pub fn threads() -> Option<usize> {
    std::thread::available_parallelism().ok().map(std::num::NonZero::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn a_linux_machine_says_its_name_its_cpu_and_its_threads() {
        assert!(host().is_some_and(|host| !host.contains('\n')));
        assert!(cpu_model().is_some_and(|model| !model.contains("  ")));
        assert!(threads().is_some_and(|threads| threads > 0));
    }
}
