---
created: 2026-12-17
---

# B-DEKQMUPFJOOSGY5I A client settings pane for view distance, coarse steps and fog, changed at runtime

## Why
The owner (2026-12-17, laptop playtest at 192 m by 128 m) wants to feel out the view on their own machine without editing content and rebuilding. What a machine can draw differs widely (a laptop's Iris Xe was GPU-bound at 13.4 ms p50 terrain; a gaming rig would not be). The server's view distance stays the ceiling the client may pick under.

## Done-when
- A settings pane in the client changes view distance, coarse steps and fog while playing, within the server's view distance
- The choice is kept in the player's folder and survives a restart

## Notes
- Pools are frozen per block (D-PSG42SGCEEZ762OS): a larger distance than the session was sized for needs a new session block; a smaller one fits.
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.
