# task/main-free-during-ci: design, merging with a short lock

The owner approved it on 2026-12-27. astra reviewed it and verified the fixes; the last mend, the look at CI right before a review is logged, is the one astra named and was not read again. The reviews are on the shelf: briefs/short-lock-review-result.md and briefs/short-lock-verify-result.md.

## Why

What costs the sessions time is not the lock on main but what runs while it is held: the gate, about 4.5 minutes on a good night and more on a loaded host, and until tonight GitHub's CI, 14 to 23 minutes. A larger design took the lock away altogether, and nearly every fault found in it came from that. With the lock kept, only one session at a time touches main, as today.

So: **test outside the lock, merge inside it, wait for no CI.** Everything else stays as it is.

## A merge

1. **`mise run gate`, in the branch's own worktree, without the lock.** The branch has origin's main taken in. It runs check, analysis and test, as today. The worktree must be clean, untracked files too, and at the same commit before and after; nobody works in it meanwhile. Only then does it write down, in one step, the full id of the commit that passed. Several sessions can do this side by side. A green `ci.yml` run of the branch counts the same, as today.
2. **The squash and `mise run integrate`, in the main checkout, under the lock,** as today, but for these:
   - *Before the squash is committed:* its tree must be the gated commit's, the top-level `.work/` left out of both. If it isn't, nothing is committed or pushed, and it says why: main got new code, so take it in and gate again. New records on main don't matter.
   - *The gate isn't run again,* and CI isn't waited for. The log line says `CI <run> unfinished`, or `CI none seen` when the run isn't listed yet.
   - *github is pushed by the command,* right after origin, at the same commit; the private-content guard is required on both.
   - The size line, the pruning and the log line stay inside the lock and in today's order, so main can't move under them, and running again after a stop works as it does today.

Records commits go in as today, under the same lock.

**CI.** `mise run main-runs` prints every run on main since the last overarching review that isn't green: red, cancelled or still running, on records commits too, and each code commit that has no run. It does not stop at a green one, since an older run can end red after a newer one ended green. A red one gets a merge of its own that repairs it. `integrate` runs it at its start, and the lead right before a review is logged as done, since that line sets the range anew: a red run is reported with the review, and one that is unfinished, or missing where a code commit should have one, holds the line back until it has ended.

## What changes in the code

- new: `mise run gate`, and its note; `mise run main-runs`
- `integrate`: takes the gate's note in place of the lead's word (`--local-gate`); compares without the top-level `.work/`; no polling; pushes github, looked at by itself, so that a run stopped between the two pushes catches it up; prints the runs that aren't green
- `log.rs`: `unfinished` is no failure any more, and doesn't keep the branch
- `scripts/wall-check.sh`: leaves the top-level `.work/` out, as `test-support/src/sources.rs` does already

The log, the count, the reviews, `--review-fix`, the checkpoint, the proof before pruning and the hooks stay as they are. D-DOPSLJLRFM5PMA55 is amended. D-KA5BQEXW4ECSEZCJ stays.

## What it gives, and what it doesn't

- **How long the lock is held.** On the night of 26 to 27 December: 6.8 minutes from the squash to the log line, of which 2.0 after the gate had passed, CI not waited for. The 4.8 before that go outside. The 2.0 may grow: the main checkout then builds for the size line itself, where last night the gate had just built there. It is measured when it is built; if it is more than 4 minutes, the size line's build is looked at next.
- A gate that fails holds up nobody.
- Of 106 to 157 commits on main a day, 10 to 33 are code. Only those can make a gate stale, and only when they land during it.
- The sessions still share the main checkout, one at a time and briefly.
- **Stacked branches:** taking main in after the lower branch was squashed can silently undo what the upper one had changed back. That is so today as well. AGENTS.md gets a sentence: compare a stacked branch's difference before and after main is taken in.

## Tests, added to `integrate-test.sh`

- records land between the gate and the merge: merged without a second gate; code lands: refused, and main and origin are as before
- no note of a gate, one of another commit, a gate over a changed or untracked file, a commit made during the gate: refused
- two sessions at once: the second waits, and is refused if the first one's code made its gate stale
- stopped after each step and run again: nothing is pushed, logged or counted twice; stopped between origin and github: github gets the same commit
- of two runs on main the newer ends green first and the older red after it: the next merge says so; the same for a red run on a records commit, and for a run that isn't listed yet
- the third counted merge's run ends red just before the review is logged: it is reported; one still running or not listed holds the review's line back

## What the review changed

| Finding | What came of it |
|---|---|
| 1, high: a gate over uncommitted changes certifies what wasn't tested | Clean and at the same commit before and after |
| 2, high: a newer green run hides an older red one | No stopping at a green run: all since the last review. The verification found that a review's own line could still hide one: the same look is taken right before it |
| 3, high: a run stopped after the lock can't be taken up again | Cut: nothing runs after the lock |
| 4, medium: the worktree isn't pruned once it is set to the squash | Cut: it isn't set to it |
| 5, medium: two size lines at once | Cut: they stay under the lock |
| 6, medium: the wall check reads `.work/` | It leaves it out |

## For the builder, from the verification

- github is reconciled apart from origin, at the squash's own commit: today `pushing` in `scripts/integrate.sh` follows from origin alone, so a run stopped between the two pushes would skip github.
- `CI none seen` and `CI <run> unfinished` are pending, not red, wherever the log is read or a run is taken up again.
- The gate's note is written whole or not at all.
- The proof before pruning and the checks of the checkpoint stay.
- Only the top-level `.work/` is left out, of the comparison and of the wall check.

Also in the task, from its scope: a project log whose last line lacks its newline is refused before any push, and AGENTS.md says who writes a review's record.
