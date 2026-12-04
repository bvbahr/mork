---
date: 2026-12-04
read_if:
  - you host Janet scripts
  - a script hang survives the watchdog
refs:
  - spike/ui/src/janet_host.c#script_host_park
---

# L-7GLUWSJLDEN4EJDI Janet's C built-ins ignore interrupts, and on shared-subtree data they run unbounded; stopped scripts must be parked, not retried

## Observation
- Janet's interrupt is checked only in bytecode. Structural `=`, `<`, `sort` and `string/format` walk a value in C, and a tree whose subtrees are shared many times over (a DAG a few levels deep) makes that walk exponential; no interrupt reaches it. The only remedy the host has is to abandon the thread running it.
- A script stopped by the watchdog or the memory limit, if simply run again next frame, hitches every frame. Parking it until its file changes keeps the frame steady.
- Long C built-ins on large input (string repeats, sorts) stay a hitch risk bounded only by the memory limit.

## Why it matters
These are the costs specific to Janet behind the UI host decision (D-LA45IPBMOXEW5VSL); a Luau probe must show whether they exist there before the host language is settled.
