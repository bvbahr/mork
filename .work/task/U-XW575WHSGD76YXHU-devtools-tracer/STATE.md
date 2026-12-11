---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'The shared core steps a `fly` mode: no gravity, the jump rises, a descend sinks, the walk''s keys move across at the kind''s flight speed, and the box still stops at floors, walls and ceilings and slides along walls (module tests in core/src/movement.rs)'
  - The mode is the actor's state and travels in the actors snapshot without growing the actor record (MAX_ACTORS unchanged); the input carries an optional mode and a descend flag, and a mode byte the wire does not name fails the input's decode, which ends the session (protocol module tests)
  - 'Content holds the values: a kind may fly only with a habitus `flight` part, whose speeds the load holds to the step''s held reach at the tick rate; the server''s `devtools.grant` (`everyone` or `nobody`) is `everyone` in the base content (content module tests)'
  - The server's welcome says, per mode, whether it admits it and why not; a granted player flies up, is stopped by a ceiling and lands again once it walks; a player the server does not grant flight is denied, counted, keeps walking and stays connected (phases of the shared walk scenarios)
  - '`env -u MORK_OUT mise run check` and `mise run test` pass on the branch tip'
---

# task/devtools-tracer

## Purpose
The first task of slice/devtools: F12 opens the devtools panel and flight works end to end. This run builds its server and core half, which rests on no question of the owner's sheet (DESIGN.md of the slice, "Flight and noclip under the server").

## Scope
In (the server and core half, PLAN.md of the slice, task 1):
- `fly` as a game-neutral movement mode of the shared core's step (`core/src/movement.rs`), the one collision step the server steps now and the client's prediction later;
- the mode as actor state, in the actors snapshot; the input's optional mode (D-TKTNTXRXZDPJEZTA) and its descend flag;
- content: the habitus's optional `flight` part with its bounded speeds, the server's `devtools.grant` in the base content granting everyone;
- the server's grant: the welcome's admission per mode with its reason, a mode not admitted denied and counted, the client kept;
- the C API carries what the server half adds (the mode and descend on an input, the mode on the view's player, the welcome's admissions in the view), so the client half only uses it;
- tests: the step's module tests in core, phases of the shared walk scenarios for grant and denial.

Out:
- the client half: the panel, F12, the tool list, the toggle node, keyboard navigation and the Luau UI wait for the owner's `panel-home` answer; the descend key (Left Shift) is the client half's, so the C client sends no descend and no mode yet;
- `fly_through` (noclip): task/devtools-noclip; the mode is a closed enum that takes it as a third value, which the actor record's mode bits already have room for;
- the playtest set and the `admins` grant: tasks 3 and 4 of the slice.

## Context & constraints
- The slice's DESIGN.md is the design; its Context names the records this is held to. D-3POLEMZNRYHNLS6C: game-neutral names (`fly`); D-276Z5EFVMZJ73CIW and D-EXHBTKQYWWCHTYMC: one step in the core; D-WBK5FRXWG7ZVCJJW: a mode not admitted is denied, a malformed input refused; D-6QHJOSKYWLWC7E27: a denial keeps the client; D-TKTNTXRXZDPJEZTA: a choice is an optional field of an input.
- L-LV4XWVD3MPHJB3NI: the actor record is at the datagram's limit, so the mode cannot be a byte of its own; it takes two bits of the flags byte, which leaves the incarnation five bits (32 incarnations of an id told apart instead of 128).
- A character keeps its position and facing between sessions, not its mode (`server/src/characters.rs`), so every join starts walking and a grant that changed between sessions is never outrun.
- AGENTS.md, Adding a test: the step's behaviour is tested in its module; grant and denial extend the walk scenarios' servers rather than start new ones.

## Next
Execute: the core step and content, then the wire and the C API, then the server's grant and the scenario phases; a pi review; check and test on the tip.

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
- 2026-12-11 initialized
- 2026-12-11 purpose, scope and criteria of the server and core half written
- 2026-12-11 phase initialize → execute
