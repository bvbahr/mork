---
status: accepted
importance: cornerstone
date: 2026-12-08
read_if:
  - you add a mod surface, a rule language or scripting
  - you design moddable UI or the base UI
  - you decide what a server may send to a client as content
refs:
  - content/ui/base.luau
  - client/src/ui_host.c
supersedes:
  - D-7RVPLTDD2HBAZ6VM
---

# D-KLDRXVXUNT5YLWRL Mods: sim surfaces are JSON and CEL; UI, base game included, is player-installable Luau; servers never push code

## Context
Skelly's content and mod design is its best part: content holds values and code holds mechanisms; the core game is a mod; typed field patches fail closed; CEL rules sit in typed envelopes (skelly's were Jsonnet; mork's content is compiled to JSON from TypeScript, D-WCWESEXMPEBP7WGG). UI also needs to be moddable, and a declarative-only UI is hard to make expressive. D-7RVPLTDD2HBAZ6VM chose Janet for UI; the UI spike and the Luau probe then led the owner to Luau (D-XWZZ4ZLC54CTEBWR, 2026-12-04), which superseded only the UI host decision and left this one naming Janet. This restates it with Luau; the sim-surface and no-pushed-code parts are unchanged.

## Decision
- Every mod surface that reaches the sim is declarative and pure: data compiled to JSON, CEL for rules.
- UI mods are Luau scripts, vetted and installed by the player, and run only on the client, under the host D-XWZZ4ZLC54CTEBWR describes.
- The base game's own UI is such a script too: the core game is a mod.
- The HUD is minimal, and modal screens (inventory, crafting) run only while shown.
- A server sends clients only data (JSON and CEL), never script. A server mod may surface hints such as "install UI mod X for features Y and Z", which the player acts on or ignores.

## Why
- Sim content must be hashable, validated at one load boundary, and identical on server and client. Pure data and rules guarantee that.
- A UI sandbox is sound enough for code the player chose, but no embedded language is hardened against hostile code. Never sending code from servers removes that trust case entirely, instead of hardening against it.
- A base UI written as a mod dogfoods the mod API. Its frame cost stays small because the HUD is minimal and modal screens are inactive when hidden.

## Consequences
- A UI script reads only what the player's client can see and acts only through the player's intents, which the server admits or refuses.
- Mod hints are a content field the client UI shows, never an install action.
