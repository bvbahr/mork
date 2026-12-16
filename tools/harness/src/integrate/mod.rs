//! What scripts/integrate.sh asks of the harness: the lead's steps after a merge on main are run in a
//! line by the script, and every reading of structured data or judgement in them is made here. The
//! project log's records (log.rs), what a checkout's changes are (tree.rs), what may be pruned of the
//! integrated branch (prune.rs), its tips and the checkpoint of the run (tips.rs), and the CI run's
//! state. The commands run git in the folder they are run in, the repository, and every git they run,
//! here and in the script, is the checkout's own (`identity::git`; the script clears the same
//! variables).

mod log;
mod prune;
mod tips;
mod tree;

use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Stdio;

use crate::identity::git;
use crate::{Done, Exit};

/// A command used wrongly is the usage; one that fails says why, in the script's words.
fn fail(said: impl Into<String>) -> Exit {
    Exit::fail(format!("integrate: {}", said.into()))
}

fn mode(word: &str) -> Result<log::Mode, Exit> {
    log::Mode::parse(word).ok_or_else(Exit::usage)
}

/// What git printed on stdout, or none when it failed.
fn git_out(args: &[&str]) -> Option<Vec<u8>> {
    let output = git(Path::new(".")).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    output.status.success().then_some(output.stdout)
}

fn git_text(args: &[&str]) -> Option<String> {
    git_out(args).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The record that a change inserts into the project's STATE.md: git's diff of the working tree against
/// the base, or of the commit against it.
fn inserted(path: &str, base: &str, commit: Option<&str>) -> Option<String> {
    inserted_by(path, base, commit, &git_text, &|file| fs::read_to_string(file).ok())
}

/// [`inserted`] on the reads it is made of: what git prints for its arguments, and a file's text. A read
/// that fails is no empty one: nothing is inserted that cannot be read.
fn inserted_by(
    path: &str,
    base: &str,
    commit: Option<&str>,
    git: &dyn Fn(&[&str]) -> Option<String>,
    file: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let range: Vec<&str> = std::iter::once(base).chain(commit).collect();
    let diff = |kind: &str| {
        let mut args = vec!["diff", kind, "--no-renames"];
        args.extend(&range);
        git(&args)
    };
    let numstat = diff("--numstat")?;
    let summary = diff("--summary")?;
    let hunks = diff("-U0")?;
    let after = match commit {
        Some(commit) => git(&["show", &format!("{commit}:{path}")])?,
        None => file(path)?,
    };
    tree::insertion(path, &numstat, &summary, &hunks, &after)
}

/// The tips of the branch here and on origin; origin's cannot be read when git cannot ask.
fn read_tips(branch: &str) -> Result<tips::Tips, Exit> {
    let local = git_text(&["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")])
        .map(|tip| tip.trim().to_owned())
        .filter(|tip| !tip.is_empty());
    let listing = git_text(&["ls-remote", "--heads", "origin", &format!("refs/heads/{branch}")])
        .ok_or_else(|| fail("origin's refs cannot be read"))?;
    Ok(tips::Tips { local, remote: tips::remote_tip(&listing, branch) })
}

/// `integrate <command> ...`.
pub fn dispatch(words: &[&str], out: &mut dyn Write) -> Done {
    match words {
        ["cadence", file, mode_word, unit, commit] => {
            let state = log::cadence(&fs::read_to_string(file)?, mode(mode_word)?, unit, commit).map_err(fail)?;
            let logged = if state.logged { "yes" } else { "no" };
            Ok(writeln!(out, "{logged} {} {}", state.count, state.review)?)
        }
        ["review-due", mode_word, count, review] => {
            let count = count.parse().map_err(|_| Exit::usage())?;
            if let Some(due) = log::due(mode(mode_word)?, count, review) {
                writeln!(out, "integrate: {due}")?;
            }
            Ok(())
        }
        ["log-line", mode_word, unit, commit, ci, count, review] => {
            Ok(writeln!(out, "{}", log::line(mode(mode_word)?, unit, commit, ci, count, review))?)
        }
        ["tip", file, short, unit, branch, mode_word] => {
            let recorded = if Path::new(file).exists() { Some(fs::read_to_string(file)?) } else { None };
            let tip =
                tips::tip(recorded.as_deref(), short, (unit, branch, mode_word), &read_tips(branch)?).map_err(fail)?;
            Ok(writeln!(out, "{tip}")?)
        }
        ["checkpoint", file, unit, branch, mode_word, tip] => {
            // The first run's checkpoint is the one that stays.
            if Path::new(file).exists() {
                return Ok(());
            }
            Ok(fs::write(file, tips::checkpoint(unit, branch, mode_word, tip))?)
        }
        ["tips", branch, tip] => {
            let refs = tips::prunable(branch, tip, &read_tips(branch)?).map_err(fail)?;
            Ok(write!(out, "{refs}")?)
        }
        ["tree", path, saved] => {
            let status = git_text(&["status", "--porcelain", "--untracked-files=all"])
                .ok_or_else(|| fail("git status failed"))?;
            let saved = fs::read_to_string(saved).ok();
            let tree = tree::tree(&status, path, saved.as_deref(), || inserted(path, "HEAD", None));
            Ok(writeln!(out, "{}", tree.word())?)
        }
        ["mode", commit, review_fix] => Ok(writeln!(out, "{}", merge_mode(commit, *review_fix == "yes")?.word())?),
        ["log-commit", path, saved, mode_word, unit, short] => {
            let record = inserted(path, "HEAD~1", Some("HEAD"));
            let saved = fs::read_to_string(saved).ok();
            let saved = saved.as_deref().map(|text| text.trim_end_matches('\n'));
            match record {
                Some(record)
                    if log::completes(&record, mode(mode_word)?, unit, short) && saved == Some(record.as_str()) =>
                {
                    Ok(())
                }
                _ => Err(Exit::status(1)),
            }
        }
        ["ci-verdict", short, line] => {
            let mut fields = line.split_whitespace();
            let (run, status, conclusion) = (fields.next(), fields.next(), fields.next().unwrap_or(""));
            match (run, status) {
                (Some(run), Some("completed")) if conclusion == "success" => Ok(writeln!(out, "{run}")?),
                (Some(run), Some("completed")) => {
                    Err(fail(format!("CI run {run} of main at {short} ended {conclusion}")))
                }
                _ => Err(Exit::status(3)),
            }
        }
        ["integrated", integration, tip] => {
            // A squash: merging the tip into the integration commit's parent is clean and gives the
            // integration commit's own tree. A tip that is the parent's own, or any ancestor, merges to
            // the parent's tree, which is not the squash's.
            let merged = git_text(&["merge-tree", "--write-tree", &format!("{integration}^"), tip]);
            let tree = git_text(&["rev-parse", &format!("{integration}^{{tree}}")]);
            match (merged, tree) {
                (Some(merged), Some(tree)) if merged.lines().next() == Some(tree.trim_end()) => Ok(()),
                _ => Err(Exit::status(1)),
            }
        }
        ["worktrees", repository, branch] => worktrees(Path::new(repository), branch, out),
        _ => Err(Exit::usage()),
    }
}

/// How the merge at `commit` is logged, by what it changed against its first parent.
fn merge_mode(commit: &str, review_fix: bool) -> Result<log::Mode, Exit> {
    let short = &commit[..commit.len().min(8)];
    git_text(&["rev-parse", "-q", "--verify", &format!("{commit}^")])
        .ok_or_else(|| fail(format!("{short} has no parent: nothing to diff")))?;
    let changed = git_out(&["diff", "--no-renames", "--name-only", "-z", &format!("{commit}^"), commit])
        .ok_or_else(|| fail(format!("git diff of {short} failed")))?;
    let paths = changed.split(|byte| *byte == 0).filter(|path| !path.is_empty());
    tree::mode(paths, review_fix).ok_or_else(|| fail(format!("{short} changes nothing against its first parent")))
}

/// What to do with each worktree that holds the branch out: a record is two NUL-ended fields, `remove` and
/// the path, or `keep` and what to report.
fn worktrees(repository: &Path, branch: &str, out: &mut dyn Write) -> Done {
    let listing =
        git_out(&["worktree", "list", "--porcelain", "-z"]).ok_or_else(|| fail("git's worktree list failed"))?;
    for checkout in prune::branch_worktrees(&listing, branch) {
        let verdict = match prune::judge(repository, &checkout) {
            prune::Verdict::IfClean if !clean(&checkout.path) => prune::Verdict::Keep("not clean"),
            verdict => verdict,
        };
        match verdict {
            prune::Verdict::Keep(why) => {
                out.write_all(b"keep\0worktree ")?;
                out.write_all(checkout.path.as_os_str().as_bytes())?;
                write!(out, ": {why}\0")?;
            }
            prune::Verdict::IfClean => {
                out.write_all(b"remove\0")?;
                out.write_all(checkout.path.as_os_str().as_bytes())?;
                out.write_all(b"\0")?;
            }
        }
    }
    Ok(())
}

/// Whether git lists no change, untracked files too, in the worktree; one it cannot read is not clean.
fn clean(path: &Path) -> bool {
    git(path)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|output| output.status.success() && output.stdout.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn called(words: &[&str]) -> (u8, String) {
        let mut out = Vec::new();
        let status = match dispatch(words, &mut out) {
            Ok(()) => 0,
            Err(exit) => exit.status,
        };
        (status, String::from_utf8(out).unwrap())
    }

    /// The script reads CI's state off a line of `gh run list`, once a poll, and acts on its status:
    /// the run's id when it is green, a failure when it ended any other way, and 3, which says to poll
    /// again, while it has not finished or the list is empty.
    #[test]
    fn a_ci_run_is_green_failed_or_not_yet_finished() {
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 completed success"]), (0, "321\n".to_owned()));
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 completed failure"]).0, 1);
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 completed cancelled"]).0, 1);
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 completed"]).0, 1, "a finished run with no conclusion");
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 in_progress "]).0, 3);
        assert_eq!(called(&["ci-verdict", "deadbeef", "321 queued"]).0, 3);
        assert_eq!(called(&["ci-verdict", "deadbeef", ""]).0, 3, "no run yet");
        let mut out = Vec::new();
        let said = dispatch(&["ci-verdict", "deadbeef", "321 completed failure"], &mut out).unwrap_err().said;
        assert_eq!(said.as_deref(), Some("integrate: CI run 321 of main at deadbeef ended failure"));
    }

    #[test]
    fn the_logs_commands_take_the_scripts_arguments() {
        let work = crate::stamp::tests::work("integrate-dispatch");
        let file = work.join("STATE.md");
        fs::write(
            &file,
            "## Log\n- 2026-12-01 review 9: merge 0 of 3 since the review at abcdef01\n\
             - 2026-12-02 drive: a merged 01234567, CI 5; merge 1 of 3 since the review at abcdef01\n",
        )
        .unwrap();
        let file = file.to_str().unwrap();
        assert_eq!(called(&["cadence", file, "counted", "a", "01234567"]), (0, "yes 1 abcdef01\n".to_owned()));
        assert_eq!(called(&["cadence", file, "counted", "a", "01234568"]), (0, "no 2 abcdef01\n".to_owned()));
        assert_eq!(called(&["cadence", file, "bogus", "a", "01234568"]).0, 2, "a mode that is none");
        let (status, line) = called(&["log-line", "counted", "u", "deadbeef", "321", "2", "abcdef01"]);
        assert_eq!(
            (status, line.as_str()),
            (0, "drive: u merged deadbeef, CI 321; merge 2 of 3 since the review at abcdef01\n")
        );
        assert_eq!(called(&["review-due", "counted", "2", "abcdef01"]), (0, String::new()));
        let (status, due) = called(&["review-due", "counted", "3", "abcdef01"]);
        assert_eq!((status, due.starts_with("integrate: REVIEW DUE: 3 merges")), (0, true));
        assert_eq!(called(&["review-due", "counted", "x", "abcdef01"]).0, 2, "a count that is none");
        fs::write(file, "## Log\n- 2026-12-01 review 9: merge 0 of 3 since the review at abcdef01\n").unwrap();
        assert_eq!(called(&["cadence", file, "records", "a", "01234567"]), (0, "no 1 abcdef01\n".to_owned()));
        fs::write(file, "## Log\n- 2026-12-02 drive: a merged 01234567 (records)\n").unwrap();
        assert_eq!(called(&["cadence", file, "records", "a", "01234567"]).0, 1, "no reset record");
    }

    #[test]
    fn the_first_checkpoint_stays() {
        let work = crate::stamp::tests::work("integrate-checkpoint");
        let file = work.join("checkpoint");
        let file = file.to_str().unwrap();
        assert_eq!(called(&["checkpoint", file, "u", "task/x", "counted", "aaa"]).0, 0);
        assert_eq!(called(&["checkpoint", file, "v", "task/y", "records", "bbb"]).0, 0);
        assert_eq!(fs::read_to_string(file).unwrap(), "u\ntask/x\ncounted\naaa\n");
    }

    /// What git prints for a diff of the one record's insertion, and a file as it is then.
    fn git_of(args: &[&str]) -> Option<String> {
        let state = ".work/project/U-A-test/STATE.md";
        let patch = "@@ -2,0 +3 @@\n+- 2026-12-16 drive: u merged deadbeef (records)\n";
        let (numstat, summary) = (format!("1\t0\t{state}\n"), String::new());
        match args {
            ["diff", "--numstat", ..] => Some(numstat),
            ["diff", "--summary", ..] => Some(summary),
            ["diff", "-U0", ..] => Some(patch.to_owned()),
            ["show", _] => Some("# p\n## Log\n- 2026-12-16 drive: u merged deadbeef (records)\n".to_owned()),
            _ => None,
        }
    }

    #[test]
    fn a_record_is_inserted_only_by_changes_git_could_all_read() {
        let state = ".work/project/U-A-test/STATE.md";
        let record = Some("drive: u merged deadbeef (records)".to_owned());
        let no_file = |_: &str| None;
        assert_eq!(inserted_by(state, "HEAD~1", Some("HEAD"), &git_of, &no_file), record);
        for failing in ["--numstat", "--summary", "-U0", "show"] {
            let fails = |args: &[&str]| if args.contains(&failing) { None } else { git_of(args) };
            assert_eq!(inserted_by(state, "HEAD~1", Some("HEAD"), &fails, &no_file), None, "{failing} fails");
        }
        let file = |_: &str| Some("# p\n## Log\n- 2026-12-16 drive: u merged deadbeef (records)\n".to_owned());
        assert_eq!(inserted_by(state, "HEAD", None, &git_of, &file), record, "the working tree's file");
        assert_eq!(inserted_by(state, "HEAD", None, &git_of, &no_file), None, "a file that cannot be read");
    }
}
