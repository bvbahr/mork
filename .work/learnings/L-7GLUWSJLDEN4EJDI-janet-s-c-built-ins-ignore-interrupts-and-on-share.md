---
date: 2026-12-04
read_if:
  - you host UI scripts
  - a script hang survives the watchdog
refs:
  - client/src/ui_host.c#abandoned
---

# L-7GLUWSJLDEN4EJDI A stopped UI script is parked, not retried, and a built-in no interrupt reaches needs its thread abandoned (learned under Janet)

## Observation
- Janet's interrupt is checked only in bytecode. Structural `=`, `<`, `sort` and `string/format` walk a value in C, and a tree whose subtrees are shared many times over (a DAG a few levels deep) makes that walk exponential; no interrupt reaches it. The only remedy the host has is to abandon the thread running it.
- A script stopped by the watchdog or the memory limit, if simply run again next frame, hitches every frame. Parking it until its file changes keeps the frame steady.
- Long C built-ins on large input (string repeats, sorts) stay a hitch risk bounded only by the memory limit.

## Why it matters
The Janet host is retired, but parking and abandoning carried over to the Luau host. Luau has its own uninterruptible built-ins (sort, plain find), which is why each name admitted to the UI environment is checked for interruptibility (D-XWZZ4ZLC54CTEBWR).
