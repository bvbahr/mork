---

---

# B-GE4IO7DBECSNTNTK Make shared content identified and checked by construction, not by remembering to feed it

## Why
A peer that leaves a shared content file out of the identity joins a server whose content differs without either side saying so, and a cross-file rule that only the compiler checks is skipped by a peer loading a folder the compiler never saw. Both rest today on lists kept by hand: a new PeerShared file compiles without Identified, MorkAnnouncement::of_this_build (core/src/announcement.rs) feeds each content by hand, and tools/content's validate lists every Content type by hand too.

## Notes
- The handshake's Scope trait keeps local files out of the identities. Load every shared file through one function that also feeds the identities, and move pack names out of the structural identity once pack contents are hashed.
- Widened by the second overarching review of 2026-12-08 (part 3, P11): core owns one "load and check a whole folder" function that tools/content calls and each peer calls for the parts it reads. The cross-file rule that a kind's model pack is among the assets' packs lives only in tools/content/src/lib.rs (validate); it moves there. the_base_set_is_valid and every_base_habitus_fits_the_chunks_held_around_an_actor (core/src/content/mod.rs) repeat a subset of what content.sh enforces on every set and go with it.
- Owner, overarching-2 sheet (content-block = remainder-5c): this is the second half of the content block's remainder, with B-H7WQF7SAJOMQ55JR, both in slice 5c (shared-world PLAN.md). Slice 5b closed without it. The asset packs' sorted set (D-KXNRJ3JUHPPXMNEZ, asset-pack-list = sorted-5c) and hashing the packs' contents (core/src/content/assets.rs, AssetsContent's feed_structural) land with it.
- Overarching review 4 (H2): doll coverage is checked at three stages with three subsets: tools/content runs validate_against_actors only, tools/assets runs Manifest::kinds without dolls.json, and only Manifest::kind_files (client load) checks that a doll has a dolls.json entry and a mob none; RoleMap::validate runs three times. The fetch resolves through Manifest::kind_files, so doll coverage fails where model names do; validate runs once, at parse. The claim above that the model-pack rule lives only in tools/content/src/lib.rs is stale: Manifest::resolve (core/src/actors/manifest.rs) checks it too, with a different message.
