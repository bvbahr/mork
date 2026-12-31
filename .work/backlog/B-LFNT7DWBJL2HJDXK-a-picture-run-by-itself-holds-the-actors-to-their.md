---
created: 2026-12-30
---

# B-LFNT7DWBJL2HJDXK A picture run by itself holds the actors to their limit

## Why
A picture run started by itself says what the actors and uploads took of the graphics card "unjudged", since a horde at arm's length was once over its 4 ms (`frame_gates.rs`, which still names the closed item B-P7NVUMM65PAO6QLC). It holds now, at 3.09 ms, and the whole load scenario judges it by `tools/harness/trials.json`. So a run by itself passes with the actors over their limit, and whoever changes a model or the upload can take that for a pass. Found by review 101 (101:5).

## Done-when
- A picture run by itself on the reference machine fails over the limits that trials.json gives that run, the actors' with them, read from there and not written a second time
- `frame_gates.rs` and `scripts/scenarios.sh` say what each of the two checks, and the reason that is gone is not named

## Notes
- The parser of the actor slots in `tools/harness/src/report.rs` stays with B-SXHALN4DDARU5RS5.
