---

---

# B-62M65JDQVDYBTNON One way for content values to say they are invalid

## Why
Content values say whether they are valid in several shapes: validate() returning Result across content, fault() returning Option on MorkBlockTable (core/src/world/block.rs) and twice in core/src/world/worldgen.rs, free check_* functions, a check_for_tick method, and entry_key and file_name validating under a noun. capi/src/state.rs mixes validate and fault in one condition. One way of doing one thing is a pillar; validate wins by count and composes with ?.

## Notes
From the overarching reviews of 2026-12-08 (part 3; the second's P10 widened it).
- Every fault() becomes validate().
- The free functions on a repr(C) content struct (check_pump_limits, check_remote_easing in core/src/content/client.rs; check_player_text) take the shape MorkHabitus::validate has, a method, or the reverse, one way for structs of equal standing; check_for_tick (core/src/content/habitus.rs, core/src/content/actors.rs) says what it checks against in the same shape.
- entry_key (core/src/content/mod.rs) and file_name (core/src/content/actors.rs) validate and read as nouns.
- ranged (habitus.rs) is between (mod.rs) for f32, with the same message under another name: one name.
