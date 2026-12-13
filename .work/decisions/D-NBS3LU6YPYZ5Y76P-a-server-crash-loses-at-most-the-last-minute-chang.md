---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you persist world or character state, or change when it reaches disk
  - you change how the server stops or recovers
refs:
  - server/src/storage/writer.rs#Saves
---

# D-NBS3LU6YPYZ5Y76P A server crash loses at most the last minute: changed chunks and characters are flushed periodically, off the tick, by atomic writes

## Context
The server aborts on panic by design, and the world store keeps edited chunks in memory (D-XKHGXTMKAA3T5NQO); nothing decided when they reach disk.

## Decision
A crash may lose the changes of the last flush period and no more. The server flushes changed chunks and characters periodically, every 10 to 30 s and never more than 60 s apart (owner, 2026-12-04: "maybe even 60 s is ok"), and on a clean shutdown. A flush writes a snapshot the sim hands off at a tick boundary, outside the tick, and replaces each file atomically, so a crash during a flush leaves the previous state whole.

## Why
Writing before acknowledging puts disk latency in the tick, and losing everything since a clean shutdown is wrong for a server that aborts on panic. A bounded period keeps disk work off the 8 ms tick (D-CBCY4M2MH23FPM7A) while a crash costs the players at most a minute.

## Consequences
D-AFK5LZ6EBNA5JZ4Z replaces this decision's replacement of each file with one whole image replaced in one step. Slice persist built it that way, paced and bounded as D-7QZAPFZY7MAYPD4P says, with one retry before an unsuccessful exit (D-XAZFWHP645BUTII7). The flush's snapshot is a copy out of the server block (D-NQZOY45L24TQMRQ7), so its size is a declared capacity, and the period is content.
