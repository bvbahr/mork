---
created: 2026-12-15
---

# B-6KF7BEYD4RFDZZIU A sharp turn at top speed overshoots it per axis, which the own step lag can take for a teleport

## Why
Perf and feel: the step's `approach` works per axis, so a walker or a flier turning sharply moves across up to about 8 % past its top speed mid-turn. The own step lag bounds a move by `fastest * seconds` and can take that overshoot for a teleport while a lag is live, dropping the ease. Predates task/devtools-tracer, found there.

## Done-when
- a sharp turn at top speed never moves an actor faster than its top speed, or the step lag's bound allows for the overshoot, held by a movement or remotes test
- the cross-host pin is reviewed for the change (D-276Z5EFVMZJ73CIW)

## Notes
- From task/devtools-tracer (U-XW575WHSGD76YXHU), its harvest.
- Since told step 4d (U-O6ZRFZEWIYDI3LLB) it also holds for remotes: `capi/src/remotes.rs#teleported` bounds another actor's move by `fastest * seconds` too, so an overshooting turn may be taken for a teleport and snapped rather than blended.
