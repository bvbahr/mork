---
created: 2026-12-04
---

# B-5PIZLSVGDH6XIX45 Budget the single-player server's process beside the client: threads, memory and its life

## Why
Single-player starts the server as a child process on loopback (D-B55FU43Y54ZJ5EEM). On the reference machine both processes share four cores and the machine's memory. D-WAITJHUJJGGWCIPM has threads budgeted in config across the client main thread, audio, core workers and the single-player server's process so a 4-core machine is not oversubscribed, but today client and server content each set their own thread counts (net_threads, worker_threads; threads, generation_threads) and nothing sums them against the machine.

## Notes
Merged from B-PHJHPWMLYATUESYI (the whole-picture review's F20).
- One thread budget across the client and the single-player server, summed against the machine; the server's block budgeted beside the client's, measured with both running.
- Starting, watching and stopping the child on Linux and Windows.
perf. For survival-loop, which builds single-player, or earlier if a measured run shows the two processes competing.
