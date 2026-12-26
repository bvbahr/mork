---
phase: initialize
parent: U-HLJBDN6AJI7YF3GW
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - Every rule of the test content gives the same answer as a published CEL implementation over a table of cases with the edges in it
  - An event in a running server asks a rule of the test content, and with only that rule turned round the world goes another way
  - A rule with a wrong type, an unknown name or a construct outside the strict part is refused at load by file, key and place
  - Running rules allocates nothing on the sim thread, and a rule that fails gives its envelope's stated answer and is counted
  - 1,000 rules of the length the first game uses take no more of a tick on the reference machine than the design set before measuring
---

# slice/rules

## Purpose
A rule written in content decides something on the server, and a wrong rule cannot get past the load.

## Scope
In:
- the strict part of CEL that DESIGN.md of the milestone names, checked for types when content loads and turned into a
  flat list of steps
- envelopes: what a rule may read, what it must give, and what holds when it fails as it runs
- one event of today's server that asks a rule of the test content
- the server's half of milestone/moddable's criterion 2

Out:
- calls, lists and maps in rules, until a rule needs them
- which rules a game has: that is content, and a private game's rules are not described here
- rules on the client

## Context & constraints
- CEL for content's rules is the owner's cornerstone (D-KLDRXVXUNT5YLWRL), and the engine has none yet.
- Content is compiled to JSON at build time, and both peers read only that (D-AMIDXHPWYNKEHYTE).
- The sim thread allocates nothing after its start (D-NQZOY45L24TQMRQ7), and gives the same world for the same input
  per build (D-276Z5EFVMZJ73CIW).
- It touches little of what others are changing, so it can be built beside slice/one-day.
- Nothing is compiled for this milestone until milestone/horde is finished.
- The design is reviewed and sound. Its section 10 has five steps, each on top of the one before, and each is opened as
  a task when the one before it is merged. The third brings a small Go program into `tools/`, run by hand and in no build
  or CI. The owner has been told of it and can still say no.


## Next

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
