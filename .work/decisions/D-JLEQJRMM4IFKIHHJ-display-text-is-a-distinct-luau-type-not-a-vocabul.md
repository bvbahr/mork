---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you add a display field, label or translated template to a UI screen
  - you change how the Luau analyzer tells display text from control strings
  - you change the type of the screen a UI script returns
refs:
  - content/ui/types.luau#Text
  - content/ui/types.luau#Windows
  - content/ui/base.luau#words
  - content/ui/base.luau#fill
  - client/src/ui_script.c#add_pattern
  - client/tests/ui-rejects/direct_screen.luau#ui
  - tools/harness/tests/checkout/view.rs#string_type
---

# D-JLEQJRMM4IFKIHHJ Display text is a distinct Luau type, not a vocabulary of permitted strings

## Context
A string that names a control in one position can be untranslated prose in another. A vocabulary scan cannot tell the two apart, and a screen assembled from separately translated fragments fixes the surrounding language's word order.

## Decision
Display fields require the Luau `Text` brand, distinct from control strings even though both cross the host boundary as strings. A translation owns the surrounding words of a composed line; the screen supplies display values or numbers. Only missing-id display and template composition assert the brand in the base script. A list of windows cannot also be a tagged node.

## Why
The type of the destination says whether a string will be shown, which the string's spelling cannot. Read-only template parts let a translation place its words around dynamic values without exposing a string library or interpreting the inserted values. Excluding a tag from a window list keeps the analyzer from accepting a malformed single node as an empty list.

## Consequences
Control ids need no translation, but cannot become captions by accident. A new display source needs a deliberate type at the host boundary. Base-language coverage stays a separate question of which ids exist, not of what the displayed words look like.
