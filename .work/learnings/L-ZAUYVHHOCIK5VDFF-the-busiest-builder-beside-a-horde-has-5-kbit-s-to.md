---
date: 2026-12-29
read_if:
  - you add to a message sent for a player's builds or edits, or repeat one more often
  - world.edit_burst is over its limit
refs:
  - core/src/protocol.rs#put_build_outcome
  - core/src/protocol.rs#BUILD_OUTCOME_REPEATS
---

# L-ZAUYVHHOCIK5VDFF The busiest builder beside a horde has 5 kbit/s to spare, about five bytes a build

## Observation
With 256 zombies about them and every player building each tick, the busiest player is sent 495 of the 500 kbit/s its edits may take, and 514 of 530 and 635 of 650 with the desk's edits on top (load scenario on the reference machine, d1a646f43, 2026-12-29). A build's outcome goes out four times, so for a player who builds 30 times a second each byte more in it is 0.96 kbit/s: the 15 bytes added for other chunks (D-UV44YD77AUGKZZXN) were 14.4, and broke the limit though most of them were zero. The tests and the gate passed all the while; only the load scenario judges these limits.

## Why it matters
There is room for about five bytes a build. A field that is seldom used goes out only when it is there, and what a wire change adds is reckoned as size by repeats by rate against these limits before it is settled. The group alone can be run on any host, as bytes don't hang on its speed much: 497, 516 and 637 on the build host.
