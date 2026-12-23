---
created: 2026-12-23
---

# B-Q4WPVU2GCGCPLJWZ The near horde's runs join the judged set, day and night, and the lit one once it holds

## Why
The owner asked for it (2026-12-22, sheet near-horde: keep-checking = yes). Today these runs are made by hand and the harness reports the actors' share there without judging it, so a change can break the frame of a horde night unseen.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
crowd-d256-near, crowd-d256-night-near, and crowd-d256-night-near-lit when task/lit-draw has merged and it holds 4 ms. Do all three in one change after lit-draw, with a fresh pin.
- lit-draw holds it at 3.77 of 4 ms (c7179537), so all three can go in now. With them, review 79's finding 1 (medium): the crowd gates count the actors before the renderer culls, so a wrong cull makes the frame cheaper and still passes. Give the submitted count its own check for each framing, the lit actors included; the framing puts some behind the eye on purpose, so never ask for all 256.
