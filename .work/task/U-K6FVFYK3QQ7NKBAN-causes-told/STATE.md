---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude (agent2)
created: 2026-12-17
success_criteria:
  - A replaced session shows its own content line on the replaced client's screen, not the generic connection-ended text
  - Content other than the announced world's (OtherContent) reaches the player as its own content line, not the session-spec error
  - Each cause of an unusable key (readable by others, damaged, a folder that cannot keep it private) is its own start failure kind with its own content line
  - Each decline and start failure message has a test that tells it from the others
  - A join declined for another protocol names the server's build, on screen or in its detail, as the announcement carries it (B-JPHANYAIHKHJXK7W)
---

# task/causes-told

## Purpose
A player whose join failed or ended reads its cause and what to do, in content's words.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-A2YWMX5VSPGOS5YM The player is told the cause: a replaced session, other content, an unusable key

### Why
States the core already tells apart reach the player as one generic text, so the player has nothing to act on. When a player joins a server again from another client, the replaced client's screen shows the generic connection-ended text; only its log says that another client took the character over (client/src/visit.c, MorkConnState_Replaced). A player whose loaded content is not the announced world's (MorkResult_OtherContent) is told "the core gave an error for the session's spec", which is false. And every unusable key (readable by others, damaged, or in a folder that cannot keep it private) gives one start failure kind, so the player reads one sentence of advice for three different mends.

### Notes
Each gives a state the core already distinguishes its own player-facing content line, through the start-failure and decline content path. Merged from B-TGZE3NA525SGN5CY and B-3AB3WB76CQYZ3UPO.
- The replaced state gets a stage and words in content, as the join's declines have.
- client/src/visit.c#open_session reports every error of mork_core_session_footprint with one line; give OtherContent its own, as the start failures do, in content when it reaches the player. Carried over from B-JL7IMI3R6XCKTFPP, whose layering of test content slice/content delivered.
- KeyError's variants (core/src/net/trust.rs#KeyError) already tell the key's causes apart; StartFailure (core/src/content/start_failures.rs#StartFailure) and content/local/start_failures.ts gain a kind each.
- Absorbed the decline-message half of B-TGJ3WLXDKC3CF33B (second overarching review of 2026-12-08, part 3, P13): a test that accepts the common suffix of two decline messages passes when one is shown for the other, so each message needs a test that tells it from the rest. The decline texts' final wording is the owner's (`full_content` and `structural_content`, content/local/declines.ts).
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.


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
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
