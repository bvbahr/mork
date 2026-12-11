---
status: accepted
date: 2026-12-11
read_if:
  - you change the GPU timer's ring or how its results are read
refs:
  - client/src/gpu.h#GPU_TIMER_RING
  - capi/src/ffi.rs#mork_core_write_profile
  - tools/harness/src/profile.rs#Profile::move_gpu_back
---

# D-NCJSPMDO3C5R73WT A profile's GPU trail is the GPU timer's ring depth, handed over by the client

## Context
The client's GPU timer reads a frame's result only when its query comes round again, rather than wait for it (slice/perf-hud, U-GEEC7FCEUHFLLWEH).

## Decision
A row holds the GPU times that arrived in its frame. The profile names the trail, the GPU timer's ring depth, which the client hands to `mork_core_write_profile`, and the harness's reader moves the GPU columns back by it. The debug text's window is long against the trail and is not shifted.

## Why
The depth is the client's to know and to change; handed over, a deeper ring moves the profile with it, and the reader needs no guess of a frame's lag.

## Consequences
A profile's last frames, as many as the trail, have no GPU time, and the reader says so rather than reading none as zero.
