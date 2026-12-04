---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The client runs UI scripts in Luau on their own thread, returning a data tree the C side lowers into a bounded draw list (D-XWZZ4ZLC54CTEBWR), ported from spike/ui and held to its tests; the spike is deleted and its records repointed
  - 'The base UI ships as a mod from content: one screen for connect, every refusal reason the handshake produces, and the server trust prompt (D-PGXHPDFUMPM7NPDX, D-HH3NYQT5LVTDT3SP); the screen''s text is content'
  - The allowlist holds only what that screen uses, and the spike's adversarial checks (runaway, memory, forbidden globals) hold in the client's test suite (B-OTZWME4ZA6AUNRJY)
  - The UI host allocates only from its own block after start, sized by its footprint (D-VJ4AJBXXRDPTBKNA), and the UI system stays under 3 ms p99 of main thread in rob1's synced frame run with the screen up
  - mise run test passes in budget, with a scenario that drives the screen through connect, a refusal and the trust prompt; shots of each state for the owner
---

# slice/ui-host

## Purpose
The Luau UI host enters the real client with one screen, so the base UI is a mod from here on and no C screen is written to be thrown away

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-E22JOKLODDRRMYLI Trim the UI allowlist to what the screens use, each opening with its reason

### Why
TODO: the need or problem, and who has it.

### Notes
For the UI host slice, per D-XWZZ4ZLC54CTEBWR: start from the probe's allowlist (spike/ui/src/luau_env.c), cut every built-in no screen uses (patterns first), and write each kept name's reason beside it. Owner: least privilege, opened only for a good reason.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
