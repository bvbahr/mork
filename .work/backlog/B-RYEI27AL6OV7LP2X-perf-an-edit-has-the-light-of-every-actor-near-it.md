---
created: 2026-12-31
---

# B-RYEI27AL6OV7LP2X Perf: an edit has the light of every actor near it worked out again

## Why
Performance work. Each edit near an actor has the client work out that actor's light again. In the load scenario's edit bursts that is 0.2 to 1.7 s of CPU for each client in 10 s as the code is, and 0.9 to 2.9 s once an edit lists only the chunks it reaches (B-JSYFN2YQEJG2PN7A), then the largest part left. Measured on deb19 on both grounds, with eight clients that all mesh; nothing was tried.

## Done-when
- [ ] It is known how many of those floods change the light they give, on both grounds.
- [ ] An edit that can't reach an actor's light starts no flood for it, or the item is dropped with the figure that says why.

## Notes
TODO
