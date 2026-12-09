---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - two builds whose wire messages differ refuse each other at the handshake, without anyone bumping a number by hand
  - a test shows a changed message definition changes what the handshake compares
  - the hand-bumped PROTOCOL_VERSION is gone or plainly derived, and every doc and record naming it is true
  - CI green
---

# task/protocol-digest

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-JKYVRQPIMDVHRS44 PROTOCOL_VERSION collides between branches as the API counter did, with more at stake

### Why
PROTOCOL_VERSION is bumped by hand. Its 3 collisions between branches all merged cleanly in git, one committed stale (751c35b) (L-QX5IJODVWULNBLJC). Unlike the API digest, its check fires for real between separately built server and client, and the build id is not compared (core/src/announcement.rs), so two builds whose branches collided would talk and misread each other's messages.

### Notes
- From task/api-version-bumps (U-5S3TCUXKA77RGVJD). The wire has no generated artefact to checksum as the header is, so it needs its own remedy (a digest over the message definitions, or the build id in the announcement).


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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
