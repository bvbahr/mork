---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add, parse or validate a content file
  - you add a cross-file content rule
  - you change what feeds the content identity or the announcement
refs:
  - core/src/content/shared.rs#SharedContent
  - core/src/content/local.rs#validate_folder
  - core/src/content/mod.rs#Content
  - core/src/identity.rs#MorkContentIdentity
---

# D-FTP7PMJWZJPWGMXM Peer-shared content is loaded, validated and identified only through one load

## Context
Shared content rested on lists kept by hand: a new shared file compiled without being identified, the announcement fed each content by hand, and tools/content's validate listed every content type by hand, so a peer could join a server whose content differed with neither side saying so. Cross-file rules lived in tools/content alone, skipped by a peer loading a folder the build tools never saw, and doll coverage and role maps were judged at several stages with different subsets (overarching reviews 2 and 4).

## Decision
Peer-shared content is parsed, validated and identified only through one load, `SharedContent`, from one payload that is the same bytes in a content folder, on the wire and in the content cache. The one load holds every shared cross-file rule and makes both identities from what it loaded. Local files load one by one, each a field of a peer's own load (`ServerLocal`, `ClientLocal`, `ClientUi`), and `validate_folder` runs every load of a folder for the build tools. Which load a file belongs to is its `Content::Kind`, held by the compiler (D-2SMYAVH65PNJUJ37). The shared files' schema and the one load are protocol sources (D-4Y4EBIKXBMFBDA77), so schema skew declines at the hello (D-HH3NYQT5LVTDT3SP).

## Why
A rule or a feed that depends on remembering is skipped the first time someone forgets; a compiler error or a source test is not. One load for every reader means the server, the client and the build tools judge a folder by the same rules and identify the same bytes. One payload means a fetched entry is verified by exactly the path that loads it.

## Consequences
A new shared file is a field of `SharedContent` or it does not compile; adding one moves both identities and the protocol digest once. A fetched entry is parsed three times (verification, footprint, load); task 5 measured the footprint's and the load's parses well under a millisecond each, so sharing one parse waits on a need (B-KYAXFY34D24I3S7G, not pursued).
