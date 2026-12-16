//! What a checkout's changes are to `integrate`: the one record of the project's log the command wrote
//! and did not commit (its pending change), what a merge's changed paths make it, and the log commit
//! that is the command's own.

use super::log;

/// The one dated line, inside the `## Log` section, that a change inserts into the project's STATE.md,
/// as the whole change: no other file, no deletion, no second line, no mode change. The inputs are
/// git's `diff --numstat`, `diff --summary` and `diff -U0` of the change (without renames) and the
/// file as it is after it.
pub fn insertion(path: &str, numstat: &str, summary: &str, hunks: &str, after: &str) -> Option<String> {
    if numstat.trim_end_matches('\n') != format!("1\t0\t{path}") || !summary.trim_end_matches('\n').is_empty() {
        return None;
    }
    let line = hunk_line(hunks)?;
    let added: Vec<&str> = hunks
        .lines()
        .filter(|line| line.starts_with('+') && line.chars().nth(1).is_some_and(|second| second != '+'))
        .collect();
    let added = added.join("\n");
    let record = log::dated(added.strip_prefix('+')?)?;
    if record.is_empty() || log::section_of(after, line)? != "## Log" {
        return None;
    }
    Some(record.to_owned())
}

/// The first line a zero-context hunk adds at, from `@@ -<a>[,0] +<line>[,1] @@`.
fn hunk_line(patch: &str) -> Option<usize> {
    patch.lines().find_map(|header| {
        let mut words = header.strip_prefix("@@ -")?.split(' ');
        let old = words.next()?;
        let new = words.next()?.strip_prefix('+')?;
        (words.next()? == "@@").then_some(())?;
        let all_digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        let (old_start, old_count) = old.split_once(',').map_or((old, None), |(start, count)| (start, Some(count)));
        let (new_start, new_count) = new.split_once(',').map_or((new, None), |(start, count)| (start, Some(count)));
        let shaped = all_digits(old_start)
            && old_count.is_none_or(|count| count == "0")
            && all_digits(new_start)
            && new_count.is_none_or(|count| count == "1");
        shaped.then(|| new_start.parse().ok()).flatten()
    })
}

/// How a checkout stands.
#[derive(Debug, PartialEq, Eq)]
pub enum Tree {
    Clean,
    /// Its only change is the record the command wrote and did not commit.
    Pending,
    Dirty,
}

impl Tree {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Pending => "pending",
            Self::Dirty => "dirty",
        }
    }
}

/// A checkout from git's `status --porcelain`: clean when it lists nothing; pending when the one change
/// is the project's STATE.md, modified, and what it inserts (`inserted`, asked only then) is the saved
/// record; dirty otherwise.
pub fn tree(status: &str, path: &str, saved: Option<&str>, inserted: impl FnOnce() -> Option<String>) -> Tree {
    let status = status.trim_end_matches('\n');
    if status.is_empty() {
        return Tree::Clean;
    }
    let only_the_log = status == format!(" M {path}") || status == format!("M  {path}");
    match saved {
        Some(saved) if only_the_log && inserted().is_some_and(|record| record == saved.trim_end_matches('\n')) => {
            Tree::Pending
        }
        _ => Tree::Dirty,
    }
}

/// How a merge is logged by what it changes: records when each path is under `.work/`, else a counted
/// merge, or a review fix when it is one. Renames are not followed, so a file moved into `.work/` is
/// a code file gone. Paths are bytes, as git reports them: a name that is no text is still a name.
pub fn mode<'a>(paths: impl IntoIterator<Item = &'a [u8]>, review_fix: bool) -> Option<log::Mode> {
    let mut any = false;
    let mut records = true;
    for path in paths {
        any = true;
        records &= path.starts_with(b".work/");
    }
    match (any, records, review_fix) {
        (false, ..) => None,
        (true, true, _) => Some(log::Mode::Records),
        (true, false, true) => Some(log::Mode::ReviewFix),
        (true, false, false) => Some(log::Mode::Counted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: &str = ".work/project/U-A-test/STATE.md";
    const AFTER: &str = "# p\n\n## Log\n- 2026-12-01 old\n- 2026-12-16 drive: u merged deadbeef (records)\n\n## Notes\n- 2026-12-06 note\n";
    const PATCH: &str = "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -4,0 +5 @@ ## Log\n+- 2026-12-16 drive: u merged deadbeef (records)\n";

    fn inserted(numstat: &str, summary: &str, patch: &str, after: &str) -> Option<String> {
        insertion(STATE, numstat, summary, patch, after)
    }

    #[test]
    fn the_one_line_the_command_wrote_is_read_out_of_its_change() {
        let numstat = format!("1\t0\t{STATE}\n");
        assert_eq!(inserted(&numstat, "", PATCH, AFTER).as_deref(), Some("drive: u merged deadbeef (records)"));
    }

    #[test]
    fn nothing_but_that_one_line_is_its_change() {
        let numstat = format!("1\t0\t{STATE}\n");
        let hunk = |header: &str| PATCH.replace("@@ -4,0 +5 @@", header);
        for (name, got) in [
            ("a deletion", inserted(&format!("1\t1\t{STATE}"), "", PATCH, AFTER)),
            ("a second line", inserted(&format!("2\t0\t{STATE}"), "", PATCH, AFTER)),
            ("another file", inserted("1\t0\tother.md", "", PATCH, AFTER)),
            ("a mode change", inserted(&numstat, " mode change 100644 => 100755 x\n", PATCH, AFTER)),
            ("no hunk", inserted(&numstat, "", "", AFTER)),
            ("a hunk that deletes", inserted(&numstat, "", &hunk("@@ -4,1 +5 @@"), AFTER)),
            ("a hunk that adds two", inserted(&numstat, "", &hunk("@@ -4,0 +5,2 @@"), AFTER)),
            (
                "an empty record",
                inserted(&numstat, "", &PATCH.replace("drive: u merged deadbeef (records)", ""), AFTER),
            ),
            ("an undated line", inserted(&numstat, "", &PATCH.replace("2026-12-16", "soon"), AFTER)),
            ("a line in another section", inserted(&numstat, "", &hunk("@@ -7,0 +8 @@"), AFTER)),
            ("a line past the file", inserted(&numstat, "", &hunk("@@ -4,0 +50 @@"), AFTER)),
        ] {
            assert_eq!(got, None, "{name}");
        }
    }

    #[test]
    fn a_hunk_may_leave_its_counts_out() {
        assert_eq!(hunk_line("@@ -4,0 +5 @@"), Some(5));
        assert_eq!(hunk_line("@@ -4 +5,1 @@ x"), Some(5));
        assert_eq!(hunk_line("@@ -4,2 +5 @@"), None);
        assert_eq!(hunk_line("@@ -x +5 @@"), None);
        assert_eq!(hunk_line("a\n@@ -1,0 +2 @@"), Some(2), "a header on a later line");
    }

    #[test]
    fn a_checkout_is_clean_pending_or_dirty() {
        let record = || Some("drive: u merged deadbeef (records)".to_owned());
        let saved = Some("drive: u merged deadbeef (records)\n");
        assert_eq!(tree("", STATE, None, || None), Tree::Clean);
        assert_eq!(tree(&format!(" M {STATE}\n"), STATE, saved, record), Tree::Pending);
        assert_eq!(tree(&format!("M  {STATE}\n"), STATE, saved, record), Tree::Pending, "staged");
        assert_eq!(tree(&format!(" M {STATE}\n"), STATE, None, record), Tree::Dirty, "no record saved");
        assert_eq!(tree(&format!(" M {STATE}\n"), STATE, saved, || None), Tree::Dirty, "more than the record");
        assert_eq!(
            tree(&format!(" M {STATE}\n"), STATE, saved, || Some("other".into())),
            Tree::Dirty,
            "another record"
        );
        assert_eq!(tree(&format!(" M {STATE}\n"), STATE, Some(""), record), Tree::Dirty, "an empty saved record");
        assert_eq!(tree("?? stray.txt\n", STATE, saved, record), Tree::Dirty, "an untracked file");
        assert_eq!(
            tree(&format!(" M {STATE}\n?? stray.txt\n"), STATE, saved, record),
            Tree::Dirty,
            "and another change"
        );
        assert_eq!(tree(&format!(" D {STATE}\n"), STATE, saved, record), Tree::Dirty, "a deleted log");
    }

    #[test]
    fn what_a_merge_changes_says_how_it_is_logged() {
        assert_eq!(mode([&b".work/a.md"[..], b".work/b/c.md"], false), Some(log::Mode::Records));
        assert_eq!(mode([&b".work/a.md"[..]], true), Some(log::Mode::Records), "a records merge is no review fix");
        assert_eq!(mode([&b".work/a.md"[..], b"src.txt"], false), Some(log::Mode::Counted));
        assert_eq!(mode([&b".work/a.md"[..], b"src.txt"], true), Some(log::Mode::ReviewFix));
        assert_eq!(mode([&b"work/a.md"[..]], false), Some(log::Mode::Counted));
        assert_eq!(mode([], false), None);
    }

    #[test]
    fn a_path_that_is_no_text_is_judged_by_its_bytes() {
        assert_eq!(mode([&b".work/\xff\xfe.md"[..]], false), Some(log::Mode::Records), "a name under .work/");
        assert_eq!(mode([&b".work/\xff.md"[..], b"src.txt"], false), Some(log::Mode::Counted));
        assert_eq!(mode([&b"\xff/.work/a.md"[..]], false), Some(log::Mode::Counted), "not under it");
        assert_eq!(mode([&b".work\xff"[..]], false), Some(log::Mode::Counted));
    }
}
