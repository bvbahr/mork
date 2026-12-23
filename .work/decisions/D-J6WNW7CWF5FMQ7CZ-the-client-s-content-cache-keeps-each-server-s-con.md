---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you read, place or evict content in the client's cache
  - you change how a join gets the server's content
  - you treat a content digest as proof, or share content across servers
refs:
  - core/src/content/cache.rs#ContentCache
  - core/src/content/cache.rs#ContentOrigin
  - core/src/net/client.rs#fetch
  - capi/src/ffi.rs#mork_core_content_seed
  - core/src/identity.rs#MorkContentIdentity
---

# D-J6WNW7CWF5FMQ7CZ The client's content cache keeps each server's content apart, keyed by the full digest

## Context
A client plays the content of the server it joins, so it must hold content it did not ship with, across connections and restarts, without trusting more than it can check. The content identity is a 64-bit FNV-1a fold (D-SVTMN53MHEW7BS6X), which a server can forge for a chosen digest; a store shared across servers would have to defend against that. The owner answered content-reach per-server and asset-source own-install (slice/cache, 2026-12-09).

## Decision
The client keeps peer-shared content in a content cache of one payload file per entry, the one load's payload (D-FTP7PMJWZJPWGMXM), keyed by the full digest and the protocol digest it is laid out for. Each entry is owned by the server that filled it, by that server's key fingerprint, or by the install, seeded from the client's own content folder at start. A join reads an entry of the announced identity only from the install or from the announcing server, never another server's. An entry holds only what the one load verified as its key, is placed by one rename and verified again at every load. The cache holds shared content only; local files come from the client's own folder. Asset packs are never fetched: they come with the install, and a server's content that wants one the install lacks declines the join.

## Why
A cache addressed by what the join asks for, the full digest, serves a join without a second lookup; keying by the structural identity would let two servers that tune differently overwrite each other's entry (D-2SMYAVH65PNJUJ37 keys a world's data, not content to run). Keeping each server's content apart takes the shared store away instead of defending it, as the owner's rule on scripts removes pushed code (D-KLDRXVXUNT5YLWRL), so no cryptographic identity is needed now. One payload for folder, wire and cache is one format with one set of bounds. A seeded install entry gives every content load one path, the cache, whatever filled it.

## Consequences
The content identity is a check between honest peers, not proof against a hostile one: nothing may treat a digest as proof across origins (a shared cache, third-party content, a mod listing) until a cryptographic digest replaces it; the cache's layout would not change. A client fetches a server's content once per server, even content another server already sent. The cache is bounded by `client.json`'s `content_cache_entries`, strictly for one placing and eventually for overlapping ones (L-2U3N4EP6MKAXUOYD), as long as its folders can be read and old entries removed: a placing that cannot tidy still succeeds, since the player can play, and says what it left, so a cache over its bound is no sign of a race.
