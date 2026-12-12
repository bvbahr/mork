---
date: 2026-12-08
read_if:
  - a screen needs text formatted
  - you add to the view model
refs:
  - client/src/luau_env.c#luau_env_install
  - client/src/ui_script.c#add_pattern
  - content/ui/base.luau#fill
---

# L-QWDERIZ4T6W2FRMM The UI's Luau has no string or table library, so text a screen needs shaped is shaped in C

## Observation
The UI's Luau environment starts from nothing (D-XWZZ4ZLC54CTEBWR) and has no string or table library. A screen can join display values with the literal parts of a translated template the host has already split, without gaining a general formatting library. The key's grouped text, for one, is made by the core and handed to the view model ready to show.

## Why it matters
Shaping a value such as a grouped key belongs to the host or the core; the wording around that value belongs to the translation. Neither need alone justifies opening a general string library to scripts (B-PLGINX3NRFRHNRW2).
