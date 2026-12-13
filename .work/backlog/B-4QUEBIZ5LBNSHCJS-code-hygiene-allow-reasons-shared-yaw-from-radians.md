---
created: 2026-12-13
---

# B-4QUEBIZ5LBNSHCJS Code hygiene: allow reasons, shared yaw_from_radians, mechanism literals, and server::desk determinism guard

## Why
Overarching review 45 (finding 13) found four small code-hygiene gaps against `PILLARS.md` and `D-F7KKKDRXO7MCKKZR`: bare `#[allow(...)]` attributes without reasons (`PILLARS.md:125`), three copies of radians-to-`yaw`, unnamed mechanism literals and a missing checkpoint-window `const` assertion, and `server::desk` left outside the Clippy determinism guard.

## Done-when
- `yaw_from_radians` lives beside `heading_radians` in `core/src/movement.rs`, and `server/src/mobs.rs:48–52`, `server/tests/support/world.rs:550–553`, and `server/tests/world.rs:1545–1547` all use it.
- `server/src/mobs.rs:15` (`LAST_SEEN_ARRIVAL_M = 0.25`) is justified as a mechanism limit or moved to `HuntContent`, and unnamed literals `1e-8` and `127` in `steer_towards` (`server/src/mobs.rs:65,67`) become named constants.
- A `const` assertion holds `2 * *CHECKPOINT_SECONDS.end() <= WINDOW.as_secs()` between `server/src/storage/writer.rs:12` and `core/src/content/server.rs:51` (`D-XAZFWHP645BUTII7`).
- `mod desk;` (`server/src/lib.rs:15`) carries `#[deny(clippy::disallowed_methods, clippy::disallowed_types)]` (`D-F7KKKDRXO7MCKKZR`).
- Every bare `#[allow(...)]` attribute carries `reason = "..."` and `clippy::allow_attributes_without_reason` is enabled workspace-wide.

## Notes
- Production bare `#[allow(...)]` sites (15): `server/src/mobs.rs:42,48,190`, `server/src/sim.rs:1425,1454`, `server/src/residency.rs:218`, `core/src/world/perception.rs:108,127,144,374`, `tools/harness/src/scenarios/mod.rs:199,208,216,227,347`.
- Test bare `#[allow(...)]` sites (21), including `#[allow(unsafe_code)]` at `core/src/replica.rs:2937,3360,3717`.
