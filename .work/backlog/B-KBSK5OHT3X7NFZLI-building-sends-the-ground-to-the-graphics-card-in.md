---
created: 2026-12-29
---

# B-KBSK5OHT3X7NFZLI Building sends the ground to the graphics card in many small copies, 9 us each

## Why
When players build, the terrain's upload sends each run of changed pages to the graphics card as two small copies, one for its quads and one for its headers. On rob1 each copy command costs about 9 us of GPU time, whatever it carries: in `frame-eyes` at the tip of task/building-plans (2026-12-29) the slowest upload took 1.5 ms for 154 copies with about 160 KB in them. `gpu-upload`'s p99 there is 0.30 to 0.90 ms between visits, and the whole frame's 7.4 to 8.0 of 14. It holds no waiting: the card had work queued throughout. No limit is broken, but the reserve is small where many build at once.

## Done-when
- In `frame-eyes` on rob1 an upload of about 150 changed runs takes under 0.5 ms, or it is shown why fewer copies cost as much

## Notes
- Where: `terrain_upload` in the client. A mend not tried: gather a frame's changed pages in one staging range and send neighbouring runs as one copy, sending a few unchanged pages between them where that is cheaper than another command.
- `frame-eyes` on main's anchor (bfce4dd60, 0.21 ms) is no measure of it: its players make 36 to 93 edits, those at the tip 179 to 210. The anchor is to be taken anew before the two are compared.
- Figures and scripts: `window-pass/` on the shelf.
