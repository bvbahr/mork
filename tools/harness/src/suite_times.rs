//! The suite's growth, shown at every merge (D-XZPKTZAKR3B25SHE): the Rust tests' count and
//! test-seconds, the slowest tests, the tests added and removed, and the phases of the tests that
//! report them, against main. It is read from the junit report nextest writes (.config/nextest.toml)
//! and shown, not gated: one run's times are noisy, so a test's time is held against the median of
//! main's runs, and the reader judges. The one gate is on the tests held to a target pinned in a
//! tracked file (`hold`, `.config/test-targets.txt`), so that the phases added to them cannot
//! drift their time up merge by merge.

use std::collections::BTreeMap;
use std::io::Write;

use crate::{Done, Exit};

/// How many of the slowest tests are shown, whatever their time.
const SLOWEST: usize = 10;

/// Past this a test is shown by name however many are slower: a test this long is where the suite's
/// time goes, and one more of them is what a merge should see.
const SLOW_SECONDS: f64 = 5.0;

/// A test with a target is named once its time passes this share of main's median, which gates
/// nothing: the slow growth its pinned target only stops at the end shows on the way.
const OVER_MEDIAN: f64 = 1.2;

/// A test of a run: its seconds, and its phases' in the order it ran them, from the
/// `figure phase.<name>.seconds` lines of its output, which the report keeps for the tests whose
/// nextest override says so.
#[derive(Debug, Default, PartialEq)]
struct Case {
    seconds: f64,
    phases: Vec<(String, f64)>,
}

/// The tests of a run by their name as nextest gives it: their binary, then their path.
type Run = BTreeMap<String, Case>;

/// The tests of a junit report. Only what the report's `testcase` tags hold is read, and the phase
/// lines of a test's kept output: what else the tags enclose (a failure's output) is text, whose markup
/// is escaped.
fn read(report: &str) -> Result<Run, String> {
    let mut run = Run::new();
    for tag in report.split("<testcase").skip(1).filter(|rest| rest.starts_with(char::is_whitespace)) {
        let attributes = attributes(tag)?;
        let attribute = |name: &str| {
            attributes
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.as_str())
                .ok_or_else(|| format!("a testcase has no {name}"))
        };
        let test = format!("{} {}", attribute("classname")?, attribute("name")?);
        let seconds = attribute("time")?.parse().map_err(|_| format!("{test}'s time is not a number"))?;
        let phases = phases(tag).map_err(|why| format!("{test}: {why}"))?;
        if run.insert(test.clone(), Case { seconds, phases }).is_some() {
            return Err(format!("{test} is reported twice"));
        }
    }
    Ok(run)
}

/// The phases a test's kept output reports, `figure phase.<name>.seconds <seconds> s` a line, as
/// test-support's `report` prints them. A phase's name is a word of the test's, which holds no markup.
fn phases(tag: &str) -> Result<Vec<(String, f64)>, String> {
    let Some((_, output)) = tag.split_once("<system-out>") else { return Ok(Vec::new()) };
    let output = output.split_once("</system-out>").map_or(output, |(output, _)| output);
    let mut phases = Vec::new();
    for line in output.lines() {
        let Some(figure) = line.trim().strip_prefix("figure phase.") else { continue };
        let (name, value) = figure
            .split_once(".seconds ")
            .and_then(|(name, rest)| Some((name, rest.strip_suffix(" s")?)))
            .ok_or_else(|| format!("the phase line `{line}` is not `figure phase.<name>.seconds <seconds> s`"))?;
        let seconds = value.parse().map_err(|_| format!("phase {name}'s seconds are not a number"))?;
        phases.push((name.to_owned(), seconds));
    }
    Ok(phases)
}

/// The attributes of a tag, from just after its name to its end, their values unescaped.
fn attributes(tag: &str) -> Result<Vec<(&str, String)>, String> {
    let mut rest = tag;
    let mut attributes = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with('>') || rest.starts_with("/>") {
            return Ok(attributes);
        }
        let (name, after) = rest.split_once('=').ok_or("a testcase tag does not end")?;
        let quote = after.chars().next().filter(|quote| *quote == '"' || *quote == '\'');
        let quote = quote.ok_or_else(|| format!("the attribute {} is not quoted", name.trim()))?;
        let (value, after) = after[1..].split_once(quote).ok_or("an attribute's value does not end")?;
        attributes.push((name.trim(), unescape(value)?));
        rest = after;
    }
}

/// An attribute's value with XML's references replaced by what they stand for.
fn unescape(value: &str) -> Result<String, String> {
    let mut text = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        text.push_str(&rest[..at]);
        let (reference, after) = rest[at + 1..].split_once(';').ok_or("a reference does not end")?;
        let character = match reference {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => reference
                .strip_prefix("#x")
                .map_or_else(
                    || reference.strip_prefix('#').and_then(|code| code.parse().ok()),
                    |code| u32::from_str_radix(code, 16).ok(),
                )
                .and_then(char::from_u32),
        };
        text.push(character.ok_or_else(|| format!("&{reference}; stands for nothing"))?);
        rest = after;
    }
    text.push_str(rest);
    Ok(text)
}

/// The pinned targets (.config/test-targets.txt), in the file's order: a line is blank, a comment
/// (`#`), or a test as nextest names it, its binary then its path, and its target in seconds.
fn targets(file: &str) -> Result<Vec<(String, f64)>, String> {
    let mut targets: Vec<(String, f64)> = Vec::new();
    for (number, line) in file.lines().enumerate().map(|(index, line)| (index + 1, line.trim())) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let form = || format!("line {number}: `{line}` is not `<binary> <test> <seconds>`");
        let [binary, test, seconds] = line.split_whitespace().collect::<Vec<_>>()[..] else { return Err(form()) };
        let seconds = seconds.parse::<f64>().ok().filter(|seconds| *seconds > 0.0).ok_or_else(form)?;
        let test = format!("{binary} {test}");
        if targets.iter().any(|(listed, _)| *listed == test) {
            return Err(format!("line {number}: {test} is listed twice"));
        }
        targets.push((test, seconds));
    }
    Ok(targets)
}

/// The median, which one slow run of main moves less than it would a mean.
fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => None,
        count if count % 2 == 1 => Some(values[middle]),
        _ => Some(f64::midpoint(values[middle - 1], values[middle])),
    }
}

/// Main's runs, newest first: what the run is held against.
struct Main(Vec<Run>);

impl Main {
    /// A test's median seconds over the runs of main that ran it.
    fn seconds(&self, test: &str) -> Option<f64> {
        median(self.0.iter().filter_map(|run| run.get(test)).map(|case| case.seconds).collect())
    }

    /// A phase's median seconds over the runs of main whose test reported it.
    fn phase(&self, test: &str, phase: &str) -> Option<f64> {
        let reported = self.0.iter().filter_map(|run| run.get(test));
        let seconds = reported.filter_map(|case| case.phases.iter().find(|(name, _)| name == phase));
        median(seconds.map(|(_, seconds)| *seconds).collect())
    }

    /// The median of main's runs' test-seconds.
    fn total(&self) -> Option<f64> {
        median(self.0.iter().map(|run| run.values().map(|case| case.seconds).sum()).collect())
    }

    /// The newest run of main, which tests were added and removed since.
    fn newest(&self) -> Option<&Run> {
        self.0.first()
    }
}

/// A row's figure against main's: the change, or what main lacks.
fn change(now: f64, main: Option<f64>) -> String {
    main.map_or_else(|| "new".to_owned(), |main| seconds_change(now - main))
}

/// A change in seconds to a tenth, signed; one that rounds to nothing reads +0.0, not -0.0.
fn seconds_change(change: f64) -> String {
    format!("{:+.1}", (change * 10.0).round() / 10.0 + 0.0)
}

/// Main's median as a column: blank when main has none.
fn main_column(main: Option<f64>) -> String {
    main.map_or_else(String::new, |main| format!("{main:.1}"))
}

/// Writes the summary of `run` against `main`'s runs, newest first, and the tests with a target
/// against theirs, as Markdown, which reads on a terminal and in CI's job summary alike.
fn summary(run: &Run, main: &Main, targets: &[(String, f64)], out: &mut dyn Write) -> Done {
    let total: f64 = run.values().map(|case| case.seconds).sum();
    writeln!(out, "### The Rust tests' times\n")?;
    if let Some(newest) = main.newest() {
        writeln!(
            out,
            "Against main: its newest run for the tests' count and the tests added and removed, the median of its \
             last {} for times. A branch behind main shows main's newer tests as removed.\n",
            main.0.len()
        )?;
        writeln!(out, "| | this run | main | change |\n|---|---|---|---|")?;
        #[allow(clippy::cast_precision_loss)] // a count of tests
        let count_change = run.len() as f64 - newest.len() as f64;
        writeln!(out, "| tests | {} | {} | {count_change:+} |", run.len(), newest.len())?;
        let main_total = main.total().unwrap_or_default();
        writeln!(out, "| test-seconds | {total:.1} | {main_total:.1} | {} |\n", seconds_change(total - main_total))?;
    } else {
        writeln!(out, "No run of main to hold this one against.\n")?;
        writeln!(out, "{} tests, {total:.1} test-seconds.\n", run.len())?;
    }

    if !targets.is_empty() {
        writeln!(
            out,
            "The tests held to a pinned target (.config/test-targets.txt), which CI gates, and named past \
             {OVER_MEDIAN} × main's median, which it does not:\n"
        )?;
        writeln!(out, "| test | s | target | main | |\n|---|---|---|---|---|")?;
        for (test, target) in targets {
            let against = main.seconds(test);
            let Some(case) = run.get(test) else {
                writeln!(out, "| {test} | | {target:.1} | {} | not run |", main_column(against))?;
                continue;
            };
            let said = if case.seconds > *target {
                "over its target"
            } else if against.is_some_and(|main| case.seconds > OVER_MEDIAN * main) {
                "over main's median"
            } else {
                ""
            };
            writeln!(out, "| {test} | {:.1} | {target:.1} | {} | {said} |", case.seconds, main_column(against))?;
        }
        writeln!(out)?;
    }

    for (test, case) in run.iter().filter(|(_, case)| !case.phases.is_empty()) {
        writeln!(out, "The phases of {test}:\n\n| phase | s | main | change |\n|---|---|---|---|")?;
        for (phase, seconds) in &case.phases {
            let against = main.phase(test, phase);
            writeln!(out, "| {phase} | {seconds:.1} | {} | {} |", main_column(against), change(*seconds, against))?;
        }
        writeln!(out)?;
    }

    let mut slowest: Vec<(&String, f64)> = run.iter().map(|(test, case)| (test, case.seconds)).collect();
    slowest.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let shown = slowest
        .iter()
        .enumerate()
        .take_while(|(rank, (_, seconds))| *rank < SLOWEST || *seconds > SLOW_SECONDS)
        .map(|(_, row)| row);
    writeln!(out, "The {SLOWEST} slowest tests, and every other over {SLOW_SECONDS} s:\n")?;
    if main.newest().is_some() {
        writeln!(out, "| test | s | main | change |\n|---|---|---|---|")?;
        for (test, seconds) in shown {
            let against = main.seconds(test);
            writeln!(out, "| {test} | {seconds:.1} | {} | {} |", main_column(against), change(*seconds, against))?;
        }
    } else {
        writeln!(out, "| test | s |\n|---|---|")?;
        for (test, seconds) in shown {
            writeln!(out, "| {test} | {seconds:.1} |")?;
        }
    }

    if let Some(newest) = main.newest() {
        let added: Vec<_> = run.iter().filter(|(test, _)| !newest.contains_key(*test)).collect();
        let removed: Vec<_> = newest.iter().filter(|(test, _)| !run.contains_key(*test)).collect();
        for (what, tests) in [("added", added), ("removed", removed)] {
            if tests.is_empty() {
                writeln!(out, "\nNo test {what}.")?;
            } else {
                writeln!(out, "\n| {what} | s |\n|---|---|")?;
                for (test, case) in tests {
                    writeln!(out, "| {test} | {:.1} |", case.seconds)?;
                }
            }
        }
    }
    Ok(())
}

/// Fails unless every test with a target ran within it: a test the run lacks fails too, as a target
/// left behind by a rename would otherwise gate nothing.
fn within(run: &Run, targets: &[(String, f64)], out: &mut dyn Write) -> Done {
    let mut missed = Vec::new();
    for (test, target) in targets {
        match run.get(test) {
            None => missed.push(format!("{test} did not run")),
            Some(case) if case.seconds > *target => {
                missed.push(format!("{test} took {:.1} s, over its target of {target:.1} s", case.seconds));
            }
            Some(case) => writeln!(out, "{test}: {:.1} s, within its target of {target:.1} s", case.seconds)?,
        }
    }
    if missed.is_empty() {
        Ok(())
    } else {
        Err(Exit::fail(format!(
            "suite-targets: {}; split the phase that grew into a sibling test, or move the target in a reviewed \
             commit that gives its reason",
            missed.join("; ")
        )))
    }
}

/// A report or the targets file that does not read, as `command` says it.
fn fail(command: &'static str) -> impl Fn(String) -> Exit {
    move |why| Exit::fail(format!("{command}: {why}"))
}

/// Shows the run's junit report `run`, and the tests of the targets file `targets` against theirs,
/// against main's reports `main`, newest first.
pub fn show(targets_file: &str, run: &str, main: &[String], out: &mut dyn Write) -> Done {
    let fail = fail("suite-times");
    let main = Main(main.iter().map(|report| read(report)).collect::<Result<_, _>>().map_err(&fail)?);
    summary(&read(run).map_err(&fail)?, &main, &targets(targets_file).map_err(&fail)?, out)
}

/// Fails unless each test of the targets file `targets` ran within its target in the junit report
/// `run`.
pub fn hold(targets_file: &str, run: &str, out: &mut dyn Write) -> Done {
    let fail = fail("suite-targets");
    within(&read(run).map_err(&fail)?, &targets(targets_file).map_err(&fail)?, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    // Only the form used for exact mork-server overrides: one test or a union of exact names.
    fn exact_server_tests(entry: &toml::Value) -> Option<(&str, BTreeSet<&str>)> {
        let filter = entry["filter"].as_str().expect("filter");
        let (binary, tests) = filter.split_once('&')?;
        let binary = binary.trim().strip_prefix("binary_id(mork-server::")?.strip_suffix(')')?;
        let tests = tests.trim();
        let names = match tests.strip_prefix('(') {
            Some(union) => union.strip_suffix(')').expect("test union"),
            None => tests,
        };
        let names = names
            .split('|')
            .map(|s| s.trim().strip_prefix("test(=").and_then(|s| s.strip_suffix(')')).expect("exact test"))
            .collect();
        Some((binary, names))
    }

    /// nextest accepts a filter that selects nothing. The ledger is held to the live test list by
    /// `harness ledger`, and CI holds the targets to the run; tie the overrides to those same names.
    #[test]
    fn the_world_group_runs_the_targeted_tests_and_keeps_their_phases() {
        let config: toml::Table = include_str!("../../../.config/nextest.toml").parse().expect("nextest config");
        let ledger = include_str!("../../../server/tests/servers.txt");
        let listed = |key: &str| ledger.lines().any(|line| line.split_whitespace().next() == Some(key));
        let held = targets(include_str!("../../../.config/test-targets.txt")).expect("checkout targets");
        let mut world_targeted = BTreeSet::new();
        for (test, _) in &held {
            let (binary, name) = test
                .strip_prefix("mork-server::")
                .and_then(|rest| rest.split_once(' '))
                .unwrap_or_else(|| panic!("unexpected target {test}"));
            let key = format!("{binary}::{name}");
            assert!(listed(&key), "{key} not listed");
            if binary == "world" {
                world_targeted.insert(name);
            }
        }
        let profiles = &config["profile"];
        let overrides = |profile: &str| profiles[profile]["overrides"].as_array().expect("overrides").iter();
        for profile in ["default", "suite"] {
            for entry in overrides(profile) {
                if let Some((binary, names)) = exact_server_tests(entry) {
                    for name in names {
                        let key = format!("{binary}::{name}");
                        assert!(listed(&key), "{profile} override names unlisted test {key}");
                    }
                }
            }
        }
        let group = overrides("default")
            .find(|s| s.get("test-group").and_then(toml::Value::as_str) == Some("world"))
            .expect("world group");
        assert!(world_targeted.contains("viewer"));
        assert_eq!(exact_server_tests(group), Some(("world", world_targeted)));
        assert_eq!(group["junit"]["store-success-output"].as_bool(), Some(true));
        let viewer = overrides("suite")
            .find(|s| exact_server_tests(s) == Some(("world", BTreeSet::from(["viewer"]))))
            .expect("viewer override");
        let threads = profiles["suite"]["test-threads"].as_integer().expect("suite parallelism");
        let required = viewer.get("threads-required").and_then(toml::Value::as_integer);
        assert_eq!(required, Some(threads - 1), "leave one place beside viewer");
    }

    /// A report as nextest writes one: a passed test's tag closes itself, a failed one's encloses its
    /// output, whose markup is escaped.
    fn report(tests: &[(&str, &str, f64)]) -> String {
        let mut cases = String::new();
        for (binary, name, seconds) in tests {
            writeln!(
                cases,
                "<testcase name=\"{name}\" classname=\"{binary}\" timestamp=\"2026-12-10T18:32:33+01:00\" \
                 time=\"{seconds}\"><failure type=\"test failure\">&lt;testcase name=&quot;not one&quot;&gt;\
                 </failure></testcase>"
            )
            .unwrap();
        }
        wrap(&cases, tests.len())
    }

    /// A report of one passed test whose output nextest kept, with its phases' lines.
    fn with_phases(name: &str, seconds: f64, phases: &[(&str, f64)]) -> String {
        let mut output = String::from("running 1 test\nfigure join.slowest 0.5 s\n");
        for (phase, seconds) in phases {
            writeln!(output, "figure phase.{phase}.seconds {seconds} s").unwrap();
        }
        let case = format!(
            "<testcase name=\"{name}\" classname=\"w\" time=\"{seconds}\">\n<system-out>\n{output}test {name} ... ok\n\
             </system-out>\n<system-err></system-err>\n</testcase>\n"
        );
        wrap(&case, 1)
    }

    fn wrap(cases: &str, count: usize) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"{count}\">\n\
             <testsuite name=\"mork-server::world\">\n{cases}</testsuite>\n</testsuites>\n"
        )
    }

    fn shown(targets: &str, run: &str, main: &[String]) -> String {
        let mut out = Vec::new();
        show(targets, run, main, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_report_reads_as_its_tests_and_their_seconds() {
        let report = "<testsuites><testsuite name=\"a\">\
                      <testcase name=\"dig::a_&lt;b&gt;_&amp;_&#x41;&#66;\" classname='mork-server::world' time=\"1.5\"/>\
                      <testcase name=\"b\" classname=\"mork-core\" time=\"0.25\" ><system-out>&lt;testcase \
                      name=\"c\"</system-out></testcase><testcases-not-a-tag/></testsuite></testsuites>";
        let run = read(report).unwrap();
        assert_eq!(run.len(), 2, "{run:?}");
        assert_eq!(run["mork-server::world dig::a_<b>_&_AB"].seconds, 1.5);
        assert_eq!(run["mork-core b"], Case { seconds: 0.25, phases: Vec::new() });
        assert_eq!(read("<testcase name=\"a\" classname=\"b\"/>"), Err("a testcase has no time".to_owned()));
        assert!(
            read("<testcase name=\"a\" classname=\"b\" time=\"1\"/><testcase name=\"a\" classname=\"b\" time=\"2\"/>")
                .is_err()
        );
        assert!(read("<testcase name=\"&bogus;\" classname=\"b\" time=\"1\"/>").is_err());
    }

    #[test]
    fn a_test_s_kept_output_reads_as_its_phases_in_order() {
        let run = read(&with_phases("crowd", 20.0, &[("join", 0.5), ("walk", 10.25)])).unwrap();
        assert_eq!(run["w crowd"].phases, [("join".to_owned(), 0.5), ("walk".to_owned(), 10.25)]);
        let broken = with_phases("crowd", 20.0, &[]).replace("join.slowest", "phase.join.seconds x");
        assert!(read(&broken).is_err(), "a phase line whose seconds are not a number");
    }

    #[test]
    fn a_targets_file_reads_as_its_tests_in_order() {
        let file = "# why\n\nmork-server::world crowd 31.5\nmork-server::world viewer 12\n";
        let read = targets(file).unwrap();
        assert_eq!(
            read,
            [("mork-server::world crowd".to_owned(), 31.5), ("mork-server::world viewer".to_owned(), 12.0)]
        );
        for broken in ["w crowd", "w crowd 3 s", "w crowd x", "w crowd 0", "w crowd 1\nw crowd 2"] {
            assert!(targets(broken).is_err(), "{broken}");
        }
    }

    #[test]
    fn the_median_is_the_middle_or_the_mean_of_the_two_there() {
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![4.0, 1.0, 3.0, 2.0]), Some(2.5));
    }

    #[test]
    fn a_change_that_rounds_to_nothing_has_no_sign_of_its_own() {
        assert_eq!(seconds_change(-0.04), "+0.0");
        assert_eq!(seconds_change(-0.06), "-0.1");
        assert_eq!(seconds_change(1.25), "+1.3");
    }

    #[test]
    fn a_run_shows_against_main_its_count_seconds_slowest_and_the_tests_added_and_removed() {
        let main = [
            report(&[("w", "join", 10.0), ("w", "walk", 6.0), ("w", "gone", 1.0)]),
            report(&[("w", "join", 12.0), ("w", "walk", 6.0)]),
            report(&[("w", "join", 20.0), ("w", "walk", 6.0)]),
        ];
        let mut run: Vec<(&str, &str, f64)> = vec![("w", "join", 13.0), ("w", "walk", 5.5), ("w", "new", 2.0)];
        let quick: Vec<String> = (0..10).map(|n| format!("quick{n}")).collect();
        run.extend(quick.iter().map(|name| ("w", name.as_str(), 0.1)));
        let said = shown("", &report(&run), &main);
        assert!(said.contains("| tests | 13 | 3 | +10 |"), "{said}");
        // Main's test-seconds: 17, 18 and 26, so 18; this run's: 13 + 5.5 + 2 + 10 × 0.1.
        assert!(said.contains("| test-seconds | 21.5 | 18.0 | +3.5 |"), "{said}");
        assert!(said.contains("| w join | 13.0 | 12.0 | +1.0 |"), "{said}");
        assert!(said.contains("| w new | 2.0 |  | new |"), "{said}");
        // The ten slowest are join, walk, new and seven quick ones; no other is over 5 s, so the last three
        // quick ones are not among them, though all ten are added.
        let (slowest, added) = said.split_once("| added |").unwrap();
        assert_eq!(slowest.matches("| w quick").count(), 7, "{said}");
        assert_eq!(added.matches("| w quick").count(), 10, "{said}");
        assert!(said.contains("| added | s |\n|---|---|\n| w new | 2.0 |\n| w quick0 |"), "{said}");
        assert!(said.contains("| removed | s |\n|---|---|\n| w gone | 1.0 |\n"), "{said}");
        assert!(!said.contains("pinned target"), "{said}");
    }

    #[test]
    fn every_test_over_five_seconds_shows_past_the_ten_slowest() {
        let names: Vec<String> = (0..12).map(|n| format!("slow{n:02}")).collect();
        let run: Vec<(&str, &str, f64)> = names.iter().map(|name| ("w", name.as_str(), 6.0)).collect();
        let said = shown("", &report(&run), &[]);
        assert!(said.contains("No run of main to hold this one against."), "{said}");
        assert!(said.contains("12 tests, 72.0 test-seconds."), "{said}");
        assert_eq!(said.matches("| w slow").count(), 12, "{said}");
        assert!(!said.contains("added"), "{said}");
    }

    #[test]
    fn a_test_with_a_target_shows_against_it_and_main_with_its_phases() {
        let main = [
            with_phases("crowd", 10.0, &[("join", 1.0), ("walk", 8.0)]),
            with_phases("crowd", 12.0, &[("join", 3.0), ("walk", 8.0)]),
        ];
        let targets = "w crowd 15\nw viewer 5\n";
        let said = shown(targets, &with_phases("crowd", 14.0, &[("join", 2.0), ("walk", 9.0), ("leave", 0.5)]), &main);
        // Main's median of crowd is 11, so 14 is past 1.2 × that and within its target of 15.
        assert!(said.contains("| w crowd | 14.0 | 15.0 | 11.0 | over main's median |"), "{said}");
        assert!(said.contains("| w viewer | | 5.0 |  | not run |"), "{said}");
        assert!(said.contains("The phases of w crowd:"), "{said}");
        assert!(
            said.contains("| join | 2.0 | 2.0 | +0.0 |\n| walk | 9.0 | 8.0 | +1.0 |\n| leave | 0.5 |  | new |"),
            "{said}"
        );
        let over = shown(targets, &with_phases("crowd", 16.0, &[]), &main);
        assert!(over.contains("| w crowd | 16.0 | 15.0 | 11.0 | over its target |"), "{over}");
    }

    #[test]
    fn the_targets_hold_only_when_every_test_with_one_ran_within_it() {
        let run = report(&[("w", "crowd", 14.0), ("w", "viewer", 5.0)]);
        let mut out = Vec::new();
        assert!(hold("w crowd 15\nw viewer 5\n", &run, &mut out).is_ok(), "a test at its target is within it");
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("w crowd: 14.0 s, within its target of 15.0 s"), "{said}");
        for (targets, why) in [
            ("w crowd 13.5\n", "w crowd took 14.0 s, over its target of 13.5 s"),
            ("w crowd 15\nw gone 5\n", "w gone did not run"),
        ] {
            let missed = hold(targets, &run, &mut Vec::new()).unwrap_err();
            assert!(missed.said.as_deref().is_some_and(|said| said.contains(why)), "{missed:?}");
        }
    }
}
