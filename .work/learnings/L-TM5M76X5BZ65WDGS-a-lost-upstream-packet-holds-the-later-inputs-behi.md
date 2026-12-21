---
date: 2026-12-21
read_if:
  - the own walk is corrected on a lossy link
  - changing the input lead or how inputs are carried
refs:
  - core/src/predict.rs#lead_ticks
---

# L-TM5M76X5BZ65WDGS A lost upstream packet holds the later inputs behind it, and a longer lead hides that without removing it

## Observation
Inputs travel on a reliable, ordered stream. When a packet is lost, inputs that have already arrived wait about a round trip for the missing bytes, pass their tick and are folded. Most late inputs on the impaired link were of this kind, and nearly every visible correction fell beside such a wait. Four more ticks of lead absorb the wait, at the cost of that much more delay before the server acts; the waits themselves stay as they were.

## Why it matters
A facing that changes with every input, as a mouse makes it, shows the folds as corrections. A scripted walk that turns only between legs does not, so it cannot judge the feel. The measurement (frame offsets, stamps and takes traced on one host) is in the history of task/impaired-own-feel, U-VIYWOGN7IFPCROXO.
