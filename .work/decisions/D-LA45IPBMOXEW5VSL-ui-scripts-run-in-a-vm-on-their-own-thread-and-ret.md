---
status: accepted
date: 2026-12-04
read_if:
  - you build or change the UI host or a screen
  - you choose or change the UI scripting language
  - you give UI scripts new node kinds or intents
refs:
  - spike/ui/src/ui_supervisor.c#ui_supervisor_frame
  - spike/ui/src/janet_host.c#script_host_frame
  - spike/ui/src/draw_list.h
---

# D-LA45IPBMOXEW5VSL UI scripts run in a VM on their own thread and return a data tree that C lowers into a bounded draw list; Janet hosts them provisionally

## Context
The founding mods decision (D-7RVPLTDD2HBAZ6VM) made UI the one scripted mod surface, in Janet, unless the UI spike measured a cost too high. The spike built a skelly-style inventory (panes, grids, a floor pile, drag and drop, timed moves, a find box, keyboard play) driven by a Janet script, hardened against 76 adversarial scripts, and measured it headless on rob1: script frame 0.96/1.19 ms p50/p99 for 200 items, GC 0.21/0.30 ms. The owner approved the screen for what it is. The owner also said they will not write UI code: modders and LLMs will.

## Decision
- A UI script runs in its own VM on its own thread. It reads a read-only view model, acts only by emitting intents, and returns a plain data tree each frame; functions appear in a tree only as callbacks the host calls inside the budgeted frame.
- C validates and lowers the tree into a bounded draw list; only the draw list reaches ImGui, on the render thread. A malformed tree is refused node by node, never trusted.
- A script that overruns its budget or memory is stopped and parked until its file changes, its last good list shown greyed; a thread stuck in a call that cannot be interrupted is abandoned, at most a few per run.
- Janet is the host language provisionally. A Luau probe on the same seam decides between them before any real screen is built.

## Why
- The thread and the draw list make the script's cost and failures the UI's problem only: the render thread never waits on a script and never sees script data.
- Lowering into a bounded list is where untrusted structure meets fixed-size memory, so every limit is enforced in one place.
- The seam does not depend on the language: view model, intents, tree, draw list, checks and bench carry over, so only the host layer changes with it.
- Janet's case rested partly on the owner writing it daily, which no longer holds. Its hardest host work is its own (uninterruptible built-ins on shared data, fatal out-of-memory, a global allocator), and it offers no types. Luau's documentation promises in-VM interrupts, per-VM allocation, incremental GC, types and a far larger modder and LLM familiarity, but none of that is verified yet.

## Consequences
- Screens are not built for real until the probe settles the language.
- Intents are the only way a UI acts, so every screen's power is the intents the game admits.
