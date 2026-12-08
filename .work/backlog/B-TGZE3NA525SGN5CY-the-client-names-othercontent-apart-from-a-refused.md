---
created: 2026-12-08
---

# B-TGZE3NA525SGN5CY The client names OtherContent apart from a refused session spec

## Why
client/src/visit.c#open_session reports every refusal of mork_core_session_footprint as "the core refused the session's spec", so a player whose loaded content is not the announced world's (MorkResult_OtherContent) is told something false and has nothing to act on.

## Notes
Carried over from B-JL7IMI3R6XCKTFPP, whose layering of test content slice/content delivered. Give OtherContent its own line, as the start failures do, in content when it reaches the player.
