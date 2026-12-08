---

---

# B-PNP4AKH5PAA6JZVW One type for assets.json, and the release check reads the kinds' models

## Why
Two Rust types read the compiled assets.json (from content/shared/assets.libsonnet): tools/assets' AssetContent and core's AssetsContent. A field added to one is missed by the other, the tool skips core's validate, and PILLARS has types live in one place per language. The same file still carries a models list, ["shambler"], which predates per-kind models (D-X2RP3UPR2HQ62XAI): the kinds draw shambler, bogling and gorehorn (content/packs/mork.body.libsonnet, mork.bestiary.libsonnet), but the release check reads only the stale list, so two models the game loads are never checked against the release manifest (PILLARS: pinned assets), and the stale list also feeds the content's tunable identity.

## Notes
From the handshake slice, widened by the second overarching review of 2026-12-08 (part 1's first code finding, part 3 P12, part 4 A2).
- tools/assets reads AssetsContent (core) instead of its own AssetContent (tools/assets/src/content.rs), and takes the file name from core rather than its own CONTENT constant (tools/assets/src/main.rs).
- models goes from AssetsContent and the content; fetch checks each kind's model (ActorsContent::models, core/src/content/actors.rs) against the manifest, pack included, which the compiler checks today only as a pack name (tools/content/src/lib.rs, validate).
- Taken into slice/avatar task 1, widened: the release check looks up mobs and dolls, and the asset tool places the pinned manifest beside the packs so the core resolves every kind's files from it.
- Its first half is on main (task/doll-load step 1, 0c78bd7): one assets type, models gone, the release check per kind with the core's lookup. The placed manifest and the core resolving from it arrive with task/doll-load's joint merge; drop this item then.
