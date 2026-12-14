---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you pick a platform API, input scheme or graphics backend
  - you add a platform-specific path
  - you write a worldgen or determinism test
refs:
---

# D-ZUBHZMHMKQ6HQSFA Targets are Linux and Windows; SteamOS and macOS are bonus goals

## Context
mork targets the owner's machines and the main PC market.

## Decision
The targets are Linux and Windows. SteamOS (Steam Deck) and macOS are bonus goals if commercial potential shows.

## Why
Linux and Windows are the owner's machines and the main PC market. The bonus targets cost gamepad and UI navigation, and another GPU backend.

## Consequences
- Build, determinism and worldgen checks cover Linux and Windows from the start.
- Nothing is designed against gamepad or macOS, but nothing should rule them out.
