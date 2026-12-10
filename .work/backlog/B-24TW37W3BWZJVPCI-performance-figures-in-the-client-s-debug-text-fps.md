---
created: 2026-12-10
priority: '2'
---

# B-24TW37W3BWZJVPCI Performance figures in the client's debug text: fps, frame time, per-system time, memory churn

## Why
TODO: the need or problem, and who has it.

## Notes
The owner asked on 2026-12-10, while planning to play branches on their own machine: the debug text (client/src/window_main.c#draw_text) should show performance figures live: fps, frame time, how long each system takes, and memory churn. Today the text shows only the visit's state (connection, ticks, chunks, terrain runs, actors, link); the numbers exist only in measured runs' reports.

The instruments are already there to read from rather than duplicate: client/src/measure.c (frame CPU and GPU times, main-thread systems in thread CPU, per D-NBONQOCRU2UWE2FN) and the counting allocator (allocation counts per frame; B-HFQL4VYHNZAJF3MU is allocation by code owner). One source for the report and the overlay, so they cannot disagree.

Open for design: a smoothed or windowed figure (mean and worst over the last second) rather than a flickering per-frame one; the GPU timer's cost and its vsync caveats (L-BPTSVAKYFEEHHH7C, L-OZNIB5CZTFPYQMXY) when it runs in play; whether the figures are always on or toggled by a key; layout is the owner's taste (shots on a sheet).
- notes The owner added on 2026-12-10: a way to collect profiles while testing in play. A key (or the client's quit) writes what the overlay reads, per frame over a recent window (frame, GPU and per-system times, allocations), with the commit, content and machine named, to a file in the player folder that the owner can send back (dert drop or files.lan) and the lead can read with the harness's tools, so a stutter seen in play becomes a profile to study. Same instruments and one source as the overlay; the file's shape is the reports' where it can be. A deeper capture (a Tracy-like timeline) is a design option to weigh, not assumed.
- notes The client already prints a timing summary on quit (per-system thread CPU, GPU timer by pass, frame interval, p50 to max; seen in the owner's play run of task/hand, 2026-12-10). The capture can start from that: the same summary, plus the per-frame window, written to the player folder.
