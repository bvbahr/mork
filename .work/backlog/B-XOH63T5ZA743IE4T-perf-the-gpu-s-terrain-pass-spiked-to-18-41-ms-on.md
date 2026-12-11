---
created: 2026-12-11
---

# B-XOH63T5ZA743IE4T perf: the GPU's terrain pass spiked to 18-41 ms on Iris Xe in the owner's play profile

## Why
The owner's first play profile, from an i7-1185G7 with Iris Xe, shows the GPU's terrain pass spiking to 18 to 41 ms in about 4 % of frames, whose frames did not stand out by their interval (twice the usual 16.6 ms); the profile's interval reached 22.0 ms at p99 and 44.5 ms at most, so whether a refresh was missed is not settled by it. A figure from the owner's machine is a data point, never a verdict (D-CBCY4M2MH23FPM7A), so this waits until it recurs in another profile or a stutter is felt with it.

## Notes
- slice/perf-hud (U-GEEC7FCEUHFLLWEH), its Evidence (`dev-proc dig U-GEEC7FCEUHFLLWEH`): profile-1796996589-247.txt, build b9ee4e4536, read by `harness profile` (2613 frames, gpu-terrain median 3.0 ms, 103 frames stood out).
- If pulled, the first step is a measured run that answers it on the reference machine; the GPU there is not Iris Xe.
