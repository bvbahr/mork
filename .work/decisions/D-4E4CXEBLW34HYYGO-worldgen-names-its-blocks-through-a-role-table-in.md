---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you change which blocks terrain is made of, or add a kind of terrain feature
refs:
  - core/src/world/worldgen.rs
  - core/src/content/worldgen.rs#RolesContent
---

# D-4E4CXEBLW34HYYGO Worldgen names its blocks through a role table in content

## Context
D-QM2KRIGLVLWDQP7E rules that worldgen chooses blocks by role from content, never by name, and left the form of a role open. The owner chose on the 2026-12-07 content sheet.

## Decision
The roles are worldgen's own closed vocabulary; content maps each role to a block name, with a list where the mechanism chooses among several (the walls). That list is ordered, since each building's plot picks its walls by their place in it, and a patch replaces it whole; it is a value of the role, not a set of entries, so D-KXNRJ3JUHPPXMNEZ's keyed maps do not apply to it. One block may fill several roles. The shape numbers sit beside the table as bounded integers.

## Why
One place says what terrain is made of, and a patch changes one key. A new role is new mechanism, so it is rightly a code change. Tags on blocks would scatter worldgen's inputs over every block entry and let an added block reshape terrain; terrain as data is a worldgen redesign that belongs with moddable. The table keeps the arithmetic unchanged, so the move can be proven bit-exact.

## Consequences
The worldgen pin is taken by block name, so it survives every renumbering and moves only when terrain does. What sizes the generator's scratch stays a mechanism limit or is sized for a declared maximum, since generators exist before content is known.
