---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add or rename a content pack, or decide which content pack an entry belongs in
refs:
  - content/packs.ts
  - content/packs
---

# D-BAKQADQCDHI5VPAG Content packs are partitioned and named as skelly partitions its mods

## Context
Keys are `<content pack>:<name>` (D-KXNRJ3JUHPPXMNEZ), so the content pack an entry sits in is part of its name and of the structural identity, and moving it later renumbers. The first cut put brick among the natural blocks and called worldgen's content pack mork.deadvox.worldgen. The owner asked on the content sheet that partitioning and names derive from how skelly partitions its mods (~/devel/skelly, ~/devel/skelly-assets), and on the 2026-12-07-identity-content sheet chose the moves.

## Decision
mork's content packs split content as skelly's mods do, by what a thing is (natural world, building blocks, manufactured blocks, structures, bodies, the bestiary), with what belongs to one game's world under that game's name (mork.deadvox.site-generation, not worldgen). Brick is a building block, in mork.building-blocks. Each content pack's id is spelt once, in content/packs.ts (owner, 2026-12-07).

## Why
One partition across the owner's projects means a reader of either knows where a thing lives, and content that crosses between skelly and mork lands in a content pack of the same name and purpose. Settling it before anything is saved costs nothing (D-D6P6OYIFXHKOTV7Z); a later move renumbers what the content pack holds.

## Consequences
A new content pack is named after skelly's counterpart when one exists. A change to skelly's partition is a question for the owner, not a silent rename here.
