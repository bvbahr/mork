---
status: accepted
date: 2026-12-04
read_if:
  - you add a mod surface, a rule language or scripting
  - you design moddable UI, base UI or embed Janet
  - you decide what a server may send to a client as content
refs:
supersedes:
  - D-ZWUMAS525G6GUV2X
---

# D-7RVPLTDD2HBAZ6VM Mods: sim surfaces are JSON and CEL; UI, base game included, is player-installable Janet; servers never push code

## Context
Skelly's content and mod design is its best part: content holds values and code holds mechanisms; the core game is a mod; typed field patches fail closed; CEL rules sit in typed Jsonnet envelopes. UI also needs to be moddable, and a declarative-only UI is hard to make expressive. An embedding probe of Janet, run under milestone founding-spikes, found in brief:
- A whitelist environment holds, as long as whitelisted macros are audited.
- The interrupt stops bytecode loops but not long C built-ins (PEG backtracking).
- Out-of-memory is fatal, but a soft limit plus interrupt plus VM reset works.
- GC is stop-the-world, and its pause grows with the heap.
- Upstream does not treat sandbox escapes as security issues.

## Decision
- Every mod surface that reaches the sim is declarative and pure: Jsonnet compiled to JSON for data, CEL for rules.
- UI mods are Janet, vetted and installed by the player, and run only on the client.
- The base game's own UI is Janet too: the core game is a mod. This stands unless the UI spike measures a cost too high.
- The HUD is minimal, and modal screens (inventory, crafting) run only while shown.
- A server sends clients only JSON and CEL, never Janet. A server mod may surface hints such as "install UI mod X for features Y and Z", which the player acts on or ignores.

## Why
- Sim content must be hashable, validated at one load boundary, and identical on server and client. Pure data and rules guarantee that.
- Janet over Luau: it embeds as plain C, its macros make a data-shaped UI language natural, and the owner works in it daily.
- Janet's sandbox is sound enough for code the player chose, but not hardened against hostile code. Never sending code from servers removes that trust case entirely, instead of hardening against it.
- A Janet base UI dogfoods the mod API. Its frame cost stays small because the HUD is minimal and modal screens are inactive when hidden.

## Consequences
- The embedding recipe (sandbox, memory limit, watchdog, GC discipline) lives in the probe report (`dev-proc dig U-SRAXZKE7Q7EQXJKP`) and later in code, not here.
- Built-ins that cannot be interrupted, such as PEG, are left off the whitelist or given bounded input.
- A UI script reads only what the player's client can see and acts only through the player's intents, which the server admits or refuses.
- Mod hints are a content field the client UI shows, never an install action.
- The UI spike's measurements may overturn the Janet base UI; only that evidence does.
