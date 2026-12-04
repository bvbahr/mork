---
created: 2026-12-04
---

# B-5PIZLSVGDH6XIX45 Budget the single-player server's process beside the client

## Why
Single-player starts the server as a child process on loopback (D-B55FU43Y54ZJ5EEM). On rob1 both processes share four cores and the machine's memory, so the server's threads and block need a budget beside the client's, measured with both running.

## Notes
For survival-loop, which builds single-player. Includes starting, watching and stopping the child on Linux and Windows.
