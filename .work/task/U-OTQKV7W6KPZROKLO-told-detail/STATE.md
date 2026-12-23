---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - After a decline by the client, `told_detail` reads what was sent, and a failure that only the player may see leaves no local text there; a test holds both.
---

# task/told-detail

## Purpose
The text a client keeps for its player never stands where the text for the server is read.

## Scope
In: the two texts of a decline or a failure, in the core and the C API
Out: tracking whether a decline reached the server

## Context & constraints
### Origin
Promoted from backlog: B-DLVVFQESMI7P42IK The shared decline keeps the player's text and the server's text apart to the end

### Why
A client that declines a join sends the server a text without anything of the player's computer, and keeps the full text for the player. Then `Shared::decline` writes the full text into both fields, and the cache's failure does the same with a path in it. Nothing private is sent today, since the send comes first. But whoever later reads `told_detail` for what the server was told gets the player's own text, and could pass it on.

### Done-when
- After a decline by the client, `told_detail` reads what was sent, and a failure that only the player may see leaves no local text there; a test holds both.

### Notes
- core/src/shared.rs#DeclineDetails, `tell_detail` and `alike`; core/src/net/client.rs; capi/src/state.rs
- The reading in capi/tests/c_api.rs that is of the local text is named so.
- Review 81, finding 1, 2026-12-23. D-4SQBHPR4NLSROU5T has the rule.


## Next
Merged; closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built at 72504ba5 and its fix round dc15f9e0, 5eb0a11b and 464755bf: a decline keeps the text it sends apart from the one it logs, and a new join starts with neither. Each fault put back fails a test, but for the clear at the content stage, which has no test of its own. check, analysis and the suite pass (2154). The first review found 3; the verification of the fixes is briefs/told-detail-verify-result.md on the shelf.
- The verification left one finding, called medium: after a send that failed, told_detail holds what was meant for the server. Its one reader outside tests is the code that sends the decline (core/src/net/client.rs, at Command::DeclineJoin), before the send, and the text holds nothing local, so it costs nobody anything: a nit, let go by the lead.
- Merged as 2100cccd (branch 215674cf, CI 51378247430 green; main's CI 51381516132 green).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
