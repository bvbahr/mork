---
created: 2026-12-11
---

# B-T3TEPUFKCBJGZE7B Wait for the servers the window and client scripts kill, if their wind-down voids a measured run

## Why
A measured suite run counts other processes' CPU against its 7 % (D-4DCUEZRCVRYPM5K4). A server a window or client script kills without waiting for it is no longer the run's child when it exits, so the CPU it spends winding down counts as other processes', and can push a counted run toward void. Xvfb was one, and window_client now waits for it (task/suite-stamp).

## Notes
If a run on the measuring host is voided by them, wait for each killed server in its script, as window_client does for Xvfb.
- notes client-test (S2) and window-ui (S4) now run under the harness's Supervisor, which reaps every server it stops; what is left is the scripts harness-process S7 and S8 move (frames.sh and its runs, ui-screen, window-smoke), which close this item when they land.
