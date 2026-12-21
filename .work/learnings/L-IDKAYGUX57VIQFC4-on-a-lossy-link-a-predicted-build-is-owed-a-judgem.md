---
date: 2026-12-21
read_if:
  - a scenario asserts that a build was judged, landed or rolled back on an impaired link
  - you count rollbacks to prove a prediction was undone
refs:
  - core/src/predict/view.rs#crowded
  - core/src/predict/builds.rs
---

# L-IDKAYGUX57VIQFC4 On a lossy link a predicted build is owed a judgement only with a complete told set, and a guess that vanished shows as answered, not as a rollback

## Observation
A placing is left unjudged while the told set may lack an actor, which one lost part causes for a whole floor window. A replay can also judge a pending build again and drop its overlay; only the first judgement is counted, and the server's later denial then adds no rollback.

## Why it matters
A test that sends a build at any moment on a lossy link, or that waits for the rollback counter, fails now and then with nothing wrong. It waits for a complete set with no pump between the check and the send, and proves a vanished guess by an answer that neither landed nor rolled back.
