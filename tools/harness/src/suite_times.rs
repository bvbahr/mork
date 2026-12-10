//! The suite's growth, shown at every merge (D-XZPKTZAKR3B25SHE): the Rust tests' count and
//! test-seconds, the slowest tests, and the tests added and removed, against main. It is read from
//! the junit report nextest writes (.config/nextest.toml) and shown, not gated: one run's times are
//! noisy, so a test's time is held against the median of main's runs, and the reader judges.

use std::collections::BTreeMap;
use std::io::Write;

use crate::{Done, Exit};

/// How many of the slowest tests are shown, whatever their time.
const SLOWEST: usize = 10;

/// Past this a test is shown by name however many are slower: a test this long is where the suite's
/// time goes, and one more of them is what a merge should see.
const SLOW_SECONDS: f64 = 5.0;

/// The seconds each test took, by its name as nextest gives it: its binary, then its path.
type Times = BTreeMap<String, f64>;

/// The tests of a junit report and their seconds. Only what the report's `testcase` tags hold is read:
/// what they enclose (a failure's output) is text, whose markup is escaped.
fn read(report: &str) -> Result<Times, String> {
    let mut times = Times::new();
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
        if times.insert(test.clone(), seconds).is_some() {
            return Err(format!("{test} is reported twice"));
        }
    }
    Ok(times)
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
struct Main(Vec<Times>);

impl Main {
    /// A test's median seconds over the runs of main that ran it.
    fn seconds(&self, test: &str) -> Option<f64> {
        median(self.0.iter().filter_map(|run| run.get(test).copied()).collect())
    }

    /// The median of main's runs' test-seconds.
    fn total(&self) -> Option<f64> {
        median(self.0.iter().map(|run| run.values().sum()).collect())
    }

    /// The newest run of main, which tests were added and removed since.
    fn newest(&self) -> Option<&Times> {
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

/// Writes the summary of `run` against `main`'s runs, newest first, as Markdown, which reads on a
/// terminal and in CI's job summary alike.
fn summary(run: &Times, main: &Main, out: &mut dyn Write) -> Done {
    let total: f64 = run.values().sum();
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

    let mut slowest: Vec<(&String, f64)> = run.iter().map(|(test, seconds)| (test, *seconds)).collect();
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
            let main_seconds = against.map_or_else(String::new, |main| format!("{main:.1}"));
            writeln!(out, "| {test} | {seconds:.1} | {main_seconds} | {} |", change(*seconds, against))?;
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
                for (test, seconds) in tests {
                    writeln!(out, "| {test} | {seconds:.1} |")?;
                }
            }
        }
    }
    Ok(())
}

/// Shows the run's junit report `run` against main's, `main` newest first.
pub fn show(run: &str, main: &[String], out: &mut dyn Write) -> Done {
    let read = |report: &str| read(report).map_err(|why| Exit::fail(format!("suite-times: {why}")));
    let main = Main(main.iter().map(|report| read(report)).collect::<Result<_, _>>()?);
    summary(&read(run)?, &main, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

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
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"{}\">\n\
             <testsuite name=\"mork-server::world\">\n{cases}</testsuite>\n</testsuites>\n",
            tests.len()
        )
    }

    fn shown(run: &str, main: &[String]) -> String {
        let mut out = Vec::new();
        show(run, main, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_report_reads_as_its_tests_and_their_seconds() {
        let report = "<testsuites><testsuite name=\"a\">\
                      <testcase name=\"dig::a_&lt;b&gt;_&amp;_&#x41;&#66;\" classname='mork-server::world' time=\"1.5\"/>\
                      <testcase name=\"b\" classname=\"mork-core\" time=\"0.25\" ><system-out>&lt;testcase \
                      name=\"c\"</system-out></testcase><testcases-not-a-tag/></testsuite></testsuites>";
        let times = read(report).unwrap();
        assert_eq!(times.len(), 2, "{times:?}");
        assert_eq!(times["mork-server::world dig::a_<b>_&_AB"], 1.5);
        assert_eq!(times["mork-core b"], 0.25);
        assert_eq!(read("<testcase name=\"a\" classname=\"b\"/>"), Err("a testcase has no time".to_owned()));
        assert!(
            read("<testcase name=\"a\" classname=\"b\" time=\"1\"/><testcase name=\"a\" classname=\"b\" time=\"2\"/>")
                .is_err()
        );
        assert!(read("<testcase name=\"&bogus;\" classname=\"b\" time=\"1\"/>").is_err());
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
        let said = shown(&report(&run), &main);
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
    }

    #[test]
    fn every_test_over_five_seconds_shows_past_the_ten_slowest() {
        let names: Vec<String> = (0..12).map(|n| format!("slow{n:02}")).collect();
        let run: Vec<(&str, &str, f64)> = names.iter().map(|name| ("w", name.as_str(), 6.0)).collect();
        let said = shown(&report(&run), &[]);
        assert!(said.contains("No run of main to hold this one against."), "{said}");
        assert!(said.contains("12 tests, 72.0 test-seconds."), "{said}");
        assert_eq!(said.matches("| w slow").count(), 12, "{said}");
        assert!(!said.contains("added"), "{said}");
    }
}
