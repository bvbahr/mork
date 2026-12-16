//! The project unit's log, read as records. A record is one `- <date> <text>` line of the `## Log`
//! section. The merge count (AGENTS.md, Drive, `cadence`) runs from the last reset record; every
//! record after it that is about a merge (it says "merged" or "merge n of 3") must be a whole record
//! of one of the forms below, or the history is ambiguous and nothing is guessed.
//!
//! - reset: `review <n>: merge 0 of 3 since the review at <commit>`; or, as a review's report logs
//!   it, `review <n> (<commit>..<commit>): ...; the count restarts here, merge 0 of 3 since the
//!   review at <commit>`, the review at the range's end
//! - counted: `drive: <unit> merged <commit>, CI <run>; merge n of 3 since the review at <commit>`,
//!   n one more than the record before, the review the reset's
//! - records: `drive: <unit> merged <commit> (records)`; legacy `drive: <unit> ... merged (records,
//!   <commit>)`
//! - review fix: `drive: <unit> merged <commit>, CI <run> (review-fix, not counted)`; legacy
//!   `drive: <unit> merged <commit> (review-fix merge, not counted)`
//!
//! The writer ([`line`]) makes the second, third and fourth forms, and [`completed`] holds a record
//! to them whole.

/// Counted merges between two reviews; the next counted one is refused after this many.
pub const REVIEW_EVERY: u64 = 3;

/// How a merge is logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Records,
    ReviewFix,
    Counted,
}

impl Mode {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "records" => Some(Self::Records),
            "review-fix" => Some(Self::ReviewFix),
            "counted" => Some(Self::Counted),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Records => "records",
            Self::ReviewFix => "review-fix",
            Self::Counted => "counted",
        }
    }
}

/// The count since the last reset and the review that reset names.
#[derive(Debug, PartialEq, Eq)]
pub struct History {
    pub counted: u64,
    pub review: String,
}

/// The text of each record in the Log section, after its date.
pub fn records(text: &str) -> Vec<&str> {
    let mut in_log = false;
    let mut found = Vec::new();
    for line in text.lines() {
        if line == "## Log" {
            in_log = true;
            continue;
        }
        if line.starts_with("## ") {
            in_log = false;
        }
        if in_log && let Some(record) = dated(line) {
            found.push(record);
        }
    }
    found
}

/// The text after the date of `- YYYY-MM-DD <text>`.
pub fn dated(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("- ")?;
    let bytes = rest.as_bytes();
    let shape = bytes.len() >= 11
        && bytes[..10]
            .iter()
            .enumerate()
            .all(|(at, byte)| if at == 4 || at == 7 { *byte == b'-' } else { byte.is_ascii_digit() })
        && bytes[10] == b' ';
    shape.then(|| &rest[11..])
}

/// The heading of the section a numbered line (from 1) of a file is in; none when the file is shorter.
pub fn section_of(text: &str, number: usize) -> Option<&str> {
    let mut section = "";
    let mut count = 0;
    for line in text.lines() {
        count += 1;
        if line.starts_with("## ") {
            section = line;
        }
        if count >= number {
            return Some(section);
        }
    }
    None
}

/// The commit a hex run names at the start of the text, and what follows it: seven to forty hex digits, the
/// whole run, so that what follows is not a hex digit.
fn sha(text: &str) -> Option<(&str, &str)> {
    let length = text.bytes().take_while(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')).count();
    (7..=40).contains(&length).then(|| text.split_at(length))
}

/// A run of digits at the start of the text, and what follows it.
fn number(text: &str) -> Option<(&str, &str)> {
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    (length > 0).then(|| text.split_at(length))
}

/// The offsets of ` merged ` that a `drive: .+ merged ` has room for: the unit takes one character at
/// least. The search starts after `drive: `, so that a unit that is itself `merged` does not hide the
/// delimiter behind its own.
fn merged_at(record: &str) -> Vec<usize> {
    const DRIVE: &str = "drive: ";
    let Some(rest) = record.strip_prefix(DRIVE) else { return Vec::new() };
    rest.match_indices(" merged ").map(|(at, _)| at).filter(|at| *at > 0).map(|at| at + DRIVE.len()).collect()
}

/// The review a reset record names, whole: `review <n>[ (<commit>..<commit>)]: [<report>; the count
/// restarts here, ]merge 0 of 3 since the review at <commit>`, the commit at the range's end the one the
/// record restarts from.
fn reset_review(record: &str) -> Option<&str> {
    const RESTART: &str = "; the count restarts here, ";

    let rest = number(record.strip_prefix("review ")?)?.1;
    let (range_end, rest) = match rest.strip_prefix(" (") {
        Some(range) => {
            let (_, range) = sha(range)?;
            let (end, range) = sha(range.strip_prefix("..")?)?;
            (Some(end), range.strip_prefix(')')?)
        }
        None => (None, rest),
    };
    let rest = rest.strip_prefix(": ")?;
    // The report's own text may hold the marker more than once: the last one that is followed by the
    // reset is the one.
    let review = rest
        .rmatch_indices(RESTART)
        .find_map(|(at, _)| reset_tail(&rest[at + RESTART.len()..]))
        .or_else(|| reset_tail(rest))?;
    range_end.is_none_or(|end| end == review).then_some(review)
}

/// The review of `merge 0 of 3 since the review at <commit>`, which the text starts with.
fn reset_tail(text: &str) -> Option<&str> {
    let after = text.strip_prefix(&format!("merge 0 of {REVIEW_EVERY} since the review at "))?;
    sha(after).map(|(commit, _)| commit)
}

/// `drive: <unit> merged <commit>, CI <run>; merge <n> of 3 since the review at <commit>`: the number
/// and the review.
fn counted_form(record: &str) -> Option<(u64, &str)> {
    merged_at(record).into_iter().rev().find_map(|at| {
        let (_, rest) = sha(&record[at + " merged ".len()..])?;
        let (_, rest) = number(rest.strip_prefix(", CI ")?)?;
        let (count, rest) = number(rest.strip_prefix("; merge ")?)?;
        let (review, _) = sha(rest.strip_prefix(&format!(" of {REVIEW_EVERY} since the review at "))?)?;
        Some((count.parse().ok()?, review))
    })
}

/// Whether a record is a whole records or review-fix record, the forms that are no count.
fn exception_form(record: &str) -> bool {
    merged_at(record).into_iter().any(|at| {
        let rest = &record[at + " merged ".len()..];
        if let Some(legacy) = rest.strip_prefix("(records, ") {
            return sha(legacy).is_some_and(|(_, after)| after.starts_with(')'));
        }
        let Some((_, tail)) = sha(rest) else { return false };
        if tail == " (records)" {
            return true;
        }
        if let Some(fix) = tail.strip_prefix(", CI ") {
            return number(fix).is_some_and(|(_, after)| after == " (review-fix, not counted)");
        }
        tail.strip_prefix(" (review-fix merge, not counted)")
            .is_some_and(|after| !after.bytes().next().is_some_and(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    })
}

/// Whether a record says "merge <n> of 3".
fn says_a_count(record: &str) -> bool {
    let marker = format!(" of {REVIEW_EVERY}");
    record
        .match_indices("merge ")
        .any(|(at, _)| number(&record[at + "merge ".len()..]).is_some_and(|(_, after)| after.starts_with(&marker)))
}

/// The count of merges since the last reset, and that reset's review; says why it cannot when the
/// history is not readable.
pub fn history(text: &str) -> Result<History, String> {
    let mut review = None;
    let mut since: Vec<&str> = Vec::new();
    for record in records(text) {
        if let Some(reset) = reset_review(record) {
            review = Some(reset);
            since.clear();
        } else {
            since.push(record);
        }
    }
    let review = review.ok_or_else(|| {
        format!("the log has no 'review <n> ... merge 0 of {REVIEW_EVERY} since the review at <commit>' reset record")
    })?;
    let mut counted = 0;
    for record in since {
        if let Some((count, named)) = counted_form(record) {
            if !(named.starts_with(review) || review.starts_with(named)) {
                return Err(format!("a count record names another review than {review}: {record}"));
            }
            if count != counted + 1 {
                return Err(format!("merge {count} follows {counted} counted: {record}"));
            }
            counted = count;
        } else if (record.contains("merged") || says_a_count(record)) && !exception_form(record) {
            return Err(format!("a merge record is no whole counted, records or review-fix record: {record}"));
        }
    }
    Ok(History { counted, review: review.to_owned() })
}

/// The record a merge of that mode is logged as.
pub fn line(mode: Mode, unit: &str, commit: &str, ci: &str, count: &str, review: &str) -> String {
    match mode {
        Mode::Records => format!("drive: {unit} merged {commit} (records)"),
        Mode::ReviewFix => format!("drive: {unit} merged {commit}, CI {ci} (review-fix, not counted)"),
        Mode::Counted => {
            format!(
                "drive: {unit} merged {commit}, CI {ci}; merge {count} of {REVIEW_EVERY} since the review at {review}"
            )
        }
    }
}

/// Whether the record is, whole, what a merge of that mode logs.
pub fn completes(record: &str, mode: Mode, unit: &str, commit: &str) -> bool {
    let prefix = format!("drive: {unit} merged {commit}");
    match mode {
        Mode::Records => record == format!("{prefix} (records)"),
        Mode::ReviewFix => record
            .strip_prefix(&format!("{prefix}, CI "))
            .and_then(number)
            .is_some_and(|(_, after)| after == " (review-fix, not counted)"),
        Mode::Counted => record
            .strip_prefix(&format!("{prefix}, CI "))
            .and_then(number)
            .and_then(|(_, after)| after.strip_prefix("; merge "))
            .and_then(|after| {
                let mut digits = after.chars();
                let first = digits.next().filter(|digit| ('1'..='9').contains(digit))?;
                after[first.len_utf8()..].strip_prefix(&format!(" of {REVIEW_EVERY} since the review at "))
            })
            .is_some_and(|review| sha(review).is_some_and(|(_, after)| after.is_empty())),
    }
}

/// Whether a record in the file's Log completes the merge.
pub fn completed(text: &str, mode: Mode, unit: &str, commit: &str) -> bool {
    records(text).into_iter().any(|record| completes(record, mode, unit, commit))
}

/// Where a merge stands against the log and the review's cadence.
#[derive(Debug, PartialEq, Eq)]
pub struct Cadence {
    /// The merge's own record is in the log already.
    pub logged: bool,
    /// The merge's number among the counted ones since the review: the log's count, plus this merge's
    /// own when it is not logged yet.
    pub count: u64,
    pub review: String,
}

/// Reads the log for a merge of that mode. Refuses a log that does not read, and a counted merge that
/// is not logged yet when the review is due.
pub fn cadence(text: &str, mode: Mode, unit: &str, commit: &str) -> Result<Cadence, String> {
    let history =
        history(text).map_err(|why| format!("the project log is not readable; fix it, then run again: {why}"))?;
    let logged = completed(text, mode, unit, commit);
    if !logged && mode == Mode::Counted && history.counted >= REVIEW_EVERY {
        return Err(format!(
            "{} of {REVIEW_EVERY} merges since the review at {}: perform the overarching review and log its \
             reset record before another counted merge",
            history.counted, history.review
        ));
    }
    let count = if logged { history.counted } else { history.counted + 1 };
    Ok(Cadence { logged, count, review: history.review })
}

/// What a counted merge says when it is the last before the review.
pub fn due(mode: Mode, count: u64, review: &str) -> Option<String> {
    (mode == Mode::Counted && count >= REVIEW_EVERY).then(|| {
        format!(
            "REVIEW DUE: {REVIEW_EVERY} merges since the review at {review}; perform the overarching review and \
             log its reset record before another counted merge"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    const RESET: &str = "review 9: merge 0 of 3 since the review at abcdef01";
    const COUNTED_ONE: &str = "drive: a merged 01234567, CI 5; merge 1 of 3 since the review at abcdef01";

    /// A project file whose Log holds the records, each dated, after a Notes section that holds one too.
    fn log_of(records: &[&str]) -> String {
        let mut text =
            String::from("# project\n\n## Notes\n- 2026-12-01 drive: u merged 0badc0de, CI 9 (records)\n\n## Log\n");
        for record in records {
            writeln!(text, "- 2026-12-02 {record}").expect("a string takes a write");
        }
        text
    }

    fn read(records: &[&str]) -> Result<(u64, String), String> {
        history(&log_of(records)).map(|history| (history.counted, history.review))
    }

    /// What `read` gives for a log that reads, so that the cases compare it whole with a failure's.
    #[allow(clippy::unnecessary_wraps)]
    fn says(counted: u64, review: &str) -> Result<(u64, String), String> {
        Ok((counted, review.to_owned()))
    }

    #[test]
    fn the_count_runs_from_the_last_reset() {
        assert_eq!(read(&[RESET]), says(0, "abcdef01"));
        assert_eq!(
            read(&[
                "drive: old merged 11111111, CI 1; merge 3 of 3 since the review at 11111111",
                "old merged, no count",
                RESET,
                COUNTED_ONE
            ]),
            says(1, "abcdef01"),
            "what is before the reset is history"
        );
    }

    #[test]
    fn the_exception_forms_are_no_count() {
        assert_eq!(
            read(&[
                RESET,
                COUNTED_ONE,
                "drive: f merged ab9bc5bb (review-fix merge, not counted) and closed",
                "drive: g diagnosed and merged (records, c40d15f4); held",
                "drive: h merged 12345678, CI 7 (review-fix, not counted)",
                "drive: i merged 22345678 (records)",
                "a note that names no merge",
            ]),
            says(1, "abcdef01")
        );
    }

    #[test]
    fn real_records_and_a_reviews_report_read() {
        assert_eq!(
            read(&[
                "review 58: merge 0 of 3 since the review at 969c9675",
                "drive: told step 5 (demo horde) merged 8ebe72a6, CI 49805574773; merge 1 of 3 since the review at 969c9675; demo servers",
                "drive: crowd 2b merged 9ebe72a6, CI 49805574774; merge 2 of 3 since the review at 969c9675",
            ]),
            says(2, "969c9675")
        );
        assert_eq!(
            read(&[
                RESET,
                COUNTED_ONE,
                "review 59 (11111111..22222222): 0 Must, 1 Should; finding 1: lapsed; the count restarts here, merge 0 of 3 since the review at 22222222; findings 2-8 follow",
                "drive: z merged 05678901, CI 8; merge 1 of 3 since the review at 22222222",
            ]),
            says(1, "22222222"),
            "the review at the range's end"
        );
    }

    #[test]
    fn a_reset_whose_range_ends_elsewhere_is_no_reset() {
        let reset =
            "review 59 (11111111..22222222): none; the count restarts here, merge 0 of 3 since the review at 33333333";
        assert!(read(&[reset]).unwrap_err().contains("no 'review <n>"), "alone it resets nothing");
        assert!(
            read(&[RESET, reset]).unwrap_err().contains("no whole counted"),
            "after a reset it is a record of no form"
        );
        let short = read(&[RESET, "review 59: merge 0 of 3 since the review at 444444"]).unwrap_err();
        assert!(
            short.contains("no whole counted"),
            "six digits is no commit, so it is a merge record of no form: {short}"
        );
    }

    #[test]
    fn an_unreadable_history_says_why() {
        for (name, records, why) in [
            ("no reset", vec![COUNTED_ONE], "no 'review <n>"),
            (
                "no CI run",
                vec![RESET, "drive: a merged 01234567; merge 1 of 3 since the review at abcdef01"],
                "no whole counted",
            ),
            (
                "no number",
                vec![RESET, "drive: a merged 01234567, CI 5; merge of 3 since the review at abcdef01"],
                "no whole counted",
            ),
            (
                "no review",
                vec![RESET, "drive: a merged 01234567, CI 5; merge 1 of 3 since the review"],
                "no whole counted",
            ),
            (
                "out of order",
                vec![RESET, "drive: a merged 01234567, CI 5; merge 2 of 3 since the review at abcdef01"],
                "merge 2 follows 0 counted",
            ),
            (
                "another review",
                vec![RESET, "drive: a merged 01234567, CI 5; merge 1 of 3 since the review at 99999999"],
                "names another review than abcdef01",
            ),
            ("a merge with no form", vec![RESET, "drive: a merged 01234567 somehow"], "no whole counted"),
            ("a count with no merge", vec![RESET, "drive: a is done; merge 1 of 3"], "no whole counted"),
            ("a short commit", vec![RESET, "drive: a merged 012345 (records)"], "no whole counted"),
            (
                "a long commit",
                vec![RESET, &format!("drive: a merged {} (records)", "a".repeat(41))],
                "no whole counted",
            ),
            ("a repeated count", vec![RESET, COUNTED_ONE, COUNTED_ONE], "merge 1 follows 1 counted"),
            (
                "no commit",
                vec![RESET, "drive: a merged, CI 5; merge 1 of 3 since the review at abcdef01"],
                "no whole counted",
            ),
            ("no merge", vec![RESET, "drive: a, CI 5; merge 1 of 3 since the review at abcdef01"], "no whole counted"),
            ("a count with no review", vec![RESET, "drive: a merged 01234567, CI 5; merge 1 of 3"], "no whole counted"),
            ("a merge with no count", vec![RESET, "drive: a merged 01234567, CI 5"], "no whole counted"),
            ("no reset at all", vec!["nothing"], "no 'review <n>"),
            (
                "a note's reset",
                vec![RESET, COUNTED_ONE, "note: remember merge 0 of 3 since the review at 99999999"],
                "no whole counted",
            ),
            (
                "a review that is deferred",
                vec![RESET, COUNTED_ONE, "review 59 deferred; remember merge 0 of 3 since the review at 99999999"],
                "no whole counted",
            ),
            (
                "a reset whose range is not hers",
                vec![
                    RESET,
                    COUNTED_ONE,
                    "review 59 (11111111..22222222): none; merge 0 of 3 since the review at 33333333",
                ],
                "no whole counted",
            ),
            ("prose alone", vec!["some prose with merge 0 of 3 since the review at abcdef01"], "no 'review <n>"),
            ("a fix with no commit", vec![RESET, "drive: x merged (review-fix, not counted)"], "no whole counted"),
            (
                "a fix with no CI run",
                vec![RESET, "drive: x merged 01234567 (review-fix, not counted)"],
                "no whole counted",
            ),
            ("records with no commit", vec![RESET, "drive: x merged (records)"], "no whole counted"),
            ("records and more", vec![RESET, "drive: x merged 01234567 (records) and then more"], "no whole counted"),
        ] {
            let said = read(&records).expect_err(name);
            assert!(said.contains(why), "{name}: {said}");
        }
    }

    #[test]
    fn only_the_log_section_holds_records() {
        let text = format!(
            "{}\n## Notes\n- 2026-12-06 review 10: merge 0 of 3 since the review at 55555555\n",
            log_of(&[RESET])
        );
        assert_eq!(history(&text).map(|history| history.review), Ok("abcdef01".to_owned()));
        assert_eq!(
            records("- 2026-12-02 outside\n## Log\n- 2026-12-02 in\n- 12-02 not dated\n## Next\n- 2026-12-03 out"),
            ["in"]
        );
    }

    #[test]
    fn the_writer_makes_the_records_the_reader_completes() {
        for (mode, record) in [
            (Mode::Records, line(Mode::Records, "u", "deadbeef", "", "", "")),
            (Mode::ReviewFix, line(Mode::ReviewFix, "u", "deadbeef", "321", "", "")),
            (Mode::Counted, line(Mode::Counted, "u", "deadbeef", "321", "2", "abcdef01")),
        ] {
            assert!(completes(&record, mode, "u", "deadbeef"), "{record}");
            assert!(completed(&log_of(&[RESET, &record]), mode, "u", "deadbeef"), "{record}");
        }
        assert_eq!(
            line(Mode::Counted, "u", "deadbeef", "321", "2", "abcdef01"),
            "drive: u merged deadbeef, CI 321; merge 2 of 3 since the review at abcdef01"
        );
    }

    #[test]
    fn a_merge_is_completed_only_by_its_whole_record_in_the_log() {
        let counted = "drive: u merged deadbeef, CI 321; merge 2 of 3 since the review at abcdef01";
        assert!(!completes(&format!("{counted}; more"), Mode::Counted, "u", "deadbeef"), "a counted record is whole");
        assert!(!completes(
            "drive: u merged deadbeef, CI 321; merge 0 of 3 since the review at abcdef01",
            Mode::Counted,
            "u",
            "deadbeef"
        ));
        assert!(!completes(counted, Mode::Records, "u", "deadbeef"), "another mode");
        assert!(!completes(counted, Mode::Counted, "v", "deadbeef"), "another unit");
        assert!(!completes(counted, Mode::Counted, "u", "deadbeee"), "another commit");
        assert!(!completes(
            "drive: u merged deadbeef, CI x (review-fix, not counted)",
            Mode::ReviewFix,
            "u",
            "deadbeef"
        ));
        assert!(
            !completed(
                &format!("# p\n\n## Notes\n- 2026-12-02 {counted}\n\n## Log\n- 2026-12-02 {RESET}\n"),
                Mode::Counted,
                "u",
                "deadbeef"
            ),
            "a record in another section"
        );
        assert!(
            !completed(&log_of(&[RESET, "drive: u merged deadbeef later"]), Mode::Counted, "u", "deadbeef"),
            "the commit named in other words"
        );
    }

    #[test]
    fn an_incomplete_record_completes_no_merge() {
        let whole = "drive: u merged 01234567, CI 12; merge 2 of 3 since the review at abcdef01";
        let more = format!("{whole}; more");
        for (name, mode, records) in [
            ("records and prose", Mode::Records, vec!["drive: u merged 01234567 (records) and then some"]),
            ("records quoted", Mode::Records, vec!["see drive: u merged 01234567 (records)"]),
            ("records of another unit", Mode::Records, vec!["drive: v merged 01234567 (records)"]),
            ("a fix with no CI run", Mode::ReviewFix, vec!["drive: u merged 01234567 (review-fix, not counted)"]),
            (
                "a fix with a CI that is no number",
                Mode::ReviewFix,
                vec!["drive: u merged 01234567, CI x (review-fix, not counted)"],
            ),
            (
                "a count with no CI run",
                Mode::Counted,
                vec!["drive: u merged 01234567; merge 2 of 3 since the review at abcdef01"],
            ),
            ("a count with no review", Mode::Counted, vec!["drive: u merged 01234567, CI 12; merge 2 of 3"]),
            ("a records record for a count", Mode::Counted, vec!["drive: u merged 01234567 (records)"]),
            (
                "a count of another commit",
                Mode::Counted,
                vec!["drive: u merged 11234567, CI 12; merge 2 of 3 since the review at abcdef01"],
            ),
            ("a count and more", Mode::Counted, vec![more.as_str()]),
            (
                "a count that is zero",
                Mode::Counted,
                vec!["drive: u merged 01234567, CI 12; merge 0 of 3 since the review at abcdef01"],
            ),
        ] {
            assert!(!completed(&log_of(&records), mode, "u", "01234567"), "{name}");
        }
        assert!(completed(&log_of(&[whole]), Mode::Counted, "u", "01234567"));
        let notes_only = format!("## Notes\n- 2026-12-01 {whole}\n## Log\n");
        assert!(!completed(&notes_only, Mode::Counted, "u", "01234567"), "a record outside the Log");
    }

    /// A unit may be called anything the writer takes: one that is the word the record is split on too.
    #[test]
    fn a_unit_named_as_a_delimiter_round_trips() {
        for unit in ["merged", "drive:"] {
            for (mode, count) in [(Mode::Records, 0), (Mode::ReviewFix, 0), (Mode::Counted, 1)] {
                let record = line(mode, unit, "deadbeef", "321", &count.to_string(), "abcdef01");
                let text = log_of(&[RESET, &record]);
                assert_eq!(history(&text).map(|history| history.counted), Ok(count), "{unit} {mode:?} reads: {record}");
                assert!(completed(&text, mode, unit, "deadbeef"), "{unit} {mode:?} completes: {record}");
            }
        }
    }

    #[test]
    fn a_merge_that_is_not_logged_counts_one_more_and_is_refused_when_the_review_is_due() {
        let counted = |count: u64| {
            format!("drive: a merged 0123456{count}, CI 5; merge {count} of 3 since the review at abcdef01")
        };
        let (one, two, three) = (counted(1), counted(2), counted(3));
        let done = line(Mode::Counted, "u", "deadbeef", "5", "3", "abcdef01");
        let judged = |records: &[&str], mode| cadence(&log_of(records), mode, "u", "deadbeef");
        assert_eq!(
            judged(&[RESET, &one], Mode::Counted),
            Ok(Cadence { logged: false, count: 2, review: "abcdef01".to_owned() })
        );
        let due = [RESET, &one, &two, &three];
        let refused = judged(&due, Mode::Counted).unwrap_err();
        assert!(refused.starts_with("3 of 3 merges since the review at abcdef01: perform the overarching review"));
        assert_eq!(judged(&due, Mode::ReviewFix).map(|state| state.count), Ok(4), "a fix is no counted merge");
        assert_eq!(judged(&due, Mode::Records).map(|state| state.logged), Ok(false));
        assert_eq!(
            judged(&[RESET, &one, &two, &done], Mode::Counted),
            Ok(Cadence { logged: true, count: 3, review: "abcdef01".to_owned() }),
            "a merge logged is finished, not refused"
        );
        let unreadable = judged(&[COUNTED_ONE], Mode::Counted).unwrap_err();
        assert!(unreadable.starts_with("the project log is not readable; fix it, then run again: "), "{unreadable}");
        assert!(judged(&[COUNTED_ONE], Mode::ReviewFix).is_err(), "a fix needs a readable log too");
    }

    #[test]
    fn the_review_is_due_after_the_third_counted_merge() {
        assert_eq!(due(Mode::Counted, 2, "abcdef01"), None);
        assert!(
            due(Mode::Counted, 3, "abcdef01")
                .unwrap()
                .starts_with("REVIEW DUE: 3 merges since the review at abcdef01;")
        );
        assert_eq!(due(Mode::ReviewFix, 3, "abcdef01"), None);
        assert_eq!(due(Mode::Records, 4, "abcdef01"), None);
    }

    #[test]
    fn a_line_is_in_the_section_above_it() {
        let text = "# p\n## Notes\n- a\n## Log\n- b\n";
        assert_eq!(section_of(text, 1), Some(""));
        assert_eq!(section_of(text, 3), Some("## Notes"));
        assert_eq!(section_of(text, 4), Some("## Log"));
        assert_eq!(section_of(text, 5), Some("## Log"));
        assert_eq!(section_of(text, 6), None);
    }
}
