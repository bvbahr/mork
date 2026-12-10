---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you load, cache, save or announce content
  - you add a content field and must say whether it is structural or a tunable
refs:
  - core/src/content/mod.rs#Identified
  - core/src/content/mod.rs#Content
  - core/src/announcement.rs#of_this_build
  - core/src/identity.rs#MorkContentIdentity
  - core/src/content/assets.rs#AssetsContent
---

# D-2SMYAVH65PNJUJ37 Content has two identities: a structural one for saves and caches, a full digest for the handshake

## Context
Saves and the client's cache are refused when content identity differs (D-D6P6OYIFXHKOTV7Z). The survival loop will tune loot and rates daily against worlds the owner wants to keep, and one digest over all content would refuse those worlds at every tweak.

## Decision
Content has two identities (owner, 2026-12-04). The structural identity covers what a world's stored data or generation depends on: the names of what peers number (blocks and actor kinds, D-KXNRJ3JUHPPXMNEZ), worldgen's inputs and the content schema. Saves are keyed by it, and a client's cache of a world's data (D-X64KZJS6PXJEYSZI's chunk cache) is checked against it. The content cache holds content to run and is keyed by the full digest (D-J6WNW7CWF5FMQ7CZ). The full digest covers every value, and the handshake compares it, so a client and server always run the same content. Each content field is declared structural or tunable where its schema is defined. Whether a content file is shared with peers at all is a type, not a convention: it is its `Content::Kind`, `SharedFile` (`Identified`) or `LocalFile` (`Local`), exactly one, which the compiler holds: either kind is only of a type that is a field of that kind's load (`InLoad`), `SharedContent` or a peer's load. Whether a shared file is structural is the `Structural` trait. Shared files are parsed, loaded and identified only through the one load (`SharedContent`). A local file (the server's own settings, the client's, the decline texts) never enters either identity. Asset packs are tuning: `assets.json` is `Identified` and not `Structural`, and all of it, the release, the manifest's digest and each asset pack's name and archive's digest, feeds the full digest only.

## Why
Tuning a value never costs a world, while a change that would misread stored data still refuses it. The handshake needs the full digest because the sim is deterministic per build and both ends must agree on every value.

## Consequences
The save's "content identity" is the structural one. Mods inherit the split, so a mod's balance patch does not refuse a world either.
