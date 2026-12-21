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

/// What `ci-verdict` exits with while the run has not finished, and once it finished without success (it
/// prints `<run> <outcome>` then, which the log record carries).
const CI_PENDING: u8 = 3;
const CI_RED: u8 = 4;

const NAMELESS_FIX: &str = "a review fix names the review and the finding it repairs: --review-fix <review>:<finding>";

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

/// Writes a tracked file whole or not at all, keeping its mode: the text goes to a file in the git dir,
/// which is renamed over it. Beside it, what a stop leaves would be an untracked file, and the run again
/// refuses a checkout that holds one.
fn replace(path: &Path, text: &str) -> Done {
    let part = git_text(&["rev-parse", "--git-path", "integrate-part"])
        .ok_or_else(|| fail("git does not say where its folder is"))?;
    let part = Path::new(part.trim_end_matches('\n'));
    fs::write(part, text)?;
    fs::set_permissions(part, fs::metadata(path)?.permissions())?;
    Ok(fs::rename(part, path)?)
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
        ["cadence", file, mode_word, unit, commit, fix] => {
            let text = fs::read_to_string(file)?;
            let state = cadence_in(&git_out, &text, mode(mode_word)?, unit, commit, fix).map_err(fail)?;
            let logged = match (state.logged, state.red) {
                (false, _) => "no",
                (true, false) => "yes",
                (true, true) => "red",
            };
            Ok(writeln!(out, "{logged} {} {}", state.count, state.review)?)
        }
        ["review-due", mode_word, count, review] => {
            let count = count.parse().map_err(|_| Exit::usage())?;
            if let Some(due) = log::due(mode(mode_word)?, count, review) {
                writeln!(out, "integrate: {due}")?;
            }
            Ok(())
        }
        ["log-line", mode_word, unit, commit, ci, count, review, fix, gate] => {
            let mode = mode(mode_word)?;
            if mode == log::Mode::ReviewFix && log::Fix::parse(fix).is_none() {
                return Err(fail(NAMELESS_FIX));
            }
            Ok(writeln!(out, "{}", log::line(mode, unit, commit, &with_gate(ci, gate)?, count, review, fix))?)
        }
        ["log-insert", path, saved, date] => {
            let written = log::insert(&fs::read_to_string(path)?, date, &fs::read_to_string(saved)?).map_err(fail)?;
            replace(Path::new(path), &written)
        }
        ["reuse", merge, runs] => match reuse_in(&git_text, merge, runs) {
            Ok(found) => Ok(writeln!(out, "{found}")?),
            Err(why) => Err(fail(why)),
        },
        ["ancestry", integration, published] => ancestry_in(&git_out, integration, published).map_err(fail),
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
        ["mode", commit, fix] => {
            if !fix.is_empty() && log::Fix::parse(fix).is_none() {
                return Err(fail(NAMELESS_FIX));
            }
            Ok(writeln!(out, "{}", merge_mode(commit, !fix.is_empty())?.word())?)
        }
        ["log-commit", path, saved, mode_word, unit, short, parent, commit] => {
            // Both are commit ids, never names that move: the commit is the merge's own child, whole,
            // with that one parent (a second parent would bring history nothing gated).
            let parents = git_text(&["rev-list", "--parents", "-n1", commit]);
            if parents.is_none_or(|found| found.trim() != format!("{commit} {parent}")) {
                return Err(Exit::status(1));
            }
            let saved = fs::read_to_string(saved).ok();
            let saved = saved.as_deref().map(|text| text.trim_end_matches('\n'));
            match inserted(path, parent, Some(commit)) {
                Some(record)
                    if log::completes(&record, mode(mode_word)?, unit, short) && saved == Some(record.as_str()) =>
                {
                    Ok(())
                }
                _ => Err(Exit::status(1)),
            }
        }
        ["ci-verdict", line] => ci_verdict(line, out),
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

/// `gh`'s line of a CI run, `<run> <status> <conclusion>`, as the script's answer and status.
fn ci_verdict(line: &str, out: &mut dyn Write) -> Done {
    let mut fields = line.split_whitespace();
    let (run, status, conclusion) = (fields.next(), fields.next(), fields.next().unwrap_or(""));
    match (run, status) {
        (Some(run), Some("completed")) if conclusion == "success" => Ok(writeln!(out, "{run}")?),
        (Some(run), Some("completed")) => {
            // The record's outcome word: gh's own conclusion, or `unknown` when it has none.
            let known =
                !conclusion.is_empty() && conclusion.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_');
            writeln!(out, "{run} {}", if known { conclusion } else { "unknown" })?;
            Err(Exit::status(CI_RED))
        }
        _ => Err(Exit::status(CI_PENDING)),
    }
}

/// A merge judged against the log and main's history, which git answers for: the log's last reset names
/// the reviewed commit, the first-parent commits after it up to the merge's parent are the history, and
/// the ones that change something outside `.work/` are what the log's records have to answer for (log.rs).
/// Git that cannot establish it, or a log that gives no reset, refuses: there is no other reading.
fn cadence_in(
    git: &dyn Fn(&[&str]) -> Option<Vec<u8>>,
    text: &str,
    mode: log::Mode,
    unit: &str,
    commit: &str,
    fix: &str,
) -> Result<log::Cadence, String> {
    let reset =
        log::reset(text).map_err(|why| format!("the project log is not readable; fix it, then run again: {why}"))?;
    let git_text = |args: &[&str]| git(args).map(|bytes| String::from_utf8_lossy(&bytes).trim_end().to_owned());
    let review = &reset.review;
    // A hex run that a branch or tag of that name resolves elsewhere names no commit: what git resolves has
    // to start with the hex the log or the caller gave.
    let placed = |hex: &str, what: &str| {
        let full = git_text(&["rev-parse", "-q", "--verify", &format!("{hex}^{{commit}}")])
            .ok_or_else(|| format!("{what} {hex} is no commit of this repository: nothing is counted from it"))?;
        if full.starts_with(hex) {
            Ok(full)
        } else {
            Err(format!("{what} {hex} resolves to {full}, which does not start with it: a branch or tag of that name?"))
        }
    };
    let full = placed(review, "the review at")?;
    let merge = placed(commit, "the merge")?;
    let chain = git_text(&["rev-list", "--first-parent", &format!("{merge}^")])
        .ok_or_else(|| "git's history of main cannot be read".to_owned())?;
    let chain: Vec<&str> = chain.lines().collect();
    let paths_of = |commit: &str| git(&["diff", "--no-renames", "--name-only", "-z", &format!("{commit}^"), commit]);
    let unit_of = |commit: &str| {
        let trailers = git_text(&["log", "-1", "--format=%(trailers:key=Work,valueonly)", commit]).unwrap_or_default();
        trailers.lines().map(str::trim).find(|unit| !unit.is_empty()).unwrap_or("<unit>").to_owned()
    };
    let code = code_since(&chain, &full, &paths_of, &unit_of)?;
    log::cadence(text, mode, unit, commit, fix, &code)
}

/// What a first push of `integration` onto origin's `published` main would carry: the merge itself is one
/// commit with one parent (its tree is what was gated or logged, so a second parent would bring history
/// nothing gated), and everything between `published` and that parent is single-parent commits that
/// change `.work/` alone (an unpublished records update; a code commit there was never gated or counted
/// by this run). The first commit that is neither is named. Git that cannot say refuses.
fn ancestry_in(git: &dyn Fn(&[&str]) -> Option<Vec<u8>>, integration: &str, published: &str) -> Result<(), String> {
    let text = |args: &[&str]| git(args).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let short = |commit: &str| commit[..commit.len().min(8)].to_owned();
    let parents = text(&["rev-list", "--parents", "-n1", integration])
        .ok_or_else(|| format!("git cannot list the parents of {}", short(integration)))?;
    let parents = parents.split_whitespace().count().saturating_sub(1);
    if parents != 1 {
        return Err(format!(
            "{} has {parents} parents: a merge is pushed as a squash, one commit on one parent, or the history it \
             brings goes out untested",
            short(integration)
        ));
    }
    let between = text(&["rev-list", "--parents", "--reverse", &format!("{published}..{integration}^")])
        .ok_or_else(|| format!("git cannot list the commits between origin's main and {}", short(integration)))?;
    for line in between.lines() {
        let mut fields = line.split_whitespace();
        let Some(commit) = fields.next() else { continue };
        let extra = fields.count();
        if extra != 1 {
            return Err(format!(
                "unpublished commit {} has {extra} parents: only single-parent commits of records go out below a merge",
                short(commit)
            ));
        }
        let changed = git(&["diff", "--no-renames", "--name-only", "-z", &format!("{commit}^"), commit])
            .ok_or_else(|| format!("git's diff of {} failed: it cannot be told whether it is code", short(commit)))?;
        let code = changed
            .split(|byte| *byte == 0)
            .find(|path| !path.is_empty() && !path.starts_with(b".work/"))
            .map(|path| String::from_utf8_lossy(path).into_owned());
        if let Some(path) = code {
            return Err(format!(
                "unpublished commit {} changes {path}: code goes out only as the gated merge, so only commits of \
                 records may be unpublished below it",
                short(commit)
            ));
        }
    }
    Ok(())
}

/// The code commits (they change something outside `.work/`) of main's first-parent `chain`, newest first,
/// after the review's commit, oldest first, each with its unit. The review has to be on that chain: a reset
/// that is only a second parent's commit would make the walk run back to wherever the two met. A diff that
/// cannot be read is a failure, not a commit that is no code.
fn code_since(
    chain: &[&str],
    review: &str,
    paths_of: &dyn Fn(&str) -> Option<Vec<u8>>,
    unit_of: &dyn Fn(&str) -> String,
) -> Result<Vec<log::Code>, String> {
    let at = chain.iter().position(|commit| *commit == review).ok_or_else(|| {
        format!("the review's commit {review} is not on main's first-parent history before the merge: nothing is counted from it")
    })?;
    let mut code = Vec::new();
    for commit in chain[..at].iter().rev() {
        let changed = paths_of(commit).ok_or_else(|| {
            format!("git's diff of {} failed: it cannot be told whether it is code", &commit[..8.min(commit.len())])
        })?;
        let paths = changed.split(|byte| *byte == 0).filter(|path| !path.is_empty());
        if tree::mode(paths, false) == Some(log::Mode::Counted) {
            code.push(log::Code { commit: (*commit).to_owned(), unit: unit_of(commit) });
        }
    }
    Ok(code)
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

/// The record's CI text with the gate after it: `gate` is `<run> <tree>` as `reuse` printed it, or nothing
/// for a merge the lead's local suite gated.
fn with_gate(ci: &str, gate: &str) -> Result<String, Exit> {
    match gate.split_whitespace().collect::<Vec<_>>()[..] {
        [] => Ok(ci.to_owned()),
        [run, tree] => Ok(format!("{ci}{}", log::gate_clause(run, tree))),
        _ => Err(Exit::usage()),
    }
}

/// The branch's CI run whose result gates a merge in place of the lead's local suite: of `runs`, one
/// `<run> <tested commit> <status> <conclusion>` a line, newest first, the first that ended green and
/// tested a commit whose tree is the tree of `merge`, as `<run> <tree>`. The merge's tree is the whole
/// of the evidence; a run of another tree, red, unfinished, or of a commit git does not hold, is none,
/// and the reason says which kind there was.
fn reuse_in(git: &dyn Fn(&[&str]) -> Option<String>, merge: &str, runs: &str) -> Result<String, String> {
    let tree_of = |commit: &str| git(&["rev-parse", &format!("{commit}^{{tree}}")]).map(|tree| tree.trim().to_owned());
    let tree = tree_of(merge).ok_or_else(|| format!("git has no tree for {merge}"))?;
    let (mut listed, mut green, mut held) = (0, 0, 0);
    for line in runs.lines().filter(|line| !line.trim().is_empty()) {
        listed += 1;
        let mut fields = line.split_whitespace();
        let (Some(run), Some(commit), Some("completed"), Some("success")) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        // What goes to git is a whole hash, never a word that reads as an option.
        if !run.bytes().all(|byte| byte.is_ascii_digit())
            || commit.len() != 40
            || !commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            continue;
        }
        green += 1;
        match tree_of(commit) {
            Some(tested) if tested == tree => return Ok(format!("{run} {}", &tree[..tree.len().min(12)])),
            Some(_) => held += 1,
            None => {}
        }
    }
    Err(match (listed, green, held) {
        (0, _, _) => "the branch has no CI run".to_owned(),
        (_, 0, _) => format!("none of the branch's {listed} CI runs ended green"),
        _ => format!(
            "no green CI run of the branch tested the merge's tree {tree} ({held} of {green} green runs held another)"
        ),
    })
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
    /// the run's id when it is green, 4 and the run with its outcome when it ended any other way (what the
    /// merge's record says of it), and 3, which says to poll again, while it has not finished or the list
    /// is empty.
    #[test]
    fn a_ci_run_is_green_failed_or_not_yet_finished() {
        assert_eq!(called(&["ci-verdict", "321 completed success"]), (0, "321\n".to_owned()));
        assert_eq!(called(&["ci-verdict", "321 completed failure"]), (4, "321 failure\n".to_owned()));
        assert_eq!(called(&["ci-verdict", "321 completed timed_out"]), (4, "321 timed_out\n".to_owned()));
        assert_eq!(called(&["ci-verdict", "321 completed"]), (4, "321 unknown\n".to_owned()), "no conclusion");
        assert_eq!(called(&["ci-verdict", "321 completed Odd-One"]), (4, "321 unknown\n".to_owned()), "no word");
        assert_eq!(called(&["ci-verdict", "321 in_progress "]), (3, String::new()));
        assert_eq!(called(&["ci-verdict", "321 queued"]), (3, String::new()));
        assert_eq!(called(&["ci-verdict", ""]), (3, String::new()), "no run yet");
    }

    /// A merge's gate is a green run of the branch that tested the merge's own tree: the newest such run,
    /// and nothing else (another tree, red, unfinished, a commit git does not hold, a malformed line).
    #[test]
    fn a_branch_run_gates_a_merge_only_on_the_same_tree() {
        let commit = |digit: char| digit.to_string().repeat(40);
        // The merge and the commits of `a`s have one tree, those of `b`s another, those of `c`s none.
        let named = |args: &[&str]| -> Option<String> {
            let spec = args.last().copied()?;
            match spec.strip_suffix("^{tree}")?.chars().next()? {
                'm' | 'a' => Some("0123456789abcdef0123\n".to_owned()),
                'b' => Some("ffffffffffffffffffff\n".to_owned()),
                _ => None,
            }
        };
        let (a, b, c) = (commit('a'), commit('b'), commit('c'));
        let same = reuse_in(&named, "merge", &format!("9 {b} completed success\n8 {a} completed success\n"));
        assert_eq!(same, Ok("8 0123456789ab".to_owned()), "the newest run of the merge's tree");
        for runs in [
            String::new(),
            format!("9 {a} completed failure\n"),
            format!("9 {a} in_progress\n"),
            format!("9 {a} completed\n"),
            format!("9 {b} completed success\n"),
            format!("9 {c} completed success\n"),
            "9 -x completed success\n".to_owned(),
            format!("x {a} completed success\n"),
        ] {
            assert!(reuse_in(&named, "merge", &runs).is_err(), "{runs:?}");
        }
        assert!(reuse_in(&named, "merge", &format!("9 {b} completed success\n")).unwrap_err().contains("tested"));
        assert!(reuse_in(&named, "merge", &format!("9 {a} completed failure\n")).unwrap_err().contains("green"));
        assert!(reuse_in(&named, "merge", "").unwrap_err().contains("no CI run"));
    }

    #[test]
    fn the_logs_commands_take_the_scripts_arguments() {
        let work = crate::stamp::tests::work("integrate-dispatch");
        let file = work.join("STATE.md");
        fs::write(&file, "## Log\n- 2026-12-02 drive: a merged 01234567 (records)\n").unwrap();
        let file = file.to_str().unwrap();
        assert_eq!(called(&["cadence", file, "records", "a", "01234567", ""]).0, 1, "no reset record");
        assert_eq!(called(&["cadence", file, "bogus", "a", "01234568", ""]).0, 2, "a mode that is none");
        assert_eq!(called(&["unlogged", file, "HEAD"]).0, 2, "the command is merged into cadence");
        let (status, line) = called(&["log-line", "counted", "u", "deadbeef", "321", "2", "abcdef01", "", ""]);
        assert_eq!(
            (status, line.as_str()),
            (0, "drive: u merged deadbeef, CI 321; merge 2 of 3 since the review at abcdef01\n")
        );
        assert_eq!(
            called(&["log-line", "counted", "u", "deadbeef", "321", "2", "abcdef01", "", "77 0123456789ab"]).1,
            "drive: u merged deadbeef, CI 321, gate: run 77 of the branch, tree 0123456789ab; merge 2 of 3 since the review at abcdef01\n"
        );
        assert_eq!(
            called(&["log-line", "counted", "u", "deadbeef", "321", "2", "abcdef01", "", "77"]).0,
            2,
            "half a gate"
        );
        assert_eq!(
            called(&["log-line", "review-fix", "u", "deadbeef", "321", "", "", "9:2", ""]).1,
            "drive: u merged deadbeef, CI 321 (review-fix 9:2, not counted)\n"
        );
        assert_eq!(
            called(&["log-line", "review-fix", "u", "deadbeef", "321", "", "", "", ""]).0,
            1,
            "no name, no line"
        );
        assert_eq!(called(&["mode", "HEAD", "bogus"]).0, 1, "a name that is none");
        assert_eq!(called(&["review-due", "counted", "2", "abcdef01"]), (0, String::new()));
        let (status, due) = called(&["review-due", "counted", "3", "abcdef01"]);
        assert_eq!((status, due.starts_with("integrate: REVIEW DUE: 3 merges")), (0, true));
        assert_eq!(called(&["review-due", "counted", "x", "abcdef01"]).0, 2, "a count that is none");
    }

    const RESET: &str =
        "review 9: 1 must, 2 should; the count restarts here, merge 0 of 3 since the review at abcdef01";

    fn counted(commit: &str, n: u64) -> String {
        format!("drive: a merged {commit}, CI 5; merge {n} of 3 since the review at abcdef01")
    }

    fn state(records: &[&str]) -> String {
        records.iter().fold(String::from("## Log\n"), |text, record| format!("{text}- 2026-12-02 {record}\n"))
    }

    /// A repository for `cadence_in` to ask: its first-parent history oldest first (a short name, what the
    /// commit changes, none for a diff that cannot be read), and commits that lie off that history.
    fn repository(chain: &[(&str, Option<&str>)], off: &[&str]) -> impl Fn(&[&str]) -> Option<Vec<u8>> + use<> {
        let whole = |short: &str| format!("{short}{}", "0".repeat(40 - short.len()));
        let chain: Vec<(String, Option<String>)> =
            chain.iter().map(|(short, paths)| (whole(short), paths.map(str::to_owned))).collect();
        let known: Vec<String> =
            chain.iter().map(|(commit, _)| commit.clone()).chain(off.iter().map(|s| whole(s))).collect();
        move |args: &[&str]| match args {
            ["rev-parse", "-q", "--verify", spec] => {
                let spec = spec.strip_suffix("^{commit}")?;
                known.iter().find(|commit| commit.starts_with(spec)).map(|commit| format!("{commit}\n").into_bytes())
            }
            ["rev-list", "--first-parent", spec] => {
                let at = chain.iter().position(|(commit, _)| Some(commit.as_str()) == spec.strip_suffix('^'))?;
                let lines: Vec<&str> = chain[..at].iter().rev().map(|(commit, _)| commit.as_str()).collect();
                Some(lines.iter().map(|commit| [commit, "\n"].concat()).collect::<Vec<_>>().concat().into_bytes())
            }
            ["diff", .., _, commit] => {
                let (_, paths) = chain.iter().find(|(known, _)| known == commit)?;
                paths.as_ref().map(|paths| paths.replace(' ', "\0").into_bytes())
            }
            ["log", "-1", _, _] => Some(b"U-X\n".to_vec()),
            _ => None,
        }
    }

    fn at(
        git: &dyn Fn(&[&str]) -> Option<Vec<u8>>,
        records: &[&str],
        mode: log::Mode,
        merge: &str,
        fix: &str,
    ) -> Result<String, String> {
        let state = cadence_in(git, &state(records), mode, "a", merge, fix)?;
        Ok(format!("{} {} {}", state.logged, state.count, state.review))
    }

    const CODE: Option<&str> = Some("src.txt");

    /// The history is git's: a log that by position is not a count (a merge numbered above the reset record
    /// and another below it) is read, on the first run and the retry; a duplicate record, within a side of
    /// the reset or across it, and a record of a commit outside the range, count nothing more.
    #[test]
    fn the_count_is_main_history_whatever_the_positions_of_the_records() {
        let git = repository(
            &[("abcdef01", CODE), ("31234567", CODE), ("51234567", CODE), ("99999999", CODE)],
            &["61234567"],
        );
        let (a, b) = (counted("31234567", 2), counted("51234567", 2));
        let log = [a.as_str(), RESET, b.as_str()];
        assert_eq!(at(&git, &log, log::Mode::Counted, "99999999", ""), Ok("false 3 abcdef01".to_owned()));
        let own = counted("99999999", 3);
        let logged = [a.as_str(), RESET, b.as_str(), own.as_str()];
        assert_eq!(
            at(&git, &logged, log::Mode::Counted, "99999999", ""),
            Ok("true 3 abcdef01".to_owned()),
            "the retry"
        );
        let duplicated = [a.as_str(), a.as_str(), RESET, a.as_str(), b.as_str(), b.as_str()];
        assert_eq!(at(&git, &duplicated, log::Mode::Counted, "99999999", ""), Ok("false 3 abcdef01".to_owned()));
        let outside = counted("61234567", 1);
        let other = [RESET, a.as_str(), b.as_str(), outside.as_str()];
        assert_eq!(at(&git, &other, log::Mode::Counted, "99999999", ""), Ok("false 3 abcdef01".to_owned()));
    }

    /// Three counted merges above the reset record are three, and git failing to place anything refuses:
    /// there is no reading by position to fall back on.
    #[test]
    fn three_merges_carried_above_the_reset_are_due_and_nothing_is_read_by_position() {
        let chain =
            [("abcdef01", CODE), ("11234567", CODE), ("21234567", CODE), ("31234567", CODE), ("99999999", CODE)];
        let git = repository(&chain, &[]);
        let (one, two, three) = (counted("11234567", 1), counted("21234567", 2), counted("31234567", 3));
        let log = [one.as_str(), two.as_str(), three.as_str(), RESET];
        let said = at(&git, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(
            said.starts_with("3 of 3 merges since the review at abcdef01: perform the overarching review"),
            "{said}"
        );
        assert!(at(&git, &log, log::Mode::ReviewFix, "99999999", "9:1").is_ok(), "a fix is no counted merge");
        // The merge's own hash that git cannot resolve, a review it cannot place, a history it cannot read.
        let said = at(&git, &log, log::Mode::Counted, "98765432", "").unwrap_err();
        assert!(said.contains("is no commit of this repository"), "{said}");
        let no_review = repository(&[("11234567", CODE), ("99999999", CODE)], &[]);
        let said = at(&no_review, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(said.contains("the review at abcdef01 is no commit"), "{said}");
        let nothing = |_: &[&str]| None;
        assert!(at(&nothing, &log, log::Mode::Counted, "99999999", "").is_err());
        let side = repository(&[("11234567", CODE), ("99999999", CODE)], &["abcdef01"]);
        let said = at(&side, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(said.contains("not on main's first-parent history"), "a reset that is a second parent's: {said}");
    }

    /// An unlogged direct commit is named, with its record, though the review is already due; a failed diff
    /// is a refusal.
    #[test]
    fn what_is_wrong_with_the_history_is_said_before_the_limit_is_enforced() {
        let chain = [
            ("abcdef01", CODE),
            ("11234567", CODE),
            ("21234567", CODE),
            ("31234567", CODE),
            ("41234567", Some("AGENTS.md")),
            ("99999999", CODE),
        ];
        let git = repository(&chain, &[]);
        let (one, two, three) = (counted("11234567", 1), counted("21234567", 2), counted("31234567", 3));
        let log = [RESET, one.as_str(), two.as_str(), three.as_str()];
        let said = at(&git, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(
            said.contains(
                "41234567: drive: U-X merged 41234567, CI none unfinished; merge 4 of 3 since the review at abcdef01"
            ),
            "{said}"
        );
        assert!(!said.contains("perform the overarching review"), "{said}");
        assert!(!said.contains("git reset"), "the refusal advises no repair: {said}");
        let unreadable =
            repository(&[("abcdef01", CODE), ("11234567", CODE), ("21234567", None), ("99999999", CODE)], &[]);
        let said = at(&unreadable, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(said.contains("diff of 21234567 failed"), "{said}");
    }

    /// What git resolves has to start with the hex given: a branch or tag named like the review's short hash,
    /// or like the merge's, that points elsewhere is refused, and the whole hash passes.
    #[test]
    fn a_ref_named_like_a_short_hash_is_no_commit() {
        let git = repository(&[("abcdef01", CODE), ("99999999", CODE)], &["77777777"]);
        let whole = |short: &str| format!("{short}{}", "0".repeat(40 - short.len()));
        let named = |name: &'static str, target: String| {
            let git = &git;
            move |args: &[&str]| match args {
                ["rev-parse", "-q", "--verify", spec] if *spec == format!("{name}^{{commit}}") => {
                    Some(format!("{target}\n").into_bytes())
                }
                _ => git(args),
            }
        };
        let log = [RESET];
        assert!(at(&git, &log, log::Mode::Counted, &whole("99999999"), "").is_ok(), "the whole hash passes");
        assert!(at(&git, &log, log::Mode::Counted, "99999999", "").is_ok(), "a short hash that is one");
        let elsewhere = named("abcdef01", whole("77777777"));
        let said = at(&elsewhere, &log, log::Mode::Counted, &whole("99999999"), "").unwrap_err();
        assert!(said.contains("the review at abcdef01 resolves to 77777777"), "{said}");
        let elsewhere = named("99999999", whole("77777777"));
        let said = at(&elsewhere, &log, log::Mode::Counted, "99999999", "").unwrap_err();
        assert!(said.contains("the merge 99999999 resolves to 77777777"), "{said}");
        assert!(
            at(&elsewhere, &log, log::Mode::Counted, &whole("99999999"), "").is_ok(),
            "the whole hash is no ref's name"
        );
    }

    /// A supplied exemption is held to its review before any mode, and before a retry of a merge logged.
    #[test]
    fn a_supplied_exemption_is_held_to_its_review_in_every_mode() {
        let git = repository(&[("abcdef01", CODE), ("99999999", CODE)], &[]);
        let fixed = "drive: a merged 99999999, CI 5 (review-fix 9:1, not counted)";
        let records = "drive: a merged 99999999 (records)";
        for (mode, log) in [
            (log::Mode::ReviewFix, vec![RESET]),
            (log::Mode::ReviewFix, vec![RESET, fixed]),
            (log::Mode::Records, vec![RESET]),
            (log::Mode::Records, vec![RESET, records]),
            (log::Mode::Counted, vec![RESET]),
        ] {
            for fix in ["9:999", "9:4", "7:1", "x"] {
                assert!(at(&git, &log, mode, "99999999", fix).is_err(), "{mode:?} {log:?} {fix}");
            }
            assert!(at(&git, &log, mode, "99999999", "9:3").is_ok(), "{mode:?} {log:?}");
        }
    }

    /// What main's history since the review asks of the log: code only (no `.work/`-only or empty commit), the
    /// review on the first-parent chain, and a diff that cannot be read is a refusal, not a skipped commit.
    #[test]
    fn main_history_since_the_review_is_read_whole_or_refused() {
        let chain = ["dddddddd", "cccccccc", "bbbbbbbb", "aaaaaaaa"];
        let diff = |commit: &str| match commit {
            "cccccccc" => Some(b".work/x.md\0".to_vec()),
            "bbbbbbbb" => Some(b"src.txt\0.work/y\0".to_vec()),
            "dddddddd" => Some(Vec::new()),
            _ => None,
        };
        let unit = |commit: &str| format!("U-{commit}");
        assert_eq!(
            code_since(&chain, "aaaaaaaa", &diff, &unit),
            Ok(vec![log::Code { commit: "bbbbbbbb".to_owned(), unit: "U-bbbbbbbb".to_owned() }]),
            "records and empty commits are no code"
        );
        let failing = |commit: &str| if commit == "bbbbbbbb" { None } else { diff(commit) };
        let said = code_since(&chain, "aaaaaaaa", &failing, &unit).unwrap_err();
        assert!(said.contains("diff of bbbbbbbb failed"), "{said}");
        let side = code_since(&chain, "eeeeeeee", &diff, &unit).unwrap_err();
        assert!(side.contains("not on main's first-parent history"), "a second parent's commit: {side}");
    }

    /// What two unpublished commits change, by path (a space between paths), for `ancestry_in`'s git.
    static UNPUBLISHED_RECORDS: [(&str, &str); 2] = [("c1", ".work/a.md .work/b.md"), ("c2", "")];
    static UNPUBLISHED_CODE: [(&str, &str); 2] = [("c1", ".work/a.md src/x.rs"), ("c2", "")];

    /// The first push carries the merge's whole ancestry from origin: the merge has one parent, and what
    /// lies between is single-parent commits of records. The first commit that is not is named.
    #[test]
    fn a_first_push_carries_one_parent_and_only_records_below_it() {
        // Between origin and the merge's parent, oldest first: a commit's parents and what it changes.
        let git =
            |parents_of_merge: &'static str, between: &'static str, diffs: &'static [(&'static str, &'static str)]| {
                move |args: &[&str]| -> Option<Vec<u8>> {
                    match args {
                        ["rev-list", "--parents", "-n1", _] => Some(parents_of_merge.as_bytes().to_vec()),
                        ["rev-list", "--parents", "--reverse", range] if range.ends_with('^') => {
                            Some(between.as_bytes().to_vec())
                        }
                        ["diff", .., _, commit] => diffs
                            .iter()
                            .find(|(known, _)| known == commit)
                            .map(|(_, paths)| paths.replace(' ', "\0").into_bytes()),
                        _ => None,
                    }
                }
            };
        let records = &UNPUBLISHED_RECORDS[..];
        let ok = git("m p", "c1 p0\nc2 c1\n", records);
        assert_eq!(ancestry_in(&ok, "m", "o"), Ok(()), "records below a squash, and nothing below");
        assert_eq!(ancestry_in(&git("m p", "", &[]), "m", "o"), Ok(()), "nothing unpublished");
        let said = ancestry_in(&git("m p q", "", &[]), "m", "o").unwrap_err();
        assert!(said.contains("m has 2 parents"), "{said}");
        assert!(ancestry_in(&git("m", "", &[]), "m", "o").unwrap_err().contains("0 parents"));
        let said = ancestry_in(&git("m p", "c1 p0\nc2 c1\n", &UNPUBLISHED_CODE), "m", "o").unwrap_err();
        assert!(said.contains("unpublished commit c1 changes src/x.rs"), "{said}");
        let said = ancestry_in(&git("m p", "c1 p0 p1\n", records), "m", "o").unwrap_err();
        assert!(said.contains("unpublished commit c1 has 2 parents"), "{said}");
        let said = ancestry_in(&git("m p", "c1 p0\nc9 c1\n", records), "m", "o").unwrap_err();
        assert!(said.contains("diff of c9 failed"), "a diff git cannot read: {said}");
        let nothing = |_: &[&str]| None;
        assert!(ancestry_in(&nothing, "m", "o").is_err(), "git that says nothing refuses");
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
