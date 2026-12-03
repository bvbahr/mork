---
status: accepted
date: 2026-12-04
read_if:
  - you add a mod surface, a rule language or scripting
  - you design moddable UI
refs:
---

# D-LVBSIK5NYKW3M4PG Mods are declarative and pure, except UI, which may use Luau

## Context
Skelly's content and mod design is its best part: content holds values and code holds mechanisms; the core game is a mod; typed field patches fail closed; CEL rules sit in typed Jsonnet envelopes. Its moddable, text-dense UI also mattered; skelly rejected Luanti over UI moddability.

## Decision
Every mod surface that reaches the sim is declarative and pure: Jsonnet for data and CEL for rules. Only UI mods may run code, in Luau, on the client.

## Why
- Sim content must be hashable, validated at one load boundary, and identical on server and client. Pure data and rules guarantee that.
- UI needs neither determinism nor purity, and a declarative-only UI is hard to make expressive. Luau is sandboxed and built for embedding.

## Consequences
- A UI script runs only on the client, reads only what that player's client can see, and acts only through the same intents the player has, which the server admits or refuses. A malicious UI mod gains nothing.
- Luau is C++, which the client already links for Dear ImGui.
- Before committing to it, an inventory-screen spike tests Dear ImGui driven by Luau.
