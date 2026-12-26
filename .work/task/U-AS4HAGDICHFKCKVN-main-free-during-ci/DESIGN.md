# task/main-free-during-ci: design

Not reviewed yet. One review, then it is built in the three steps below; each is a merge of its own and useful alone.

## What changes for a lead

`integrate` pushes the merge, notes its CI run in the log and ends, two or three minutes after it began. Main is free from then on. What CI made of the merge is asked for later: by the next `integrate`, and by one command at the start of a pass.

Main may be red for a while. The owner accepts that (2026-12-26, shelf sheet drive-calls/2026-12-26-open-questions, main-during-ci), so nothing here holds a merge back for a red run; it only makes sure a red run is told and written down.

## Step 1: the log record doesn't wait

The order in `scripts/integrate.sh`:

1. The checks, as today. One more: a project log whose last line lacks its newline is refused here, before anything is pushed.
2. Push the merge to origin, then the same commit to the remote `github`. It goes alone, before the log commit: CI skips a push that ends in records only by looking at the whole push, and its run is of the push's last commit.
3. Ask `gh` for the run of that commit, every 10 s for at most two minutes.
4. Write, commit and push the log record: `CI <run> unfinished`, or `CI none unfinished` when no run was found or github could not be reached. Both forms are in the log's grammar today.
5. Prune the branch and the builds. The proof stays as it is (the tip unmoved, its changes exactly the merge's); only the condition that CI was green goes. A repair starts from main.
6. Say what is still owed: the size line, and the review if it is due.

In `log.rs`, a record's CI is red, green or open. `unfinished` is open; today it reads as red. `integrate.sh` no longer asks whether a merge logged before was red.

### What a run became

`mise run integrate-owed` is new: a script that asks `gh`, and a harness command that judges the answers. `integrate` runs it among its checks, and a lead runs it at the start of a pass. It looks at the newest six code merges in main's history, which is two rounds of the review count, and says for each:

- ended red and not in the log: the exact line to add, `drive: CI <run> of <commit> ended <outcome>`, printed at every call until the log has it
- still running, or ended green: one word, nothing to do
- no run found: the push to `github` to make
- no size line: the command that makes it

It never refuses anything and writes nothing. When `gh` doesn't answer, it says so and `integrate` goes on.

A green run gets no line of its own: `unfinished` in an old record then means only that nobody wrote more, and CI still has the answer.

### The size line

`mise run sizes` builds the bundle of the checkout it stands in, so today it keeps main still for as long as the build takes. It gets a form that takes a commit and builds in a linked worktree kept for this, detached at that commit. The lead runs it after `integrate`, without the lock. The build measures what that folder costs on disk; if that is too much, the folder is removed after each run and the build is a cold one.

CI's own bundle can't be used in its place: CI makes no Linux bundle.

### A run that stops half-way

- Before the push: nothing happened, run it again.
- After the push, main still at the merge: run it again, as today.
- After the push, with another lead's commit on top: `integrate` can't go on, and need not. The next one already names a code commit without its record and prints the line to add.

## Step 2: records don't undo a gate

`reuse_in` compares whole trees, so any record on main after the branch's run undoes that run. It compares the top-level entries without `.work/` instead. Nothing in check, analysis or test reads `.work/` (AGENTS.md, light-test). The log's gate clause then names the tree the run tested, which need not be the merge's.

## Step 3: a counted suite run as the gate

`mise run suite-measure <commit>` runs the same suite on the measuring host in 6 to 7 minutes, against 6 to 20 here. `integrate` takes such a run in place of `--local-gate` when it was counted, passed, and is of a commit equal to the merge as step 2 compares them. Check and analysis are still run here. How the run's result is read from the measuring host is open; if it needs more than a file the run already leaves, this step is dropped and said so.

## Tests

`scripts/integrate-test.sh` gets a case for each of:
- a second merge while the first one's run is still going: both logged, both counted
- the first one's run ends red later: told by the next `integrate`, which still goes through, told again until the log has the line, and not after
- another lead's record between the two merges
- another lead's record between a push and the log record of a stopped run: the next merge prints the missing line
- no run found, and `gh` not answering
- a log without its last newline: refused, nothing pushed
- step 2: a green run of the same code with other records is taken, and one with other code is not

What the reviews of the first attempt found is kept as cases: a merge is counted once, however often a run is repeated, and the case that breaks off a run breaks off the one it means to.

## Documents that change with it

- AGENTS.md: `ci`, `integrate` and `cadence`. The lead no longer pushes to `github` by hand, and it says who writes a review's record: the lead, under `## Log`.
- D-DOPSLJLRFM5PMA55: what counts as the same code for a gate.
