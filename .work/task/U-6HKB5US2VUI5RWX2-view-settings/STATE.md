---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - A settings pane in the client changes view distance, coarse steps and fog while playing, within the server's view distance
  - The choice is kept in the player's folder and survives a restart
  - A window UI scenario's shots show the pane changing the view distance, coarse steps and fog, a longer pick's rejoin with the character where it stood, and a restart keeping the choice
  - 'Only offers the plan would grant can be picked, by one rule with the join''s, each other shown with its reason: module tests bind the server, the memory and the GPU'
  - The owner has tried it in play and approved the pane and its words
---

# task/view-settings

## Purpose
A player picks how far they see, how soon the ground coarsens and where the fog begins while playing, and keeps the choice.

## Scope
In: the parent's DESIGN.md, Task 5 (Problem and Approach): the choice, its file, the rejoin, the pane and its tests.
Out: an Escape menu, the client half of content/measured (the backlog note below), and ranking actors by the session's view distance (task/interest-view).

## Context & constraints
- The design is reviewed; task/largest-view, whose offers, plan and notice it reuses, is on main (c2951a67).
- The words are placeholders until the owner words them.
- Its window UI scenario lengthens the suite outside the Rust tests. Whether that waits for a counted run is with the owner (drive-calls/2026-12-22-view-and-gates, `suite-time-gate`), so it does not merge before the answer.

### Origin
Promoted from backlog: B-DEKQMUPFJOOSGY5I A client settings pane for view distance, coarse steps and fog, changed at runtime

### Why
The owner (2026-12-17, laptop playtest at 192 m by 128 m) wants to feel out the view on their own machine without editing content and rebuilding. What a machine can draw differs widely (a laptop's Iris Xe was GPU-bound at 13.4 ms p50 terrain; a gaming rig would not be). The server's view distance stays the ceiling the client may pick under.

### Done-when
- A settings pane in the client changes view distance, coarse steps and fog while playing, within the server's view distance
- The choice is kept in the player's folder and survives a restart

### Notes
- Pools are frozen per block (D-PSG42SGCEEZ762OS): a larger distance than the session was sized for needs a new session block; a smaller one fits.
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.
- The owner (2026-12-19) asked whether a host-local config.json should set the view in place of the measured content tree. This item's settings file is that file, keyed by what a run is for, not by host: the reference machine also runs archives and playtests at the shipped view, and the suite and CI measure on other hosts. Once it exists, a measured run writes and stamps it to pin the client's view at the measured 128 by 48, which retires the client half of content/measured; the server half stays, as max_subscriptions sizes the server's block from server content. It waits on B-QQYOWTSUQFIPT4P3: the client sizes its pools from its content's view, and the announcement carries no caps yet.
- 2026-12-22: the fog's end and its start as a share land with task/largest-view, whose shortened sessions need them; this item keeps the list of fog options and the choice.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Being built on task/view-settings.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
