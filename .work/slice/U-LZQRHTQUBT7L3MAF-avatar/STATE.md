---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - The player kind is drawn as skelly-assets' player doll, with no stand-in model
  - Idle and walk use skelly's clips, and the slice closes on the interim jump and place motions (airborne holds the gait and blends to idle; dig and place use the jab), all chosen from the server's movement and builds; every client shows the same state for a player
  - In first person the player sees their own full body (legs, torso, arms), without the camera clipping into the head
  - Eight animated players hold the frame and tick budgets on the reference machine (D-CBCY4M2MH23FPM7A)
  - Shots of first person and of another player in each state, judged by the owner
---

# slice/avatar

## Purpose
Players are drawn as skelly-assets' player doll (D-L5Z3CAXLHO5IQNRE), animated by what they do, and each player sees their own full body in first person.

## Scope
In: the tasks of DESIGN.md, in order (PLAN.md): 0 datagram ceiling (done), 1 doll-load, 2 doll-mesh, 3 locomotion, 4 pitch, 5 action, 6 first-person, 7 measure; task 1 takes in B-PNP4AKH5PAA6JZVW (one assets type, the release check per kind).
Out: dressing (a later slice), mouse look, third-person view, the downlink budget (B-2A7BOWBMRMBGMAOP).

## Context & constraints
- Slice/content is on main: each kind's entry holds its habitus and its model, `pack/name`, both tuning (D-X2RP3UPR2HQ62XAI, `core/src/content/{actors,habitus}.rs`); the player kind is `content/packs/mork.body.ts`'s, drawn as the doll, its eye height checked against the doll's at load.
- The core resolves mobs and dolls through the pinned manifest and loads/assembles the player doll (D-L5Z3CAXLHO5IQNRE). Clip selection is typed per-kind content (dolls.json); locomotion, pitch and action are on main (walkers.sh and action.sh shoot them in CI), locomotion closed with the owner's acceptance of its gaits, action closed on the owner's acceptance of its strike and the jab's fade (sheet drive-calls/2026-12-10-action); first person is on main too, the owner's five calls on it answered (sheet drive-calls/2026-12-10-first-person) and made by task/first-person-calls; the measurement too, task/avatar-measure closed on the owner's acceptance of its shots and of the frames' gaps (sheet drive-calls/2026-12-11-avatar), the feel left to play later.
- Must stay true: one table and one instanced draw per kind (D-BRIC4XEFD4VCJ7SO, L-DKE6PW55RUZ5O5UH); state not events on the wire (D-X64KZJS6PXJEYSZI); the C client never parses content; the suite under its budget.
- Owner, overarching-2 sheet (2026-12-08): keep the 1.8 m box and accept head clipping under a ceiling; the slice may close on interim motions; measurements wait for low outside load and retain the existing validity checks.
- Resources: skelly-assets v0.16.0 (the pin) and issues 497-499 asked of it; skelly's first-person body as prior art; the reference machine for measurement.

### Origin
Promoted from backlog: B-WLWEKLYAZ3VRUC53 A player avatar: the skelly player doll, animated by what the player does

### Why
Players are drawn as the shambler stand-in; the two-player session of slice 13 should show real players.

### Notes
Owner, 2026-12-07: the skelly-assets default player doll, not UAL (D-L5Z3CAXLHO5IQNRE). Proposed as a shared-world slice after content (which keys the player kind's model and body) and before 13: the player kind's own model; animation states (idle, walk, jump, dig, place) driven by server movement and builds, the same on every client; first-person body or arms; eight-player budget on the reference machine. Out: held items (slice 10), a third-person camera unless the owner wants one. Settled since: the full body in first person (criterion 3), no third-person view (Scope), clips requested of skelly-assets (497-499, Evidence).


## Next
Close: every criterion holds, the feel judged good by the owner (2026-12-15), and the harvest is recorded.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design pass (Opus, 2026-12-08): DESIGN.md. The player doll is five part models on a 50-bone rig with its own clips (doll.locomotion, doll.melee), not a mob: the core gains a rig reader, a doll assembler and a doll figure. Clips exist for idle, walk, run, jab; jump/fall/land/place missing. Locomotion derived per client from replicated state; pitch and action added to the wire (+4 B an actor after the review, 34 B). First person: the camera at the gameplay eye, the own body shifted so its eye sits on it, head and neck hidden by a per-row region mask. Estimates: 0.2 ms pump for 9 dolls, about 1 ms GPU.
- Fable review of DESIGN.md (2026-12-08): build after amendments. Verified against v0.16.0 (manifest sha matches the pin): five parts on the 50-bone rig revision 15, no usable mob form (parts lack the COLOR_0/TEXCOORD_1 glb.rs needs), 14,914 triangles, clip speeds and strides, no jump/fall/land/place, QUIC floor 1150-1162 B (the review's datagram figures, before task 0 took the ceiling from the transport, are superseded by DESIGN section 2). Must-amend: the shipped rig has no eye (only the bust's eye anchors, 1.708 m); three-axis anchoring floats the feet (run root 12.6 cm a stride, about 20 cm looking down), needs a vertical policy and a sole-height sweep; D-L5Z3CAXLHO5IQNRE's Why was false (a second rig, clip format and conformance set are needed; the decision has since been amended); the near-plane test radius is the corner distance (~0.17 m); a path camera must not drag the own body (explicit nullable first-person eye). Should-amends on the mask, time base, datagram ceiling as its own first task, naming against Locomotion/ActorInput, content scope of presentation fields, fixtures, earlier measurement. Sheet revised (doll-form question added, shift-doll option removed); designer amending.
- DESIGN.md amended per the review (2026-12-08): eye from the bust's eye anchors (1.708 m), request to export it; own body anchored horizontally, soles on the ground, camera up to ~0.21 m above the posed eye, sweep asserts sole height; near-plane test at the corner radius (expects near_m 0.05); an explicit nullable first-person eye in the pump; head and neck hidden by collapsing their palette bones (region mask deferred to dressing); one frame-dt clock, actions re-anchored per snapshot; derived motion replaces Locomotion, 'pitch layer', BREAK/PLACE tags, doll a figure variant in the one table; presentation-only fields in a client-local file; tasks 0 datagram, 1 doll-load, 2 doll-mesh, 3 locomotion, 4 pitch, 5 action, 6 first-person, 7 measure.
- Owner's calls (avatar sheet, 2026-12-08): keep the doll, assembled in the core (D-L5Z3CAXLHO5IQNRE amended); content's eye height raised to the doll's 1.708 m with a test that they agree; clips requested from skelly-assets (issues 497 jump/fall/land, 498 place and dig, 499 the eye exported with the rig) and built meanwhile with the interims; pitch and action on the wire with the datagram ceiling from the transport; walk_speed stays 5 m/s, the run paced by distance (owner: the speed must be tunable, growing by skill later; backlogged); bare doll now, dressing a later slice. The name for content's per-kind movement, size, eye and reach went back to the owner, who named it the habitus (D-X2RP3UPR2HQ62XAI).
- Owner's overarching-2 answers read 2026-12-08: player-box-height=keep; avatar-close-interims=interims (criterion amended); quiet-rob1=wait-quiet. doll-clips is a tech-debt question, not approval; investigation precedes the map-source decision. Mixed-topic sheets remain open until all answers are applied.
- Inline pass in mork2: source-independent motion increment is on task/avatar-motion-inline (code 94f1b5c, evidence 480f643), not integrated: replicated velocity/facing/contact retained, old table input replaced, scripted C API adapted. Five motion unit tests, ten actor-table tests and seventeen C API tests pass; CI 48029928093 passed Linux checks/tests/assets and Windows cross-build. Full playback/scenario/owner criteria remain open; continuation uses that branch, not the old copied worktree. Clip-source approval and standing-doll judgement requested through dert (`/_/s/vjgfw5d75n`). This is inline self-review, not independent review.
- Owner accepted the sol-6 review feedback for incorporation, not the clip-source option. Priority correction: independent motion testing, review/integration and evidence preparation continue while the source/visual decisions stay open. Updated dev-drive-inline to inspect activity-level dependencies before stopping, and revised avatar.ask.json with explicit Local-to-shared identity gate, pending schema/asset-validation obligations, narrow D-BRIC wording and limited standing-shot acceptance.
- Owner answered revised avatar-inline sheet 2026-12-08T17:44:07Z: typed-content approved, closer standing-doll shot requested. Applied the scoped D-BRIC amendment and source choice in DESIGN/PLAN, released doll-load and doll-mesh for implementation/evidence capture. Sheet remains open until the requested closer evidence is delivered; no assembly acceptance inferred.
- Motion-input increment integrated from task/avatar-motion-inline after source 6897deb passed CI 48122632829. Includes stateful separate Remotes/Table replicas and lifecycle tests; no gait or multi-client visual completion claimed. Overarching inline review recorded beside shared-world as review-overarching-2026-12-08d.md; stale loader/fixture docs and landing-state wording corrected. Continue typed clip content and closer doll evidence.
- Typed per-kind figures content integrated from task/avatar-clip-content-inline, source 763636e validated by CI 48126996103 (Linux and Windows). RoleMap::interim removed; load-time coverage/selection/gait checks and Local identity tests added. This implements the approved source choice, not gait playback or visual acceptance.
- Closed doll-load U-M3P4GC6S3AP4HBLA after integration and harvest. perf: trimmed manifest, selected clips only and exact arena/no-pump-allocation proof; no new timings. The startup gap closed with task/first-frame: content's load is its own launch marks, and the GPU's wake is in no budget (D-CBCY4M2MH23FPM7A); the per-file parse attribution is B-FWUTYJNYDQZABGEG. Doll joint-order prerequisite is B-EPYUG7LLOO2XZHAF; shared resolution is D-KRHM3ETE3FE6CWUA.
- Closer isolated assembly evidence delivered through dert (`/_/s/hjsjo7k5sp`) after CI 48130432720. Capture scenario integrated from 1eff1bd; source reviewed inline as a Local-only overlay and existing renderer reuse. Original avatar-inline sheet applied; the new assembly judgement remains open. Formal deploy transport is blocked by localhost SSH authentication; direct visual capture is not substituted for measured evidence.
- Task 6 (first-person, U-6JQWEWDZRKE324OF) merged at e23a2c42 (CI 48501788595), harvested at 63babaeb: the own row drawn as the full doll from its posed eye, head and neck collapsed, its strike from the click (D-XBNNKJR7UBBUIRZK), the near plane's corner inside the clearance at load (D-AU2CCJZVZMBZ6TH4); the owner answered its five calls on drive-calls/2026-12-10-first-person (strike-up cap-aim, feet-pitch fine, mob-kind-own hide-own, refused-swing cut-swing, eyes-option keep) and it closed at dd1e0d09. Without an eye the own row now draws whole, so frame runs carry one more doll than before; task 7 measures it.
- task/model-identity (U-WOQWDQ24LTHGXXVH, from B-4TXX7Z7E422W6WE4): a model resolves by its asset pack and id and a duplicate is refused (D-Z32GZN23UEAK2S5L); merged 456de6fb (resolved against content-fetch's LoadError), CI 48515770634.
- task/first-person-calls (U-X2OJNCDQ2MVFOBQG): the owner's first-person calls: strike aim capped at 25 degrees in content, a mob's own body hidden from its eyes (D-PHVFWONGEEIDBXX5), a refused build's swing cut short; merged ecf4f170, closed d1018485.
- Perf line (task/avatar-measure, U-PCDQYMJ3HGXCWKRQ; criterion 4, held with its gaps stated, owner on drive-calls/2026-12-11-avatar, frames = accept-gaps): eight animated players on the reference machine at e203c65394, three judged scenarios runs (20261211T095723Z, 100301Z and 100826Z), parts frame-players and frame-eyes, 2847–3111 frames each; within every frame, tick and memory budget of D-CBCY4M2MH23FPM7A, lowest to highest across both parts: GPU p99 7.2–8.6 ms of 14, actors' GPU 1.8–1.9 ms of 4 (the own striking arm included), main-thread frame p99 1.4–1.6 ms of 8, worst system 0.9–2.2 ms of 3, actors-pump p99 0.09–0.10 ms, server tick busy p99 0.78–0.88 ms of 8, resident 128–131 MiB of 2 GiB; GPU memory not known on radeonsi. No avatar breach: each run's one breach is the world scenario's viewer join (5.37–5.46 s of 5). The parts' own connect-to-playable, 18.8–22.4 s, is not judged: it is a 128 m load beside seven other joins, and the join budget is the world scenario's. Gaps: the p99s span each whole visit, mostly the join and load (about 1–2 s in the world once playable), as a measured window's warm-up starts over while builds keep the view not whole, so they bound the bulk of the frames, not the tail of eight players standing in view (B-DA4DK4U6PXFMSSZW, L-IB7KYENKBAM3YMSW); the client's frame interval p99 (13.3–14.1 ms) carries the seven seats' CPU on the same machine (B-N76FUYA3BOUDAMV3); a join with players in view is not measured (B-6PXRH67DW35AI4PP); the own body in the eyes' frames is the striking arm, not the feet.
- Criterion 5, the feel in play: the owner judged it good (owner, 2026-12-15, sheet 2026-12-15-owner-gates, avatar-feel = good).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-BRIC4XEFD4VCJ7SO amended for the doll's clips (owner approved typed per-kind content on the avatar-inline sheet)
- [x] decision: D-X64KZJS6PXJEYSZI gains the consequence that an actor's last build travels as state, its kind and age in ticks, not as an event (task 5) → D-N6QU5CUSP5XM562R, cited from D-X64KZJS6PXJEYSZI's Consequences
- [x] decision: a kind's model is resolved in the pinned release manifest, as a mob or a doll, and mork no longer copies skelly-assets' layout (task 1) → D-KRHM3ETE3FE6CWUA
- [x] decision: a kind drawn as a doll whose eye height is more than 1 cm from the doll's standing eye fails at load (task 2) → a consequence on D-2A5WZM4ZFZPHHUAU
- [x] decision: D-L5Z3CAXLHO5IQNRE gains refs to the doll reader and assembler once they exist (tasks 1-2) → refs added
- [x] backlog: the crowd's direct actor calls (`mork_core_actor_set_motion`, `_start_attack`, `_start_flinch`, `_set_head_yaw`) leave the public header once the server drives mobs (slice 12); due before task 3 merges → B-TMKXP2T44GQ4IJ27
- [x] backlog: hide the own head and neck in the eye pass only, not every pass, once slice 10's flashlight casts shadows from the eye → B-ZOND2E2NNMDZ3CSW
- [x] perf: open until task 7 → the perf line in Evidence (task/avatar-measure), its gaps accepted by the owner and filed as B-DA4DK4U6PXFMSSZW, B-N76FUYA3BOUDAMV3 and B-6PXRH67DW35AI4PP

## Log
- 2026-12-07 initialized
- 2026-12-08 the owner's avatar calls and the second overarching review's avatar items folded into DESIGN.md; PLAN.md written with task 1 ready; held for doll-clips
- 2026-12-08 phase initialize → execute
- 2026-12-08 overarching review 3 (R3-B9, R3-D1, R3-D3): task 1 runs as task/doll-load, each task a child unit on its own branch; Next cleared, the owner's open calls under Context; the superseded datagram figures marked; harvest backlog ticked (B-TMKX, B-ZOND)
- 2026-12-08 owner's overarching-2 calls in DESIGN.md's settled list: the 1.8 m box kept, the clip accepted; the slice closes on the interim jump and place motions (criterion 2 says so); doll-clips stays open. The base set, not the shipped one, in prose (D-WBK5FRXWG7ZVCJJW)
- 2026-12-08 overarching review 4: Context brought up to main (the player drawn as the doll, figures.json, locomotion merged); doll-clips settled by the owner's typed-content approval; harvest decisions recorded (D-KRHM3ETE3FE6CWUA, D-2A5WZM4ZFZPHHUAU, D-L5Z3CAXLHO5IQNRE), the D-BRIC fixture line dropped (the reference poses the doll's primitives)
- 2026-12-09 B-EPYUG7LLOO2XZHAF (doll joint order) done by task/twist-order U-OIVVKOGYSKKOVNUL: `rig::Joint::pronates`, D-GNKQZ3VRTUWMPDFC.
- 2026-12-09 owner (drive-calls/2026-12-09-doll-height): a doll 1.8 m tall reads right against the terrain
- 2026-12-11 owner (sheet avatar, frames): accept-gaps; criterion 4 holds with its gaps stated
- 2026-12-11 task/avatar-measure (U-PCDQYMJ3HGXCWKRQ, task 7) closed: the perf line in Evidence, its gaps filed as three perf backlog items and two learnings; held on the owner's feel, in play later
- 2026-12-15 owner's play verdict asked on sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json, question avatar-feel
- 2026-12-15 owner (sheet 2026-12-15-owner-gates, avatar-feel): good; every criterion holds
- 2026-12-15 phase execute → finalize
