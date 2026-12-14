---
created: 2026-12-13
---

# B-4QUEBIZ5LBNSHCJS Code hygiene: allow reasons, shared yaw_from_radians, mechanism literals, and server::desk determinism guard

## Why
Overarching review 45 (finding 13) found four small code-hygiene gaps against `PILLARS.md` and `D-F7KKKDRXO7MCKKZR`: bare `#[allow(...)]` attributes without reasons (`PILLARS.md:125`), three copies of radians-to-`yaw`, unnamed mechanism literals and a missing checkpoint-window `const` assertion, and `server::desk` left outside the Clippy determinism guard.

## Done-when
- `yaw_from_radians` lives beside `heading_radians` in `core/src/movement.rs`, and `server/src/mobs.rs:238–246`, `server/tests/support/world.rs:550–553`, and `server/tests/world.rs:1545–1547` all use it.
- `server/src/mobs.rs:15` (`LAST_SEEN_ARRIVAL_M = 0.25`) and `core/src/content/actors/kinds.rs:21` (`WANDER_ARRIVAL_M = 0.25`, duplicated discrete-tick arrival constant across crates) are unified or each justified as a mechanism limit / moved to content, and unnamed literal `1e-8` in `steer_towards_at_pace` (`server/src/mobs.rs:272`; `127` became `FULL_INPUT` in `78aaf23b`) becomes a named constant.
- A `const` assertion holds `2 * *CHECKPOINT_SECONDS.end() <= WINDOW.as_secs()` between `server/src/storage/writer.rs:12` and `core/src/content/server.rs:51` (`D-XAZFWHP645BUTII7`).
- `mod desk;` (`server/src/lib.rs:15`) carries `#[deny(clippy::disallowed_methods, clippy::disallowed_types)]` (`D-F7KKKDRXO7MCKKZR`).
- Every bare `#[allow(...)]` attribute carries `reason = "..."` and `clippy::allow_attributes_without_reason` is enabled workspace-wide.

## Notes
- Production bare `#[allow(...)]` sites (17; three `server/src/mobs.rs` sites fixed in `78aaf23b`, five `core/src/predict/evidence.rs` sites added in `d0e41cac` where `:278` uses a trailing comment rather than `reason = "..."`): `core/src/predict/evidence.rs:278,280,283,285,287`, `server/src/sim.rs#compute_body_light_into` and `#compute_body_light_parts`, `server/src/residency.rs:218`, `core/src/world/perception.rs:108,127,144,374`, `tools/harness/src/scenarios/mod.rs:199,208,216,227,347`.
- Test bare `#[allow(...)]` sites (21), including `#[allow(unsafe_code)]` at `core/src/replica.rs:2937,3360,3717`.
- Overarching review 47, finding 5: test site `server/tests/scenarios/cache.rs:99` (`737632c2`) carries `#[allow(clippy::too_many_lines)]` with a trailing comment rather than `reason = "..."`.
- Overarching review 48, finding 4: production sites `core/src/predict.rs:465` (a trailing comment rather than `reason = "..."`) and `core/src/predict/view.rs:113` (`2b4e6217`).
