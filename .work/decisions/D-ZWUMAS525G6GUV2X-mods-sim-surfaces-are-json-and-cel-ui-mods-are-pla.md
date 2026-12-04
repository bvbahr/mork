---
status: accepted
date: 2026-12-04
read_if:
  - you add a mod surface, a rule language or scripting
  - you design moddable UI or embed Janet
  - you decide what a server may send to a client as content
refs:
supersedes:
  - D-LVBSIK5NYKW3M4PG
---

# D-ZWUMAS525G6GUV2X Mods: sim surfaces are JSON and CEL; UI mods are player-installed Janet; servers never push code

## Context
Skelly's content and mod design is its best part: content holds values and code holds mechanisms; the core game is a mod; typed field patches fail closed; CEL rules sit in typed Jsonnet envelopes. UI also needs to be moddable, and a declarative-only UI is hard to make expressive. An embedding probe of Janet (v1.43.1+, run under milestone founding-spikes; `dev-proc dig U-SRAXZKE7Q7EQXJKP` finds its report) found:
- A whitelist environment holds, as long as whitelisted macros are audited.
- The interrupt stops bytecode loops but not long C built-ins (PEG backtracking).
- Out-of-memory is fatal, but a soft limit plus interrupt plus VM reset works.
- GC is stop-the-world: about 1 ms at 4 MiB.
- Upstream does not treat sandbox escapes as security issues.

## Decision
- Every mod surface that reaches the sim is declarative and pure: Jsonnet compiled to JSON for data, CEL for rules.
- UI mods are Janet, vetted and installed by the player, and run only on the client.
- A server sends clients only JSON and CEL, never Janet. A server mod may surface hints such as "install UI mod X for features Y and Z", which the player acts on or ignores.

## Why
- Sim content must be hashable, validated at one load boundary, and identical on server and client. Pure data and rules guarantee that.
- Janet over Luau: it embeds as plain C, its macros make a data-shaped UI language natural, and the owner works in it daily.
- Janet's sandbox is sound enough for code the player chose, but not hardened against hostile code. Never sending code from servers removes that trust case entirely, instead of hardening against it.

## Consequences
- The embedding follows the probe's recipe:
  - removal flags at build time;
  - Janet's allocator pointed at a pool from the client's block, with an allocator that merges freed blocks;
  - an audited whitelist environment, one child environment per mod, then sandbox with every capability disabled;
  - a watchdog thread, a soft memory limit that interrupts, and a VM reset at the hard cap;
  - a GC pass at the end of each frame, with mod heaps kept at 4 MiB or less.
- Built-ins that cannot be interrupted, such as PEG, are left off the whitelist or given bounded input.
- A UI script reads only what the player's client can see and acts only through the player's intents, which the server admits or refuses.
- Mod hints are a content field the client UI shows, never an install action.
