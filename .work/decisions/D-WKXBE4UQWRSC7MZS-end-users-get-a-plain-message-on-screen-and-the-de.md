---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you report a failure a player or server operator meets
  - you add a decline reason or an error message
refs:
  - content/local/declines.libsonnet
  - core/src/protocol.rs#MorkDeclineDetail
  - server/src/session.rs#log_decline
  - client/src/visit_log.c#visit_log_declined
---

# D-WKXBE4UQWRSC7MZS End users get a plain message on screen and the detail in the log

## Context
The owner, answering the declines sheet (2026-12-09): "In general, we should aim for excellent tracing and error reporting for the sake of the end users", and for a declined join: "it'd be good if we could provide more detailed info, e.g. dumped to the log file, so server operator and/or player can determine what's the issue".

## Decision
Every failure an end user meets (player or server operator) carries two layers: a short plain message on screen that says what happened and what to do, and the detail that lets them find the cause (which file, value, identity or pack differed, on which side) written to the log of the side that met it. A failure is never reported only as a code.

## Why
A player or operator who cannot tell why something failed cannot fix it, and asks the project instead; the detail exists at the point of failure and costs little to keep. The on-screen text stays short and readable (D-WBK5FRXWG7ZVCJJW's words); the log carries the rest.

## Consequences
A new failure path is not done until both layers exist and a test reads the detail. Existing reasons gain their detail as their units are next touched; the declines have theirs (task/decline-detail), the two only cache task 5 sends gaining it there.
