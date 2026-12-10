---
status: accepted
date: 2026-12-10
read_if:
  - you change how the manifest resolves a kind's model, or the fixtures' reference
refs:
  - core/src/actors/manifest.rs#Manifest::resolve
  - core/src/actors/manifest.rs#Manifest::doll_files
  - tools/fixtures/reference.mjs
---

# D-Z32GZN23UEAK2S5L An actor model is identified by its asset pack and id

## Context
Manifest::resolve took the first mob and the first doll with the model's id, while doll_files and the fixtures' reference matched a doll by asset pack and id; which entry was drawn could depend on the manifest's order.

## Decision
A configured model is the one mob or doll of the release with its asset pack and id; more than one candidate is the manifest's fault and is refused.

## Why
Every configured model already names its pack, so pack and id is the identity the rest of the code uses; resolving by it makes the manifest's order irrelevant, as D-KRHM3ETE3FE6CWUA requires of an ambiguous model.

## Consequences
- A model whose id is only in other packs is refused naming those packs.
