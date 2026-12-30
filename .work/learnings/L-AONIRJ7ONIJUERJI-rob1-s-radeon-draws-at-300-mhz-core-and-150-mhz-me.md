---
date: 2026-12-29
read_if:
  - you measure frames or GPU time on rob1, or set a GPU budget
  - a copy, a clear or a fill costs far more GPU time than the card should need
  - you compare GPU times and suspect the card's clock
refs:
  - client/src/world_target.c#world_target_blit
---

# L-AONIRJ7ONIJUERJI rob1's Radeon draws at 300 MHz core and 150 MHz memory, on mains and cool, and a read tells its clock

## Observation
On 2026-12-29 the Radeon read 300 MHz core and 150 MHz memory in all 13,010 samples, ten a second, taken beside 18
drawn visits. One of them kept the GPU about 95 % busy (`crowd-d256-told-night-near-lit`), and it stayed there too.
Mains was online, the platform profile was performance and the card was at 42 to 60 degrees, so neither battery nor heat
explains it. No level is forced: awake, `power_dpm_force_performance_level` reads auto and `power_dpm_state` balanced;
asleep, the first reads off. Why it stays there isn't known, as the kernel's own power table (`radeon_pm_info` in
debugfs) needs root.

A fill's speed fits: 1280x720 at 4 bytes a pixel is written in 0.53 ms, 6.9 GB/s, where 150 MHz gives a 128-bit GDDR5
bus 9.6 GB/s at most.

To read the clock without setting anything: while `/sys/class/drm/renderD128/device/power/runtime_status` says `active`,
open `/dev/dri/renderD128`, ask the ioctl `RADEON_INFO` (0xC0106467) for 0x22 (core, MHz), 0x23 (memory, MHz) and 0x21
(temperature, thousandths of a degree), and close it again. A look at the status first leaves a sleeping card asleep,
and an open kept would hold it awake. The script is on the shelf, `window-pass/clk.py`.

## Why it matters
Every GPU time read there is one of this clock, if it held when that time was taken; an older figure has no clock beside
it. What moves many bytes is dear: one copy of the picture takes about 1 ms. A clock that changed would move every span
at once, so a span that grows alone has another cause.
