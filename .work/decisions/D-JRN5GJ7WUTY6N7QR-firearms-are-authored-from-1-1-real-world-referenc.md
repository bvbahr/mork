---
status: accepted
importance: structural
date: 2026-12-25
read_if:
  - you design, model or proportion a firearm or held weapon for mork
  - you shape or rig the player doll's hands or weapon grips
refs:
  - core/src/actors/doll.rs#Doll
---

# D-JRN5GJ7WUTY6N7QR Firearms are authored from 1:1 real-world references, then stylized at 1.0x length beside refined doll hands

## Context
In the look study (D-CY5FH4CY3BX7P2ZV), the initial firearms had weak proportions and were scaled uniformly to 1.15x to read next to the faceted dolls. Building a 1:1 real-world Remington 870 reference (branch study/rem870 at 93376cfd4) confirmed the silhouette, but holding it in the real client showed a visual mismatch between true-scale firearm cross-sections and the dolls' coarse mitt hands. A controlled 2x2 real-client comparison (default vs. refined hand geometry with fitted grip pose, crossed with 1:1 vs. stylized firearm cross-sections at 1.0x length, reviewed read-only by astra) isolated both axes.

## Decision
The owner, 2026-12-25, chose C4 (refined hand treatment combined with stylized firearm proportions at 1.0x length) as the direction for mork's firearms, confirmed the standing retention rule across all models, and narrowed firearm/doll modelling authorship:
- Author each firearm first as a 1:1 real-world dimensional reference, kept in the repository as the datum for silhouette and feature placement. Keep the unstylized 1:1 reference models alongside their stylized revisions for future reference across all models past, present, and future (owner, 2026-12-25).
- Derive the in-game stylized revision from that reference at 1.0x longitudinal length with widened transverse cross-sections and simplified low-poly facet frequency suited to the dolls, rather than uniformly scaling the whole gun up.
- Pair stylized firearms with refined doll hand geometry and fitted weapon grips (distinct index finger held relaxed and clear of trigger blade, guard, and receiver; two-piece articulated thumb on UAL1's `thumb_01`/`thumb_02` bones wrapping cleanly around pistol grips and handguards; grouped remaining fingers; proportioned gloved and bare hands sized ~13% smaller than the initial refined pass while keeping stiff per-bone UAL1 attachment, D-7DNZCEYDB75XLWS6).
- Author firearm and doll geometry/hold modelling exclusively with Claude Opus 5.6 (at xhigh effort), after side-by-side comparison of 1:1 AKM builds favoured Opus's modelling quality (owner, 2026-12-25), keeping independent read-only review with the reviewer role.

## Why
Uniformly scaling a realistic firearm makes long guns look oversized in length while thin barrels and narrow receivers still read as too fine against chunky low-poly figures. Widening only the transverse proportions at true length preserves believable weapon reach and shoulder fit while lowering triangle count and matching the dolls' facet scale. Refining and sizing the hands down by ~13% with relaxed off-trigger finger angles and a two-piece articulated thumb removes mitt obstruction, contorted trigger-finger silhouettes, and stiff single-segment thumb clipping around grips and handguards where close views and over-the-shoulder framing look directly at the weapon. Keeping the 1:1 reference beside the stylized spec prevents proportion drift across weapons and makes future adjustments mechanical rather than ad hoc.

## Consequences
- New firearms follow the two-stage pattern (1:1 reference spec first, then C4 stylized revision), retaining every unstylized 1:1 model alongside its C4 variant: Remington 870 (`study/rem870` @ `93376cfd4`), Colt M16A2 (`study/m16a2-opus` @ `9b3511738`, C4 approved 2026-12-25), Izhmash AKM (`study/akm-opus` @ `bf03bcd23`, Opus 1:1 selected, Stage 2 C4 AKM approved 2026-12-26), and HK MP5A3 (`study/mp5-opus` @ `64c3b214d` 1:1 reference approved 2026-12-26; unified `study/mp5-opus` @ `d64f46922` carrying all four 1:1 + C4 firearms, the two-piece refined thumb pass across all 16 holds, and Stage 2 C4 MP5A3, verified `approve` read-only by `astra` and approved by the owner 2026-12-26; firearm model building paused for now).
- The revised refined hand treatment (with two-piece thumbs) and stylized proportion guide are proven in the look study on Soldier and Farm Hand across Remington 870, M16A2, AKM, and MP5A3, and remain to be verified across the remaining characters and melee holds as each is built.
- Moving-zombie and UAL rig decisions (D-7DNZCEYDB75XLWS6) stay unchanged: finger and two-piece thumb joints (`index_01`/`02`, `middle_01`/`02`, `thumb_01`/`02`) used for posed study grips are subject to the 64-bone budget when the real player rig is converted.
