//! The figure lines a test prints and the measured scenarios read: the one place both agree on.

use std::collections::BTreeMap;

/// A figure as a run gives it: a value in a unit, as the world scenario prints one (`figure <name>
/// <value> <unit>`, test-support's `wall::report`), or a drawn part's KPI read from its client's log.
/// A span the run times once is in seconds (`scenarios::ONCE`), and a statistic over samples in microseconds,
/// which is how the comparison tells one from the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub value: f64,
    pub unit: String,
}

pub type Figures = BTreeMap<String, Measured>;

/// What the world scenario prints for a check of its own that failed (`support::world::Checks`): a
/// run that did not do what it measures, so its figures are not the scenario's.
const CHECK_FAILED: &str = "check failed: ";

/// The world scenario's figures, from its log; refused, saying which, for a check the scenario says
/// failed, a `figure` line that does not read, a value that is not a finite number of zero or more,
/// or a figure printed twice.
pub fn world_figures(log: &str) -> Result<Figures, String> {
    let failed: Vec<&str> = log.lines().filter_map(|line| line.strip_prefix(CHECK_FAILED)).collect();
    if !failed.is_empty() {
        return Err(format!("the world scenario's checks failed: {}", failed.join("; ")));
    }
    let mut figures = Figures::new();
    for line in log.lines().filter(|line| line.starts_with("figure ")) {
        let broken = || format!("a figure line does not read: {line}");
        let words: Vec<&str> = line.split_whitespace().collect();
        let [_, name, value, unit] = words[..] else { return Err(broken()) };
        let value: f64 = value.parse().map_err(|_| broken())?;
        if !value.is_finite() || value < 0.0 {
            return Err(broken());
        }
        if figures.insert(name.to_owned(), Measured { value, unit: unit.to_owned() }).is_some() {
            return Err(format!("the figure {name} is printed twice"));
        }
    }
    if figures.contains_key("predict_build.ticks")
        && !figures.get("predict_build.judged_landed").is_some_and(|f| f.value > 0.0)
    {
        return Err("the predict_build timed window had no predicted build".into());
    }
    Ok(figures)
}
