---
status: accepted
date: 2026-12-04
read_if:
  - you choose a language, library or build tool for client, server or shared code
  - you add logic that both client and server need
  - you change the C/Rust boundary
refs:
---

# D-EXHBTKQYWWCHTYMC C + sokol client, Rust server, Rust shared core over cbindgen

## Context
Both sides need some of the same logic: worldgen (clients regenerate untouched terrain from the seed and must match bit for bit), movement and collision for prediction, content loading, the protocol codec and the actor composer. The sibling prototypes compared stacks. td1 tried Zig + raylib, C#, Godot and Zig + sokol, and the owner chose sokol. raylib broke skelly models (16-bit indices, colour and alpha handling, MSAA lost in post), and Godot as host brought import and headless friction.

## Decision
The client is written in C on sokol. The server is Rust. Every rule both sides need lives once in a Rust shared core, which the server links natively and the client links as a static library through a cbindgen-generated C header.

## Why
- C on the client: sokol is C-native, the language is frozen (unlike Zig 0.x, whose churn cost td1 five of its first eight learnings), and explicit memory management in the Zig style (allocators passed in, arenas, pools) gives a high performance ceiling.
- Rust on the server: a networking ecosystem (QUIC through quinn), deterministic f64 rapier as a cargo feature, native jrsonnet and CEL, and a strict compiler for agent-written rules.
- One shared core instead of two implementations held together by fixtures: worldgen drift would show as terrain seams, and every rule change would be made twice. A thin client that streams all terrain was rejected because it gives up seed-plus-edits streaming.

## Consequences
- The C ↔ Rust surface is an explicit, narrow API. The C client owns platform, rendering, audio, UI and input only.
- Two toolchains. Rust static libraries must cross-build for every client target.
- The C client needs its own static-analysis pillar: warnings as errors, sanitizers in tests, clang-tidy, and an approved list of headers and functions.
- Dear ImGui (C++) comes through sokol's cimgui support, so the client links C++ anyway.
