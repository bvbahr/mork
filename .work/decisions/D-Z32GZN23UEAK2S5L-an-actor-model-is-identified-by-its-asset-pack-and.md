---
status: accepted
importance: structural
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
Manifest::resolve took the first mob and the first doll with the model's id, and doll_files and the fixtures' reference, handed a doll, took the first part model and every motions file of its asset pack; which entry was drawn could depend on the manifest's order.

## Decision
A configured model is the one mob, doll or figure of the placed manifest (D-KRHM3ETE3FE6CWUA) with its asset pack and id, and a doll's part model and each of its rig's motions ids are the one entry of the doll's asset pack with that id; more than one candidate is the manifest's fault and is refused.

## Why
Every configured model already names its pack, so pack and id is the identity the rest of the code uses; resolving by it makes the manifest's order irrelevant, as D-KRHM3ETE3FE6CWUA requires of an ambiguous model.

## Consequences
- A model whose id is only in other packs is refused naming those packs.
- A model, part model or motions id listed more than once is refused as broken (`LoadError::Broken`): the install's fault, which declines no join. Before, a duplicate silently resolved to the first entry.
