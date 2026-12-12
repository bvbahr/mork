---
status: accepted
date: 2026-12-12
read_if:
  - you change the base UI's text lookup, template helpers or typed export
  - you change how the shipped UI is checked for untranslated prose
  - you consider applying the shipped-script source guard to player-installed UI
refs:
  - core/src/content/player_text/script.rs#check_script
  - core/src/content/player_text.rs#the_shipped_script_keeps_the_display_type_boundary
  - core/src/content/player_text.rs#every_player_text_in_base_is_an_id_in_the_base_language
  - content/ui/base.luau#fill
---

# D-KTYO7L723HV5Z7X7 The shipped UI text guard checks authoring mistakes, not player mods

## Context
The base UI must keep its player-facing words translatable even on screens no scenario visits. Luau's type assertions and unchecked modes can defeat that guarantee without an ordinary type error.

## Decision
The shipped-script source guard protects the trusted display conversions and the typed export, and requires direct literal text lookups. Its scope is accidental mistakes in base content, not adversarial scripts, and not a source policy for player-installed mods (D-KLDRXVXUNT5YLWRL).

## Why
Checking only an assertion leaves room to introduce prose just before it. Checking only visited screens leaves dormant lookups unaccounted for. Extending an authoring convention to player scripts would restrict the mod surface without providing a runtime safety boundary.

## Consequences
Changing the trusted helpers needs a deliberate review of the guard alongside them. The host's runtime validation and resource limits remain responsible for installed scripts; the base-language coverage test remains responsible for shipped ids.
