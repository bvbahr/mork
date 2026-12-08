---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - Every record fix in parts 1 and 2 of the overarching review, and the remaining F19-F22 items, is applied (stale decisions superseded rather than amended where the call changed; read_if lines fixed), or noted in Evidence as left to the owner's sheet or to a branch that already queues it
  - Every backlog drop, merge, narrowing and re-home in part 2 is applied; items with a TODO Why get their why or are dropped
  - 'Refs carry their decisions: part 1''s ref findings applied'
  - dev-proc check is clean
---

# task/records-sweep

## Purpose
Make the records true again: the whole-picture review's F19-F22 list (never done) and the overarching review of 2026-12-08 (review-overarching-2026-12-08.md beside the milestone), parts 1 and 2: record fixes, backlog drops, merges and narrowings, harvest lines that would make wrong records.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-4QZLB73KJAXJTJ6I Backlog review-1's open list and sweep the stale records

### Why
review-1's "backlog now" list (persistence engine, mod asset distribution, localisation keys, audio, death, brightness) was never backlogged and its riff is due for deletion, while D-XKHGXTMKAA3T5NQO refs a file inside it; accepted decisions carry stale claims, seven read_if lines will not fire, and some backlog items contradict the plan. Review F19 to F22 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
Work through the lists in the review: record or drop each, replace stale decisions rather than amend, fix the read_if lines, merge or drop the backlog items.
- D-7RVPLTDD2HBAZ6VM still says UI mods and the base UI are Janet, while D-XWZZ4ZLC54CTEBWR (the UI spike) and the founding decisions chose Luau; supersede D-7RVPLTDD2HBAZ6VM with its sim-surface and no-pushed-code parts and Luau for UI.


## Next
The sweep is done on its branch; the lead merges it, then finalizes this unit.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Supersessions: D-7RVPLTDD2HBAZ6VM by D-KLDRXVXUNT5YLWRL (UI is Luau; sim surfaces JSON/CEL and no pushed code unchanged), D-SBD2YLMUDS6ZXK2L by D-SC4FSQVV67QKFLLA (CI is ci.yml on GitHub, pushed on main and dispatched per branch; steps counted, not builds; the private-content premise kept, open with the owner). Citing records repointed (D-4YGM, D-VJ4A, D-XWZZ). Unit docs: project Scope and shared-world Out say Luau; shared-world's spike/ line says deleted (verified: spike/ gone at cfe6e8a, 7b8d807, d20dc92). Left: moddable's criterion 3 (owner's sheet, old-items).
- Decision fixes (amended, the call unchanged; each checked against the code): D-ZPKO (client logs its GPU, gpu.c#gpu_report; stamp refuses an unknown one), D-25NN (gcc also runs -fanalyzer per lint-c.sh; link check is every build plus CI's windows job; panic=abort and X11 prerequisites done; gnullvm moved to B-7A4RHVOHXHVEHJ5V; refs to the build scripts), D-4SQB (generational handles exist, actors/table.rs), D-NQZO (no client datagrams in protocol.rs: unreliable-input clause cut; late inputs defer to D-WOOM; refs left to slice/content), D-6DMU (a held want pushes back the control stream, stats.rs counts want and move pushbacks apart), D-CBCY (spike numbers qualified per D-MGVB and L-GD2F; single-player is a process; remeshing done by D-F63W; powersave governor from L-B4FD; refs timings.rs, frame.sh), D-ACRG (child process; read_if the save), D-F63W (no free page: the chunk keeps its old mesh, replica.rs:1316), D-D6P6 (edits stored whole), D-XKHG (ref core/src/world/store.rs, not the riff), D-SFT7 (16 cubed per D-BRJG; skylight per D-DN5S), D-JVZK (rob1, not turd1; read_if replicate or save), D-ZS43 and D-RT4G (Radeon numbers from L-GD2F), D-WAIT thread budget to B-PHJHPWMLYATUESYI. Refs that carry the decision: D-6YBF build.rs#judge/#aim, D-RD4M stamp.sh, D-L5Z3 cleared (no doll code yet), D-PGXH, D-276Z, D-BRJG, D-NSOU, D-X64K, D-PSG4, D-WAIT, D-FM5H, D-D6P6, D-ACRG, D-PEN2, D-T5XZ, D-2ALC, D-CBCY, D-SFT7, D-JVZK. read_if (F21): D-WAIT, D-DN5S, D-ACRG, D-ZUBH, D-JVZK, D-CLC2. Refs into core/src/content.rs avoided (slice/content splits it).
- Learning fixes (checked against the code): L-DVZI (gpu.c reports the renderer, the stamp's gpu line shows it), L-NAOH (sokol_impl.c builds sokol_imgui with sokol_app, ui_window.c uses simgui_handle_event: the bullet marked as the spike's EGL path, title follows), L-HIBY (observation kept; prescription now D-NBON's real display, no EGL path per D-CLC2; F20), L-26YT (the measuring mode allocates each piece, arena.rs:3-5), L-7GLU (retitled as host practice learned under Janet; ref to the abandoned flag), L-V7VX (ref server/src/desk.rs).
- Backlog curation (each checked against the code): dropped as done B-AZKR (world_target.c, sized from render_width/height), B-BZRQ (mork_core_look_from), B-O4KT (paged pool, no 64 KiB slots); merged and dropped B-TNUS into B-ZD6E (residency.rs answers no hashes; B-ZD6E's note corrected), B-NM7P into B-YPZK, B-QT3V and B-HFQL's heap budget into B-7YKV, B-V6FX into B-JYU2 (its 'departure from D-AHGQ' was wrong), B-56SO into B-KXSF (retitled); cut B-EOIM's fixtures bullet (B-XYSV), B-QOFK's CI timeouts (B-4HIJ), B-JSYF's suite bullet, B-MNF7's datagram bullet (protocol.rs every_datagram_message_at_its_fullest_fits_a_datagram), B-CIGV's handles bullet (MorkResult StaleHandle exists), B-A4SZ's count clause; narrowed B-AHWO (pin on Windows, with B-62X6), B-NQ3Y (deadline before Hello and Join; patience exists; cap is B-7YKV's), B-Y4FB (env! in tools/assets/tests/pin.rs), B-3VPJ (the crowd's 5.6 ms only; dead B-7527 ref gone); Luau settled in B-PS2B, B-PLGI, B-VCXU (Janet numbers labelled, no target in any record); B-H4A3's terrain figure; B-73CX repointed to D-4YGM; re-homed B-EBJZ (no slice owns replay), B-XEFX (11a landed: due with the next screen), B-GXIF (measure at fit's 14157 chunks); B-Z5FC's dead B-OTZW ref. TODO whys: 36 of the 45 given a why (or merged away); 9 left: B-GE4I, B-H7WQ, B-JL7I (slice/content drops them at finalize), B-JDA7, B-WJXZ (slice/fit's), B-DELP, B-T6EV, B-QDNY (owner's largest-view call), B-POK4 (owner's old-items call). Rejected: merging B-3FGU with B-3NBA (the pump's extra walk is a slot check per kind, small beside composing; cross-referenced instead). Harvest lines: identity's four fixed lines ticked with their identity-followups commits, its suite, launch and test-switch duplicates ticked onto B-RNOI (ci-budget), B-PYQW, B-Z5FC; identity-followups' two fixed lines ticked (40d32ec, 0fbd47c), its forget perf line corrected, its client-test duplicate ticked onto B-J4DB. Code comments citing ids dropped here, for the comment task: client/src/world_target.h (B-AZKR), core/src/session.rs:12 (B-O4KT), server/src/residency.rs:2 (B-TNUS), server/tests/allocation.rs:5 (B-QT3V).
- New backlog items from the overarching review, each checked in the code: B-XZMO (stamp records no CPU governor; B1), B-4AG3 (float_roundtrip absent, 1e-11 tolerance; B2), B-USS3 (MAX_QUADS under the two-block checkerboard; A2), B-CSZP (Session::abandon has no caller; A4), B-GWTH (inbox freed from client.rs end and the API thread; A3), B-FVAL (MorkView.trust not cleared by trust(); B4), B-62M6 (validate vs fault; P2), B-EULU (C lifecycle pairs and stderr prefixes; P4, P5), B-BCBM (N7, N8, window_frames, LEAST_/MIN_, _BYTES, MAX_ACTORS, seat), B-UFHU (N5, N6, after fit), B-FJ3O (content units, after content). P1 (AssetContent) was already B-PNP4, now with a why. Not filed: N1, N2, N3, N4, N9's replica window, N10 and Pins (owner's sheet); P3 falls out of N1; parts 4 B1-B3, B5 and C-G are comment and doc fixes for the comment task; 4 A1, A5, A6 are owner calls (bool-capi, work-on-branches, pre-commit).
- F19: review-1's Lens 3 'backlog now' list checked against the records: persistence and crash safety is D-NBS3, mod asset distribution is PLAN slice 5c, platforms D-ZUBH; recorded the rest as B-F44H (localisation keys), B-W4TQ (death, respawn, bodies), B-5WCZ (server admin and ops), B-YWMV (audio), B-JY4H (brightness and gamma), B-YXNQ (licence deny list). The riff is deleted (D-XKHG already cites no riff path); project STATE's riff line and DESIGN.md's alternatives line say so; DESIGN's pools line now says blocks sized exactly (D-PSG4, D-VJ4A) and its risks keep only prediction scope and snapshot rates. F20 and F21 were done in the decision and learning commits (D-LA45 is already superseded by D-XWZZ). F22: the dead B-H3LI in D-AHGQ's consequences now cites D-F63W and the paged storage (D-ZS43); PLAN's dead B-PLIC, B-H3LI and B-NM7P mentions repointed; B-ROC5 in B-H7WQ and the host path in B-QDNY are left with content and the owner.
- Dead-id scan of .work: the ids left are history (supersedes lists, 'was B-…', PLAN's 'From B-…' origins, review reports) or in content's and the owner's items (B-ROC5 in B-H7WQ, B-YXHS in D-NQZO); PILLARS.md still names D-GB2U, for the comment-and-doc task. dev-proc check: clean apart from slice/avatar's pre-existing Next warning, not this unit's.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 phase execute → finalize
