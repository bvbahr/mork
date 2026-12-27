//! main's CI since the last overarching review, which `integrate` does not wait for: every run that is
//! not green, on records commits too, and every code commit that has none. A green run hides none: an
//! older run can end red after a newer one ended green. A code commit with no run on main can be given
//! one after the fact, a dispatch at that very commit on another branch.

use std::collections::HashSet;

use super::{gate, log};

/// What there is to say of main's runs, a line each, and whether any of it is still to come: a run that
/// has not ended, a code commit without one, or a list that may hide one. A red run has ended: it is
/// said, and waited for no further.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub lines: Vec<String>,
    pub waiting: bool,
}

/// Judges `runs`, gh's list of main's runs, `<run> <commit> <status> <conclusion>` a line, against the
/// `code` commits since the review. `dispatched` is the same list of the dispatched runs of any branch: one
/// at a code commit that `runs` has none of stands for it, with its own result; the others are not said. `reviewed` says whether a commit is the reviewed one or before it,
/// whose runs that review answered for; `limit` is how many runs gh was asked for.
pub fn report(
    runs: &str,
    dispatched: &str,
    code: &[log::Code],
    limit: usize,
    reviewed: &dyn Fn(&str) -> bool,
) -> Result<Report, String> {
    let short = |commit: &str| commit[..commit.len().min(8)].to_owned();
    let mut report = Report { lines: Vec::new(), waiting: false };
    let runs = parsed(runs)?;
    let dispatched = parsed(dispatched)?;
    let ran: HashSet<&str> = runs.iter().map(|run| run.commit).collect();
    let lacking: HashSet<&str> =
        code.iter().map(|entry| entry.commit.as_str()).filter(|commit| !ran.contains(commit)).collect();
    let made_up = dispatched.iter().filter(|run| lacking.contains(run.commit));
    for run in runs.iter().filter(|run| !reviewed(run.commit)).chain(made_up) {
        let Some(outcome) = run.outcome else { continue };
        report.waiting |= outcome == UNFINISHED;
        report.lines.push(format!("run {} of {}: {outcome}", run.id, short(run.commit)));
    }
    // Newest first, as gh lists the runs.
    for entry in code.iter().rev().filter(|entry| lacking.contains(entry.commit.as_str())) {
        if dispatched.iter().any(|run| run.commit == entry.commit) {
            continue;
        }
        report.waiting = true;
        report.lines.push(format!("code commit {} has no run", short(&entry.commit)));
    }
    // A full list of dispatched runs matters only where one of them would be looked for.
    if runs.len() >= limit || (!lacking.is_empty() && dispatched.len() >= limit) {
        report.waiting = true;
        report.lines.push(format!("the list of runs is full at {limit}: older runs may be hidden"));
    }
    Ok(report)
}

const UNFINISHED: &str = "unfinished";

/// A line of gh's list; `outcome` is what there is to say of the run, nothing of a green one.
struct Run<'a> {
    id: &'a str,
    commit: &'a str,
    outcome: Option<&'a str>,
}

fn parsed(list: &str) -> Result<Vec<Run<'_>>, String> {
    let unread = |line: &str| format!("a line of gh's list of runs does not read: '{line}'");
    list.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut fields = line.split_whitespace();
            let (Some(id), Some(commit), Some(status)) = (fields.next(), fields.next(), fields.next()) else {
                return Err(unread(line));
            };
            if !id.bytes().all(|byte| byte.is_ascii_digit()) || !gate::whole_id(commit) {
                return Err(unread(line));
            }
            let outcome = match (status, fields.next()) {
                ("completed", Some("success")) => None,
                ("completed", conclusion) => Some(conclusion.unwrap_or("unknown")),
                _ => Some(UNFINISHED),
            };
            Ok(Run { id, commit, outcome })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use super::*;

    fn id(digit: char) -> String {
        digit.to_string().repeat(40)
    }

    fn list(runs: &[(u32, char, &str)]) -> String {
        let mut list = String::new();
        for (run, commit, state) in runs {
            writeln!(list, "{run} {} {state}", id(*commit)).unwrap();
        }
        list
    }

    fn judged(runs: &[(u32, char, &str)], code: &[char]) -> Report {
        made_up(runs, &[], code)
    }

    fn made_up(runs: &[(u32, char, &str)], dispatched: &[(u32, char, &str)], code: &[char]) -> Report {
        let code: Vec<log::Code> = code.iter().map(|c| log::Code { commit: id(*c), unit: "U".to_owned() }).collect();
        report(&list(runs), &list(dispatched), &code, 100, &|commit| commit == id('0')).unwrap()
    }

    fn said(lines: &[&str], waiting: bool) -> Report {
        Report { lines: lines.iter().map(|line| (*line).to_owned()).collect(), waiting }
    }

    #[test]
    fn a_newer_green_run_hides_no_older_one() {
        let green = "completed success";
        assert_eq!(judged(&[(2, 'b', green), (1, 'a', green)], &['a', 'b']), said(&[], false));
        assert_eq!(
            judged(&[(2, 'b', green), (1, 'a', "completed failure")], &['a', 'b']),
            said(&["run 1 of aaaaaaaa: failure"], false),
            "a red run has ended: said, and waited for no further"
        );
        assert_eq!(
            judged(&[(2, 'b', green), (1, 'a', "completed cancelled")], &['a', 'b']),
            said(&["run 1 of aaaaaaaa: cancelled"], false)
        );
        assert_eq!(
            judged(&[(2, 'b', green), (1, 'a', "in_progress ")], &['a', 'b']),
            said(&["run 1 of aaaaaaaa: unfinished"], true)
        );
        assert_eq!(judged(&[(1, 'a', "queued")], &['a']), said(&["run 1 of aaaaaaaa: unfinished"], true));
    }

    #[test]
    fn runs_of_records_commits_count_and_a_code_commit_needs_one() {
        // `e` is no code commit: its red run is said all the same, and it needs none.
        assert_eq!(
            judged(&[(3, 'e', "completed failure"), (1, 'a', "completed success")], &['a']),
            said(&["run 3 of eeeeeeee: failure"], false)
        );
        assert_eq!(
            judged(&[(3, 'b', "completed success")], &['a', 'b', 'c']),
            said(&["code commit cccccccc has no run", "code commit aaaaaaaa has no run"], true)
        );
        assert_eq!(judged(&[], &[]), said(&[], false), "nothing since the review");
    }

    #[test]
    fn a_dispatch_at_the_commit_makes_up_for_a_run_main_lacks_and_hides_none() {
        let green = "completed success";
        assert_eq!(made_up(&[], &[(7, 'a', green)], &['a']), said(&[], false));
        assert_eq!(
            made_up(&[], &[(7, 'a', "completed failure")], &['a']),
            said(&["run 7 of aaaaaaaa: failure"], false)
        );
        assert_eq!(made_up(&[], &[(7, 'a', "queued")], &['a']), said(&["run 7 of aaaaaaaa: unfinished"], true));
        // Where main has a run, or the commit is no code commit of the range, a dispatched run is not looked at.
        assert_eq!(
            made_up(&[(1, 'a', "completed failure")], &[(7, 'a', green), (8, 'e', "completed failure")], &['a']),
            said(&["run 1 of aaaaaaaa: failure"], false)
        );
    }

    #[test]
    fn what_the_review_answered_for_is_left_out_and_a_full_list_is_not_whole() {
        assert_eq!(judged(&[(1, '0', "completed failure")], &[]), said(&[], false), "the reviewed commit's");
        let full = format!("1 {} completed success\n", id('a'));
        let found = report(&full, "", &[], 1, &|_| false).unwrap();
        assert!(found.waiting && found.lines[0].contains("full at 1"), "{found:?}");
        for broken in ["1", "1 abc completed success", "x aaaa completed success"] {
            assert!(report(broken, "", &[], 9, &|_| false).is_err(), "{broken}");
        }
    }
}
