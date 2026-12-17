//! Where origin's main stands against a run of `integrate`. Two sessions push main, so a run finds it
//! at its integration commit, at its log commit, behind it (a first push is due), or advanced by what
//! the other session pushed meanwhile: that is accepted when it is commits of records alone, which the
//! run's log commit then goes on top of, and refused, naming the commit, when it is anything else.

/// What git prints on stdout for its arguments, or none when it failed.
pub type Git<'a> = &'a dyn Fn(&[&str]) -> Option<Vec<u8>>;

/// How origin's main stands against the integration commit and the run's log commit.
#[derive(Debug, PartialEq, Eq)]
pub enum Origin {
    /// Behind the integration commit: the first push is due.
    Behind,
    /// At the integration commit.
    Integration,
    /// At the log commit: the run is whole.
    Log,
    /// Past the integration commit (and the log commit's base, if there is one), by records alone, the
    /// log commit, if any, not among them: the log goes on top of what is there.
    Ahead,
    /// Past the log commit, by records alone: the log is pushed.
    AheadOfLog,
}

impl Origin {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::Integration => "integration",
            Self::Log => "log",
            Self::Ahead => "ahead",
            Self::AheadOfLog => "ahead-of-log",
        }
    }
}

/// Why a commit is no commit of records alone.
pub enum Unrecorded {
    Parents(usize),
    Code(String),
}

pub fn short(commit: &str) -> &str {
    &commit[..commit.len().min(8)]
}

/// The first commit of `range` (oldest first) that is not a single-parent commit that changes `.work/`
/// alone, and why; none when all are. A commit whose diff git cannot read is a failure, not a commit of
/// records.
pub fn unrecorded(git: Git, range: &str) -> Result<Option<(String, Unrecorded)>, String> {
    let between = git(&["rev-list", "--parents", "--reverse", range])
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok_or_else(|| format!("git cannot list the commits of {range}"))?;
    for line in between.lines() {
        let mut fields = line.split_whitespace();
        let Some(commit) = fields.next() else { continue };
        let extra = fields.count();
        if extra != 1 {
            return Ok(Some((commit.to_owned(), Unrecorded::Parents(extra))));
        }
        let changed = git(&["diff", "--no-renames", "--name-only", "-z", &format!("{commit}^"), commit])
            .ok_or_else(|| format!("git's diff of {} failed: it cannot be told whether it is code", short(commit)))?;
        let code = changed.split(|byte| *byte == 0).find(|path| !path.is_empty() && !path.starts_with(b".work/"));
        if let Some(path) = code {
            return Ok(Some((commit.to_owned(), Unrecorded::Code(String::from_utf8_lossy(path).into_owned()))));
        }
    }
    Ok(None)
}

/// What the other session put on `from..to`, said of the first commit that is not records.
fn records_only(git: Git, from: &str, to: &str) -> Result<(), String> {
    match unrecorded(git, &format!("{from}..{to}"))? {
        None => Ok(()),
        Some((commit, why)) => {
            let what = match why {
                Unrecorded::Parents(count) => format!("has {count} parents"),
                Unrecorded::Code(path) => format!("changes {path}"),
            };
            Err(format!(
                "origin's main {} has advanced past {} by commit {}, which {what}: only commits of records may sit \
                 on top of a merge this run finishes, so nothing is done",
                short(to),
                short(from),
                short(&commit)
            ))
        }
    }
}

/// Where origin's `remote` main stands against `integration` and `log_commit` (empty when the run has
/// made none), all full ids. A log commit is this run's when its parent is the integration commit or a
/// commit of records above it; origin's main must be past it, or at it, then. Anything but a main behind
/// the integration commit, at it or at the log commit, or past either by commits of records alone, is
/// refused, naming the commit that is not.
pub fn origin_in(git: Git, integration: &str, log_commit: &str, remote: &str) -> Result<Origin, String> {
    let ok = |args: &[&str]| git(args).is_some();
    let ancestor = |old: &str, new: &str| ok(&["merge-base", "--is-ancestor", old, new]);
    if !ok(&["cat-file", "-e", &format!("{remote}^{{commit}}")]) {
        return Err(format!("origin's main {} is not in this repository and cannot be fetched", short(remote)));
    }
    let own_log = !log_commit.is_empty();
    // What the log commit sits on: the integration commit, or records above it.
    let mut base = integration.to_owned();
    if own_log {
        let parent = git(&["rev-parse", &format!("{log_commit}^")])
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
            .filter(|parent| !parent.is_empty())
            .ok_or_else(|| format!("git cannot name the parent of the log commit {}", short(log_commit)))?;
        if parent != integration {
            if !ancestor(integration, &parent) {
                return Err(format!(
                    "the log commit {} is not on {}: nothing is done",
                    short(log_commit),
                    short(integration)
                ));
            }
            records_only(git, integration, &parent)?;
        }
        base = parent;
    }
    let past_base = base != integration;
    if remote == integration && !past_base {
        return Ok(Origin::Integration);
    }
    if own_log && remote == log_commit {
        return Ok(Origin::Log);
    }
    if !past_base && ancestor(remote, integration) {
        return Ok(Origin::Behind);
    }
    if own_log && ancestor(log_commit, remote) {
        records_only(git, log_commit, remote)?;
        return Ok(Origin::AheadOfLog);
    }
    if ancestor(integration, remote) {
        records_only(git, integration, remote)?;
        return Ok(Origin::Ahead);
    }
    Err(format!(
        "origin's main {} is not {}, nor behind it, nor its log commit, nor past it by commits of records",
        short(remote),
        short(integration)
    ))
}

/// The integration commit a run at HEAD is of, and its own log commit when HEAD is that: HEAD, whose
/// subject is `drive: <unit> merged <8 hex>`, with the merge among its ancestors, is the log commit of
/// that merge; any other HEAD is the integration commit. Printed as `<integration> <log commit or ->`.
pub fn commits_in(git: Git, unit: &str) -> Result<String, String> {
    let text = |args: &[&str]| git(args).map(|bytes| String::from_utf8_lossy(&bytes).trim_end().to_owned());
    let head = text(&["rev-parse", "HEAD"]).ok_or("git cannot name HEAD")?;
    let own = (|| {
        let subject = text(&["log", "-1", "--format=%s", "HEAD"])?;
        let named = subject.strip_prefix(&format!("drive: {unit} merged "))?;
        if named.len() != 8 || !named.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
            return None;
        }
        let merge = text(&["rev-parse", "-q", "--verify", &format!("{named}^{{commit}}")])?;
        let below = text(&["rev-parse", "-q", "--verify", "HEAD~1"])?;
        (merge.starts_with(named) && git(&["merge-base", "--is-ancestor", &merge, &below]).is_some()).then_some(merge)
    })();
    Ok(match own {
        Some(merge) => format!("{merge} {head}"),
        None => format!("{head} -"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A history of commits `name: parents`, and what each changes, for `origin_in`'s git. Names are
    /// the commits' ids; `a < b` is the ancestry the lines give.
    struct History {
        parents: Vec<(&'static str, Vec<&'static str>)>,
        changes: Vec<(&'static str, &'static str)>,
    }

    impl History {
        fn ancestors(&self, of: &str) -> Vec<String> {
            let mut seen = vec![of.to_owned()];
            let mut at = 0;
            while at < seen.len() {
                if let Some((_, parents)) = self.parents.iter().find(|(name, _)| *name == seen[at]) {
                    for parent in parents {
                        if !seen.iter().any(|known| known == parent) {
                            seen.push((*parent).to_owned());
                        }
                    }
                }
                at += 1;
            }
            seen
        }

        fn git(&self) -> impl Fn(&[&str]) -> Option<Vec<u8>> + '_ {
            move |args: &[&str]| match args {
                ["cat-file", "-e", spec] => {
                    let name = spec.strip_suffix("^{commit}")?;
                    self.parents.iter().any(|(known, _)| *known == name).then(Vec::new)
                }
                ["merge-base", "--is-ancestor", old, new] => {
                    self.ancestors(new).iter().any(|known| known == old).then(Vec::new)
                }
                ["rev-parse", spec] => {
                    let name = spec.strip_suffix('^')?;
                    let (_, parents) = self.parents.iter().find(|(known, _)| *known == name)?;
                    parents.first().map(|parent| parent.as_bytes().to_vec())
                }
                ["rev-list", "--parents", "--reverse", range] => {
                    let (from, to) = range.split_once("..")?;
                    let old = self.ancestors(from);
                    let mut lines = Vec::new();
                    for name in self.ancestors(to).iter().rev() {
                        if old.contains(name) {
                            continue;
                        }
                        let (_, parents) = self.parents.iter().find(|(known, _)| known == name)?;
                        lines.push(format!("{name} {}", parents.join(" ")));
                    }
                    Some(lines.join("\n").into_bytes())
                }
                ["diff", .., _, commit] => self
                    .changes
                    .iter()
                    .find(|(known, _)| known == commit)
                    .map(|(_, paths)| paths.replace(' ', "\0").into_bytes()),
                _ => None,
            }
        }
    }

    /// root - p - i (integration) - r1 - r2 (records), with c (code) off i, a merge m of i and r1, and the
    /// log commit l on i, and l2 on r1.
    fn history() -> History {
        History {
            parents: vec![
                ("root", vec![]),
                ("p", vec!["root"]),
                ("i", vec!["p"]),
                ("r1", vec!["i"]),
                ("r2", vec!["r1"]),
                ("c", vec!["i"]),
                ("m", vec!["i", "r1"]),
                ("l", vec!["i"]),
                ("l2", vec!["r1"]),
                ("r3", vec!["l"]),
                ("r4", vec!["r2", "c"]),
                ("c2", vec!["r1"]),
                ("r5", vec!["c2"]),
            ],
            changes: vec![
                ("r1", ".work/a.md"),
                ("r2", ".work/b.md .work/c.md"),
                ("c", "src/x.rs"),
                ("l", ".work/project/p/STATE.md"),
                ("l2", ".work/project/p/STATE.md"),
                ("r3", ".work/d.md"),
                ("c2", ".work/e.md src/y.rs"),
                ("r5", ".work/f.md"),
            ],
        }
    }

    #[test]
    fn origin_stands_at_behind_or_past_by_records() {
        let history = history();
        let git = history.git();
        let at = |log: &str, remote: &str| origin_in(&git, "i", log, remote);
        assert_eq!(at("", "i"), Ok(Origin::Integration));
        assert_eq!(at("", "p"), Ok(Origin::Behind));
        assert_eq!(at("", "root"), Ok(Origin::Behind));
        assert_eq!(at("l", "l"), Ok(Origin::Log));
        assert_eq!(at("l", "p"), Ok(Origin::Behind));
        assert_eq!(at("", "r1"), Ok(Origin::Ahead), "records on top of the merge");
        assert_eq!(at("", "r2"), Ok(Origin::Ahead), "two commits of records");
        assert_eq!(at("l", "r1"), Ok(Origin::Ahead), "a log commit made before the records came");
        assert_eq!(at("l", "r3"), Ok(Origin::AheadOfLog), "records on top of the log commit");
        assert_eq!(at("l2", "r1"), Ok(Origin::Ahead), "a log commit on records, origin at its base");
        assert_eq!(at("l2", "r2"), Ok(Origin::Ahead), "a log commit on records, origin past its base");
        assert_eq!(at("l2", "l2"), Ok(Origin::Log));
    }

    #[test]
    fn origin_past_by_anything_else_is_refused_by_name() {
        let history = history();
        let git = history.git();
        let at = |log: &str, remote: &str| origin_in(&git, "i", log, remote);
        let said = at("", "c").unwrap_err();
        assert!(said.contains("commit c, which changes src/x.rs"), "{said}");
        assert!(said.contains("origin's main c"), "{said}");
        let said = at("", "r4").unwrap_err();
        assert!(said.contains("commit c, which changes src/x.rs"), "code under a merge: {said}");
        let said = at("", "r5").unwrap_err();
        assert!(said.contains("commit c2, which changes src/y.rs"), "{said}");
        let said = at("l", "r4").unwrap_err();
        assert!(said.contains("origin's main"), "{said}");
        // A rewrite: main that is neither behind, at nor above the commits.
        let said = at("", "m").unwrap_err();
        assert!(said.contains("which has 2 parents"), "a merge above: {said}");
        let said = origin_in(&git, "r1", "", "c").unwrap_err();
        assert!(said.contains("is not r1, nor behind it"), "a sibling: {said}");
        let said = origin_in(&git, "i", "", "gone").unwrap_err();
        assert!(said.contains("is not in this repository"), "{said}");
        // A log commit that is not on the integration commit, or whose records are not.
        let said = origin_in(&git, "r2", "l", "r2").unwrap_err();
        assert!(said.contains("is not on r2"), "{said}");
        let nothing = |_: &[&str]| None;
        assert!(origin_in(&nothing, "i", "", "i").is_err(), "git that says nothing refuses");
    }

    /// A log commit on commits that are not records, or a main behind its base, is no run's own.
    #[test]
    fn a_log_commit_above_code_or_pushed_behind_is_refused() {
        let mut history = history();
        history.parents.push(("l3", vec!["c2"]));
        history.changes.push(("l3", ".work/project/p/STATE.md"));
        let git = history.git();
        let said = origin_in(&git, "i", "l3", "r1").unwrap_err();
        assert!(said.contains("changes src/y.rs"), "{said}");
        let said = origin_in(&git, "i", "l2", "p").unwrap_err();
        assert!(said.contains("is not"), "a main behind the log commit's base: {said}");
    }

    fn head_git<'a>(
        subject: &'a str,
        head: &'a str,
        below: &'a str,
        merges: &'a [(&'a str, &'a str)],
    ) -> impl Fn(&[&str]) -> Option<Vec<u8>> + 'a {
        move |args: &[&str]| match args {
            ["rev-parse", "HEAD"] => Some(format!("{head}\n").into_bytes()),
            ["log", "-1", "--format=%s", "HEAD"] => Some(format!("{subject}\n").into_bytes()),
            ["rev-parse", "-q", "--verify", "HEAD~1"] => Some(format!("{below}\n").into_bytes()),
            ["rev-parse", "-q", "--verify", spec] => {
                let short = spec.strip_suffix("^{commit}")?;
                merges
                    .iter()
                    .find(|(known, _)| known.starts_with(short))
                    .map(|(known, _)| format!("{known}\n").into_bytes())
            }
            ["merge-base", "--is-ancestor", old, new] => {
                merges.iter().any(|(known, under)| known == old && *under == *new).then(Vec::new)
            }
            _ => None,
        }
    }

    #[test]
    fn head_is_the_integration_commit_or_its_own_log_commit() {
        let full = |short: &str| format!("{short}{}", "0".repeat(40 - short.len()));
        let (merge, head, base) = (full("deadbeef"), full("1111"), full("2222"));
        let merges = [(merge.as_str(), base.as_str())];
        let log = "drive: u merged deadbeef";
        assert_eq!(commits_in(&head_git(log, &head, &base, &merges), "u"), Ok(format!("{merge} {head}")));
        assert_eq!(commits_in(&head_git("merge", &head, &base, &merges), "u"), Ok(format!("{head} -")));
        assert_eq!(commits_in(&head_git(log, &head, &base, &merges), "v"), Ok(format!("{head} -")), "another unit's");
        assert_eq!(
            commits_in(&head_git("drive: u merged deadbee", &head, &base, &merges), "u"),
            Ok(format!("{head} -")),
            "not eight hex digits"
        );
        assert_eq!(commits_in(&head_git("drive: u merged main", &head, &base, &merges), "u"), Ok(format!("{head} -")));
        let elsewhere = full("3333");
        assert_eq!(
            commits_in(&head_git(log, &head, &elsewhere, &merges), "u"),
            Ok(format!("{head} -")),
            "a merge that is not below HEAD"
        );
        assert!(commits_in(&|_: &[&str]| None, "u").is_err());
    }
}
