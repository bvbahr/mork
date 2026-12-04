---
created: 2026-12-04
---

# B-5PIZLSVGDH6XIX45 Budget the single-player in-process server apart from the client

## Why
Single-player is an in-process server (D-GB2UEMPM6DXPL7LQ). It must share the process with the client without polluting the client's frozen-allocation check, and its threads and memory need a budget apart from the client's.

## Notes
TODO
