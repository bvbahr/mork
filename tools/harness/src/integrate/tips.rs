//! The integrated branch's tips, and the checkpoint a first run keeps so that a run again is the same
//! run: the tip it recorded must be the tip the branch still has, here and on origin, or the run is
//! refused. At its start that is before it pushes or logs; at the prune, which follows the record, the
//! record is pushed already, the branch stays and no size line is recorded.

/// The branch's tip in this checkout and on origin; none for a ref that is not there.
#[derive(Debug, PartialEq, Eq)]
pub struct Tips {
    pub local: Option<String>,
    pub remote: Option<String>,
}

impl Tips {
    /// Whether each tip that is there is the given one.
    fn at(&self, tip: &str) -> bool {
        [&self.local, &self.remote].into_iter().flatten().all(|there| there == tip)
    }

    /// Where the branch is, for a refusal.
    fn said(&self) -> String {
        let said = |tip: &Option<String>| tip.as_deref().unwrap_or("none").to_owned();
        format!("local {}, remote {}", said(&self.local), said(&self.remote))
    }
}

/// The tip of `refs/heads/<branch>` in the output of `git ls-remote --heads origin`, which names the
/// ref, whatever else matches the pattern.
pub fn remote_tip(listing: &str, branch: &str) -> Option<String> {
    let wanted = format!("refs/heads/{branch}");
    listing.lines().find_map(|line| {
        let (tip, name) = line.split_once('\t')?;
        (name == wanted && !tip.is_empty()).then(|| tip.to_owned())
    })
}

/// What a first run recorded of what it integrated, a field a line: the unit, the branch, the mode and
/// the branch's tip.
pub fn checkpoint(unit: &str, branch: &str, mode: &str, tip: &str) -> String {
    format!("{unit}\n{branch}\n{mode}\n{tip}\n")
}

/// The tip this run integrates: the one a first run recorded, which the branch must still have, or, for
/// a first run, the branch's own. Refuses a branch whose tips differ, one that is nowhere, a run that is
/// not the first's, and a branch that moved since.
pub fn tip(
    recorded: Option<&str>,
    short: &str,
    (unit, branch, mode): (&str, &str, &str),
    tips: &Tips,
) -> Result<String, String> {
    if let (Some(local), Some(remote)) = (&tips.local, &tips.remote)
        && local != remote
    {
        return Err(format!("{branch}'s tip differs: local {local}, remote {remote}"));
    }
    let Some(recorded) = recorded else {
        return tips
            .local
            .clone()
            .or_else(|| tips.remote.clone())
            .ok_or_else(|| format!("{branch} is on neither this checkout nor origin"));
    };
    // A checkpoint that was cut short, or has more than it was written with, names no tip to hold the
    // branch to: with both refs gone, an empty one would match them.
    let fields: Vec<&str> = recorded.lines().collect();
    let [first_unit, first_branch, first_mode, first_tip] = fields[..] else {
        return Err(format!("the checkpoint of {short} is not whole: {} fields, not four", fields.len()));
    };
    if first_tip.is_empty() {
        return Err(format!("the checkpoint of {short} is not whole: it records no tip"));
    }
    if (first_unit, first_branch, first_mode) != (unit, branch, mode) {
        return Err(format!(
            "{short} was integrated before as {first_unit}, {first_branch}, {first_mode}: not as {unit}, {branch}, {mode}"
        ));
    }
    if !tips.at(first_tip) {
        return Err(format!("{branch}'s tip moved since the first run: it was {first_tip}, it is {}", tips.said()));
    }
    Ok(first_tip.to_owned())
}

/// The refs to prune at the recorded tip, `local <tip>` and `remote <tip>` a line each, none when the
/// branch is gone from both. Refuses a branch that moved.
pub fn prunable(branch: &str, tip: &str, tips: &Tips) -> Result<String, String> {
    if !tips.at(tip) {
        return Err(format!(
            "{branch}'s tip moved since the first run, from {tip} to {}: nothing is pruned",
            tips.said()
        ));
    }
    let refs = [("local", &tips.local), ("remote", &tips.remote)]
        .into_iter()
        .filter_map(|(place, there)| there.as_ref().map(|there| format!("{place} {there}\n")))
        .collect();
    Ok(refs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: (&str, &str, &str) = ("u", "task/x", "counted");

    fn tips(local: Option<&str>, remote: Option<&str>) -> Tips {
        Tips { local: local.map(str::to_owned), remote: remote.map(str::to_owned) }
    }

    #[test]
    fn origins_listing_is_read_for_the_ref_named() {
        assert_eq!(remote_tip("abc\trefs/heads/task/x\n", "task/x").as_deref(), Some("abc"));
        assert_eq!(remote_tip("abc\trefs/heads/task/x\ndef\trefs/heads/task/xy\n", "task/xy").as_deref(), Some("def"));
        assert_eq!(remote_tip("abc\trefs/heads/other/task/x\n", "task/x"), None, "only the ref itself");
        assert_eq!(remote_tip("", "task/x"), None);
    }

    #[test]
    fn a_first_run_takes_the_branchs_tip_where_it_is() {
        assert_eq!(tip(None, "deadbeef", AT, &tips(Some("a"), Some("a"))), Ok("a".to_owned()));
        assert_eq!(tip(None, "deadbeef", AT, &tips(Some("a"), None)), Ok("a".to_owned()));
        assert_eq!(tip(None, "deadbeef", AT, &tips(None, Some("b"))), Ok("b".to_owned()));
    }

    #[test]
    fn a_branch_with_two_tips_or_none_is_refused() {
        assert_eq!(
            tip(None, "deadbeef", AT, &tips(Some("a"), Some("b"))),
            Err("task/x's tip differs: local a, remote b".to_owned())
        );
        let recorded = checkpoint("u", "task/x", "counted", "a");
        assert_eq!(
            tip(Some(&recorded), "deadbeef", AT, &tips(Some("a"), Some("b"))),
            Err("task/x's tip differs: local a, remote b".to_owned()),
            "a run again too"
        );
        assert_eq!(
            tip(None, "deadbeef", AT, &tips(None, None)),
            Err("task/x is on neither this checkout nor origin".to_owned())
        );
    }

    #[test]
    fn a_run_again_must_be_the_first_run_and_the_branch_where_it_was() {
        let recorded = checkpoint("u", "task/x", "counted", "a");
        assert_eq!(tip(Some(&recorded), "deadbeef", AT, &tips(Some("a"), Some("a"))), Ok("a".to_owned()));
        assert_eq!(
            tip(Some(&recorded), "deadbeef", AT, &tips(None, Some("a"))),
            Ok("a".to_owned()),
            "pruned here already"
        );
        assert_eq!(
            tip(Some(&recorded), "deadbeef", AT, &tips(None, None)),
            Ok("a".to_owned()),
            "pruned everywhere already"
        );
        for (name, run, said) in [
            (
                "a unit",
                ("v", "task/x", "counted"),
                "deadbeef was integrated before as u, task/x, counted: not as v, task/x, counted",
            ),
            (
                "a branch",
                ("u", "task/y", "counted"),
                "deadbeef was integrated before as u, task/x, counted: not as u, task/y, counted",
            ),
            (
                "a mode",
                ("u", "task/x", "records"),
                "deadbeef was integrated before as u, task/x, counted: not as u, task/x, records",
            ),
        ] {
            assert_eq!(
                tip(Some(&recorded), "deadbeef", run, &tips(Some("a"), Some("a"))),
                Err(said.to_owned()),
                "{name}"
            );
        }
        for moved in
            [tips(Some("b"), Some("a")), tips(Some("a"), Some("b")), tips(Some("b"), None), tips(None, Some("b"))]
        {
            let said = tip(Some(&recorded), "deadbeef", AT, &moved).unwrap_err();
            assert!(said.starts_with("task/x's tip "), "{moved:?}: {said}");
        }
        assert_eq!(
            tip(Some(&recorded), "deadbeef", AT, &tips(Some("b"), None)),
            Err("task/x's tip moved since the first run: it was a, it is local b, remote none".to_owned())
        );
    }

    #[test]
    fn a_checkpoint_that_is_not_whole_holds_no_branch_to_a_tip() {
        // With both refs gone, a tip that is empty or missing would match them: it must be refused.
        let gone = tips(None, None);
        for (name, recorded, said) in [
            ("no tip field", "u\ntask/x\ncounted\n", "the checkpoint of deadbeef is not whole: 3 fields, not four"),
            ("two fields", "u\ntask/x\n", "the checkpoint of deadbeef is not whole: 2 fields, not four"),
            ("nothing", "", "the checkpoint of deadbeef is not whole: 0 fields, not four"),
            ("an empty tip", "u\ntask/x\ncounted\n\n", "the checkpoint of deadbeef is not whole: it records no tip"),
            (
                "an extra field",
                "u\ntask/x\ncounted\na\nb\n",
                "the checkpoint of deadbeef is not whole: 5 fields, not four",
            ),
        ] {
            assert_eq!(tip(Some(recorded), "deadbeef", AT, &gone), Err(said.to_owned()), "{name}, both refs gone");
            assert_eq!(
                tip(Some(recorded), "deadbeef", AT, &tips(Some("a"), None)),
                Err(said.to_owned()),
                "{name}, a ref there"
            );
        }
        let whole = checkpoint("u", "task/x", "counted", "a");
        assert_eq!(tip(Some(&whole), "deadbeef", AT, &gone), Ok("a".to_owned()), "a whole one, pruned already");
    }

    #[test]
    fn the_refs_to_prune_are_those_there_at_the_recorded_tip() {
        assert_eq!(prunable("task/x", "a", &tips(Some("a"), Some("a"))), Ok("local a\nremote a\n".to_owned()));
        assert_eq!(prunable("task/x", "a", &tips(None, Some("a"))), Ok("remote a\n".to_owned()));
        assert_eq!(prunable("task/x", "a", &tips(Some("a"), None)), Ok("local a\n".to_owned()));
        assert_eq!(prunable("task/x", "a", &tips(None, None)), Ok(String::new()), "pruned already");
        assert_eq!(
            prunable("task/x", "a", &tips(Some("b"), None)),
            Err("task/x's tip moved since the first run, from a to local b, remote none: nothing is pruned".to_owned())
        );
        assert!(prunable("task/x", "a", &tips(Some("a"), Some("b"))).is_err());
    }
}
