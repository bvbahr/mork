---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you add, move or load a world seed
refs:
  - server/src/main.rs
  - server/src/server.rs#restoring
---

# D-FSLDFU4UE2IYJJPF The secret seed never enters the repo; the terrain seed seeds new worlds from content

## Context
The world slice put both seeds in committed server content; the secret seed derives what clients must not predict, and a value committed to a repo is not secret.

## Decision
The server takes the secret seed for a new world at start from its command line or environment and draws a random one when given none; it never sends or logs it. The terrain seed stays in `ServerWorldContent` to seed newly created worlds; once a world exists, `world.save` stores and restores both seeds (`server/src/server.rs#restoring`).

## Why
A secret anyone with the repo can read protects nothing, and a random default means a forgotten setting fails safe rather than reusing a published value.

## Consequences
Creating a fresh world that reproduces its secret-derived features passes the same `--secret-seed`; restarting an existing world restores both seeds from `world.save` and ignores seed overrides.
