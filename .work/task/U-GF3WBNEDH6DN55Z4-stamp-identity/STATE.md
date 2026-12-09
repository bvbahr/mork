---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'a build identity is never taken from an empty index when the real one exists or cannot be copied: the stamp fails, or the tracked-file list comes from an authoritative source'
  - stamp-test covers a tracked file matching an ignore rule on the path that used to fall back
  - the comment in scripts/stamp.sh says what the code does
  - CI green
---

# task/stamp-identity

## Purpose
A build identity must never certify two source trees as one build: stamp.sh's identity loses the tracked-file list when it falls back to an empty index, so it must fail instead, keeping one way of computing the identity.

## Scope
In: scripts/stamp.sh identity (the fallback and its comment), scripts/stamp-test.sh coverage of it.
Out: how build.sh and deploy use the identity; the stamp's other parts.

## Context & constraints
D-APOFYGVUKEGASUON (build.sh refuses a checkout that changed while it built) and D-RD4M4XKIL3AKTVZI (a measurement names its build) rest on the identity. One way of computing it: failing loudly is preferred over a second path that silently differs.

### Origin
Promoted from backlog: B-IDEIVQTQMJ7AFTIP Do not issue a build identity after losing the tracked-file list

### Why
A build's identity (scripts/stamp.sh, identity) is the tree of the files as they are, written from a throwaway index that starts as a copy of the real one. When the copy fails, or there is no index to copy, it starts empty, and its comment calls that "slower and as right". It is not: with the copied index `git add -A` keeps a tracked file that matches an ignore rule, and with an empty one it leaves that file out, so two contents of it give one stamp. scripts/build.sh compares the stamps taken before and after a build to refuse a checkout that changed while it built (D-APOFYGVUKEGASUON), and a measurement names its build by them (D-RD4M4XKIL3AKTVZI); on the fallback both can certify two source trees as the same build.

### Notes
From overarching review 6 (F1), 2026-12-09. Confirmed in a scratch repository: a tracked file `f` matched by `.gitignore`, written `one` then `two`, gives one tree from an empty index (4e46bc5 both times) and two from a copied one. mork tracks no such file today (`git ls-files -ci --exclude-standard` is empty), so the gap is latent.
- Fail the stamp when an existing index cannot be copied, or build the tracked-file list from an authoritative source (HEAD's tree, `git ls-files`) rather than an empty index; a missing index in a checkout is the same question.
- stamp-test covers a tracked file that matches an ignore rule on the fallback path.
- Correct the comment's "as right" with the fix.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- never from an empty index: scripts/stamp.sh identity copies the real index or dies ("the index … cannot be copied"); the empty-index fallback is gone, so there is one way of computing the identity. A missing index fails the same way (cp has nothing to copy). begin's `now=$(identity)` is the last command of its and-or list, so set -e stops begin on it too.
- stamp-test: the throwaway repository tracks a file its .gitignore matches (force-added); an edit to it must change the identity, and with the index moved away the identity must fail with "cannot be copied". Local run: exit 0. Negative control: stamp-test against origin/main's stamp.sh exits 1, the old fallback giving that checkout an identity (`changes 37b55b7d…`).
- comment: the block above the copy now says the real index is the list of tracked files, why no other start is taken, and that a missing or uncopyable index fails the stamp; the "slower and as right" claim is gone.
- CI green: run 48227563255 on ceba5ba0, linux (10m6s) and windows (4m1s) both passed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 stamp.sh identity fails without a copy of the real index; stamp-test covers a tracked, ignored file
- 2026-12-09 phase execute → finalize
