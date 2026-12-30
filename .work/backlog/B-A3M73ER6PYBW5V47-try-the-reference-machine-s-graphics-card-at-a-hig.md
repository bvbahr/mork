---
created: 2026-12-29
---

# B-A3M73ER6PYBW5V47 Try the reference machine's graphics card at a higher speed, once the new looks are on main

## Why
The Radeon of rob1 read 300 MHz core and 150 MHz memory in every sample taken, also at 95 % load, on main's commit as on the look branches (L-AONIRJ7ONIJUERJI). It chooses its own speed, and why it stays low isn't known. Every GPU limit was judged like that, and we don't know what the card does at a higher speed.

The owner decided on 2026-12-29 (sheet graphics-limits, card-clock = keep-then-try): leave it until the new looks are on main, then try a higher speed once.

## Done-when
- After the look branches are on main, the owner has raised the card's speed on rob1 once, and the standing frame runs were taken before and after it at one commit.
- The difference is told to the owner, who says which speed the limits are judged at, and the setting is back to what they chose.

## Notes
- It needs root on rob1, so the switch is the owner's. We read the clocks and never set them.
- `clk.py` on the shelf (`window-pass/`) reads the clocks and the temperature while the card is awake.
