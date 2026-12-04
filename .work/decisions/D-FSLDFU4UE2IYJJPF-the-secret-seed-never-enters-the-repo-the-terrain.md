---
status: accepted
date: 2026-12-04
read_if:
  - you add, move or load a world seed
refs:
  - server/src/main.rs
---

# D-FSLDFU4UE2IYJJPF The secret seed never enters the repo; the terrain seed stays in content until the save holds it

## Context
The world slice put both seeds in committed server content; the secret seed derives what clients must not predict, and a value committed to a repo is not secret.

## Decision
The server takes the secret seed at start from its command line or environment and draws a random one when given none; it never sends or logs it. The terrain seed, which every client needs to generate terrain, stays in content until world saves hold both seeds.

## Why
A secret anyone with the repo can read protects nothing, and a random default means a forgotten setting fails safe rather than reusing a published value.

## Consequences
A world that must reproduce its secret-derived features passes the same seed again until the save carries it.
