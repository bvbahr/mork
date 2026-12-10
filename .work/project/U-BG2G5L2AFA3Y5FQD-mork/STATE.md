---
phase: execute
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Two or more players share one persistent, procedurally generated, editable voxel world served by an authoritative server, with the deadvox survival loop, playable smoothly on the reference machine (D-I3IQ65MTM54VNXKW)
  - Content and mods load through the declarative pipeline; a new content entry that uses an existing mechanism needs no code change
---

# project/mork

## Purpose
Build the native, server/client successor to skelly's deadvox: a multiplayer voxel zombie-survival game, built properly from the start and taking only skelly's good parts. mork is the engine and platform it runs on, made so a second, different game can run on it too (D-3POLEMZNRYHNLS6C).

## Scope
In:
- An authoritative Rust server; a C + sokol client; a Rust shared core linked into both (via cbindgen for the client). Both run on Linux and Windows.
- A procedurally generated cubic-chunk voxel world with persistent edits, streamed to clients.
- The deadvox survival loop, ported as design and content rather than code: scavenging, bodies, crafting, zombies, darkness.
- A declarative, pure content and mod pipeline (Jsonnet + CEL); Luau for UI, the base game's and player-installed mods' (D-KLDRXVXUNT5YLWRL).
- Graphics and audio consumed from [skelly-assets](https://github.com/roobie/skelly-assets) through a pinned, verified release.

Out:
- Porting skelly's TypeScript, its browser plumbing, or its lockstep plan.
- A general-purpose engine or editor.
- Time compression and pausing.
- Hosting or matchmaking services, until a milestone asks for them.

Milestone order: founding-spikes → shared-world → horde → survival-loop → moddable. The content pipeline
starts in shared-world, because the first slice already loads content; moddable adds mod stacks on top.

## Context & constraints
- [Skelly](https://github.com/roobie/skelly) is the reference, not the source. Its pillars (content holds values and code holds mechanisms, typed moddability, zero drift, static analysis) carry over in spirit.
- Sibling prototypes that also consume skelly-assets inform the stack: td1 (Zig + sokol), arpg2 (Nim + raylib), ahg3 (sim behind a session with snapshots), rog1 (pinned assets, determinism enforcement).
- The founding riff material (survey reports, synthesis, protocol write-up, answered question sheets) was deleted by task/records-sweep on 2026-12-08, its unrecorded review-1 items backlogged; git keeps it.
- Reference machine: named in AGENTS.md's Drive, a laptop of the owner's that agents measure on without the owner (D-I3IQ65MTM54VNXKW). Hundreds of actors must be smooth on it. turd1, the owner's Iris Xe laptop, is a second data point.
- The owner owns all code and assets, so the licence can change later. Commercial use is possible.
- Build output and caches go under `MORK_BUILD`, which each host sets in its own config; no repo file names a host path.
- Process: dev-proc for work; dert for reviews and owner questions.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
- [x] process: the founding riff lived in dert shelf files before the repo existed. Owner ruled: relevant shelf material moves into the owning unit's folder in .work, so git tracks it, and is deleted once its spikes or questions settle

## Log
- 2026-12-04 initialized from the founding riff (stack, determinism, time, mods, protocol, memory, lighting, darkness rulings)
- 2026-12-04 phase initialize → execute
- 2026-12-04 review-1's rulings applied: save identity, player identity, same rules for all actors, split seed, time tied to a running server, actors/navigation/breakability split, Janet base UI, Linux and Windows targets, and the spike-plan changes
- 2026-12-04 drive: shared-world to execute; started worker-spike (U-WZLO6NSKSHEVLPR5) and foundation (U-WBPZQCAOQX7LXJMB); budgets (U-ZJ4Z3HG763L7NYRC) gated on the owner's frame rate and resolution
- 2026-12-04 drive: owner set 60 fps at a 720p world render; budgets drafted as D-CBCY4M2MH23FPM7A, awaiting the owner's acceptance
- 2026-12-04 drive: budgets accepted by the owner (D-CBCY4M2MH23FPM7A); task closed
- 2026-12-04 drive: worker spike merged and closed (D-AHGQ7ATNXARUGNTS)
- 2026-12-04 drive: foundation fixed and pushed as slice/foundation; gated on the owner (no CI runner on Gitea, PILLARS.md, shutdown wait)
- 2026-12-04 drive: foundation (U-WBPZQCAOQX7LXJMB) merged and closed; started world (U-XC5MJV4UHPCJPIYD) and deploy-rob1 (U-UWXOCE2NIZRQNM4X); luau-probe awaits the owner's UI language sheet
- 2026-12-04 drive: CI moves to GitHub (owner); its first run failed (gcc 13 lacks -std=c23, empty cargo cache path); a coder is fixing it
- 2026-12-04 drive: closed bench-stamp; CI green on GitHub
- 2026-12-04 drive: closed block-lifecycle (D-VJ4AJBXXRDPTBKNA) and the world slice
- 2026-12-04 drive: closed server-sim-decision (D-NQZOY45L24TQMRQ7); world server rework is B-MUUEVTDCI6YLCOR6
- 2026-12-04 drive: closed luau-probe on the owner's call (D-XWZZ4ZLC54CTEBWR)
- 2026-12-04 drive: merged and closed instruments; every budget measured on rob1, first frame over on the GPU wake
- 2026-12-04 drive: merged and closed slice 5a handshake (U-ZRGUEZO4N3XSB6MC); composer merging main on top
- 2026-12-04 drive: merged and closed slice 3 composer (U-BTZV4HHGPC3DGUPC); started slice reshape (U-QC2VFX4APAOJK6SL)
- 2026-12-04 drive: merged and closed slice reshape (U-QC2VFX4APAOJK6SL); 6a split, terrain-draw running
- 2026-12-04 drive: merged and closed slice terrain (U-HWPHXRB3UE2XVDIJ) at a 6-chunk view; walk fixing review findings
- 2026-12-04 drive: merged and closed ui-host (Luau base UI, 184 us p99 screen up on rob1); walk fixes in, re-review after it merges main
- 2026-12-05 drive: merged and closed walk (deterministic loads, 0.43 ms p99 for 8 walkers on rob1); sky in flight; owner asked the drive to stop once in-flight work settles
- 2026-12-05 drive: merged and closed sky (column heights authority, desk cap 24); drive stopped at the owner's request, nothing in flight
- 2026-12-05 drive: resumed on the owner's word, inline in a worktree without subagents; started slice 6a2 interest (U-O65GKOOCQOGDHQAD)
- 2026-12-05 drive: merged and closed interest (the view follows the camera; tables in the session block; pump 0.96 ms p99 on rob1 for the shipped view walked at 16 m/s), worked inline at the owner's request
- 2026-12-07 drive: started slice 6c dig and the design of slice 5b content
- 2026-12-07 drive: content design reported; slice 5b held on the owner's calls (2026-12-07-content sheet); started slice 7 fit
- 2026-12-07 drive: owner answered the content sheet; four decisions recorded, slice 5b content to execute, waiting for a slot after dig
- 2026-12-07 drive: stopped for a harness restart at the owner's word; dig reviewed with fixes pending, fit part-way, content ready to start after dig; each unit's Next says where it stands
- 2026-12-07 drive: resumed after the restart; owner chose line of sight and adjacency for builds (D-6YBFH3WEBI7SLHEA); dig fixes and fit restarted in their worktrees
- 2026-12-07 drive: parallel raised to 3 by the owner; started slice 11a identity (U-MMOSMXR34JPKLIJE)
- 2026-12-07 2026-12-07 drive: dig (083385a) and identity (780be59) merged after reviews; fit, task/input-stream and content are unmerged branches with their state in each unit's Next; sheets open: 2026-12-07-identity, 2026-12-07-content-names; paused by the owner (no new tasks). rob1 is on the performance governor (the owner switched it about 16:10 with ~/cpu-governor on rob1; it returns to powersave on reboot); a performance frame run of main at 8fd9312 is at /opt/coding/share/mork/governor/ (frame CPU p50 0.56 ms against about 1.47 on powersave in a different run type); the matching powersave run of main is owed. Stale branches worktree-agent-* can be deleted. Host parallelism is in CLAUDE.local.md.
- 2026-12-07 2026-12-07: origin now pushes to two URLs, the LAN Gitea and the public GitHub repo that runs Actions. On this host the GitHub push needs the token mise provides: push with 'mise x -- git push' (a plain git push updates Gitea and fails on GitHub). The last Actions run before today (2026-12-05) failed; today's run on 379792b is the first since.
- 2026-12-07 drive: 2026-12-07 pause lifted, parallel 2; workers on task/input-stream (dig) and slice/fit; identity and content calls rebuilt on a dert sheet
- 2026-12-07 drive: merged task/input-stream (72421a5) after a Fable review; started task/green-ci
- 2026-12-07 drive: fit ready at ec843fd (both open items within budget on powersave); Fable review running, shots and answers_per_tick on the owner's sheet
- 2026-12-07 drive: closed slice/dig (owner played two clients over the LAN); fit's sheet answered (far terrain good, 512); green-ci reviewed, fixes queued at the parallel limit
- 2026-12-07 drive: parallel raised to 3 by the owner; green-ci's review fixes started
- 2026-12-07 drive: owner: the default C client stays lean on sokol; richer clients come later on the C API (D-3HPAQES75JLJC2T7)
- 2026-12-07 drive: merged task/green-ci (e5508b8); identity follow-ups done, in review; sheet /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/identity-forget/identity-forget.ask.json for the forget flow, suite budget and terrain frame bound
- 2026-12-07 drive: main green at e5508b8; started slice/content (merge main, then the owner's calls)
- 2026-12-07 drive: fit's fixes green at 72892aa, in a Fable re-check; green-ci's trim (owner's calls) started
- 2026-12-07 drive: owner: fit merges with its pump spike backlogged; the avatar is the skelly player doll (D-L5Z3CAXLHO5IQNRE, B-WLWEKLYAZ3VRUC53)
- 2026-12-07 drive: queued slice/avatar (U-LZQRHTQUBT7L3MAF) for the next free slot (owner: full body in first person)
- 2026-12-07 drive: green-ci's trim over budget on a slow runner (window smoke 31 s), re-dispatched; fit's re-check fixes started
- 2026-12-07 drive: identity follow-ups green at 9b6b361, in a Fable re-check; avatar design pass started
- 2026-12-08 drive: merged green-ci's trim (a965b2b) and closed green-ci; overarching review due once fit merges
- 2026-12-08 drive: avatar design in; owner's calls on the avatar sheet
- 2026-12-08 drive: merged identity follow-ups (3181748); criterion 2's on-screen reason under way
- 2026-12-08 drive: avatar's task 0 (datagram ceiling) started; identity's on-screen startup failure in a Fable check
- 2026-12-08 drive: input-stream tidy started (B-RX4RYV6EPQ253CC6)
- 2026-12-08 drive: startup-failure screen checked (merge as is, should-fixes queued); owner sheet for exit status, startup wording and the CI budget
- 2026-12-08 drive: merged identity follow-ups' startup-screen fixes (c94010a); the task awaits the owner's two calls. Merges since the review was due: input-stream, green-ci, green-ci trim, identity follow-ups x2: the overarching review starts now at c94010a
- 2026-12-08 drive: owner's sheet answered: startup exit nonzero and wording in content (identity follow-ups), CI budgets the test steps (task/ci-budget U-KLL4WWZD4SKJZBJX from B-RNOIDG55YKMDHTQQ); downlink budget asked back (its measured basis)
- 2026-12-08 drive: overarching review at 513e90f (four Fable reviewers): report beside shared-world (review-overarching-2026-12-08.md); records swept by task/records-sweep (U-TNZXZTMI4X6LY3PT, from B-4QZLB); comment and doc fixes to follow once fit and content merge; owner sheet drive-calls/2026-12-08-overarching.ask.json. drive: merge 0 of 3 since the review at 513e90f; then merged task/datagram-ceiling (2fc2d07): merge 1 of 3 since the review at 513e90f
- 2026-12-08 drive: main red after the ceiling merge on one inputs scenario (a session ended lost); task/inputs-scenario-lost started. CI budget split green (88 of 105 s), in review.
- 2026-12-08 drive: merged task/records-sweep (9a4a48b; records only) and closed it; review-doc-fixes (U-EJTS56EC6TTFGFPC) queued for after fit and content
- 2026-12-08 drive: owner answered the overarching sheet: naming calls into task/naming-calls (U-VRQ5WAI6APVLYGPS, after fit and content); AGENTS.md follows the branch ruling; D-WAIT's tripwire restated; moddable's criterion says Luau; largest view merged into B-QQYOWTSUQFIPT4P3; server actor handle B-DB445PHF25GQVI2G; content stays private: B-6K6I priority 1 (the repo is public and tracks content/); free-fly kept as an admin tool; sheet applied
- 2026-12-08 drive: merged task/ci-budget (21f9b1b): CI holds the undrawn steps to 105 s, rob1 judges the whole suite at 120 s (D-4DCUEZRCVRYPM5K4 supersedes D-LLHSP6UXEYNJMLBR); merge 2 of 3 since the review at 513e90f
- 2026-12-08 drive: merged task/inputs-scenario-lost (e1252fc; a race in the test, not the ceiling) and closed it and task/datagram-ceiling; merge 3 of 3 since the review at 513e90f: the next overarching review is due, run once fit and content are on main (imminent; the same rule as last time). Owner: a rob1 suite run counts only exclusive, other load <= 7 %, governor known (D-4DCUEZRCVRYPM5K4); task/suite-stamp (U-2RO7LTGYAKJ2YYUK, from B-XZMO) started
- 2026-12-08 drive: merged task/identity-followups (ac4a77b; MORK_API_VERSION 13); the fourth merge since the review at 513e90f, the overarching review is due once fit and content land
- 2026-12-08 drive: merged task/input-stream-tidy with slice/fit (210b31e); both in finalize; content next
- 2026-12-08 drive: merged slice/content (cf945b0) and closed it; fit, identity and content are all on main; task/naming-calls under way; the overarching review is due
- 2026-12-08 drive: overarching review 2 at 50f3a70 (review-overarching-2026-12-08b.md, four Fable reviewers); owner sheet drive-calls/2026-12-08-overarching-2.ask.json; record fixes in task/records-sweep-2 (U-CZSD6XY7GHXWME3C); the merge count restarts: 0 of 3 since the review at 50f3a70
- 2026-12-08 drive: merges since 513e90f: datagram-ceiling 1, ci-budget 2, inputs-scenario-lost 3, then identity-followups, input-stream-tidy with fit, suite-stamp, content; review 2 at 50f3a70
- 2026-12-08 drive: merged task/naming-calls (3242ec0; all calls but the look, held for the owner's sheet); merge 1 of 3 since the review at 50f3a70; records follow the new words (in progress); task/review-doc-fixes started
- 2026-12-08 drive: merged task/review-doc-fixes (8325d09) and closed it; merge 2 of 3 since the review at 50f3a70
- 2026-12-08 drive: merged task/ci-timeouts (39c7445) and closed it; merge 3 of 3 since the review at 50f3a70: overarching review 3 due
- 2026-12-08 drive: overarching review 3 at 55ec36f (review-overarching-2026-12-08c.md beside shared-world); the count restarts: 0 of 3 since the review at 55ec36f; its rob1 run void (outside load 15), re-run waits for a quiet host
- 2026-12-08 drive: merged task/doll-load's step 1 (B-PNP4's first half); merge 1 of 3 since the review at 55ec36f
- 2026-12-08 drive: merged task/doll-load + task/doll-mesh (baf49ad): the player is drawn as skelly's doll; both held for the owner (doll-clips; box height, quiet-rob1); merge 2 of 3 since the review at 55ec36f
- 2026-12-08 drive: avatar-targeted pass applies box/interim/measurement answers; releases doll-mesh for low-load measurement; starts isolated locomotion work and doll-clips debt investigation. Merge count unchanged: 2 of 3 since review at 55ec36f.
- 2026-12-08 drive: both Opus launches hit the weekly quota before work and were stopped (e0da063c, f97e0765); isolated branches and briefs retained for resume. Continuing doll-mesh measurement only; no substitute designer/coder model assumed.
- 2026-12-08 drive: doll-mesh crowd measurement completed on rob1 after refreshing stale unpacked assets; stress baseline recorded, cold first frame 5.162 s remains above budget and attached to B-PYQWHCN7EXOY4HQR. No code merged; Opus availability blocks the delegated implementation/design work.
- 2026-12-08 drive inline: avatar resumed in mork2; investigated clip-map debt and asked for explicit typed-content approval and standing-doll evidence judgement on the new shelf. Locomotion proceeds inline on the source-independent input path; no delegated sessions.
- 2026-12-08 drive inline: avatar motion input implemented and tested on task/avatar-motion-inline, not merged while full locomotion remains unfinished and clip-source approval pending. Main records the review sheet and doll-mesh visual gate. Merge count unchanged: 2 of 3 since 55ec36f; next integration requires overarching inline review.
- 2026-12-08 drive inline: fixed the overbroad stopping rule first; resume independent replica/table testing on task/avatar-motion-inline rather than wait for clip-source approval. Review sheet amended from sol-6 findings without selecting an owner option.
- 2026-12-08 drive inline: applied avatar-inline answers; typed content approved, closer doll evidence actionable. Narrow D-BRIC and Local/shared identity boundary recorded. Independent locomotion validation proceeds, then source implementation and closer shot.
- 2026-12-08 drive: merge 3 of 3 since the review at 55ec36f — avatar motion input and persistent replica tests. CI 48122632829 passed; overarching inline review and direct doc fixes accompany this integration. Counter resets at this commit; typed doll content and closer evidence are actionable next.
- 2026-12-08 drive: merge 1 of 3 since the review at eed9da3 — typed doll clip content, CI 48126996103 green. GitHub Actions is the validator; no more routine on-host validation. Continue loader harvest and closer standing evidence.
- 2026-12-08 drive inline: doll-load finalized after GH CI and harvest. Continue doll-mesh closer evidence and locomotion; no whole-slice owner hold. Merge counter remains 1 of 3 since eed9da3.
- 2026-12-08 drive: merge 2 of 3 since the review at eed9da3 — reproducible close doll shots, GH CI 48130432720 green, new owner sheet delivered. Localhost SSH blocked deploy capture; same binaries captured visual evidence directly on rob1 under lock, no budget judgement. Continue independent locomotion.
- 2026-12-08 drive inline: doll-mesh independent evidence and harvest complete; only the closer-shot assembly judgement gates that task. Bundle-layout gap is B-YJRF3UB7MTJKWC56. Formal future deploy measurements need localhost SSH restored. Move to locomotion; no whole-slice hold.
- 2026-12-08 drive: the owner chose this session as mork's only driver (drive-calls/2026-12-08-two-drivers); merged the other session's main (a17a8d2): doll clips from figures.json, doll-load closed, motion input; review 4 of the other session is review-overarching-2026-12-08d.md
- 2026-12-08 drive: started coders on naming-calls (renames), tick-cpu (U-GPEZZEPWABPVJMLV), suite-stamp (wait-quiet, B-W5FF) and ci-shots (U-SPHKEASSB66ULI27); locomotion in Fable review
- 2026-12-08 drive: merge 3 of 3 since the review at 55ec36f (task/locomotion); overarching review 4 starts
- 2026-12-08 The inline pass at eed9da3 (review-overarching-2026-12-08d.md) was not an overarching review under the rule (Fable reviewers, read-only); merges are counted from 55ec36f; review 4 is at 5bafd87 and the count restarts there.
- 2026-12-08 overarching review 4's code comment fixes: the doll's ignored mob calls, set_motion's argument errors, figures.json's clip choice, the plan cites gone from the doll tests, the airborne hold, the trimmed manifest's sizes, the frame runs that share frames.sh
- 2026-12-08 drive: overarching review 4 at 5bafd87 (review-overarching-2026-12-08e.md); merge count restarts
- 2026-12-08 drive: merge 1 of 3 since the review at 5bafd87 (task/suite-stamp: wait-quiet, failures judged); its judged rob1 run starts
- 2026-12-08 drive: overarching-4 answered (standing-key, dolls, judge-overruns, keep-both); started task/pitch (U-5RFFBTIRJM24MQII) and task/tick-waits (U-B4CUBGCUFJLCADF7)
- 2026-12-08 drive: deploy to localhost waits on the owner running $(dert shelf)/drive-calls/deploy-key-setup.sh (standing key, Fable-reviewed); until then rob1 runs go through local flock runs, not deploy
- 2026-12-08 drive: merge 2 of 3 since the review at 5bafd87 (task/tick-cpu, 2b8620b, CI 48163493529 on the merged result); its harvest carried to L-2F3F, B-LCRK, B-5MJ6, B-2FX4; its S2 rob1 release run of the join tests is running
- 2026-12-08 drive: deploy to localhost works again: the owner ran deploy-key-setup.sh (agent1's standing key ~/.ssh/mork_deploy, loopback only, restrict,pty); batch ssh localhost verified
- 2026-12-08 drive: merge 3 of 3 since the review at 5bafd87 (task/ci-shots, cfe2f47, CI 48170512156); overarching review 5 due
- 2026-12-08 drive: merge 1 of 3 since the review at 93a4f01 (task/stamp-racy-index into suite-stamp's work); overarching review 5 running on 93a4f01
- 2026-12-08 drive: merge 2 of 3 since the review at 93a4f01 (task/tick-waits, CI 48174267451); review 5's D-CBCY fixes applied with it
- 2026-12-09 drive: merge 3 of 3 since the review at 93a4f01 (task/naming-calls via naming-calls-2, a334563, CI 48179505055); overarching review 6 due, the first by pi -p with the review-model
- 2026-12-09 drive: owner (2026-12-09) asks each stack-retrospective friction looked into properly, and reserves every slot that frees for these four meta units before other work
- 2026-12-09 drive: owner answered drive-calls/2026-12-09-backlog-curation: apply the curation with Fable's corrections (after review 6's fixes merge); a waiting step is 'stalled', 'held' stays the chunks; rename the near view (connect-to-near-meshed, 'the near part of the view distance', 'the whole view distance')
- 2026-12-09 drive: overarching review 6 applied (merge 36b5990, CI 48185317826); the merge count restarts: next merge is 1 of 3 since the review at 36b5990
- 2026-12-09 drive: merged task/backlog-curation (152 to 127 items, records only); drive: merge 1 of 3 since the review at 36b5990
- 2026-12-09 drive: owner (2026-12-09) gives britkab2.lan as the reference machine; opened task/reference-machine (U-TSDTZCY6GIJCNULY), project-meta, next free slot
- 2026-12-09 drive: owner answered drive-calls/2026-12-09-api-version: fix now; the build stamps the header's checksum (E); rename to digest (MORK_API_DIGEST), 'mork owes no-one backwards compat'. task/api-version-bumps implements it after pitch and validate-one-way land.
- 2026-12-09 drive: merged task/keys-stop; drive: merge 2 of 3 since the review at 36b5990
- 2026-12-09 drive: merged task/validate-one-way (API 22); drive: merge 3 of 3 since the review at 36b5990, overarching review 7 is due
- 2026-12-09 drive: overarching review 7 (pi) at f2259a0: 7 findings, all applied (records fixed, B-UTNSYI7UAKWH5JEE, B-JBYTBGQYNZ6XL2LA); the count restarts
- 2026-12-09 drive: merged task/api-version-bumps (the build-stamped MORK_API_DIGEST; CI 48193309929 green on 602ccd8); drive: merge 1 of 3 since the review at 2d9d36a
- 2026-12-09 drive: merged task/near-view-rename (B-3VBG done); started task/readable-font (owner: Intel One Mono); drive: merge 2 of 3 since the review at 2d9d36a
- 2026-12-09 drive: merged task/play-in-eyes (CI 48196452451 green), awaiting the owner's play; drive: merge 3 of 3 since the review at 2d9d36a, overarching review 8 is due
- 2026-12-09 drive: overarching review 8 at 84d34c2 (review-overarching-2026-12-09c.md): 6 findings, 4 record fixes applied, 2 backlog; drive: merge 0 of 3 since the review at 84d34c2. Started suite-lead-time O1+O2 (owner's sheet); demo server up at 84d34c2
- 2026-12-09 owner: mork is a platform; deadvox its first game, a 3D terrarioid a second (D-3POLEMZNRYHNLS6C); the riff is on the shelf (riffs/3d-terrarioid.md)
- 2026-12-09 drive: merged task/pitch (CI 48201832829), owner's up-shares 20/40/40 applied; drive: merge 1 of 3 since the review at 84d34c2
- 2026-12-09 drive: merged task/reference-machine (D-I3IQ65MTM54VNXKW: britkab2 is the reference machine); merge 2 of 3 since the review at 84d34c2
- 2026-12-09 owner (sheet decision-weight): decisions carry importance (cornerstone, structural; local is its absence). The five the owner confirmed are marked cornerstone: D-3POLEMZNRYHNLS6C, D-KLDRXVXUNT5YLWRL, D-276Z5EFVMZJ73CIW, D-B55FU43Y54ZJ5EEM, D-EXHBTKQYWWCHTYMC. Structural proposals and any further cornerstone candidates go on a Fable-checked sheet.
- 2026-12-09 For overarching review 9 (from the importance sweep): D-RU4GBQ3TL5VLVQQ4 (live composer) is restated by D-BRIC4XEFD4VCJ7SO without being superseded; D-MGVB3Y5TZOICNH6Y (rob1's Radeon as the reference GPU) still reads as current though D-I3IQ65MTM54VNXKW moved the reference machine; D-T5XZ24HUDQ6WR2KP's 'enemies are dumb' and D-ACRGUUGY43XFEXGW's hordes are recorded as engine decisions, which D-3POLEMZNRYHNLS6C places in deadvox's content.
- 2026-12-09 owner (sheet decision-importance): D-PSG42SGCEEZ762OS (static allocation) is a cornerstone, the sixth; all 24 proposed are structural. The borderline question is still open.
- 2026-12-09 owner (sheet decision-importance, borderline): D-IBHNQ4KHH6FS5FEP (half-metre voxel) is structural; the other borderline ones stay local. Sheet applied.
- 2026-12-09 drive: started task/trial-instruments (slice/limits' first unit); running: readable-font, digest-first, suite-lead-time (CI), trial-instruments
- 2026-12-09 drive: merged and closed task/suite-lead-time (O1, O2); merge 3 of 3 since the review at 84d34c2: overarching review 9 due
- 2026-12-09 drive: suite-lead-time closed (merge 3 of 3); overarching review 9 running; started ci-no-pr, quad-bound, build-compiles-content
- 2026-12-09 drive: overarching review 9 done at 5dcdad3 (report review-overarching-2026-12-09d.md; owner calls on shelf review-9); merge 0 of 3 since the review at 5dcdad3
- 2026-12-09 drive: origin is now bvbahr/mork (owner); CI dispatched there through mise x -- gh; secret-guard merged in agentic-tools; digest-first's merge CI moved to bvbahr; sheets open: review-9, digest-gate
- 2026-12-09 drive: merged and closed ci-no-pr, quad-bound, build-compiles-content, trial-instruments and digest-first (merge/batch3, CI 48224739858 green); merges 1 to 5 since the review at 031ee3d, so overarching review 10 is due
- 2026-12-09 drive: overarching review 10 done (report review-overarching-2026-12-09e.md): 8 findings, all the lead's; 3 backlog items, 5 record fixes. Merges count from here.
- 2026-12-09 drive: merged readable-font (awaits the owner's play) and door-height (closed); merge 2 of 3 since the review at ff1c1b3
- 2026-12-09 drive: steady-ticks-flake merged and closed; merge 3 of 3 since the review at ff1c1b3, so overarching review 11 is due
- 2026-12-09 drive: overarching review 11 done (review-overarching-2026-12-09f.md): 6 findings, all the lead's; 1 backlog item, 5 record fixes. Demo at 57817a6 (new data folder) for the owner's play: font, doors, keys-stop, play-in-eyes. Merges count from here.
- 2026-12-09 drive: stamp-identity merged and closed (a build identity needs the real index); merge 1 of 3 since the review at edcc285
- 2026-12-09 drive: block-key-reasons merged and closed; merge 2 of 3 since the review at edcc285
- 2026-12-09 drive: stalled-names merged and closed; merge 3 of 3 since the review at edcc285: overarching review 12 due
- 2026-12-09 drive: ticks-given merged and closed; merge 1 of 3 since review 12 (running at 29d29bb)
- 2026-12-09 drive: overarching review 12 at 29d29bb (pi, Fable-verified): records fixed (D-WOOM, D-WBK5, D-4CXQ, L-A7M3, L-DWIW, B-2FX4, B-JJEY), backlog B-VM2A6U3LG2G2JISN and B-IOGYWWEW6LCSOPLY, notes on B-JBYT and B-BCBM, sheet drive-calls/2026-12-09-overarching-12 (D-WBK5's rank, a frame's stall); report review-overarching-2026-12-09g.md
- 2026-12-09 drive: protocol-digest merged and closed (the wire's identity is PROTOCOL_DIGEST, D-4Y4EBIKXBMFBDA77); merge 2 of 3 since review 12
- 2026-12-09 drive: analyzer-key merged and closed; merge 3 of 3 since review 12 at 29d29bb: overarching review 13 due
- 2026-12-09 drive: timing-names merged and closed; merge 1 of 3 since review 13 (at 716cdd2)
- 2026-12-09 drive: runs-drawn merged and closed; merge 2 of 3 since review 13
- 2026-12-09 drive: overarching review 13 at 716cdd2 applied (report review-overarching-2026-12-09h.md); one owner call on drive-calls/2026-12-09-overarching-13.ask.json; the judged suite is now mise run test --measured, run bare, once quiet-before-lock lands
- 2026-12-09 drive: quiet-before-lock merged and closed; merge 3 of 3 since review 13 (at 716cdd2), so review 14 is due. The judged suite is now mise run test --measured, run bare.
- 2026-12-09 drive: player-folder merged and closed; merge 1 of 3 since review 14 (at 73f370a)
- 2026-12-09 drive: xwayland-composited merged and closed; merge 2 of 3 since review 14. rob1's root filled (87G of stale build outputs); the lead removed those of deleted checkouts not listed by any clone (24G freed)
- 2026-12-09 drive: validation-shape merged and closed; merge 3 of 3 since review 14 (at 73f370a); review 15 due once review 14 is applied
- 2026-12-09 drive: build-provenance merged and closed; merge 1 of 3 since review 15 (pending)
- 2026-12-09 drive: window-clean-end merged and closed
- 2026-12-09 drive: refusal-bounds merged and closed (B-5AUJ done); merge 2 of 3 since review 15 (pending). It moves PROTOCOL_DIGEST: the demo is rebuilt at the next play
- 2026-12-09 drive: void-rung merged and closed (B-XLIB done). Count since review 14 closed its window at validation-shape: build-provenance, window-clean-end, refusal-bounds and void-rung are 4 merges; review 15 is overdue behind review 14's pi run and covers them all
- 2026-12-09 drive: deploy-lock merged and closed (B-TEIZ done); 5 merges since review 14's window closed, review 15 overdue
- 2026-12-09 drive: overarching review 14 at 953efd3, covering review 15's range (716cdd2..de826c8; its first pi run stalled and was stopped): four record and doc fixes applied, backlog B-HKCI, owner calls on drive-calls/2026-12-09-overarching-14. The merge count restarts here
- 2026-12-09 drive: twist-order merged (batch24, CI 48243784557), harvested into D-GNKQZ3VRTUWMPDFC and closed; merge 1 of 3 since the review at 89b11b8
- 2026-12-09 drive: prune-builds merged (batch25, CI 48244283427), harvested and closed; its unattended --remove on drive-calls/2026-12-09-prune-builds; merge 2 of 3 since the review at 89b11b8
- 2026-12-09 drive: pump-cpu and bundle-runs merged (batch27 over batch26, CI 48246343155), harvested and closed; merges 3 and 4 since the review at 89b11b8: overarching review 15 due
- 2026-12-09 drive: wine-quiet merged (batch28, CI 48246964840), harvested and closed; merge 5 since the review at 89b11b8, review 15 running
- 2026-12-09 drive: overarching review 15 at e373e57 (89b11b8..0b2ced5): D-ZPKO, B-TTBU and a replica comment fixed; backlog B-COWK and B-EPGF; D-NBON's rank on drive-calls/2026-12-09-overarching-15. The merge count restarts here
- 2026-12-09 drive: evidence-runs (batch29, CI 48249331891) and schema-identity (batch30, CI 48249672661) merged, harvested and closed; merges 1 and 2 of 3 since the review at e373e57
- 2026-12-09 drive: count-between (batch31, CI 48250304117) merged, harvested and closed; merge 3 of 3 since the review at e373e57: overarching review 16 due
- 2026-12-09 drive: overarching review 16 at 69fe64c (0b2ced5..56d7a53): limits DESIGN and STATE, B-Y4FB fixed; backlog B-G6JA, B-4CGA; no owner call. The merge count restarts here
- 2026-12-09 drive: unpack-once (batch32, CI 48251895858) merged, harvested and closed; merge 1 of 3 since the review at a5cc703
- 2026-12-09 drive: content-sets (batch33, CI 48253429898) merged, harvested and closed (B-EPGF done, review 15's finding 2); merge 2 of 3 since the review at a5cc703
- 2026-12-09 drive: alpn-identity (batch34, CI 48254535986) merged, harvested and closed (B-WVOK done); merge 3 of 3 since the review at a5cc703: overarching review 17 due
- 2026-12-09 drive: overarching review 17 (a5cc703..330e7cac) done: D-HH3N fixed, B-YJRF deleted as done, B-BHQ6 and B-TT4P recorded, one finding dropped; nothing for the owner; report review-overarching-2026-12-09l.md. The count restarts here.
- 2026-12-09 drive: shot-display (batch35, CI 48256057147) merged, harvested and closed; merge 1 of 3 since the review at ffb7155
- 2026-12-09 drive: structural-split (batch36, CI 48256588433) merged, harvested and closed (B-7IJO done); merge 2 of 3 since the review at ffb7155
- 2026-12-09 drive: prune-unknown (batch37, CI 48260818802) merged, harvested and closed (B-COWK done); merge 3 of 3 since the review at ffb7155: overarching review 18 due
- 2026-12-09 drive: doll-mesh (batch38, CI 48260931457) merged, harvested and closed; the owner's eye on the grounded doll's height asked on drive-calls/2026-12-09-doll-height.ask.json (unblocks slice/avatar, holds nothing); merge 1 of 3 since the review at bd5ead2 (review 18 runs over ffb7155..bd5ead2)
- 2026-12-09 drive: overarching review 18 (ffb7155..bd5ead20) done: all seven findings hold; L-VZFR and B-Y4FB fixed, B-OEN3, B-LUZW, B-O3PM and B-WDAL recorded; nothing for the owner; report review-overarching-2026-12-09m.md. The count restarts after doll-mesh: merge 1 of 3 since this review.
- 2026-12-09 drive: place-validated (batch39, CI 48264089132) merged, harvested and closed (B-BHQ6 and B-TT4P done); merge 2 of 3 since review 18
- 2026-12-09 drive: generation-cpu (batch40, CI 48265197965) merged, harvested and closed; merge 3 of 3 since review 18, overarching review 19 due
- 2026-12-09 drive: overarching review 19 at 0ba61095 (report review-overarching-2026-12-09n.md): avatar PLAN and STATE, the world.rs generation comment and D-4YGM fixed; B-H7KK recorded; D-6APL's rank added to the open rerank-route question; merge count restarts
- 2026-12-09 drive: count-least (batch41, CI 48268016549) merged, harvested and closed (B-DRAF done); merge 1 of 3 since review 19 at dab24ae6
- 2026-12-09 drive: measure-gate (batch42, CI 48268659065) merged, harvested and closed (B-G6JA done); merge 2 of 3 since review 19; B-LUZW, B-O3PM and B-WDAL now pickable
- 2026-12-09 drive: prune-proof (batch43, CI 48271141945) merged, harvested and closed (B-OEN3 done); merge 3 of 3 since review 19, overarching review 20 due
- 2026-12-09 drive: overarching review 20 at de54ae44 (report review-overarching-2026-12-09o.md): D-KMHX, prune-builds' header and B-OVJL fixed; B-R4W7 (p2), B-QCG4 and B-M7PG recorded; merge count restarts
- 2026-12-09 drive: fixtures-content (batch44, CI 48274590300) merged, harvested and closed (B-6LPX done); merge 1 of 3 since review 20 at a7b3c678
- 2026-12-09 drive: ci-headroom (batch45, CI 48277787824) merged, harvested and closed (B-5LOS done); merge 2 of 3 since review 20
- 2026-12-09 drive: renderer-check (batch46, CI 48277823297) merged, harvested and closed (B-LUZW done); merge 3 of 3 since review 20, overarching review 21 due
- 2026-12-09 drive: loader-counts (batch47, CI 48280589748) merged, harvested and closed; merge 1 of 3 since review 21
- 2026-12-09 drive: release-text (batch48, CI 48284499639) merged, harvested and closed (B-OVJL done); merge 2 of 3 since review 21
- 2026-12-09 drive: the owner's play closed readable-font, keys-stop and play-in-eyes; backlog B-2XNDZRWNFVNZ43OJ (text background, p1) and B-BERSMNCMPEO32DWV (spawn on the ground); parallel set to 2 by the owner
- 2026-12-09 drive: batch49 (CI 48286325013) merged mesh-p50 (closed) and harness-step1 (harvest in progress); merge 3 of 3 since review 21, whose pi run is being redone
- 2026-12-09 drive: overarching review 21 (a7b3c678..52aff48c) done: review-overarching-2026-12-09p.md; B-N5VB, B-4TXX, B-5HU4 recorded, B-2WDR fixed. batch49 came after its range, so it is merge 1 of 3 since the review at 52aff48c (the earlier 3-of-3 line miscounted)
- 2026-12-09 drive: batch50 (CI 48294704461) merged tick-paced (harvest in progress) and owner/decline-text; merge 2 of 3 since the review at 52aff48c
- 2026-12-09 drive: merged task/one-load (slice 5c step 1, CI 48327879886) and its Harvest; closed. merge 3 of 3 since the review at 52aff48c: overarching review 22 due
- 2026-12-09 drive: overarching review 22 started (pi, range 52aff48c..6a3a2473); task/asset-packs (cache step 2) started; task/trial-driver back with the coder for review changes
- 2026-12-09 drive: overarching review 22 done (report review-overarching-2026-12-09q.md, 3 findings fixed, no owner calls); next review after 3 merges since 6a3a2473
- 2026-12-09 drive: merged task/asset-packs (slice 5c step 2, CI 48343774286) and its Harvest; closed. merge 1 of 3 since the review at 6a3a2473. task/content-block (step 3) started
- 2026-12-09 drive: merged task/trial-driver (merge/batch51, CI 48368325497) and its Harvest; closed. merge 2 of 3 since the review at 6a3a2473. Queue variants (B-F5YAB3CRTBGGMUYX, p2) feed the owner's call on the queue
- 2026-12-09 drive: task/queue-variants measured (no join gain from a bigger queue); its docs merged; gated on the owner's queue sheet
- 2026-12-09 drive: merged task/content-block (merge/batch52, CI 48384502503) and its Harvest; closed. merge 3 of 3 since the review at 6a3a2473: overarching review 23 due
- 2026-12-09 drive: overarching review 23 at aee37c17 (report beside milestone/shared-world, 2026-12-09r): three record/doc fixes applied, no owner calls; the merge count restarts at the review at aee37c17
- 2026-12-09 drive: owner asked whether the focus is too narrow; tandem plan (frontier and depth slots, tracers of full quality, direction reviews) reviewed by pi and put on drive-calls/2026-12-09-tandem.ask.json
- 2026-12-09 owner answered drive-calls/2026-12-09-tandem: frontier and depth slots, pull rule, direction reviews after each tracer's play, one sheet per pass (CLAUDE.local.md's Drive); drift reviews stay every third merge; frontier order in shared-world's PLAN.md
- 2026-12-09 drive: owner answered the queue sheet (keep 16,384; task/queue-variants closed) and the declines sheet (texts applied; D-WKXBE4UQWRSC7MZS; B-UOVBSSBHBHYQDJST); parallel set to 1
- 2026-12-09 owner answered the cache sheet (own-install, per-server; slice/cache's tasks 4 and 5 freed) and the text-backing sheet (all as built; the look's settings from content whole: B-DKKLK4KZJUO7GTXH)
- 2026-12-09 drive: four stale sheets withdrawn (owner saw them as stale): digest-gate (its unit U-LFPRWWSALH4KQ3K6 closed, moot); overarching-12, -14, -15 carried to the next direction review's sheet: rank D-WBK5FRXWG7ZVCJJW, D-GFA2WEPZTFD5MWA7 and D-NBONQOCRU2UWE2FN structural?; may 'stall' keep its plain sense for a frame?; may an overarching review re-rank local to structural itself?
- 2026-12-10 drive: merged task/text-backing (CI 48423575413) and closed it; merge 1 of 3 since the review at aee37c17
- 2026-12-10 drive: frontier: slice/night (U-UPRHFJO5K7EPJW3G) opened, design first (slice 10 of shared-world's plan)
- 2026-12-10 drive: slice/night's design merged after pi's review and two verifies; its four calls on the night sheet (drive-calls/2026-12-10-night.ask.json); the slice awaits the owner
- 2026-12-10 drive: night sheet answered and applied (8x, black always, walk-all, 'wielded'); slice/night released, task 1 next
- 2026-12-10 drive: frontier: task/day (U-5RFBKF3TATFB4GUA), night's tracer step 1, started
- 2026-12-10 drive: frontier: task/day (U-5RFBKF3TATFB4GUA), night's tracer step 1, started
- 2026-12-10 drive: parallel 2 (owner, 2026-12-10); depth: slice/cache's design folded with the owner's answers (asset-source own-install, content-reach per-server) before task 4
- 2026-12-10 drive: depth: task/decline-detail (U-AOFUG2QT6VNTECGN, from B-UOVBSSBHBHYQDJST) started while pi reviews slice/cache's folded design
- 2026-12-10 drive: slice/cache's folded design merged after pi's review and verifies; task 4 (content-cache) next in the depth slot when one frees
- 2026-12-10 drive: depth: task/content-cache (U-5WU43LBYFG2INPNX), slice/cache's task 4, started
- 2026-12-10 drive: task/content-cache (U-5WU43LBYFG2INPNX) all five parts pushed at fee71c88, CI 48452583770 green on linux and windows; open: the perf line, --cache in the client manual, pi's unit review, then merge (the coder stopped at the weekly budget's end)
- 2026-12-10 drive: merged task/decline-detail (686f088f, pi verified, CI 48452868543 green), harvested and closed; merge 2 of 3 since the review at aee37c17
- 2026-12-10 drive: the owner moved the project rules of CLAUDE.local.md into AGENTS.md (priorities, roles, ci, demo, cadence, slots, pull rule, after-tracer steps, one sheet per pass, the overarching review); CLAUDE.local.md keeps the host's lines (parallel, local runs, paths, review model). Host switch: the owner carries agentic-tools; dert's shelf stays on rob1, its sheets being applied into the records
- 2026-12-10 drive: owner answered drive-calls/2026-12-10-host-switch: rob1 stays the reference machine and builds nothing (D-RU5OXNOXJ2EKDEIZ supersedes D-XOGMLIGS5HT6DYH4); the shelf backed up to files.lan/rob1/agent1/mork/dert-shelf-mork-2026-12-10.tar.gz (273 files, no open sheet but this one); the client manual split (lasting parts into the repo, the demo's with the demo); the demo starts fresh on the new host; agentic-tools the owner's
- 2026-12-10 drive: the owner chose a LAN Gitea repo for the dert shelf over files.lan: gitea.lan.bjro.dev/agent1/mork-dert (274 files, the shelf as of rob1 plus a README); a new host clones it as its dert shelf; the files.lan copy removed
- 2026-12-10 drive: merged task/content-cache (694ac49c, pi verified twice, CI 48464133393 green merged with main), harvested (L-2U3N4EP6MKAXUOYD, B-KYAXFY34D24I3S7G) and closed; README gains the cache; merge 3 of 3 since the review at aee37c17: an overarching review is due
- 2026-12-10 drive: owner answered drive-calls/2026-12-10-terrain-residual: measure first; task/day runs ten counterbalanced frame runs on rob1 (main 2c5eaf71 and the branch merged with it), accepting if every branch terrain p99 <= 7.0 ms and the mean paired difference <= 0.3 ms, set before the runs
- 2026-12-10 drive: overarching review 24 (aee37c17..694ac49c, pi): seven findings, six fixed directly (36f9f5bd), the budget records' disagreement on the sheet drive-calls/2026-12-10-budgets-after-move.ask.json; count restarts at 694ac49c
