---
phase: initialize
parent: U-H6ENG7RWTVIE7KFY
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - In two servers of the test set that differ in one rule, the same walk and the same build wake the mob at the build in one and at the steps in the other
  - A kind that hears and names no rule, a rule with an unknown name, and one that gives no yes or no are refused at load by file, key and place
  - The base game's hearing kinds wake as before, each with its rule written in content
  - The block's exact-size tests hold with the rules counted in it, and a server refuses a table whose ids belong to other rules
---

# task/rules-tracer

## Purpose
One rule goes the whole way: written in content, checked at load, asked by the running server, and seen to change what a
mob does. Everything later in slice/rules widens this way and none of it changes its course.

## Scope
In (step 1 in section 10 of the slice's DESIGN.md):
- the reader, the check and the runner for names, constants, comparisons, `&&`, `||` and `!`
- the envelope `Waking`, its table written by hand
- the field `wakes` of a hearing kind, in all sets, and `what` made a noise
- `Rules` in the server's block, its ids tied to it by a digest

Out: arithmetic, `? :`, failures and their count (step 2); the comparison with cel-go (step 3); limits and the full set of
messages (step 4)

## Context & constraints
- Sections 2 to 8 of the slice's DESIGN.md are the design. Its citations were read at 8bdfc1be3, so look again where main
  has moved, above all in `server/src/hearing.rs` and `server/src/sim.rs#sense`.
- The two servers can't share a scenario, as a server's content is fixed at its start. That is their reason in
  `server/tests/servers.txt`.
- The lookups of hearing run on every tick with a noise, so what they cost is on the Harvest's `perf:` line.


## Next
Goes to a coder once milestone/horde is finished, as nothing of this milestone compiles before that.
Its rule is asked in the horde's tick too, for each noise and hearer. If the owner lets it start earlier, it merges
after the horde's last measurement on the reference machine, with a before and after there on the horde's load scenario,
and a test that every kind hears as before, noise for noise.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
