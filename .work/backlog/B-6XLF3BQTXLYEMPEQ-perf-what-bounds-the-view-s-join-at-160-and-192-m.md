---
priority: "3"
created: 2026-12-09
---

# B-6XLF3BQTXLYEMPEQ perf: what bounds the view's join at 160 and 192 m on the reference machine

## Why
perf (task/queue-variants). The view's join at 192 m on the reference machine was observed longer with a deeper workers' queue (mean 6.24 s at 16,384, n=3, against 7.87 and 8.06 s with nothing refused, n=2 each), and the 160 m join (then 5.2 to 6.4 s against the 5 s budget, D-CBCY4M2MH23FPM7A) bound the view's limit, with its bottleneck not established.

## Notes
Study by counterbalanced repeats and timing of the join's stages, starting with the order a first-in, first-out queue serves a join's tasks in, compared with the replica's order for listed, refused tasks; then whether serving nearest first shortens the 160 m join. Pulled when the frontier needs a larger view.
- 160 m now joins in 4.78 to 5.28 s and refuses none (B-PHRGSAWCU2PNIIMB); re-take the view trial first.
