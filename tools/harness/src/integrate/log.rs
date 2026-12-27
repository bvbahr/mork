//! The project unit's log, read as records, and main's history judged against it. A record is one
//! `- <date> <text>` line of the `## Log` section. The count of merges toward the next review
//! (AGENTS.md, Drive, `cadence`) is main's: the code commits on its first-parent history after the last
//! reset record's reviewed commit, each answered by a record that names it, so that neither a record's
//! place in the log, a duplicate, nor a record of some other commit moves it. A record answers for a
//! commit only when it is whole, one of the forms below.
//!
//! - reset: `review <n>: merge 0 of 3 since the review at <commit>`; or, as a review's report logs
//!   it, `review <n> (<commit>..<commit>): ...; the count restarts here, merge 0 of 3 since the
//!   review at <commit>`, the review at the range's end. It carries the review's findings as
//!   `<n> findings`, or in the older resets `<n> must, <m> should` (any case), which an exemption's finding is held to
//! - counted: `drive: <unit> merged <commit>, <ci>; merge n of 3 since the review at <commit>`
//! - records: `drive: <unit> merged <commit> (records)`; legacy `drive: <unit> ... merged (records,
//!   <commit>)`; it answers for no code
//! - review fix: `drive: <unit> merged <commit>, <ci> (review-fix <review>:<finding>, not counted)`,
//!   the overarching review and the finding it repairs. The unnamed forms of earlier reviews, `, CI <run>
//!   (review-fix, not counted)` and `drive: <unit> merged <commit> (review-fix merge, not counted)`, are
//!   still read, but answer for no code commit: every one after a reviewed commit needs a counted record
//!   or a named, validated exemption
//!
//! where `<ci>` is what `integrate` saw of the run main's push started, which it does not wait for:
//! `CI <run> unfinished`, or `CI none seen` when the run was not listed yet. Records of merges that were
//! waited for read too: `CI <run>` for a green run, `CI <run|none> <outcome>` (`failure`, `cancelled`,
//! ...) for one that did not end green. A pushed code revision is a record whatever CI says of it, and a
//! later repair is a record of its own, so neither erases the other. How main's runs ended is asked of
//! GitHub (`main-runs`), never read off the log.
//! A merge pushed without the lead's local suite names the branch's CI run it rests on right after
//! its `<ci>`: `, gate: run <run> of the branch, tree <tree>` ([`gate_clause`]).
//!
//! The writer ([`line`]) makes the last three forms, and [`completed`] holds a record to them whole.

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

/// An overarching review's reset record: its number and how many findings it counts (none when the
/// record does not say).
#[derive(Debug, PartialEq, Eq)]
pub struct Reviewed {
    pub number: u64,
    pub findings: Option<u64>,
}

/// The overarching review and the finding of it that a review-fix merge repairs, written
/// `<review>:<finding>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fix {
    pub review: u64,
    pub finding: u64,
}

impl Fix {
    pub fn parse(text: &str) -> Option<Self> {
        let (review, rest) = number(text)?;
        let (finding, rest) = number(rest.strip_prefix(':')?)?;
        let (review, finding) = (review.parse().ok()?, finding.parse().ok()?);
        (rest.is_empty() && finding > 0).then_some(Self { review, finding })
    }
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

/// The file with the saved `record`, dated, after the last line of its Log section that is not blank.
/// Refused whenever git would see more than that one line added, as `tree` and `log-commit` take no
/// other change: a last line without its newline cannot be added after.
pub fn insert(text: &str, date: &str, record: &str) -> Result<String, &'static str> {
    let record = record.trim_end_matches('\n');
    if record.is_empty() || record.contains(['\n', '\r']) {
        return Err("the saved record is not one line");
    }
    if dated(&format!("- {date} ")) != Some("") {
        return Err("the record's date is not YYYY-MM-DD");
    }
    let (mut at, mut end, mut in_log) = (0, None, false);
    for whole in text.split_inclusive('\n') {
        at += whole.len();
        let line = whole.trim_end_matches(['\n', '\r']);
        if line.starts_with("## ") {
            if end.is_some() {
                break;
            }
            in_log = line == "## Log";
        }
        if in_log && !line.trim().is_empty() {
            end = Some(at);
        }
    }
    let (before, after) = text.split_at(end.ok_or("the project log has no ## Log section")?);
    if !before.ends_with('\n') {
        return Err("the project log ends without a newline");
    }
    Ok(format!("{before}- {date} {record}\n{after}"))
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

/// Whether two commits, each a whole hash or a hex prefix of one, are the same.
fn same_commit(one: &str, other: &str) -> bool {
    one.starts_with(other) || other.starts_with(one)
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

/// The findings a reset record counts: its `<n> findings` (a review rates them high, medium and low), or
/// for the older reviews `<n> must, <m> should` in any case; the findings a review numbers (its nits are
/// listed and not numbered).
fn finding_count(record: &str) -> Option<u64> {
    let lower = record.to_ascii_lowercase();
    let plain = lower.match_indices(" findings").find_map(|(at, _)| {
        let digits = lower[..at].bytes().rev().take_while(u8::is_ascii_digit).count();
        let alone = !lower[..at - digits].ends_with(|c: char| c.is_ascii_alphanumeric());
        if digits == 0 || !alone {
            return None;
        }
        lower[at - digits..at].parse().ok()
    });
    plain.or_else(|| must_should(&lower))
}

/// The `<n> must, <m> should` of a lower-cased record, as their sum.
fn must_should(lower: &str) -> Option<u64> {
    const MUST: &str = " must, ";
    lower.match_indices(MUST).find_map(|(at, _)| {
        let digits = lower[..at].bytes().rev().take_while(u8::is_ascii_digit).count();
        let must: u64 = lower[at - digits..at].parse().ok()?;
        let (should, after) = number(&lower[at + MUST.len()..])?;
        after.starts_with(" should").then_some(())?;
        Some(must + should.parse::<u64>().ok()?)
    })
}

/// What follows `CI <run|none>[ <outcome>]`, and the gate clause if there is one, at the start of the
/// text; an outcome is one lower-case word (`unfinished`, `seen`, `failure`, `timed_out`).
fn after_ci(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("CI ")?;
    let rest = match number(rest) {
        Some((_, rest)) => rest,
        None => rest.strip_prefix("none")?,
    };
    let outcome = rest
        .strip_prefix(' ')
        .map_or(0, |word| word.bytes().take_while(|byte| byte.is_ascii_lowercase() || *byte == b'_').count());
    let rest = if outcome > 0 { &rest[1 + outcome..] } else { rest };
    Some(without_gate(rest))
}

/// The clause a merge that reused a branch run's result as its gate carries after its CI: the run
/// and the tree (a hex prefix) both ran.
pub fn gate_clause(run: &str, tree: &str) -> String {
    format!(", gate: run {run} of the branch, tree {tree}")
}

/// The text without the gate clause it starts with, if it does.
fn without_gate(text: &str) -> &str {
    let clause = || {
        let (_, rest) = number(text.strip_prefix(", gate: run ")?)?;
        let (_, rest) = sha(rest.strip_prefix(" of the branch, tree ")?)?;
        Some(rest)
    };
    clause().unwrap_or(text)
}

/// What a review-fix record says it repairs: the review and finding, or nothing (the legacy forms, which
/// are read but exempt no commit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Exemption {
    Legacy,
    Named(Fix),
}

/// The exemption of ` (review-fix <review>:<finding>, not counted)`, or the legacy
/// ` (review-fix, not counted)`, which the text is, whole.
fn fix_suffix(text: &str) -> Option<Exemption> {
    if text == " (review-fix, not counted)" {
        return Some(Exemption::Legacy);
    }
    let named = text.strip_prefix(" (review-fix ")?.strip_suffix(", not counted)")?;
    Fix::parse(named).map(Exemption::Named)
}

/// A whole merge record, by what it says of the commit it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whole<'a> {
    Counted(&'a str),
    Records(&'a str),
    ReviewFix(&'a str, Exemption),
}

impl<'a> Whole<'a> {
    fn commit(self) -> &'a str {
        match self {
            Self::Counted(commit) | Self::Records(commit) | Self::ReviewFix(commit, _) => commit,
        }
    }
}

/// The form a record is, whole, or none.
fn whole(record: &str) -> Option<Whole<'_>> {
    merged_at(record).into_iter().find_map(|at| {
        let rest = &record[at + " merged ".len()..];
        if let Some(legacy) = rest.strip_prefix("(records, ") {
            let (commit, after) = sha(legacy)?;
            return after.starts_with(')').then_some(Whole::Records(commit));
        }
        let (commit, tail) = sha(rest)?;
        if tail == " (records)" {
            return Some(Whole::Records(commit));
        }
        if let Some(fix) = tail.strip_prefix(", ") {
            let after = after_ci(fix)?;
            if let Some(exemption) = fix_suffix(after) {
                return Some(Whole::ReviewFix(commit, exemption));
            }
            let (_, after) = number(after.strip_prefix("; merge ")?)?;
            sha(after.strip_prefix(&format!(" of {REVIEW_EVERY} since the review at "))?)?;
            return Some(Whole::Counted(commit));
        }
        tail.strip_prefix(" (review-fix merge, not counted)")
            .is_some_and(|after| !after.bytes().next().is_some_and(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
            .then_some(Whole::ReviewFix(commit, Exemption::Legacy))
    })
}

/// The last reset record the log holds, and the overarching reviews it holds a reset record for.
#[derive(Debug, PartialEq, Eq)]
pub struct Reset {
    /// The reviewed commit the last reset names, as the log wrote it.
    pub review: String,
    pub reviews: Vec<Reviewed>,
}

/// The reset the count runs from, by the log's text alone; says why it cannot when the log has none.
pub fn reset(text: &str) -> Result<Reset, String> {
    let mut review = None;
    let mut reviews = Vec::new();
    for record in records(text) {
        if let Some(reset) = reset_review(record) {
            review = Some(reset);
            let digits = record.strip_prefix("review ").and_then(number).and_then(|(n, _)| n.parse::<u64>().ok());
            reviews.extend(digits.map(|number| Reviewed { number, findings: finding_count(record) }));
        }
    }
    let review = review.ok_or_else(|| {
        format!("the log has no 'review <n> ... merge 0 of {REVIEW_EVERY} since the review at <commit>' reset record")
    })?;
    Ok(Reset { review: review.to_owned(), reviews })
}

impl Reset {
    /// Whether an exemption names a finding its review has: the review needs a reset record in the log that
    /// counts its findings.
    pub fn holds(&self, fix: Fix) -> Result<(), String> {
        let reviewed = self.reviews.iter().rev().find(|reviewed| reviewed.number == fix.review).ok_or_else(|| {
            format!("review {} has no reset record in the log: the fix repairs no review of it", fix.review)
        })?;
        let findings = reviewed.findings.ok_or_else(|| {
            format!(
                "review {}'s reset record counts no '<n> findings' (or '<n> must, <m> should'): its findings are not known, so a fix \
                 cannot name one",
                fix.review
            )
        })?;
        if fix.finding > findings {
            return Err(format!("review {} has {findings} findings, not {}", fix.review, fix.finding));
        }
        Ok(())
    }
}

/// A code commit of main's first-parent history after the reviewed commit, with its unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub commit: String,
    pub unit: String,
}

/// Where the code commits stand against the log: how many a counted record answers for, and each that
/// neither a counted record nor a valid review fix answers for, with the counted record that would log it.
#[derive(Debug, PartialEq, Eq)]
pub struct History {
    pub review: String,
    pub counted: u64,
    pub missing: Vec<(String, String)>,
}

/// Judges each of `code`, the code commits of main since the reviewed commit and before the merge being
/// integrated, oldest first, by the whole records that name it, wherever they stand in the log: a counted
/// record counts it once however many say so; a review fix that repairs a finding its review has is
/// exempt; a records record, a fix of a finding its review lacks, a legacy fix that names none, and no
/// record at all leave it missing. A record that names no commit of `code` is none of its business.
pub fn history(text: &str, reset: &Reset, code: &[Code]) -> History {
    let whole_records: Vec<Whole> = records(text).into_iter().filter_map(whole).collect();
    let mut counted = 0;
    let mut unanswered = Vec::new();
    for entry in code {
        let named: Vec<Whole> =
            whole_records.iter().copied().filter(|record| same_commit(&entry.commit, record.commit())).collect();
        let exempt = |record: &Whole| match record {
            Whole::ReviewFix(_, Exemption::Named(fix)) => reset.holds(*fix).is_ok(),
            Whole::ReviewFix(_, Exemption::Legacy) | Whole::Counted(_) | Whole::Records(_) => false,
        };
        if named.iter().any(|record| matches!(record, Whole::Counted(_))) {
            counted += 1;
        } else if !named.iter().any(exempt) {
            unanswered.push(entry);
        }
    }
    let missing = unanswered
        .into_iter()
        .zip(counted + 1..)
        .map(|(entry, count)| {
            let short = &entry.commit[..entry.commit.len().min(8)];
            let record = line(Mode::Counted, &entry.unit, short, "none seen", &count.to_string(), &reset.review, "");
            (short.to_owned(), record)
        })
        .collect();
    History { review: reset.review.clone(), counted, missing }
}

/// The record a merge of that mode is logged as. `ci` is `<run>` for a green run, `<run|none> <outcome>`
/// for any other; `fix` is the `<review>:<finding>` of a review fix.
pub fn line(mode: Mode, unit: &str, commit: &str, ci: &str, count: &str, review: &str, fix: &str) -> String {
    match mode {
        Mode::Records => format!("drive: {unit} merged {commit} (records)"),
        Mode::ReviewFix => format!("drive: {unit} merged {commit}, CI {ci} (review-fix {fix}, not counted)"),
        Mode::Counted => {
            format!(
                "drive: {unit} merged {commit}, CI {ci}; merge {count} of {REVIEW_EVERY} since the review at {review}"
            )
        }
    }
}

/// Whether the record is, whole, what a merge of that mode logs.
pub fn completes(record: &str, mode: Mode, unit: &str, commit: &str) -> bool {
    let complete = || {
        let after = record.strip_prefix(&format!("drive: {unit} merged {commit}"))?;
        match mode {
            Mode::Records => (after == " (records)").then_some(()),
            Mode::ReviewFix => {
                matches!(fix_suffix(after_ci(after.strip_prefix(", ")?)?), Some(Exemption::Named(_))).then_some(())
            }
            Mode::Counted => {
                let after = after_ci(after.strip_prefix(", ")?)?.strip_prefix("; merge ")?;
                let mut digits = after.chars();
                let first = digits.next().filter(|digit| ('1'..='9').contains(digit))?;
                let review =
                    after[first.len_utf8()..].strip_prefix(&format!(" of {REVIEW_EVERY} since the review at "))?;
                sha(review).is_some_and(|(_, after)| after.is_empty()).then_some(())
            }
        }
    };
    complete().is_some()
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
    /// The merge's number among the counted ones since the review: the counted merges before it, plus it.
    pub count: u64,
    pub review: String,
}

/// Judges a merge of that mode against the log and main's history (`code`, the code commits since the
/// reviewed commit and before the merge). In this order, each refused before the next is looked at: a log
/// with no reset; an exemption (`fix`, `<review>:<finding>`) that is supplied, whatever the mode or a
/// retry, or that the mode needs, and does not name a finding of a review the log holds; a code commit no
/// record answers for, named with the record that logs it; a counted merge that is not logged yet when the
/// review is due.
pub fn cadence(text: &str, mode: Mode, unit: &str, commit: &str, fix: &str, code: &[Code]) -> Result<Cadence, String> {
    let reset = reset(text).map_err(|why| format!("the project log is not readable; fix it, then run again: {why}"))?;
    if mode == Mode::ReviewFix || !fix.is_empty() {
        let named = Fix::parse(fix).ok_or_else(|| {
            format!("a review fix names the review and the finding it repairs as <review>:<finding>, not '{fix}'")
        })?;
        reset.holds(named)?;
    }
    let history = history(text, &reset, code);
    if !history.missing.is_empty() {
        let records: Vec<String> =
            history.missing.iter().map(|(short, record)| format!("\n  {short}: {record}")).collect();
        return Err(format!(
            "main holds code commits after the review at {} that the project log has no counted or review-fix \
             record of (a run that stopped after its push leaves one). The lead logs each on main, below the \
             pending merge, as the record below, with its CI run in place of 'none seen' if there was \
             one:{}",
            history.review,
            records.concat()
        ));
    }
    // The merge is given whole and logged by its first eight digits.
    let logged = completed(text, mode, unit, &commit[..commit.len().min(8)]);
    if !logged && mode == Mode::Counted && history.counted >= REVIEW_EVERY {
        return Err(format!(
            "{} of {REVIEW_EVERY} merges since the review at {}: perform the overarching review and log its \
             reset record before another counted merge",
            history.counted, history.review
        ));
    }
    Ok(Cadence { logged, count: history.counted + 1, review: history.review })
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

    const RESET: &str =
        "review 9: 0 must, 3 should; the count restarts here, merge 0 of 3 since the review at abcdef01";
    const OLD_RESET: &str =
        "review 8: 1 must, 1 should; the count restarts here, merge 0 of 3 since the review at 11111111";

    /// A project file whose Log holds the records, each dated, after a Notes section that holds one too.
    fn log_of(records: &[&str]) -> String {
        let mut text =
            String::from("# project\n\n## Notes\n- 2026-12-01 drive: u merged 0badc0de, CI 9 (records)\n\n## Log\n");
        for record in records {
            writeln!(text, "- 2026-12-02 {record}").expect("a string takes a write");
        }
        text
    }

    /// The commit a short name stands for, as a whole hash.
    fn full(short: &str) -> String {
        format!("{short}{}", "0".repeat(40 - short.len()))
    }

    fn code(shorts: &[&str]) -> Vec<Code> {
        shorts.iter().map(|short| Code { commit: full(short), unit: "U-X".to_owned() }).collect()
    }

    fn counted(short: &str, n: u64) -> String {
        format!("drive: a merged {short}, CI 5; merge {n} of 3 since the review at abcdef01")
    }

    /// What the log says of the code commits: how many are counted, and which are missing.
    fn judged(records: &[&str], shorts: &[&str]) -> (u64, Vec<String>) {
        let text = log_of(records);
        let history = history(&text, &reset(&text).unwrap(), &code(shorts));
        (history.counted, history.missing.into_iter().map(|(short, _)| short).collect())
    }

    fn judge(records: &[&str], mode: Mode, commit: &str, fix: &str, shorts: &[&str]) -> Result<Cadence, String> {
        cadence(&log_of(records), mode, "u", commit, fix, &code(shorts))
    }

    #[test]
    fn the_last_reset_in_the_text_is_the_one() {
        let text = log_of(&[OLD_RESET, "drive: a merged 01234567 (records)", RESET]);
        let found = reset(&text).unwrap();
        assert_eq!(found.review, "abcdef01");
        assert_eq!(
            found.reviews,
            vec![Reviewed { number: 8, findings: Some(2) }, Reviewed { number: 9, findings: Some(3) }]
        );
        assert!(reset(&log_of(&[counted("01234567", 1).as_str()])).unwrap_err().contains("no 'review <n>"));
        assert!(reset(&log_of(&["some prose with merge 0 of 3 since the review at abcdef01"])).is_err());
        let range =
            "review 59 (11111111..22222222): none; the count restarts here, merge 0 of 3 since the review at 33333333";
        assert!(reset(&log_of(&[range])).is_err(), "a reset whose range ends elsewhere is none");
        let report = "review 59 (11111111..22222222): 0 Must, 1 Should; finding 1: lapsed; the count restarts here, merge 0 of 3 since the review at 22222222; findings 2-8 follow";
        assert_eq!(reset(&log_of(&[RESET, report])).unwrap().review, "22222222", "the review at the range's end");
        let text = format!(
            "{}\n## Notes\n- 2026-12-06 review 10: merge 0 of 3 since the review at 55555555\n",
            log_of(&[RESET])
        );
        assert_eq!(reset(&text).unwrap().review, "abcdef01", "only the Log holds records");
        assert_eq!(
            records("- 2026-12-02 outside\n## Log\n- 2026-12-02 in\n- 12-02 not dated\n## Next\n- 2026-12-03 out"),
            ["in"]
        );
    }

    #[test]
    fn findings_are_the_number_a_reset_counts_in_either_form() {
        for (record, findings) in [
            ("review 65 (a..b): 6 findings (1 high, 3 medium, 2 low) and 1 inherited nit", Some(6)),
            ("review 65: 12 Findings; the count restarts here", Some(12)),
            ("review 65: 0 findings", Some(0)),
            ("review 65: a few findings", None),
            ("review 65: x6 findings", None),
            ("review 65: 6 finding", None),
            ("review 3: 1 must, 6 should and 4 findings", Some(4)),
        ] {
            assert_eq!(finding_count(record), findings, "{record}");
        }
    }

    #[test]
    fn findings_are_the_must_and_should_an_older_reset_counts() {
        for (record, findings) in [
            ("review 3: 0 Must, 5 Should, 4 Nit", Some(5)),
            ("review 3: 1 must, 6 should, no nits", Some(7)),
            ("review 3: 12 MUST, 3 SHOULD", Some(15)),
            ("review 3: 0 must 5 should", None),
            ("review 3: must, 5 should", None),
            ("review 3: 2 must, should", None),
        ] {
            assert_eq!(finding_count(record), findings, "{record}");
        }
    }

    /// Each commit is answered by the whole records that name it, wherever they stand in the log.
    #[test]
    fn a_commit_is_answered_by_a_counted_or_a_valid_review_fix_record() {
        let at = |records: &[&str]| judged(records, &["01234567"]);
        let none = (0, vec![]);
        assert_eq!(at(&[RESET]), (0, vec!["01234567".to_owned()]));
        assert_eq!(at(&[RESET, &counted("01234567", 1)]), (1, vec![]));
        assert_eq!(
            at(&[RESET, "drive: a merged 01234567, CI 5 failure; merge 1 of 3 since the review at abcdef01"]),
            (1, vec![])
        );
        let fixed = "drive: a merged 01234567, CI 5 (review-fix 9:3, not counted)";
        assert_eq!(at(&[RESET, fixed]), none, "{fixed}");
        for unanswered in [
            // The unnamed forms of earlier reviews are read, and answer for no commit after the review.
            "drive: a merged 01234567, CI 5 (review-fix, not counted)",
            "drive: a merged 01234567 (review-fix merge, not counted)",
            "drive: a merged 01234567 (records)",
            "drive: g merged (records, 01234567); held",
            "drive: a merged 01234567, CI 5 (review-fix 9:999, not counted)",
            "drive: a merged 01234567, CI 5 (review-fix 7:1, not counted)",
            "drive: a merged 01234567 somehow",
            "drive: a merged 01234567, CI 5; merge of 3 since the review at abcdef01",
        ] {
            assert_eq!(at(&[RESET, unanswered]).1, vec!["01234567".to_owned()], "{unanswered}");
        }
    }

    /// The count is of commits: a record's place above or below the reset, a second record of the same
    /// commit, and a record of a commit outside the range, do not move it.
    #[test]
    fn the_count_is_of_distinct_commits_of_the_range() {
        let (a, b, c) = (counted("31234567", 2), counted("41234567", 2), counted("51234567", 3));
        let outside = counted("61234567", 1);
        // Two merges after the reviewed commit, one logged above the reset record, one below it.
        assert_eq!(judged(&[&a, OLD_RESET, &c], &["31234567", "51234567"]), (2, vec![]));
        // The same commit logged twice, within a side of the reset and across it, is one.
        assert_eq!(judged(&[&a, &a, RESET, &c], &["31234567", "51234567"]), (2, vec![]));
        assert_eq!(judged(&[&a, RESET, &a, &b], &["31234567", "41234567"]), (2, vec![]));
        assert_eq!(judged(&[RESET, &c, &c], &["51234567"]), (1, vec![]));
        // A record of a commit outside the range answers for none of it.
        assert_eq!(judged(&[RESET, &outside, &c], &["51234567"]), (1, vec![]));
        assert_eq!(judged(&[RESET, &outside], &["51234567"]), (0, vec!["51234567".to_owned()]));
        // A red record counts, and so does a merge whose CI never finished.
        let red = "drive: a merged 31234567, CI 4 failure; merge 1 of 3 since the review at abcdef01";
        let open = "drive: a merged 51234567, CI none unfinished; merge 2 of 3 since the review at abcdef01";
        assert_eq!(judged(&[RESET, red, open], &["31234567", "51234567"]), (2, vec![]));
        // What no record answers for is named with the counted record that logs it, the next numbers on.
        let text = log_of(&[RESET, &a]);
        let found = history(&text, &reset(&text).unwrap(), &code(&["31234567", "41234567", "51234567"]));
        assert_eq!(
            found.missing,
            vec![
                (
                    "41234567".to_owned(),
                    "drive: U-X merged 41234567, CI none seen; merge 2 of 3 since the review at abcdef01".to_owned()
                ),
                (
                    "51234567".to_owned(),
                    "drive: U-X merged 51234567, CI none seen; merge 3 of 3 since the review at abcdef01".to_owned()
                ),
            ]
        );
        assert_eq!(found.counted, 1);
    }

    #[test]
    fn a_review_fix_names_what_it_repairs() {
        let reviews = [
            RESET,
            "review 10 (11111111..22222222): 2 Must, 6 Should, 1 Nit; the count restarts here, merge 0 of 3 since the review at 22222222",
        ];
        let at = |fix: &str| judge(&reviews, Mode::ReviewFix, "deadbeef", fix, &[]);
        assert_eq!(at("10:1").map(|state| state.count), Ok(1), "a fix of a review the log has");
        assert_eq!(at("10:8").map(|state| state.count), Ok(1), "its last numbered finding");
        assert_eq!(at("9:3").map(|state| state.count), Ok(1), "an earlier review's, too");
        for (fix, why) in [
            ("10:9", "review 10 has 8 findings, not 9"),
            ("10:999", "review 10 has 8 findings, not 999"),
            ("9:4", "review 9 has 3 findings, not 4"),
            ("", "names the review and the finding"),
            ("10", "names the review and the finding"),
            ("10:", "names the review and the finding"),
            ("10:0", "names the review and the finding"),
            ("x:1", "names the review and the finding"),
            ("10:1 ", "names the review and the finding"),
            ("11:1", "review 11 has no reset record"),
        ] {
            let said = at(fix).unwrap_err();
            assert!(said.contains(why), "'{fix}': {said}");
        }
        let bare = ["review 9: merge 0 of 3 since the review at abcdef01"];
        let said = judge(&bare, Mode::ReviewFix, "deadbeef", "9:1", &[]).unwrap_err();
        assert!(said.contains("counts no '<n> findings'"), "{said}");
    }

    /// A supplied exemption is held to its review whatever the mode, and a retry of a merge logged already.
    #[test]
    fn a_supplied_exemption_is_checked_before_any_mode_or_retry() {
        let logged = line(Mode::ReviewFix, "u", "deadbeef", "5", "", "", "9:1");
        let records = line(Mode::Records, "u", "deadbeef", "", "", "", "");
        let done = line(Mode::Counted, "u", "deadbeef", "5", "1", "abcdef01", "");
        for (name, mode, record) in [
            ("a retry of a fix", Mode::ReviewFix, logged.as_str()),
            ("a records merge", Mode::Records, records.as_str()),
            ("a counted merge", Mode::Counted, done.as_str()),
            ("a counted merge not logged", Mode::Counted, "nothing"),
        ] {
            let said = judge(&[RESET, record], mode, "deadbeef", "9:999", &[]).unwrap_err();
            assert!(said.contains("review 9 has 3 findings, not 999"), "{name}: {said}");
            let said = judge(&[RESET, record], mode, "deadbeef", "x", &[]).unwrap_err();
            assert!(said.contains("names the review and the finding"), "{name}: {said}");
            assert!(judge(&[RESET, record], mode, "deadbeef", "9:3", &[]).is_ok(), "{name}: a good one");
        }
        let state = judge(&[RESET, &logged], Mode::ReviewFix, "deadbeef", "9:1", &[]).unwrap();
        assert!(state.logged, "a fix logged is finished");
        assert!(judge(&[RESET, &records], Mode::Records, "deadbeef", "", &[]).is_ok(), "no exemption, none checked");
    }

    /// What is wrong with the history is said before the review's limit is enforced, so that a due review
    /// does not hide the commit that has no record.
    #[test]
    fn a_missing_record_is_named_before_the_limit_is_enforced() {
        let (one, two, three) = (counted("11234567", 1), counted("21234567", 2), counted("31234567", 3));
        let due = [RESET, &one, &two, &three];
        let shorts = ["11234567", "21234567", "31234567"];
        let refused = judge(&due, Mode::Counted, "deadbeef", "", &shorts).unwrap_err();
        assert!(refused.starts_with("3 of 3 merges since the review at abcdef01: perform the overarching review"));
        let direct = ["11234567", "41234567", "21234567", "31234567"];
        let said = judge(&due, Mode::Counted, "deadbeef", "", &direct).unwrap_err();
        assert!(said.contains("41234567: drive: U-X merged 41234567, CI none seen; merge 4 of 3"), "{said}");
        assert!(!said.contains("perform the overarching review"), "{said}");
        let no_reset = judge(&[&one], Mode::Counted, "deadbeef", "", &[]).unwrap_err();
        assert!(no_reset.starts_with("the project log is not readable; fix it, then run again: "), "{no_reset}");
        assert!(judge(&[&one], Mode::ReviewFix, "deadbeef", "9:1", &[]).is_err(), "a fix needs a readable log too");
    }

    #[test]
    fn a_merge_not_logged_counts_one_more_and_a_logged_one_is_finished() {
        let (one, two) = (counted("11234567", 1), counted("21234567", 2));
        let two_merges = ["11234567", "21234567"];
        let counted_one = |records: &[&str], mode| judge(records, mode, "deadbeef", "9:1", &["11234567"]);
        assert_eq!(
            counted_one(&[RESET, &one], Mode::Counted),
            Ok(Cadence { logged: false, count: 2, review: "abcdef01".to_owned() })
        );
        let due = [RESET, &one, &two, &counted("31234567", 3)];
        let three = ["11234567", "21234567", "31234567"];
        assert_eq!(judge(&due, Mode::ReviewFix, "deadbeef", "9:1", &three).map(|state| state.count), Ok(4));
        assert_eq!(judge(&due, Mode::Records, "deadbeef", "", &three).map(|state| state.logged), Ok(false));
        let done = line(Mode::Counted, "u", "deadbeef", "5", "3", "abcdef01", "");
        assert_eq!(
            judge(&[RESET, &one, &two, &done], Mode::Counted, "deadbeef", "", &two_merges),
            Ok(Cadence { logged: true, count: 3, review: "abcdef01".to_owned() }),
            "a merge logged is finished, not refused"
        );
        // However its CI stood when it was logged, a merge logged is finished.
        for ci in ["5 unfinished", "none seen", "5 failure"] {
            let record = line(Mode::Counted, "u", "deadbeef", ci, "3", "abcdef01", "");
            let state = judge(&[RESET, &one, &two, &record], Mode::Counted, "deadbeef", "", &two_merges).unwrap();
            assert!(state.logged, "{record}");
        }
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

    #[test]
    fn the_writer_makes_the_records_the_reader_completes_and_judges() {
        for (mode, record, whole_form) in [
            (Mode::Records, line(Mode::Records, "u", "deadbeef", "", "", "", ""), Whole::Records("deadbeef")),
            (
                Mode::ReviewFix,
                line(Mode::ReviewFix, "u", "deadbeef", "321", "", "", "9:2"),
                Whole::ReviewFix("deadbeef", Exemption::Named(Fix { review: 9, finding: 2 })),
            ),
            (
                Mode::ReviewFix,
                line(Mode::ReviewFix, "u", "deadbeef", "321 failure", "", "", "9:2"),
                Whole::ReviewFix("deadbeef", Exemption::Named(Fix { review: 9, finding: 2 })),
            ),
            (
                Mode::Counted,
                line(Mode::Counted, "u", "deadbeef", "321", "2", "abcdef01", ""),
                Whole::Counted("deadbeef"),
            ),
            (
                Mode::Counted,
                line(Mode::Counted, "u", "deadbeef", "321 failure", "2", "abcdef01", ""),
                Whole::Counted("deadbeef"),
            ),
            (
                Mode::Counted,
                line(Mode::Counted, "u", "deadbeef", "none unfinished", "2", "abcdef01", ""),
                Whole::Counted("deadbeef"),
            ),
            (
                Mode::Counted,
                line(Mode::Counted, "u", "deadbeef", "321 unfinished", "2", "abcdef01", ""),
                Whole::Counted("deadbeef"),
            ),
            (
                Mode::Counted,
                line(Mode::Counted, "u", "deadbeef", "none seen", "2", "abcdef01", ""),
                Whole::Counted("deadbeef"),
            ),
            (
                Mode::ReviewFix,
                line(Mode::ReviewFix, "u", "deadbeef", "none seen", "", "", "9:2"),
                Whole::ReviewFix("deadbeef", Exemption::Named(Fix { review: 9, finding: 2 })),
            ),
        ] {
            assert!(completes(&record, mode, "u", "deadbeef"), "{record}");
            assert!(completed(&log_of(&[RESET, &record]), mode, "u", "deadbeef"), "{record}");
            assert_eq!(whole(&record), Some(whole_form), "{record}");
        }
        assert_eq!(
            line(Mode::Counted, "u", "deadbeef", "321", "2", "abcdef01", ""),
            "drive: u merged deadbeef, CI 321; merge 2 of 3 since the review at abcdef01"
        );
        assert_eq!(
            line(Mode::ReviewFix, "u", "deadbeef", "321", "", "", "64:1"),
            "drive: u merged deadbeef, CI 321 (review-fix 64:1, not counted)"
        );
    }

    #[test]
    fn a_gate_clause_after_the_ci_leaves_the_record_whole() {
        let gate = gate_clause("77", "0123456789ab");
        for (mode, ci_text) in [(Mode::Counted, "321"), (Mode::Counted, "321 failure"), (Mode::ReviewFix, "321")] {
            let record = line(mode, "u", "deadbeef", &format!("{ci_text}{gate}"), "2", "abcdef01", "9:2");
            assert!(record.contains(", gate: run 77 of the branch, tree 0123456789ab"), "{record}");
            assert!(completes(&record, mode, "u", "deadbeef"), "{record}");
            assert_eq!(whole(&record).map(Whole::commit), Some("deadbeef"), "{record}");
        }
        let broken =
            line(Mode::Counted, "u", "deadbeef", "321, gate: run x of the branch, tree 0123456", "2", "abcdef01", "");
        assert!(!completes(&broken, Mode::Counted, "u", "deadbeef"), "a gate clause that does not read");
    }

    /// A unit may be called anything the writer takes: one that is the word the record is split on too.
    #[test]
    fn a_unit_named_as_a_delimiter_round_trips() {
        for unit in ["merged", "drive:"] {
            for (mode, count) in [(Mode::Records, 0), (Mode::ReviewFix, 0), (Mode::Counted, 1)] {
                let record = line(mode, unit, "deadbeef", "321", &count.to_string(), "abcdef01", "9:1");
                assert!(completed(&log_of(&[RESET, &record]), mode, unit, "deadbeef"), "{unit} {mode:?}: {record}");
                assert_eq!(whole(&record).map(Whole::commit), Some("deadbeef"), "{unit} {mode:?}: {record}");
            }
        }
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
    fn a_record_is_inserted_as_one_line_at_the_end_of_the_log() {
        let written = |text: &str| insert(text, "2026-12-21", "new\n");
        for (before, after) in [
            ("# p\n## Log\n- a\n", "# p\n## Log\n- a\n- 2026-12-21 new\n"),
            ("## Log\n- a\n\n## Notes\n- b", "## Log\n- a\n- 2026-12-21 new\n\n## Notes\n- b"),
            ("## Log\n- a\n## Notes\n", "## Log\n- a\n- 2026-12-21 new\n## Notes\n"),
            ("## Log\n## Notes\n", "## Log\n- 2026-12-21 new\n## Notes\n"),
            ("## Log\n- a\n\n", "## Log\n- a\n- 2026-12-21 new\n\n"),
        ] {
            assert_eq!(written(before).as_deref(), Ok(after), "{before:?}");
        }
    }

    #[test]
    fn a_record_is_refused_where_it_would_not_be_one_added_line() {
        for text in ["", "# p\n## Notes\n- a\n", "## Logs\n", "## Log\n- a", "## Log"] {
            assert!(insert(text, "2026-12-21", "new").is_err(), "{text:?}");
        }
        for (date, record) in [("2026-12-21", ""), ("2026-12-21", "\n"), ("2026-12-21", "a\nb"), ("today", "new")] {
            assert!(insert("## Log\n", date, record).is_err(), "{date:?} {record:?}");
        }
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
