---
date: 2026-12-04
read_if:
  - you measure frames, GPU time or a shot on rob1
  - you need to know which GPU a client drew on
refs:
  - scripts/deploy.sh
  - client/src/gpu.c#gpu_report
---

# L-DVZIEHVJRWR6FUZY rob1's display runs on the Intel iGPU; the Radeon needs DRI_PRIME=1

## Observation
rob1's Xorg session on :0 drives the Intel HD 530; glxinfo reports it unless DRI_PRIME=1, which gives "VERDE (radeonsi)". A process that logs no renderer shows its GPU in /proc/<pid>/fd (the render node, whose vendor 0x1002 is AMD) and /proc/<pid>/maps (libdrm_amdgpu).

## Why it matters
A run on rob1's display without DRI_PRIME measures the wrong GPU, and only the stamp's gpu line, from the client's renderer report, shows it.
