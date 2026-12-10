---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - changing what a character carries, the kit's size, or how a replaced character starts
refs:
  - server/src/characters.rs#Kits
  - core/src/content/items/kit.rs#SpawnKit
---

# D-P4LVRTC4GUFM4IHU A character's kit is a plain-data row in the server's block, written whole from the spawn kit

## Context
Night task 2 gives every character a kit that must persist with the character (taken up again keeps it; replaced starts anew) and allocate nothing in steady ticks (D-PSG42SGCEEZ762OS).

## Decision
The server's characters table holds a kit table beside its rows, sized at start from the content's kit_slots: per character that many item numbers and the slot in hand. A row is written whole from the content's spawn kit whenever a character is made or put in another's place, and left alone when one is taken up again. The actor a character drives is told the item in that hand, which goes out on the wire each frame.

## Why
Rows indexed like the characters share their lifetime and replacement with no bookkeeping of their own, and one byte a slot is the item number the wire and the client already use. A kit inside the character would fix its slots at compile time against content holding the value; a kit per character on the heap would allocate on make.

## Consequences
kit_slots is structural (a kept kit is that many slots); the spawn kit is tuning, full digest only. The server block grows with characters × (kit_slots + 1).
