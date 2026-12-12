---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you add a kind of content entry, or a list a mod could patch
  - you number blocks, actor kinds or items, or store or send such a number
  - you put player-facing text in content
  - you add a translation or change how the client selects a language
  - you give a UI script access to local text
refs:
  - core/src/world/block.rs
  - core/src/content/player_text.rs#TextContent
  - capi/src/settings.rs#MorkSettings
  - client/src/ui_script.c#install_call
  - content/ui/types.luau#Translations
  - core/src/content/blocks.rs#BlocksContent
  - core/src/content/mod.rs#validate_entry_key
  - core/src/content/assets.rs#AssetsContent
  - content
---

# D-KXNRJ3JUHPPXMNEZ Content entries are namespaced keys in keyed maps, and what a peer numbers is numbered by sorted name

## Context
Slice 5b gives content its first schemas, and three milestones of content are authored before the mechanism that lets a mod patch it (review F15). Block ids were code constants and actor kinds were numbered by their place in a list, so adding either was a code change or a silent renumbering. The plan left block ids to the owner at the slice's start (review F6); the owner chose on the 2026-12-07 content sheet, after an independent review of the options.

## Decision
Every content entry is a namespaced key (`<content pack>:<name>`) in a keyed map; no positional list holds entries a patch could target. A list of names that is one value of an entry, such as a worldgen role filled by several blocks, may be ordered (D-4E4CXEBLW34HYYGO). Whatever peers number (blocks, actor kinds, items) takes its number from its rank among the loaded names, ASCII and compared bytewise, with block 0 kept by the mechanism as empty. Player-facing strings are namespaced ids into the player's selected local language table. An untranslated id displays itself, never words from another language, so a missing translation is visible and can be reported exactly. Entries and UI scripts share that selection; scripts receive read-only data rather than another global, library or generated program, so translation needs no new privilege and no server payload (D-JLEQJRMM4IFKIHHJ). The base game loads as a stack of one.

## Why
Names are already in the structural identity (D-2SMYAVH65PNJUJ37), so deriving numbers from them makes "same names" and "same numbers" one fact on both ends, independent of file or content-pack order, with no table on the wire. The owner weighed authored numbers in a follow-up sheet and kept the sorted rule (owner, 2026-12-07): explicit numbers would buy stability a palette change cannot use before 1.0 (D-D6P6OYIFXHKOTV7Z) and let two mods collide; a table per world costs a variable announcement and a remap at every join for a payoff the identity rule forbids. A schema without keyed, namespaced entries is rewritten wholesale at moddable.

## Consequences
Adding or renaming an entry renumbers those after it, which the structural identity refuses. Nothing pinned may hash raw numbers: pins and tests go through names. A save that records its name list can later be migrated by remapping. The palette is sized by content up to a declared maximum. The asset packs a content set draws from (`assets.json`) are a keyed map, each asset pack's name to its archive's SHA-256, beside the manifest's digest, read and hashed in sorted order, so reordering them changes no identity (owner, 2026-12-08, asset-pack-list; `asset_packs_written_in_another_order_are_the_same_content`).
