//! The client's timing lines, as its reports print them (client/src/report.c) and a play profile holds
//! them (capi/src/timings.rs `TimingLine`): the timings the core names, a line's summary, and what a
//! reader says of a line that does not read. A rung run's logs (trial/logs.rs) and a play profile
//! (profile.rs) are read by these, so the two readers cannot part on a line's shape.

/// The timings the client prints, by the names the core gives them (capi/src/timings.rs `name`); a
/// budget on any other is refused (trial/plan.rs), and so is a profile's column, so a misspelt or
/// renamed one never reads as a figure not given.
pub const TIMINGS: [&str; 28] = [
    "pump",
    "worker-job",
    "worker-latency",
    "frame",
    "frame-interval",
    "visit",
    "draw",
    "gpu",
    "actors-pump",
    "actors-script",
    "gpu-actors",
    "gpu-upload",
    "gpu-terrain",
    "mesh-job",
    "terrain-upload",
    "ui",
    "ui-script",
    "column-job",
    "edit-shown",
    "light-job",
    "terrain-pages",
    "terrain-cull",
    "actors-upload",
    "cone-job",
    "gpu-plants",
    "gpu-land",
    "gpu-window",
    "gpu-sky",
];

/// A timing's place in `TIMINGS`; `name` must be one, as a name the code holds is.
pub fn place(name: &str) -> usize {
    TIMINGS.iter().position(|known| *known == name).unwrap_or_else(|| panic!("'{name}' is no timing in TIMINGS"))
}

/// A timing's summary: each percentile as the bounds of its bucket, in microseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    pub p50: [u64; 2],
    pub p95: [u64; 2],
    pub p99: [u64; 2],
    pub max: u64,
    pub mean: u64,
    pub counted: u64,
}

/// What a reader says of a line of a kind it knows that does not read as that kind: a broken
/// instrument.
pub fn broken(line: &str) -> String {
    format!("the line '{line}' does not read as its kind")
}

/// `p50 12..13` and its like: the bounds after the word.
fn bounds(words: &[&str], word: &str) -> Option<[u64; 2]> {
    let at = words.iter().position(|said| *said == word)?;
    let (low, high) = words.get(at + 1)?.split_once("..")?;
    Some([low.parse().ok()?, high.parse().ok()?])
}

/// The number after the word.
fn after(words: &[&str], word: &str) -> Option<u64> {
    let at = words.iter().position(|said| *said == word)?;
    words.get(at + 1)?.parse().ok()
}

/// A summary as the core prints one: `p50 <l>..<h> p95 <l>..<h> p99 <l>..<h> max <n> mean <n> us, <n>
/// counted`, and nothing after.
pub fn summary(text: &str) -> Option<Timing> {
    let words: Vec<&str> = text.split_whitespace().collect();
    (words.len() == 13 && words[12] == "counted").then_some(())?;
    Some(Timing {
        p50: bounds(&words, "p50")?,
        p95: bounds(&words, "p95")?,
        p99: bounds(&words, "p99")?,
        max: after(&words, "max")?,
        mean: after(&words, "mean")?,
        counted: words[11].parse().ok()?,
    })
}

/// `timing <name> [<clock>]: <summary>`: the name, the clock and the summary.
pub fn timing(line: &str) -> Option<(&str, &str, Timing)> {
    let (name, rest) = line.strip_prefix("timing ")?.split_once(" [")?;
    let (clock, figures) = rest.split_once("]: ")?;
    Some((name, clock, summary(figures)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The timings are the ones the core names, read from its own list, so a timing added or renamed
    /// there is one here too.
    #[test]
    fn the_timings_known_are_the_ones_the_core_names() {
        let source =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../capi/src/timings.rs")).unwrap();
        let body = &source[source.find("pub const fn name(self)").unwrap()..];
        let body = &body[..body.find("\n    }\n").unwrap()];
        let named: Vec<&str> =
            body.lines().filter_map(|line| line.split_once("=> \"")?.1.strip_suffix("\",")).collect();
        assert_eq!(named, TIMINGS);
    }

    #[test]
    fn a_timing_line_reads_as_its_name_clock_and_summary() {
        let line = "timing gpu [gpu timer]: p50 9000..9500 p95 11000..11500 p99 12000..12500 max 13000 mean 9100 us, \
                    1490 counted";
        let (name, clock, summary) = timing(line).unwrap();
        assert_eq!((name, clock, summary.p99, summary.counted), ("gpu", "gpu timer", [12_000, 12_500], 1490));
        assert_eq!(timing(&line.replace(", 1490 counted", "")), None);
    }

    #[test]
    #[should_panic(expected = "'gpus' is no timing in TIMINGS")]
    fn a_name_the_code_holds_that_is_no_timing_fails_loudly() {
        place("gpus");
    }
}
