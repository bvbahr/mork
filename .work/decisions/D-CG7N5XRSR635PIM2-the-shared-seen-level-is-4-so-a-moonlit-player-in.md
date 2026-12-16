---
status: accepted
date: 2026-12-15
read_if:
  - you retune seen_from_level or the night's sky levels
  - you judge whether carried lights are worth their risk
refs:
  - core/src/content/actors.rs#ActorsContent
  - core/src/content/actors/kinds.rs#seen_from_level
---

# D-CG7N5XRSR635PIM2 The shared seen level is 4, so a moonlit player in the open is seen

## Context
D-IKUFEJPLYD5D3JUI puts one seen level for every viewer in shared content, chosen against the shipped light curve. The recommendation was 5, which would hide a player in open moonlight.

## Decision
`seen_from_level` is 4 in the base set (owner, 2026-12-11): a moonlit player in the open is seen, and only shade and caves hide. It stays tunable in content.

## Why
The owner wants carried lights used, but thoughtfully: with 4, darkness is something a player seeks out rather than the default, and a light buys sight at the price of being seen from further. The owner judged the hunt at night good with this value (sheet 2026-12-15-night-play).

## Consequences
The test pack sets its own level, so retuning the base set moves no test.
