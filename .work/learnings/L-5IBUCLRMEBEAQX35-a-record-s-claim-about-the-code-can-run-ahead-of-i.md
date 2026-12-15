---
date: 2026-12-15
read_if:
  - you rest a design on what a decision record says the code does
  - you log or expose the build id on the client
refs:
  - client/src/visit_log.c#visit_log_client
  - core/src/identity/build_id.rs#build_id_text
---

# L-5IBUCLRMEBEAQX35 A record's claim about the code can run ahead of it: the client did not log its own build id

## Observation
D-SD7M4DRPYS7VCG7N said a build id is logged by both ends, and the playtest design rested on it, but the client logged only the server's build (at the join) and the core exposed no build id to C at all: only the profile writer read it, through its own copy of the conversion. The design found the gap by reading the code, and the task added the client's start line and the one way out of the core.

## Why it matters
A record's description of the code is a claim from the day it was written; a design that rests on what a record says the code does checks it against the refs before building on it, and a record whose claim does not hold gets its wording or its code fixed in the same unit.
