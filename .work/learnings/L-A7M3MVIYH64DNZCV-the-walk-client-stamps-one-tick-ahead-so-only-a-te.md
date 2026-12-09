---
date: 2026-12-05
read_if:
  - you change how the client stamps or sends input
refs:
  - client/src/walk.c#walk_step
---

# L-A7M3MVIYH64DNZCV The walk client stamps one tick ahead, so only a test client exercises the full lead window

## Observation
The walk client stamps one input per tick it hears, for the tick after it, skipping a tick whose stamp would repeat. Over 10 s of eight walkers on rob1 that gave no late and no refused inputs. It never stamps the full lead window by itself; only a test client does.

## Why it matters
The lead window, the input queue's size and the rule that a stall refuses nothing (D-WOOMKLKSYA4SIZUH) are proven against both a one-ahead client and a full-lead one; a client that stamps out of order is the case nothing covers.
