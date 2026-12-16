---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Two clients and one server on a LAN share a generated cubic-chunk world, streamed as seed plus edits with hash checks
  - Players break and place blocks with predicted actions that the server acknowledges or denies, and every client sees the result
  - Own movement and block actions are predicted against voxel collision, and feel is measured under 100 ms latency with 2 % loss
  - The server announces its build id, worldgen version, protocol digest and content identity; a join with protocol or worldgen skew is declined with a message, differing content is fetched into the client's cache and verified before play, and a client missing an installed asset pack is declined
  - The zombie is posed by the composer in the core, held to conformance fixtures generated from skelly-assets' JavaScript
  - One zombie perceives players (light-aware) and chases them, simulated by the server
  - Night is pitch black where neither sky light nor a light source reaches, dimly moonlit wherever any sky light reaches, and moonlit blue under open sky; the spawn kit's glowstick comes from content
  - The server world saves and restores with identity checks (save-format version, worldgen version, content identity), and a save whose identities mismatch is refused with a message saying why
  - A character persists across a reconnect, keyed by the player's key (a client keypair)
  - Gameplay is proven by headless scenario tests against the server, and a frame budget is measured on the reference machine
  - Every value the milestone uses (block palette, spawn kit, glowstick, the zombie's kind and perception) comes from content compiled through the declarative pipeline, and a new block or light item needs no code change
---

# milestone/shared-world

## Purpose
First playable: prove server authority, streaming, persistence and the content pipeline with two players before any depth system.

## Scope
In:
- The real repo: the core, server and client that the game grows from, with the tasks, checks and CI every later milestone relies on.
- Everything the criteria name, at the thinnest depth that proves it: one block palette, one zombie, a glowstick and a flashlight, two players.
- The game's performance budgets on the reference machine, set early so every slice measures against them.

Out:
- Depth systems: scavenging, crafting, bodies, inventory beyond the spawn kit (survival-loop).
- Crowds, activity tiers, widened prediction, bandwidth budgets per entity (horde).
- Third-party packs and mod stacks (moddable); the handshake here carries the base game's packs only.
- The in-game UI beyond what play needs; the Luau UI host grows where a slice needs a screen.

The slices and their order are in PLAN.md.

## Context & constraints
- CI requires both the Windows cross-build and `windows-run`. Neither proves Windows world rendering (B-QIIXAJKYZDVFKWZY).
- The founding spikes settled the stack, chunk size, light, actor posing and the UI approach; their code is deleted (D-D2ZAXHAV2YK3ZHCX); git keeps it.
- The reference machine (D-RU5OXNOXJ2EKDEIZ), named in AGENTS.md's Drive; agents measure there without the owner.
- The test suite stays within 151 s on the measuring host (D-4DCUEZRCVRYPM5K4); headless scenario tests against the server grow with every slice, rather than arriving at the end.
- Every slice accounts for its performance (D-N7G7P7MV55V2NHX2) against the budgets once they exist.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- Night (U-UPRHFJO5K7EPJW3G) delivered server-clock day and night, a content kit with wieldable glowstick and shadow-casting flashlight, and GPU never-darker checks (82180da1, beam CI 49022812562). The tracer reached play at 6737cff7; beam timings cover dusk, not a separate night frame run.
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Owner's LAN demo, rob1 server at 9253ffd on 0.0.0.0:7777, about 40 min, stopped 2026-12-07 (log: scratchpad demo/server.log): 71677 ticks, 0 missed; tick busy p99 147 us, max 8.2 ms; tick lateness p99 3.1 ms, max 51 ms (powersave, host shared with builds); 5 sessions, 4 clean, 1 replaced, 0 lost; inputs late 395, refused 0; want pushbacks 891; 28329 chunks served, 0 answers dropped; 2 builds applied, none denied; peak send 153 kbit/s.
- Review 29 (review-overarching-2026-12-10g.md): 0 Must, 7 Should, 5 Nit; fixes merged 1e68ddb6, CI 48529331584 green (76 of 105 s): doll parts and motions refused when listed twice, D-SW75/D-K5AJ in line with MORK_HARNESS, the cargo path tested again, the machine names and night DESIGN's dead refs gone; leftovers in B-HNIR3OZ6MEFIRBP4.
- Review 30's fixes (fix/review-30) merged 6e748dfc, CI 48546370913 green (77 of 105 s): night DESIGN matches the shipped C API and marks the unknown-kind change; the figure-light test can fail (checked by breaking it); a slot publishes the colour its job asked for, with a test failing on the old code; D-KMHX retitled; measure-test's stray-target check can fail.
- Review 31's fixes merged at 2cf529c9 (fix/review-31): all ten findings fixed or filed (B-63OB62Q6TRLYZ7JJ, B-DFD5E7ISSGPXTMQH); finding 1's acceptability is the owner's on drive-calls/2026-12-10-review-31.
- Criterion 8 (save and restore), slice persist (U-HKUYPFM3MGI22KKB) delivered and closed: all five tasks merged (last at 967237a8, branch CI green, Windows included). Beyond the tracer: the fault matrix of saves, restarts and the writer; one retry then an unsuccessful exit; play counted once across cuts and rate changes; a fingerprint index and the offline `mork-server characters list|remove` for a full kept table; allocation-free capture and publication. The reference-machine world run passed every standing budget with a fully dirty 1024-chunk cut (capture 2.3 ms, writer 26.6 ms, 8.4 MB, the next tick at most 0.3 ms late). Twelve decisions (the save's shape: D-AFK5LZ6EBNA5JZ4Z) and three learnings; capture's own budget left as B-GAMC3HZX6UNU4SJZ; tracer lessons in tracer-persist.md.
- Criterion 3: predict-walk tracer (task 1, 94509a84) and hardening (task 2, d0e41cac: 8-manoeuvre cross-host step pin, stream-loss/edit/flight peer scenarios, `Sim::place`, distance-histogram evidence, settled on `rtt-100` after dropping `each-way-100`) merged; task 3's measurement (869b72c0: `scenario-world`, the acceptance route `world::predicted_walk::route` on clean and `rtt-100`, and the drawn `frame-walk`, measured on the reference machine at 198071b0) merged within every standing budget; the owner judged the walk good overall, the step ease excepted, which step-ease-snap fixed and the owner judged smooth (sheet 2026-12-15-owner-gates: predict-walk-feel = change, step-ease-feel = smooth), and the slice closed. Block actions predicted: slice predict-build, closed 2026-12-14.
- Task server-full-early (U-I2Y6U3AHJQVX7ZWD) delivered: a full server declines a stranger at its hello, so it is announced nothing and fetches no content, while a dead link's takeover and a rejoin after an orderly leave still go through (merge e800a32a, CI 49646460239 green; D-QOXN5NQH26F6AGBU). What still holds the milestone: slice zombie's criterion 3, the owner's night verdict of the hunt in play.
- Criterion 6 (one zombie perceives players, light-aware, and chases them, simulated by the server): slice zombie (U-45X757YODQ7ARBVM) delivered and closed. Perception is a core function over the client's own light code; the night phases of `server/tests/night.rs` judge a lit player seen and chased and a dark one not on the server's own verdicts; the zombie's kind, sight, hunt and wander come from content (`mork.bestiary:zombie_1`) and it is posed by the composer as any remote actor; the measured `scenario-world` run held every budget (hunt CPU p99 375 µs, 20261214T001446Z). The owner played the night fixture and judged the hunt good (drive-calls/2026-12-15-night-play, 2026-12-15).
- Verified at finalize, criterion by criterion, against the closed units: 1 world (scripted clients agree on every chunk hash after edits, under loss) and dig (the owner played two clients over the LAN), with the owner's 40-minute LAN demo above; 2 predict-build (acknowledge, deny and roll back; two builders under `rtt-100` stay in sync); 3 predict-walk (`rtt-100` is 50 ms and 2 % loss at each end) and predict-build, both judged by the owner in play; 4 handshake (5a), cache (5c) and server-full-early, criterion 4 restated to what 5c built (2026-12-14); 5 composer (slice 3), held to skelly-assets' fixtures in CI; 6 zombie; 7 night; 8 persist; 9 identity (11a); 10 the scenario suite grew with every slice, and frame budgets are measured on the reference machine (avatar's eight animated players, predict-walk's `frame-walk`); 11 content (5b), the glowstick from night and the zombie's values from zombie.
- Not run as slices, on the owner's word (2026-12-16, sheet drive-calls/2026-12-15-horde-and-backlog, sw-unrun-slices = close-defer): PLAN's slice 13 playable (a two-player session with the reference machine as one client, the scenario suite reviewed against every criterion) is waived, two-player play going to horde's horde-night slice; largest-view stays in the backlog (B-QQYOWTSUQFIPT4P3). Neither is a criterion; what the criteria ask of them is met by the units above.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 owner (BR) ruled on review-1 finding 7: own-movement and block prediction and the content handshake move into shared-world; horde keeps only widening prediction; moddable keeps third-party packs
- 2026-12-04 purpose review of the slice plan applied: walking skeleton by slice 6 (server-simulated walk and dig, prediction after), the worker spike first, world split from rendering, terrain-fits-rob1 its own slice, composer its own slice, test instruments in foundation, version skew in the handshake, values from content as a criterion, walkability left to horde, single-player and weather out
- 2026-12-04 phase initialize → execute
- 2026-12-04 whole-picture review (Fable) kept at review-whole-picture.md; owner calls on /opt/coding/share/mork/drive-calls/2026-12-04-whole-picture.ask.json; findings backlogged
- 2026-12-04 owner (terrain-split sheet): 6a split as planned; block light in content now, keyed by today's names; the full 128 m view and coarse far terrain are slice 7's; the flashlight is slice 10's; the 48 m vertical view reaches each way (the server's 33x33x13 sizing stands); terrain ships at 6 chunks until slice 7
- 2026-12-08 slice/identity U-MMOSMXR34JPKLIJE delivered and closed (slice 11a); its follow-ups U-FPWSKKQDE6TOIL5N closed
- 2026-12-08 slice/content (U-XYQ6EMFPBXXITYE5) closed: content compiled from Jsonnet sets, blocks and actor kinds keyed and numbered by sorted name, each kind with its habitus and model, overlays for test content and variants; the content block, identity by construction and pack-content hashing stay open (B-H7WQF7SAJOMQ55JR, B-GE4IO7DBECSNTNTK, 5c)
- 2026-12-08 closings not logged when they happened (records sweep 2): slice/dig, slice/fit, task/datagram-ceiling and task/ci-budget delivered and closed; task/suite-stamp merged (69ca542) and held for a judged rob1 run
- 2026-12-08 task/records-sweep-2 (U-CZSD6XY7GHXWME3C) delivered and closed: review 2's record fixes on main, its code findings backlogged, review-doc-fixes' checklist written; its calls wait on the owner's sheet
- 2026-12-08 task/naming-calls (U-VRQ5WAI6APVLYGPS) merged (3242ec0): the owner's naming calls but the look, which it holds for the owner; recorded as D-WBK5FRXWG7ZVCJJW (logged at overarching review 3)
- 2026-12-08 task/review-doc-fixes (U-EJTS56EC6TTFGFPC) delivered and closed (merged 8325d09, closed 91112ee): both reviews' doc and comment findings (logged at overarching review 3)
- 2026-12-08 task/ci-timeouts (U-SQTEFPO3YDSDECMC) delivered and closed (merged 39c7445, closed 4aaed36): CI job timeouts from measured cold and warm runs, the fixtures cache keyed exactly (logged at overarching review 3)
- 2026-12-08 owner's naming calls of the overarching-2 and -3 sheets recorded in D-WBK5FRXWG7ZVCJJW (base, qualified packs, the sim's reach, the pump's checks, view distance kept); criterion 9 and D-PGXHPDFUMPM7NPDX say the player's key; the records' interest volume follows the called words and B-J2UKKBPN2QHK5ZDR is dropped
- 2026-12-08 owner's overarching-2 calls content-block, asset-pack-list and plan-avatar: slice 5c takes the content block's remainder (B-H7WQF7SAJOMQ55JR), identity by construction (B-GE4IO7DBECSNTNTK) and the asset packs as a sorted set (D-KXNRJ3JUHPPXMNEZ); PLAN.md gains slice avatar and, after it, largest-view (B-QQYOWTSUQFIPT4P3)
- 2026-12-08 avatar motion-input increment integrated; third-merge overarching inline review in review-overarching-2026-12-08d.md. Avatar added to this milestone's plan; locomotion remains open.
- 2026-12-08 overarching review 4 at 5bafd87: the avatar slice appears once in PLAN.md (Wave D); the avatar, doll-mesh and locomotion docs brought up to main; findings in review-overarching-2026-12-08e.md
- 2026-12-09 owner (tandem sheet, 2026-12-09): frontier order night, zombie, persist, predict-walk, predict-build, playable; each a tracer first, slice criteria unchanged; the glowstick does not wait for 5c
- 2026-12-10 task/spawn-standing (U-Z3VAZUHHATLVFN25) merged at 743e76eb (CI 48506088381): a player spawns standing on its seat's column, with headroom; held for the owner's calls spawn-no-wait, spawn-highest and pillar-fallback on drive-calls/2026-12-10-spawn-fetch (logged at overarching review 28)
- 2026-12-10 slice/cache closed (4bca0f44): D-FTP7PMJWZJPWGMXM, D-J6WNW7CWF5FMQ7CZ; six decisions amended
- 2026-12-11 slice/perf-hud delivered and closed: the in-game figures from the suite's instruments, a play profile the harness reads, the owner's four levels (D-IQJ6MADYRW2U22CP)
- 2026-12-13 direction review after predict-walk task 1: keep tasks 2-3 (task 2 crosses peers first; task 3 measures both presets); predict-build design opened in parallel (U-MTZREF7D7WPMUOWO); zombie tasks 2-4 proceed while only the play verdict waits; tracer note tracer-predict-walk.md
- 2026-12-14 owner's review-45 call criterion-4 (match-5c): criterion 4 restated to what slice 5c built and D-J6WNW7CWF5FMQ7CZ accepted
- 2026-12-14 hunt-split-frame (U-AQ4Q2Q27UJXPQC47) merged as eb735bfe and closed: told_actors returns the last complete actors frame
- 2026-12-14 Review 55 (69e2a060..a45f0812, review-overarching-2026-12-14j.md): 0 Must, 2 Should, 1 Nit; seven decisions raised to structural; finding 1 and nit 3 to B-VR2RH7FYQZKDBDNW; finding 2's records fixed by the lead (CI ids on the project log, S4/S5 evidence and close commits in harness-process, B-T3TEPUFKCBJGZE7B closed as met, devtools-keys and B-C2IJOED4D23UBM3S repointed)
- 2026-12-14 predict-build (U-MTZREF7D7WPMUOWO) closed: predicted breaks and places drawn at once, judged by the server's own judge; at rtt-100 over the settled window 1 of 49 unjudged, 0 rollbacks; owner judged the feel good
- 2026-12-15 step-ease-snap (U-FFTD6EN67TEWHE7C) closed: the eye rises up a walked step without dropping back (20283ba8), judged smooth by the owner; L-GRIFJAOWNJNE4WLL
- 2026-12-15 predict-walk (U-Z6CGNDOIBQFD2UYB) closed: own walking predicted against voxel collision and reconciled to the server, within every standing budget; the owner's feel holds: good overall, the step ease fixed by step-ease-snap (sheet 2026-12-15-owner-gates); D-HAFDQYA55JPRKLSW, D-NTKW5HHXYHUXCDWG, D-3DHMLFXBHQKGS7FD and eight learnings
- 2026-12-15 avatar (U-LZQRHTQUBT7L3MAF) closed: players drawn as skelly's doll, animated from the server's movement and builds, the full own body in first person, eight players within budget; the owner judged the feel good (sheet 2026-12-15-owner-gates)
- 2026-12-15 server-full-early (U-I2Y6U3AHJQVX7ZWD) closed: a full server declines a stranger at its hello (e800a32a, CI 49646460239); D-QOXN5NQH26F6AGBU supersedes D-YQ7DUUPOZY6J7B5R; the milestone waits on slice zombie's night verdict
- 2026-12-16 zombie (U-45X757YODQ7ARBVM) closed: one zombie hunts by sight and light, chases, wanders and climbs, simulated by the server from content; the owner judged the night hunt good; seventeen decisions (D-CK4TW5OW3IWJX3LO and on), D-4CXQJOFPTWSCCYRH widened to every actor, the desk's stress shapes folded into D-6SOY4R5SXJMLFWWL, B-P4QVZO3FSG7XQSKZ and B-YHDP2UFC2B7ZGML2 for survival-loop
- 2026-12-16 phase execute → finalize
- 2026-12-16 every criterion verified against the closed units (Evidence); no harvest left; no retrospective
