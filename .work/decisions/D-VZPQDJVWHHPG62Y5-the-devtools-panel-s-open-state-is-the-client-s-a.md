---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - routing keys around the devtools panel or another screen that takes input
  - changing when a UI draw list may act or hold input
refs:
  - client/src/devtools_keys.c#devtools_keys_event
  - client/src/ui_input.c#ui_input_list_stale
  - client/src/ui_window.c#ui_window_holds_input
---

# D-VZPQDJVWHHPG62Y5 The devtools panel's open state is the client's; a draw list built for another state is inert

## Context
The devtools panel is a Luau screen (D-XWZZ4ZLC54CTEBWR), but whether it is open decides where keys go: the devtools key, Escape and each tool's key must be taken before Dear ImGui and the walk see them, and the walk's keys must reach play the moment the panel closes. The script runs on its own thread, so the draw list on screen can be one built before the panel opened or closed.

## Decision
- The panel's open state is the client's (`devtools_keys`): the window takes F3 and F9 first, then the client takes the devtools key, Escape while open and each tool's key, before Dear ImGui and the walk; the view model shows the tools only while the panel is open, so a tool intent built while it is closed names no tool and is a bad node.
- Each draw list records the panel state it was built for; a list built for another state than the live one is drawn disabled, gets no Dear ImGui events and holds no input, until a list built for the live state arrives.

## Why
- Keys go where the live state says at the press; a state the script reports back arrives a list later, so the walk would move under an open panel or stay held after it closed.
- An enabled stale list let a click or Space on an old toggle act after the panel had closed, and a stale list that held input kept play keys from the world; a list that is inert until current cannot do either, whatever the screen's look (the panel alone, a custom window, a persistent HUD).

## Consequences
- A modder's screen decides the panel's look, never whether it is open.
- A press accepted while the panel was open is delivered even if the panel closes before the next frame, while the player stays in the world.
