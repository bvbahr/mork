---
created: 2026-12-04
---

# B-3VPJ2PY2MRFETFOF Re-measure the spikes' rob1 numbers on the Radeon

## Why
perf. The terrain camera pass (6.4 ms), the shadow pass, the crowd draw (5.6 ms) and the UI frames on rob1 ran headless on the first hardware EGL device, which may have been the iGPU; budgets (B-7527E3UPP5BZY33U) must rest on Radeon numbers (D-ZS43UVPNS5JBWJAV, D-BRIC4XEFD4VCJ7SO).

## Notes
After the measurement stamp lands: run each through deploy with the Radeon selected, stamped, and correct the records whose numbers move.
