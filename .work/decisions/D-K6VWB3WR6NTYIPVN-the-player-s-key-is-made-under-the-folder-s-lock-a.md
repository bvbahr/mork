---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change how the player's or a server's key is made or stored
  - you write to the player's folder
refs:
  - core/src/net/trust.rs#create_key
  - core/src/net/trust.rs#Draft
  - core/src/net/trust.rs#FOLDER_LOCK
  - core/src/net/trust.rs#KeyError
---

# D-K6VWB3WR6NTYIPVN The player's key is made under the folder's lock and placed by rename; a folder that cannot keep it private is refused

## Context
The player's key is the player (D-PGXHPDFUMPM7NPDX), so a copy others can read is a stolen character, and a half-written key is a lost one. Two clients of one player may start at once, and some filesystems have no Unix modes or no hard links.

## Decision
A new key is made under the player folder's lock, the same one the known servers file is written under, written to a temporary file that only the owner can read, checked, and placed by rename. A folder that cannot keep the key private is refused with the folder named, not worked around.

## Why
Under the lock two clients cannot both make a key and each keep a different one. A rename places a whole key or none, and needs no hard link. Refusing a folder that would leave the key readable keeps the promise the key makes; a key quietly kept in the open would only move the failure to someone else's server.

## Consequences
A player whose folder cannot keep a key private cannot start until they choose another folder; the start failure says so in content's words.
