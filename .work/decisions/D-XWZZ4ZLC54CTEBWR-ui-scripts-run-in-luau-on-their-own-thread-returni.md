---
status: accepted
date: 2026-12-04
read_if:
  - you build or change the UI host or a screen
  - you give UI scripts a built-in, a library, a node kind or an intent
  - you choose or change the UI scripting language
refs:
  - spike/ui/src/ui_supervisor.c#ui_supervisor_frame
  - spike/ui/src/luau_env.c#luau_env_install
  - spike/ui/src/luau_host.c#on_interrupt
  - spike/ui/src/draw_list.h
  - spike/ui/ui/types.luau
supersedes:
  - D-LA45IPBMOXEW5VSL
---

# D-XWZZ4ZLC54CTEBWR UI scripts run in Luau, on their own thread, returning a data tree that C lowers into a bounded draw list, with the least privilege the screens need

## Context
UI is the one scripted mod surface (D-7RVPLTDD2HBAZ6VM), written by modders and LLMs rather than the owner. The UI spike built the seam (view model, intents, data tree, bounded draw list) under Janet and held it against 76 adversarial scripts; the Luau probe put Luau behind the same seam, held it against its own adversarial set and a review that found an uninterruptible sort, a quadratic plain find and an allowlist bypass, all fixed and verified. The owner chose Luau and asked that scripts get less, not more: least privilege, opened only for a good reason (2026-12-04).

## Decision
- A UI script runs in its own Luau VM on its own thread, with a per-VM allocator and an interrupt the host raises. It reads a read-only view model, acts only by emitting intents, and returns a plain data tree each frame; functions appear in a tree only as callbacks the host calls inside the budgeted frame.
- C validates and lowers the tree into a bounded draw list; only the draw list reaches ImGui, on the render thread. A malformed tree is refused node by node.
- A script that overruns its budget or memory is stopped and parked until its file changes, its last good list shown greyed; a thread stuck in a call that cannot be interrupted is abandoned, at most a few per run.
- The environment is an allowlist that starts from nothing. A built-in or library is admitted only when a screen needs it and the host can interrupt it; each admitted name has its reason beside it in the host. Scripts cannot catch errors or yield (no pcall, xpcall or coroutines), and get no metatables, raw access, buffer or vector.
- Every script imports the host's types file and is checked against the view model before it runs.

## Why
- Luau gives what Janet's host had to build or could not: interrupts inside the VM, allocation per VM, incremental GC, types for the view model, and far wider modder and LLM fluency.
- A caught error could swallow the interrupt that stops a runaway script, so catching is withheld; the rest of the cuts close paths around the allowlist or into the VM's internals.
- Least privilege makes every opening a choice with a reason, so the surface a mod can misuse grows only as fast as screens need it, and each addition is reviewed for interruptibility.
- The thread and the draw list make the script's cost and failures the UI's problem only.

## Consequences
- The Janet host is retired; the UI host slice builds on Luau and trims the probe's allowlist to what its screens use.
- Patterns are the first candidate to cut: kept only if a screen needs them.
- Intents are the only way a UI acts, so every screen's power is the intents the game admits.
