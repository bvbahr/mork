---
created: 2026-12-04
---

# B-PYQWHCN7EXOY4HQR Separate the GPU's wake from the client's own start in the launch marks

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Launch to first frame is 4.27 s on rob1 against 3 s, about 4.2 s of it the Radeon waking (L-QJRSJPSAI3AV32QW). Mark the context's creation apart, and wake the GPU at launch in parallel with the rest of startup if the owner counts the wake (owner's call on /opt/coding/share/mork/drive-calls/2026-12-04-instruments.ask.json).
