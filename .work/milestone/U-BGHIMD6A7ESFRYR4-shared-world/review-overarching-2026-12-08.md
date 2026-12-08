# Overarching review, 2026-12-08 (main at 513e90f)

The first review under CLAUDE.local.md's "Overarching review", due after the third merge since the whole-picture review (review-whole-picture.md) and run after five: input-stream, green-ci, green-ci's trim, identity follow-ups twice. Four Fable reviewers, read-only, one per check; their reports follow unedited. Not covered: the unmerged branches (fit, content, input-stream-tidy) except where a reviewer says so.

## What follows from it
- Record and doc errors: fixed directly by task/records-sweep (records) and a comment-and-doc task after fit and content merge (code comments, PILLARS, AGENTS, scripts).
- Code findings: backlog items, recorded with the sweep.
- Calls for the owner: one sheet, drive-calls/2026-12-08-overarching.ask.json on the shelf.

## 1. Code against records


`dev-proc check` reports no unresolved refs. I read all 73 decisions and 41 learnings and checked them against the code by reading and searching; nothing was built or run.

### Record fixes (the lead can make these)

**Record wrong, code right**

1. **D-7RVPLTDD2HBAZ6VM** — title and Decision say UI mods and the base UI are Janet. The client is Luau throughout and no Janet remains in the tree. D-XWZZ4ZLC54CTEBWR chose Luau but supersedes only D-LA45, so D-7RVP was never amended. Fix: replace the Janet clauses with "Luau, per D-XWZZ"; the rest (JSON/CEL sim surfaces, servers never push code) stands.
2. **D-ZPKOLVF6FK4D3ZIK**, Consequences — "The client does not yet log its GL renderer (B-IONV…)". It does (`client/src/gpu.c:49`, D3D at `:145`), and `scripts/stamp.sh:128` refuses an unknown renderer. Strike the sentence.
3. **L-DVZIEHVJRWR6FUZY**, Why — "nothing in its logs says so". Same cause: the client log and the stamp now name the GPU. Reword to "the stamp's gpu line shows it".
4. **D-25NNWIRHCCKJBMSL** — "System gcc is used only for ASan builds". gcc also runs the C static analysis (`scripts/lint-c.sh:41`, `mise-tasks/prerequisites.tsv:21`), as D-4SQB requires. Amend to "ASan builds and the static analysis".
5. **D-25NN**, Consequences — "keep a check that links a trivial Rust static library for both targets". No such check exists; the real staticlib is linked for both targets by `build.sh linux` and CI's `build-windows` job. Reword to what is done.
6. **D-4SQBHPR4NLSROU5T** Consequences and **B-CIGVZOGUCJ4RVU6V** 4th bullet — list generational entity handles with a StaleHandle code as backlog. They exist (`core/src/actors/table.rs:16-21`, `:94`). Strike both.
7. **D-NQZOY45L24TQMRQ7** — "unreliable inputs that do not fit are dropped and counted". There are no client-to-server datagrams; `core/src/protocol.rs:13-23` makes every input reliable on the input stream. The clause governs nothing; strike it while its refs are being edited anyway.
8. **L-NAOHFXKG7EB6FDVD**, bullet 2 — "sokol_imgui must be built without sokol_app, and the client feeds ImGui the input itself". The client builds it with sokol_app (`client/vendor/sokol_impl.c:4-10`) and uses `simgui_handle_event` (`client/src/ui_window.c:293`). The bullet was true of the spike's EGL path only; mark it so.
9. **L-HIBYQSNT77ESV437**, Why — "frame runs go headless wherever a hardware device exists, Xvfb only a fallback". The client has no EGL path (D-CLC2), and measured runs draw on the real display (D-NBON, D-ZPKO, `scripts/env.sh:141-151`). Keep the observation; rewrite the Why to point at D-NBON.
10. **L-26YTUI47V4LIT7B4** — "a measuring arena that only adds up offsets and alignments". The measuring mode makes each piece a transient heap allocation (`core/src/actors/arena.rs:3-5`, `:22-24`). The point (one path for both) holds; fix the description.
11. **L-7GLUWSJLDEN4EJDI** — a Janet learning whose ref is the Luau host's `abandon`. Parking and abandoning still hold; the Janet built-in specifics are history. Retitle as host practice with Janet as origin, or drop the ref.

**Code comment wrong (dead ids)**

12. `server/src/lib.rs:1` and `PILLARS.md:67` cite D-GB2UEMPM6DXPL7LQ, superseded by D-B55FU43Y54ZJ5EEM and gone from the records. Cite D-B55F. In PILLARS the sentence still reads true.
13. Three more dead ids in code:
    - `core/src/replica.rs:21` and `server/tests/interest.rs:1` cite B-A5F2…; cite D-KFVSEX4SLQPSYIIH.
    - `client/src/luau_env.h:9` cites B-OTZW…; cite D-XWZZ or B-PLGINX3NRFRHNRW2.
    - `scripts/ui-screen.sh:5` cites closed unit U-JYAH…

**Refs resolve but do not carry the decision**

14. **L-V7VXVJ6B552HKA7J** → `server/src/sim.rs`. The desk moved to `server/src/desk.rs` (`:79`, `:113`, `:122`). Learning still true; B-U2WT tracks it.
15. **D-6YBFH3WEBI7SLHEA** → `PILLARS.md` only. Carried by `core/src/build.rs#judge` and `#aim`.
16. **D-XKHGXTMKAA3T5NQO** → a riff ask.json. Carried by `core/src/world/store.rs`.
17. **D-RD4MXKIL3AVTVZI** → `bundle.sh`, `bench.sh`. The "one shared stamp" is `scripts/stamp.sh`; add it.
18. **D-25NN** → `mise.toml`, `mise-tasks/setup`. Add `scripts/zig-cc.sh`, `scripts/build.sh`, `scripts/header.sh`, `scripts/glibc-floor.sh`, `capi/Cargo.toml`.
19. **D-L5Z3CAXLHO5IQNRE** → `core/src/actors/rig.rs`. That is the mob rig, which the decision says the doll is not; no doll code exists while slice/avatar is in initialize. Clear the ref until doll-load lands.
20. **Empty refs although code names the decision:**

| Decision | Code that carries it |
|---|---|
| D-PGXH | `core/src/net/trust.rs`, `server/src/characters.rs`, `server/src/main.rs` |
| D-276Z | `core/src/world/worldgen.rs`, `core/src/world/hash.rs`, `core/src/movement.rs` |
| D-BRJG, D-SFT7 | `core/src/world/coords.rs` |
| D-NSOU | `core/src/actors/position.rs` |
| D-JVZK | `core/src/actors/table.rs` |
| D-X64K | `core/src/protocol.rs`, `core/src/replica.rs` |
| D-PSG4 | `server/src/block.rs`, `server/tests/allocation.rs` |
| D-WAIT | `capi/src/ffi.rs`, `core/src/lib.rs` |
| D-FM5H | `core/src/world/worldgen.rs`, `core/src/content.rs` |
| D-D6P6 | `core/src/world/worldgen.rs` (WORLDGEN_VERSION) |
| D-ACRG | `server/src/sim.rs:42` |
| D-PEN2 | `server/src/actors.rs` |
| D-T5XZ | `core/src/build.rs` |
| D-2ALC | `core/src/net/` |
| D-CBCY | `capi/src/timings.rs`, `scripts/frame.sh` |

### Backlog items

- **B1. The stamp does not record the CPU governor.** L-B4FDU6J4UGHQGRBS says timings double on powersave and refs `scripts/stamp.sh`, which has no governor or frequency field. Units write it by hand (fit and content STATE.md). The code is wrong: D-RD4M requires the stamp to record what moves a number.
- **B2. `float_roundtrip` is absent.** L-IQJ62FOFGMFMDSI4 says matching JavaScript floats needed serde_json's `float_roundtrip`. `core/Cargo.toml:23` enables only `raw_value`, and the feature was never in either Cargo.toml on main. The 1e-11 tolerance in `core/tests/actor_conformance.rs:21` would hide a 1-ULP parse difference. Not settled by reading: either enable the feature or correct the learning to two requirements.

### Owner calls

- **O1. D-SBD2XLMUDS6ZXK2L and B-6K6IQMTBLIKOY6JC no longer describe CI.** The decision says a scripted clean-clone run stands in for CI until mork runs on GitHub's runners, with a Gitea origin and no runner. Origin is now GitHub, `ci.yml` runs on `ubuntu-24.04`, and L-HKRO and L-JND4 record GitHub runs. No clean-clone script exists in `scripts/` or `mise-tasks/`. The records are wrong: the half about counting steps not builds stands, the stand-in half is dead. B-6K6I's premise and its Gitea token note are stale too; only its question about private content on a public repo remains. Needs a superseding decision or amendment.
- **O2. D-JVZKFAZKHJMQBQBJ against the server's actor table.** The decision says tables are keyed by generational actor handle. The core's table is (`core/src/actors/table.rs`, u32 generation). The server's is keyed by slot plus an incarnation count that wraps within a few bits (`server/src/actors.rs:19-24`, `core/src/protocol.rs:658`), and the slot is the wire id. Either the decision admits the wire id as the server's key, or the server adopts the handle before mobs arrive (B-AKJY).
- **O3. D-WAITJHUJJGGWCIPM's tripwire.** "Past a few dozen functions, logic is leaking into C": `capi/src/ffi.rs` exports 40. Not a breach; the owner may want to say whether the threshold still means what it did, given D-3HPA makes the C API the product.

### Covered elsewhere, not reported

- D-4YGM, D-KXNR, D-4E4C, D-4LRB and D-QM2K are not carried on main (plain committed JSON, bare block names, a positional kinds list, no role table); origin/slice/content carries them. After that merge, D-4YGM's and D-KXNR's directory-level refs (`content`, `scripts`) should name the compile tool and `content/sets`.
- D-2ALC's "ring not locked in, revisit at trust-on-first-use" is answered only in `core/Cargo.toml:12-15`; slice/identity's Harvest has the pending decision.
- The night, flashlight and shadow clauses of D-DN5S and D-ZS43, D-X64K's actor deltas and client chunk cache, and D-NBS3, D-B55F and D-ZCXI are unbuilt and planned (PLAN slices 5c, 8-11), not contradicted.

The remaining learnings and decisions I checked hold as written.


## 2. Records against each other


Read-only; nothing built or run. I read all decisions, learnings and backlog items, the open units' STATE/PLAN/DESIGN (avatar's DESIGN only by grep), and the four branches' unit STATE. "F19–F22" refers to the 2026-12-04 whole-picture review in `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md`.

One thing frames much of this: B-4QZLB73KJAXJTJ6I ("sweep the stale records", from F19–F22) has been open and untouched since 2026-12-04. Several findings below are its unfinished list plus drift added since; the cheapest fix is to do that sweep now with these folded in.

### Record fixes

1. **D-SBD2YLMUDS6ZXK2L against D-LBWFFPODJ6TRMWGB, D-RST3TMLDWCF77PJZ, L-JND4OT3TJWTZLXM6, L-HKROBNJJH74O7KEE and the project log.**
   - D-SBD says origin is a Gitea with no runner, a scripted clean-clone run is CI, and nothing guards main.
   - The later records all speak of GitHub runners; the project log has "CI moves to GitHub (owner)" on 2026-12-04, and `origin` is GitHub.
   - D-SBD is wrong: its own "until mork runs on GitHub's runners" clause fired.
   - Fix: supersede it, keeping "the budget counts steps, not builds" and stating that CI is `ci.yml` dispatched on GitHub.

2. **D-7RVPLTDD2HBAZ6VM against D-XWZZ4ZLC54CTEBWR** (already noted in B-4QZLB, not done).
   - D-7RVPL's title and decision still say UI is Janet; D-XWZZ chose Luau and superseded only D-LA45.
   - The same stale text sits in project STATE Scope ("Janet for UI"), shared-world STATE Out ("the Janet UI host"), and moddable's success criterion 3 ("A Janet UI mod").
   - The Janet texts are wrong: D-XWZZ is the owner's later call and the code has no Janet.
   - Fix: supersede D-7RVPL (keep JSON/CEL sim surfaces and no pushed code; UI is Luau) and edit the three unit docs.

3. **D-6DMUI2ZACVTNRVOB against D-NQZOY45L24TQMRQ7.**
   - D-6DMUI says a held want makes "the client's input ring push back behind it".
   - D-NQZOY was amended in 0d83cf7: inputs travel on their own stream so held wants never delay them, and `server/src/stats.rs` counts `want_pushbacks` and `move_pushbacks` apart.
   - D-6DMUI is wrong, left behind by the input-stream split. Fix: edit.
   - In the same paragraph, D-NQZOY's "unreliable inputs that do not fit are dropped and counted" describes nothing: the protocol has no client-to-server datagrams (`core/src/protocol.rs:16`) and D-Y44D3GMEBBFV7MLS puts all inputs on the stream. Fix: cut the clause.

4. **D-NQZOY45L24TQMRQ7 against D-WOOMKLKSYA4SIZUH** (silent partial supersession).
   - D-NQZOY: a late input "is applied at the next boundary and acknowledged".
   - D-WOOM, a day later: overdue inputs fold into the newest, and a folded input "never takes effect and is never acknowledged".
   - D-NQZOY's sentence is wrong; D-WOOM is later and came from a measured failure. Fix: edit D-NQZOY to defer to D-WOOM.

5. **L-HIBYQSNT77ESV437 against D-NBONQOCRU2UWE2FN, D-ZPKOLVF6FK4D3ZIK and D-CLC25LSX4O57M6W** (F20, still standing).
   - The learning says frame runs go headless through an EGL device display.
   - The decisions say a drawing measurement runs on a real, awake display, and that the real client has no EGL seam.
   - The learning's prescription is wrong (the owner's later call); its observation about composited desktops stands. Fix: edit the learning to keep the observation and point at D-NBON.

6. **D-ZPKOLVF6FK4D3ZIK and L-DVZIEHVJRWR6FUZY against D-NBONQOCRU2UWE2FN.**
   - D-ZPKO: "the client does not yet log its GL renderer (B-IONVWBZVQJMDDAOV)"; L-DVZIE: "nothing in its logs says so".
   - That item no longer exists, `client/src/gpu.c:49` prints the renderer, and D-NBON refs `gpu_report`.
   - Both sentences are wrong. Fix: edit.

7. **L-GD2FKL5WRNUN7H5R against D-ZS43UVPNS5JBWJAV, D-RT4GMB2MWNBOLGCO, D-CBCY4M2MH23FPM7A, PLAN slice 7, B-32BZUWP7VQ3M5PNZ and B-H4A3HQP4RZLBSDJG.**
   - The decisions and items quote the spike's "6.4 ms for about 1.2M quads on rob1" (and "7.5 ms against 7").
   - The learning measured 1.2M quad slots on the Radeon at 28.9 ms, 9.5 ms after culling.
   - D-MGVB2JRAZJMXIYNB already says the spike numbers took the first hardware GPU and must be re-measured.
   - The 6.4 ms figure is the suspect one; the learning is the later measurement on the named GPU.
   - Fix: B-3VPJ2PY2MRFETFOF is exactly this job. Its terrain half is answered by the learning and fit's runs, so correct the quoted numbers and narrow it to the crowd's 5.6 ms. Its ref to B-7527E3UPP5BZY33U is dead.

8. **D-CBCY4M2MH23FPM7A and D-ACRGUUGY43XFEXGW against D-B55FU43Y54ZJ5EEM and D-F63WDL4UOI764WSK.**
   - D-CBCY's Why says "the in-process server"; D-ACRGU's Context says "single-player is a server inside the client". D-B55 made it a child process.
   - D-CBCY's Consequences say remeshing "must leave the main thread (B-H3LI5JQDJXQXSKY3)"; that is done under D-F63W and the item is gone.
   - The three phrases are wrong. Fix: edit.

9. **D-F63WDL4UOI764WSK against B-A4SZSWDRR3RC4ZJ5.**
   - The decision: "a mesh that finds no free page waits".
   - The item and `core/src/replica.rs:1316`: the chunk keeps what it had until it changes; nothing waits or retries.
   - The decision's wording is wrong. Fix: edit it to say so and cite the item.
   - The item's "count the misses" is already done (the comment says the workers count); cut that clause.

10. **B-V6FXPYTWGAF4PKO4 against D-AHGQ7ATNXARUGNTS.**
    - The item calls the single mutex-and-condvar queue "a departure from" the decision; the decision's last sentence chooses exactly that queue.
    - The item is wrong. Fix: edit. Its ref to B-A5F2GN3MT54BPDXG is dead.

11. **Project DESIGN.md and shared-world STATE against accepted decisions** (F19, still standing).
    - DESIGN: pools "estimate + N%, clamped … frozen after content loads", against D-VJ4AJBXXRDPTBKNA and D-PSG42SGCEEZ762OS (exact, per block).
    - DESIGN's risks still list chunk size "on turd1", skylight and the build tool as open, against D-BRJGP6EVDI7UABQI, D-DN5S2O3ILYK6OQWP and D-25NNWIRHCCKJBMSL.
    - shared-world STATE says spike code is "frozen reference under `spike/`"; D-D2ZAXHAV2YK3ZHCX deleted the spikes and the tree has none.
    - The unit docs are wrong. Fix: edit.

12. **Still standing from F20, each wrong as F20 said.**
    - D-D6P6OYIFXHKOTV7Z's Context ("edits stored as diffs") against D-XKHGXTMKAA3T5NQO.
    - D-SFT73DWJCAWLJOYP ("chosen on turd1, leans 16³") against D-BRJGP6EVDI7UABQI.
    - D-JVZKFAZKHJMQBQBJ ("smooth on turd1") against D-RT4GMB2MWNBOLGCO.
    - D-25NNWIRHCCKJBMSL ("gcc only for ASan") against D-4SQBHPR4NLSROU5T (gcc `-fanalyzer` on every check).
    - Horde's criterion 1 ("instanced GPU skinning") against D-BRIC4XEFD4VCJ7SO (rigid bones).
    - Fix: the B-4QZLB sweep.

13. **L-B4FDU6J4UGHQGRBS carries a ruling no decision holds.**
    - "Budgets are judged on powersave, the owner's setting" is in the learning only; D-CBCY and D-RD4M4XKIL3AKTVZI are silent on the governor.
    - Fix: put it in D-CBCY's measurement paragraph.

14. **Harvest lines that would create wrong records at finalize** (not queued anywhere).
    - identity-followups, unticked but done by its own later commits: "startup errors reach only stderr" (40d32ec) and "is_directory and arguments still ANSI" (0fbd47c). Tick or drop them.
    - Candidates that duplicate existing items:
      - launch-to-first-frame (identity twice, fit once) duplicates B-PYQWHCN7EXOY4HQR.
      - "client-test.sh reads client-killed.log" duplicates B-J4DBWMZU4UB7D243.
      - "--ui-clicks ships / hello_as_version" (twice in identity) duplicates B-Z5FCBVQGAJHCDH3T.
      - "suite at 114 s" duplicates B-RNOIDG55YKMDHTQQ.
    - Fix: append to the existing item instead of recording a new one.

15. **Not queued on the branches** (their Harvests do not name these).
    - **fit:**
      - Drop B-WJXZDGOVFF6R4WDU (its criterion 1) and B-JDA7PR5IRUWZ6O6E (128 m at 4.8–5.5 ms).
      - Drop or re-justify B-32BZUWP7VQ3M5PNZ: unloading was done by D-KFVSEX4SLQPSYIIH, and fit's evidence says no occlusion culling was needed. D-CBCY's Consequences cite it.
      - Narrow B-KNPYPSBAFAV4TXTJ to the vertical ring.
      - Re-check B-CTMKL6BEQ2XTF4SEV after the face mask.
      - L-EOVEURXNV3KQTXUJ's "64 completions per pump" goes stale once pump limits live in client content.
      - D-KFVSEX's Consequences still say the window is a cube that fit will change.
    - **content:**
      - B-H7WQF7SAJOMQ55JR and B-GE4IO7DBECSNTNTK are in its Scope; drop them at finalize.
      - B-VXMLRC5DXCKQLQL7's solidity bullet is done on the branch.
      - B-73CXCEED3A3KJ7MM cites B-CSKQ, which is queued for drop; repoint it to D-4YGMDV6C6WHJW46H.
      - D-2A5WZM4ZFZPHHUAU ("eye height in the peer-shared movement content", ref `MovementContent`) will disagree with "the body keyed per kind".
      - D-2SMYAVH65PNJUJ37's "until packs carry contents (slice 5b)" is now 5c.
      - B-2PRVVZVPUYUSL6TN, B-VXML and B-HB433MRVUFQ6KDI7 name `content/*.json` files; the branch's `content/` no longer has top-level `.json` files.
    - **datagram-ceiling:** B-MNF7EVJPOPT7P4UI's second bullet is done by its new fits-a-datagram test.
    - **avatar:** DESIGN.md line 121 says it amends D-BRIC's "clips chosen by role"; the Harvest is empty, so nothing carries that to a record.

### Backlog drops and merges

**Drop, done**
- B-O4KTBHGB62DL2 (mesh slots): done by D-F63W's pages; no 64 KiB slots remain in `core/src`.
- B-AZKRGORUVKFAE62N (720p target): `client/src/world_target.c` exists and `window_main.c:111` sizes it from `render_width`/`render_height`.
- B-BZRQ3Z2JUJTY7GPE (centre the view on the eye): done by the interest slice (D-KFVSEX, `mork_core_look_from`).

**Merge**
- B-TNUSO73AGY5D2FU2 into B-ZD6EKICRGMLAYAMH. The pool exists (`server/src/residency.rs`), but it answers no hashes (the file has no hash code). B-ZD6E's note "the sim-resident pool answers wants near players" is therefore wrong; correct it.
- B-NM7PKKTUHM2WPBKO into B-YPZKNWQ6F4WOIWVI. Its remainder (worker scratch into the process block) is the same item; its ref to B-JUPNBGEG5QL32I2A is dead.
- B-XYSVP4URTRFDNMCE with bullet 2 of B-EOIMEYAWW4IC7RWF (conformance fixtures shipped by skelly-assets). Keep B-XYSV, cut the bullet.
- The third clause of B-QOFKQFYNQF2MXYAF (CI timeouts) duplicates B-4HIJHV7WGT2HHLLC. Cut the clause; `ci.yml` still has both jobs at 15 minutes.
- B-HFQL4VYHNZAJF3MU's "budget for the third-party heap" and B-QT3VLXEB7P4UI2S6 into B-7YKVF46JR7RUJEPJ. B-HFQL's premise (attribution "by thread and phase" in the spike) predates the real allocation test.
- B-V6FXPYTWGAF4PKO4 into B-JYU2O6CFKXEM5CLF: per-worker rings are the possible outcome of that measurement.
- B-3FGUTOQCAHMLI2S6 with B-3NBAIFL3WAMWLEHR: both are the client's actor pump at 300 actors, and the second may be the first's answer. Candidate only; I did not verify the cause.
- B-56SO6JKGGJSHMOHA, B-KXSFEIW642UCFZTV and B-POK4PYL5G3AJ7QF2 into one item: the window client's play against its scripted visit.
- B-DELP6VLULURXXGPF, B-T6EVE7P5MPFQKW63 and B-QDNYNV6LQGXUH6S6 into one item. They are one chain: announce the caps, size the session from the view within the cap, find the largest view that fits. Their slice labels ("5a", "6 or 7") are closed, and the owner's calls they waited on are answered. What remains: the announcement carries no per-client caps (`core/src/announcement.rs:29-38`), and the footprint still reads client content (`capi/src/settings.rs:248`).

**Narrow or edit**
- B-AHWO3UGEHHRWSBGY: `WORLDGEN_VERSION` and the pin test exist. What is left is running the pin on a Windows build, which goes with B-62X67LUUJ2HQHUJN (CI's windows job only cross-builds).
- B-NQ3YZEI32CKFWL4S: its second note (the gate has no deadline) was fixed by identity (`join_patience_ms`, `server/src/session.rs:89`). Re-scope to the pre-Hello deadline and the connection cap; the cap overlaps B-7YKV's "listener refuses past the player capacity".
- B-JSYFN2YQEJG2PN7A's last bullet (suite at 95 s): overtaken by green-ci's trim and B-RNOIDG. Cut it.
- B-PS2BSVIDQ6PLNUQV ("applies if the owner chooses Luau"), B-PLGINX3NRFRHNRW2 and B-VCXUJSR73UYBZJ4Y ("whichever host the Luau probe settles on"): settled by D-XWZZ. Edit.
- B-Y4FBBL5DY2JOV4WV: its "find how" is answered by L-VZFRS2LFXK5QTIMU. What remains is `env!` in `tools/assets/tests/pin.rs:9`.

**Trigger fired, item not picked up** (re-home each)
- B-CIGVZOGUCJ4RVU6V: entity handles "in the actor slice"; walk closed.
- B-EBJZ2ZFBOV66GKAT: "slice 6b's replay and digest work"; 6b closed without it.
- B-XEFXTFTCX2Y63TAX: "when the trust prompt (11a) builds on the host"; 11a is merged.
- B-GXIFE3EKHV7Z4ABY: "if the view grows, as slice 7's may"; fit holds 14157 chunks.

**Quality**
- 45 of the 106 backlog items still contain a `TODO` placeholder, mostly "Why: TODO: the need or problem, and who has it".

### Owner calls

1. **Does content stay private?** B-6K6IQMTBLIKOY6JC, D-SBD and D-4YGMDV6C6WHJW46H all rest on "the content and mods stay private; public CI must run without them". `content/` is tracked in the repo whose origin is the GitHub repo that runs Actions (the project log calls it public). Either the plan changed, and B-6K6I is done and can be dropped, or the content is published against it.
2. **Which machine does the 120 s suite budget name?** D-LLHSP6UXEYNJMLBR sets it "on the development machine (i7-11700KF)". The suite now runs on GitHub runners and this host is rob1. B-RNOIDG is already on the owner's sheet; the answer should also restate D-LLHSP's machine, or the two will disagree again.
3. **Where does "join at the largest view that fits" go?** D-VJ4A requires announced caps and that rule. No PLAN slice owns it now that 5a is closed and fit does not build it (the merged item above).
4. **B-ILFRAXOY7ESFRYR4 (Janet upstream notes):** the Janet host is retired. File them or drop the item.
5. **B-POK4PYL5G3AJ7QF2 (free-fly camera):** its own condition ("the walking camera may make it unneeded") has arrived. Still wanted?
6. **Moddable's criterion 3** names Janet. It follows from D-XWZZ, but a success criterion is the owner's to change.


## 3. Code against itself


Read-only; nothing built or run. The codebase is fairly homogeneous in mechanism (error shapes, logging, shell scripts, fixed-capacity containers), but naming has ten real collisions or synonym sets, most of them left by slices that each added a concept under the nearest free word. Findings already fixed by the four unmerged branches are left out; where one survives on a branch I say so.

### Naming: collisions and synonyms

### N1. "Refusal" names four things, and the join refusal has a second name, "Declined"
- **Join refusal:** `JoinRefusal` (`core/src/protocol.rs:128`), `MorkRefusal` (`capi/src/state.rs:184`), `RefusalContent` and `content/refusals.json`, `UI_STAGE_REFUSED`, Luau `Refusal`.
- **Same thing as "declined":** `Message::Declined` (`protocol.rs:~240`), `MorkConnState::Declined` (`state.rs:236`), `sessions_declined` / `declined_for` (`server/src/stats.rs:50,115`). `state.rs:449-450` uses both words in one sentence: "Why the join was refused … `None` unless the state is `Declined`".
- **Want refusal:** bare `protocol::Refusal` (`protocol.rs:110`), carried by `Message::Refused` / `ColumnRefused`.
- **A C API call that returned non-Ok:** `capi::state::Refusal { result, why }` (`state.rs:169`), `core_refused` (`client/src/window_main.c:97`), and PILLARS' "a refusal is a result…".
- **Others:** `refused_seq` for an input; `MorkTrustVerdict::Refused` for the player declining a key.
- **Build refusal under a third word:** `build::Denied` (`core/src/build.rs:83`), `builds_denied`.

Which side is wrong: the owner settled "refusal" as the join refusal, so the bare `Refusal` types are the wrong ones. `Message::Declined` and `Message::Refused` are told apart only by a synonym.

Suggested direction:
- `protocol::Refusal` becomes `WantRefusal`.
- `Message::Refused` becomes `ChunkRefused`, which also pairs with `ColumnRefused` (see N10).
- `Declined` becomes the refusal word on the wire, in the conn state and in stats.
- `capi::Refusal` takes a non-refusal name; it is an API call's error.

**Size:** owner call on the words, then one backlog item. It is a rename only, but it touches `MORK_API_VERSION` and the header.

### N2. "identity" names the content's, the build's and the player's
- **Content identity:** `MorkContentIdentity`, `IdentityHasher`, `Identified` (`core/src/identity.rs:38,48,95`).
- **Build identity:** `client_identity()` / `server_identity()` / `world_identity()` files (`scripts/env.sh:42-45`), `stamp.sh identity`.
- **Player's key folder:** `MorkConfig::identity_dir` (`capi/src/state.rs:73`), `--identity`, `MorkResult::NoIdentity` (`state.rs:162`), `fn identity()` (`state.rs:543`, `server/src/main.rs:122`).

Prose and newer code call the third one "the player's folder" everywhere: `PLAYER_FOLDER_BYTES` and the `Options.identity_dir` comment (`client/src/launch.h:10,22`), `playerFolder` in `content/ui/types.luau`, `PLAYER_KEY` (`core/src/net/trust.rs:24`). The identifiers are the stale side.

Suggested direction: `player_dir`, `--player`, `NoPlayerKey`. Content and build identity are one concept ("what it is called, to tell agreement") and can stay.

**Size:** backlog item (API and CLI rename, scripts follow).

### N3. "view" names five things
- **Borrowed C API snapshot:** `MorkView`, `mork_core_view`, `MorkActorsView`.
- **Volume of chunks a client sees:** `view_horizontal_m`, `MAX_VIEW_METRES`, `view_chunks` / `view_resident` / `view_meshed` (`core/src/replica.rs:76-78`).
- **Render-look content:** `ViewContent`, `content/view.json`, `MorkViewSettings`.
- **Named camera viewpoints:** `camera.views[]`, `MORK_MAX_VIEWS`, `MorkViewPoint`, `--view-shots`.
- **UI view model:** `UiViewModel`, `UiHostView`.

`client/src/visit.c:298` reads `view->world.view_chunks`, two meanings in one expression.

Which is wrong: none alone. The API "view" is anchored in PILLARS ("views into the block"). The camera ones could be "viewpoints" (the type is already `MorkViewPoint`), and the content file is really the "look" or "render" settings.

**Size:** owner call (naming taste), then backlog.

### N4. "block" names the voxel block and the lent memory block
- **Voxel:** `BlockId`, `MorkBlockTable`, `content/blocks.json`, `place_block`, `UnknownBlock`.
- **Memory:** `server/src/block.rs`, `BLOCK_ALIGNMENT` (`core/src/session.rs:52`), `MorkResult::BadBlock`, `OwnedBlock`, `session_block`, `content_block`, `block_alloc` / `block_free` (`client/src/platform.h`).

The memory block itself has three names: "process block" (`core/src/inbox.rs:3`, `core/src/workers.rs:8`, `capi/src/ffi.rs:217`), `core_block` (`capi/tests/c_api.rs`), and "the client's block" (`state.rs` at `MorkCore`).

Both uses are embedded in decisions and PILLARS, so this is a settled call that no longer fits cleanly.

**Size:** owner call. The synonym set (process / core / client's block) is a small direct fix; "process block" is the most specific.

### N5. want / follow / subscription / ask for one relation; "interest" for two
- **Wire and API:** `Want` / `Unwant`, `mork_core_want_chunk`.
- **Server struct:** `Subscription`, `subscriptions`, `Follows` (`server/src/sim.rs:86,104,131`).
- **Content:** `max_subscriptions()`, `MAX_SUBSCRIPTIONS` (`core/src/content.rs:128,532`).
- **Stats and refusal:** `chunks_followed`, `TooManyFollowed`, `wants_refused`.
- **Server prose:** "asks", `take_asks` (`server/src/sim.rs:543`, `server/src/session.rs:173`).
- **Client side of the same:** "let go" (`chunks_let_go`) against wire `Unwant`.

"Interest" means the range within which actors are told (`interest_horizontal_m`, `server/src/actors.rs:78`). But `server/tests/interest.rs` tests the chunk view following the camera, and `server/tests/world.rs:792` says "interest volume" for followed chunks.

Suggested direction: the client wants, the server follows; `Subscription` is the outlier (rename to `Followed`, `max_followed`). Keep "interest" for actors and rename the test file (for example `view_follow.rs`).

**Size:** backlog. The test-file rename is small, but slice/fit touches it.

### N6. `chunks_resident` beside `columns_held`; "resident" on both peers
- `MorkWorldStats` has `chunks_resident` and `columns_held` in adjacent fields (`core/src/replica.rs:71,95`), plus `view_resident`, `resident_chunks` in client.json, and `MorkResult::NotHeld`.
- The server's `Residency` (`server/src/residency.rs`) is a different mechanism: sim-held collision chunks, sized by `sim_*_m`.
- "held" also means a player stalled for chunks (`steps_held`, `builds_held`) and a want waiting for a slot (`client.held`, `sim.rs:674`).

Suggested direction: the client says "held" (`chunks_held`, `view_held`); "resident" stays the server sim's. Rename `steps_held` / `builds_held` to "stalled" or similar.

**Size:** backlog. slice/fit rewrites the replica, so do it after that merges.

### N7. An `Actors` datagram is a "snapshot" and a "frame"
- "snapshot": `core/src/protocol.rs:16,83`, `core/src/net/client.rs:347`.
- "frame": `capi/src/remotes.rs:40-128` (`begin_frame` / `end_frame`), `server/src/sim.rs:596-598`.
- `remotes.rs:3` uses "every frame" for the render frame in the same file.
- `read_frame` (`core/src/net/mod.rs:56`) uses "frame" for a message's bytes.

"snapshot" should win; it is the protocol's own word and is free.

**Size:** small direct fix (`begin_snapshot` / `end_snapshot`, comments).

### N8. generation / incarnation
- The slot-reuse counter is "incarnation" in the server's actor table and on the wire (`server/src/actors.rs:23`, `protocol.rs:176`).
- It is "generation" in the client's actor table (`core/src/actors/table.rs:209-304`, `capi/src/actors.rs:79`).
- "generation" also means worldgen (`server/src/generation.rs`, `generation_threads`, `sim_generations`).

"incarnation" should win for the counter, leaving "generation" to worldgen.

**Size:** small direct fix; it is internal to core and capi.

### N9. "window" in one content file means two things
- `content/ui.json`: `window_frames` is a look-back span counted in frames; `first_window_px` and `window_cascade_px` are UI windows.
- "window" is also the OS window (`WindowContent`) and the replica's held volume ("the window follows the view", `replica.rs:19-24`; still so on slice/fit).

**Size:** small fix for `window_frames` (for example `budget_frames`, also `MAX_UI_WINDOW_FRAMES`). The replica's "window" against "view" is an owner call.

### N10. Chunk and column message pairs are named unevenly
- `Want` / `WantColumn`, `Refused` / `ColumnRefused`, `Edit` / `ColumnEdit`, `Digests` / `ColumnDigests`, but `ChunkState` / `ColumnState`.
- `Message::ChunkState` (state plus payload) collides with the struct `store::ChunkState` (version plus hash) that it contains.
- The in-place readers already call it `ChunkAnswer` / `ColumnAnswer` (`protocol.rs:299,307`), and the server says "answer" throughout.

Suggested direction: the messages become `ChunkAnswer` / `ColumnAnswer`; chunk variants get the `Chunk` prefix as columns have theirs.

**Size:** backlog, folded into N1's protocol rename. No wire change.

### Smaller naming items
- **`LEAST_*` against `MIN_*` bounds:** `LEAST_RATE`, `LEAST_RADIUS_METRES`, `LEAST_HEIGHT_METRES` against `MIN_OUTBOX`, `MIN_IDLE_TIMEOUT_MS` (`core/src/content.rs`; survives in `habitus.rs` on slice/content). `MIN_` wins by count. Small.
- **Unit suffixes:** content fields carry `_m`, `_ms`, `_s`, `_px`, `_kib`, `_voxels`, `_ticks`. The exceptions are all of movement/habitus, `spawn_x` / `spawn_z` (voxels, beside `spawn_spacing_voxels`), `visit.chunks.radius` (chunks) against movement `radius` (metres), and `remote_blend_per_second` against `stream_kbit_per_s`. `MAX_SPEED_METRES` and `MAX_ACCELERATION_METRES` label m/s and m/s² as metres. slice/content's habitus also keeps `MAX_BODY_METRES`, a "body" remnant. Backlog, after slice/content.
- **Buffer-size suffixes:** C uses `_BYTES` everywhere except `REASON_CAPACITY` (`launch.h:13`), `PATH_CAPACITY` (`crash_log.c:23`), `SHOT_PATH_CAPACITY` (`window_main.c:37`), `STAT_CAPACITY` (`platform.c:36`). Rust has `KEY_TEXT_LEN` (`trust.rs:95`) against `MORK_KEY_TEXT_BYTES`. Small.
- **Word order:** `MORK_UI_MAX_WINDOW_FRAMES` (`capi/src/settings.rs:37`) against core `MAX_UI_WINDOW_FRAMES`. Small.
- **`protocol::MAX_ACTORS`** is per datagram, beside `MAX_SERVER_ACTORS` and `MAX_DRAWN_ACTORS`. `MAX_ACTORS_PER_DATAGRAM` would say so. Small.
- **`server/src/lane.rs:227`** says "a client slot's side"; everywhere else it is a seat. Small.
- **Pins / known servers:** `Pins`, `MorkFailure::Pins` against "known servers" in the file name, UI stages and API. The player-facing word is "known servers"; `MorkFailure_Pins` leaks the internal one. Owner call, low.
- **Doc slip:** `capi/src/state.rs:445` says "What the server announced in its welcome", but the announcement arrives in `Announce`, before `Join` and `Welcome`. The doc is wrong. Small.

### One way of doing one thing

- **P1. Content type defined twice in Rust.** `tools/assets/src/content.rs:9` `AssetContent`, with its own `ContentError`, re-declares `core::content::AssetsContent` (`content.rs:1131`) for the same `assets.json` and skips core's `validate()`. This breaks "types live in one place per language". The tool is wrong; it should depend on mork-core. Unchanged on slice/content. Backlog.
- **P2. Two shapes for "is this value valid".** `validate() -> Result<(), String>` across content, against `fault() -> Option<String>` on `MorkBlockTable` (`core/src/world/block.rs:70`). `capi/src/state.rs:510` mixes both in one condition, and slice/content adds a second `fault()` for worldgen. Pick one; `validate` wins by count and by `?`. Small to backlog.
- **P3. Three state enums for one join.** `VisitStage` (`client/src/visit.h`), `UiStage` (`ui_view_model.h`) and `MorkConnState` each use a different vocabulary: `VISIT_JOIN` / "connecting" / `Connecting`; "refused" / `Declined`; `VISIT_TRUST` / `Trusting`. The layering is fine. The vocabulary should be one, and it falls out of N1.
- **P4. C lifecycle pairs.** `init` is undone by `shutdown` (terrain, actors_render, gpu_timer), `destroy` (lock, signal), `free` (ui_pool) or `release` (visit); also `open`/`close`, `start`/`stop`, `load`/`release`. `world_target_init` has no counterpart. Suggest `init`/`shutdown` for owned resources and `start`/`stop` for threads. Backlog, low.
- **P5. C stderr prefixes.** Most modules write `module: the core refused X (result %u)`. `window_main.c`, `headless_main.c`, `report.c`, `gpu.c` and `launch.c` write with no prefix. Small.
- **Checked and consistent:** `all()` / `index()` / `from_byte` on wire enums; the capi constant mirror with const assertions; shell script headers (`set -eu`, `env.sh`); fixed-capacity containers (the server reuses core's `Spsc` and `PosTable`); sentence-style test names. The repeated `CARGO_MANIFEST_DIR/../content` path in tests is fixed by slice/content.

### Glossary (as the code stands)

| Term | Means | Collides with / synonyms |
|---|---|---|
| player | a person, named by their key's fingerprint | `MorkPlayer` is their actor's state |
| character | what the server keeps of a player between sessions | — |
| actor | anything that walks; id is its table slot | "remote" = another player's actor on the client |
| seat | one of the server's `capacity.players` places | "client slot" (lane.rs), "place" (refusal text) |
| kind | an actor kind; also block kinds, `JobKind` | — |
| session | one QUIC connection after welcome; also the client's session block | "visit" = the C client's whole connect–leave run |
| want | client asks for a chunk or column | follow, subscription, ask (N5) |
| interest | range in which actors are told | used for the chunk view in tests (N5) |
| view | see N3 | five meanings |
| window | OS window; UI window; replica's held volume; frame span | N9 |
| held / resident | chunk present with current state | N6 |
| refusal | see N1 | declined, denied |
| failure | `MorkFailure` = how a join or session ended badly; `HostFailure` = start failure | two things, typed apart |
| identity | see N2 | three meanings |
| key / fingerprint / pin | key = the keypair; fingerprint = its name; pin = key bound to an address | pins = known servers |
| block | voxel type; lent memory | N4 |
| heights / tops | heights = the edits' effect on a column; tops = derived sky-light start | distinct, defined (`core/src/world/sky.rs`) |
| column | chunk column, or voxel column | disambiguated in prose only |
| state | `ChunkState` = version + hash; `ActorState`; conn, session, slot states | `Message::ChunkState` (N10) |
| digest | a (pos, state) record in a datagram | "full digest" = content identity |
| snapshot | an `Actors` datagram | "frame" (N7) |
| frame | render frame | wire message bytes; `Actors` datagram |
| generation | worldgen work | client handle counter = "incarnation" (N8) |
| step | one movement step of an actor | `visit_step`, scenario `STEP_LIMIT`, `step_height` |
| stamp | measurement stamp (scripts) | an input "stamped" with a tick |
| pack | a skelly asset pack, announced | slice/content adds content packs (`mork.*`); watch for a collision at merge |

### For the owner's sheet

1. **N1:** which words for the want refusal, the API-call refusal and the build refusal, and whether "declined" goes.
2. **N3:** which uses of "view" keep the word.
3. **N4:** whether voxel "block" and memory "block" stay as they are.
4. **N2:** `identity_dir` / `--identity` to "player folder".
5. **N9:** whether the replica's held volume stays "window".
6. Pins against known servers in `MorkFailure`.


## 4. Docs against code


The docs disagree with the code in about 80 places: six need the owner's call, most of the rest are direct wording fixes, and a handful want backlog items. None is fixed by the four unmerged branches.

I read the top-level docs, scripts, CI, mise tasks and unit docs myself. Three Fable readers covered comments in `core/`, `server/` + `capi/`, and `client/` + `tools/`. I spot-checked their strongest claims (A1, A2, A3's second `free` caller, A4's missing caller, C1's `capi/src/lib.rs` sentence) and took the rest as reported. Nothing was edited, built or run. Paths are relative to `/home/agent1/devel/mork`.

### A. Calls for the owner (the code, or a settled rule, may be the wrong side)

1. **`bool` crosses the C API.** `capi/src/ffi.rs:16-17` says "Enums and `bool` never come in from C", and `PILLARS.md:60` says everything from C is checked first.
   - `capi/src/ffi.rs:325` takes `trusted: bool`; `core/src/world/block.rs:45` has `opaque: bool` inside `MorkBlockTable`, which arrives by value in `MorkConfig.blocks`.
   - Code is wrong: every other call takes `u8`/`u32`. Fix is `u8` for both, which changes the API, or narrow the rule.
2. **`MAX_QUADS` is not the maximum.** `core/src/world/mesh.rs:16-17` gives "a 3D checkerboard, every block showing six faces" as `VOLUME / 2 * 6`.
   - `shows` (`mesh.rs:88-91`) keeps a face between two different non-opaque blocks, so a glass/lamp checkerboard gives `VOLUME * 6`.
   - `core/src/workers.rs:233` sizes the worker scratch from it, so such a chunk would grow the Vec after the freeze. Comment and constant are both wrong: backlog item.
3. **Who frees inbox buffers.** `core/src/inbox.rs:20,91` says "the API thread frees, the network task claims".
   - `core/src/net/client.rs:131` also frees from the runtime, onto a single-producer ring.
   - If both can free at once the code is wrong; if not, the comment should name the second caller and say why they never overlap.
4. **Dead method.** `Session::abandon` (`core/src/net/server.rs:254-257`) has a doc and no caller anywhere. Backlog: delete it.
5. **`.work/` on branches.** `PILLARS.md:50` says "Every commit keeps `.work/` current"; `AGENTS.md:10-12` says `.work/` is edited on main only.
   - Practice follows neither cleanly: datagram-ceiling (28d570e), fit (5 commits) and input-stream-tidy (11 commits) edit `.work/` on their branches.
   - Two docs contradict each other; one needs a carve-out or the practice changes.
6. **The pre-commit check is opt-in.** `PILLARS.md:75-76` says "the check runs before every commit" and names `.githooks/pre-commit`.
   - The hook runs only where `core.hooksPath` is set; in this clone, which all the worktrees share, it is unset.
   - Either set it on this host or word the pillar as "once enabled per clone; CI is the enforcement".

### B. Intent written as present fact (reword, or the code is behind the decision)

1. `core/src/world/light.rs:8-9` and `mesh.rs:8-10`: "the mesh and the server's perception read the same values". Nothing on the server reads light; `light::perceived` has no caller outside its test.
2. `core/src/world/codec.rs:3`, `worldgen.rs:16`, `core/src/identity.rs:38`: speak of "the save" and "the content cache". Neither exists on main.
3. `server/src/server.rs:49-51`: "loot, spawns and container contents are placed from it" (the secret seed). Nothing reads it; spawns use the terrain seed (`server/src/sim.rs:513`).
4. `capi/src/state.rs:451-453`: `MorkView.trust` is "`None` unless the state is `Trusting` or `Untrusted`". `trust()` (`state.rs:970-979`) leaves it `Asked` through Connecting, Connected and Closed. Code probably wrong: clear it.
5. `client/src/launch.h:55-56` and the usage at `launch.c:152`: `--crash-test` is offered to both clients; only the headless one acts on it. Say "headless only" or refuse it in the window client.

### C. Direct doc fixes: top-level docs, CI, scripts

1. **Dangling decision.** `PILLARS.md:67` and `server/src/lib.rs:1` cite D-GB2UEMPM6DXPL7LQ, deleted and superseded by D-B55FU43Y54ZJ5EEM. Cite the latter.
   - `capi/src/lib.rs:3-4` still says "A single-player build can link the server into this crate", which D-B55FU43 forbids. Drop the sentence.
2. **Dangling backlog and unit ids.**
   - B-A5F2GN3MT54BPDXG (done, deleted) at `core/src/replica.rs:21` and `server/tests/interest.rs:1`: drop.
   - B-OTZWME4ZA6AUNRJY at `client/src/luau_env.h:9`: repoint to B-PLGINX3NRFRHNRW2 or drop.
   - U-JYAHWXOWSI7GPI4P at `scripts/ui-screen.sh:5`: a finished unit; cite D-CBCY4M2MH23FPM7A.
3. **`AGENTS.md:21`**: "an Opus review is addressed". The host rule and every recorded review say Fable. Write "a review"; the model is host config, as `parallel` already is.
4. **`.github/workflows/ci.yml:4`**: "anything else arrives as a pull request". Branches arrive by `workflow_dispatch`. Fix: "Only main is pushed here; a branch is run by dispatch."
   - `CLAUDE.local.md:17` says "its check, test and windows jobs". The jobs are `linux` (steps Check, Test, Pinned assets) and `windows`.
5. **`scripts/ui-analyze.sh:16`**: the error says "run `mise run setup`". Setup never fetches Luau; `scripts/deps.sh` does. Fix the message to name `scripts/deps.sh`.
6. **`PILLARS.md:58-59`** "Output is written only when a call succeeds" and `capi/src/ffi.rs:18` "written only by `deliver`". `why` is written on every return, and three calls write outside `deliver`.
   - Fix: "…only on success; the exception is `why`, which every return writes."
7. **`PILLARS.md:90-91`** and `tools/assets/src/lib.rs:6-7`: a moved tag is "an error". It is checked only under `fetch --remote`, which CI runs. Add "(checked in CI)".
8. **`PILLARS.md:82`**: "Rust denies `unsafe` except in modules that say why at their top". `core/src/replica.rs:1514` has `#[allow(unsafe_code)]` with no reason.
   - `PILLARS.md:85` "with the reason beside it": none at `core/src/metrics.rs:75` or `server/tests/support/mod.rs:171`. Code is wrong; add the reasons.
9. **`scripts/build.sh:4,7`**: "headless client only" and "Client outputs: `client` … `client-window`". Every variant also builds `ui-test`, and linux builds `world-test`.
10. **`mise-tasks/test:2`** and `scripts/test.sh:2-3`: the listed steps omit stamp enforcement, the window smoke and the window UI. Cue `scripts/test.sh` instead of listing.
11. **`AGENTS.md:21`** "prune merged branches": `origin/task/green-ci` and `origin/task/green-ci-trim` are fully merged and still there.

### D. Direct doc fixes: unit docs

1. **Janet.** `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/STATE.md:37`, `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:22` and `.work/milestone/U-EYF5V55I3D7NBFHE-moddable/STATE.md:11` say the UI is Janet. The code and D-XWZZ4ZLC54CTEBWR are Luau. The first whole-picture review flagged this and it was never fixed.
   - For the records reviewer: D-7RVPLTDD2HBAZ6VM's title and body still rule Janet, and D-CBCY4M2MH23FPM7A:27 still says "in-process server".
2. **`spike/`.** Shared-world `STATE.md:43` says the spikes' code is "frozen reference under `spike/`". The folder is gone (cfe6e8a, 7b8d807, d20dc92). Fix: "their code is deleted; git keeps it."
3. **Project `DESIGN.md:17-18`**: pools "estimate + N%, clamped to a share of system memory". D-VJ4AJBXXRDPTBKNA made sizes exact and the clamp a check. Reword.
4. **Project `DESIGN.md:27-32`**: lists as open what is settled: the skylight spike, chunk size "by measurement on turd1" (16³; the reference is rob1), the build tool (`zig cc`), clang-tidy (not in the check, B-6XWLL7VQ4ZOYB7SF). Keep only prediction scope and snapshot rates.
5. **Project `STATE.md:36`**: `riff/` is "to be deleted once founding-spikes settles". It has settled and `riff/` is still there.
6. **Stale harvest candidates** that would become false backlog items at finalize:
   - `.work/slice/U-MMOSMXR34JPKLIJE-identity/STATE.md:72-75` (patience overrun, loose-permission advice, key creation, non-ASCII APPDATA): all fixed by identity-followups.
   - `.work/task/U-FPWSKKQDE6TOIL5N-identity-followups/STATE.md:149-150` (startup errors only on stderr, ANSI calls on Windows): fixed at 40d32ec and 0fbd47c. Line 153's perf line still says forget is a blocking write; it now runs on the runtime.
7. **B-AZKRGORUVKFAE62N** (draw at 720p and scale) is open, but `client/src/world_target.c` implements it. The backlog item is stale.

### E. Direct comment fixes: core (comment wrong unless noted)

1. `replica.rs:203`: a refused column's "tops are the seed's". The code sets open sky (`replica.rs:911-913`).
2. `session.rs:880-881`: `column_input` doc claims it returns the moved range; it returns only the heights.
3. `protocol.rs:24-26`: the list of tags with counted trailing lengths omits `Digests` and `ColumnDigests`.
4. `protocol.rs:241-242` and `net/server.rs:84-85`: omit the server's `Declined` at a join when full.
5. `net/server.rs:218-220`: "the tick loop … reads that tick". The sim admits and returns the tick.
6. `net/client.rs:283,294`: a stream ending is reported as `Protocol`, not by the datagram side.
7. `world/store.rs:4`: "takes the generator it edits with". It takes a closure and never sees a generator.
8. `actors/rigs.rs:12`: a palette row holds `MAX_BONES` transforms. It holds the largest loaded rig's (`table.rs:226`).
9. `actors/compose.rs:16` and `layers.rs:13-14`: "Handle index of the actor". It is the spawn seed.
10. `world/worldgen.rs:81`: "Three scalings". There are two.
11. `world/light.rs:335`: roof "above the volume". It is inside it, above the centre chunk.
12. `movement.rs:327`: wall "two metres tall". It is 2.5 m.
13. `net/server.rs:96-97,137`: "The Hello and the Welcome" are counted. So are Announce and Join.
14. `net/mod.rs:1-2`: tokio "stays behind this module". `shared.rs`, server and capi use it directly.
15. `workers.rs:8-9`: "Everything here lives in the process block". Each worker's scratch is heap.
16. `shared.rs:75-76`: `announced` is not set when the server declines at the hello.
17. `world/coords.rs:12-14`: the "voxel's edge in metres" doc sits on `VOXELS_PER_METRE`; move it to `VOXEL_METRES`.
18. `world/light.rs:188-189`: the seeding rule is misdescribed.
19. `inbox.rs:1-3`: omits column heights.
20. `actors/table.rs:335`, `compose.rs:75`, `capi/src/ffi.rs:653`: "hits after `windup_seconds`" holds only when the wind-up fits the clip's `hit_at`.
21. Low: `actors/table.rs:187,160`; `actors/rig.rs:420`; `protocol.rs:82` (steps per metre, not metres per step); `protocol.rs:3-6`; `replica.rs:7-9,1176`; `world/table.rs:1-3`; `content.rs:312-313`.

### F. Direct comment fixes: server and C API

1. `capi/src/ffi.rs:425` "The one function that lends the client memory" and `:19-20`. Chunk, terrain, actor mesh and actors view lend too. The PILLARS wording (views into lent blocks) holds; the ffi wording does not.
2. `capi/src/timings.rs:14` "The core measures the first ones itself", and `ffi.rs:981-982`. The core's timings are interleaved (0, 1, 2, 8, 13, 17, 18).
3. `server/src/stats.rs:59`: `chunks_served` "Chunk states". It counts every answer, including column states and refusals.
4. `capi/src/ffi.rs:872-874`: stale input is tied to `input_lead_ticks`. The code uses `stale_after_ticks`; both happen to be 15.
5. `server/src/stats.rs:43` and `server/tests/world.rs:41-42`: `world_work` also covers chunk loads.
6. `capi/src/state.rs:421`: `refused_seq` "as stamped too far ahead". A full queue refuses too.
7. `server/src/main.rs:141`: "cannot listen on" is printed for content faults and thread failures too. Use "cannot start".
8. `server/src/residency.rs:531-532`: "seats 1 to 15 are not players". Players sit at 0, 3 and 9.
9. `server/src/residency.rs:6-7`: "a tick never generates". A desk edit of an unheld chunk does (`sim.rs:444-448`).
10. Low: `server/src/main.rs:11` omits the `key`, `build` and `block` lines; `capi/src/ffi.rs:366` omits `BadState`.

### G. Direct comment fixes: client

1. `client/src/ui_tree.h:17`: lists two intent verbs. Seven are accepted (`ui_tree.c:10-18`).
2. `client/src/platform.c:1` and `crash_log.c:1`: "strict C17". The build is `-std=c23`.
3. `client/src/ui_script.c:195`: the comment sits on `set_lines` and describes `push_view` (line 219). Move it.
4. `client/src/report.h:21-23` and `report.c:8`: "blocks the client gave the core". The UI host's block is counted too.
5. `client/src/ui_pool.h:25`: "never growing in place". A request that fits returns in place.
6. `client/src/walk.h:29`: "The server is not told" (pitch). A build's look carries it.
7. `client/approved-headers.txt:2-3`: omits terrain's use of `GL/gl.h`.
8. `client/src/terrain.c:14`: "16 MiB, short of a view's pages". Main's 12288 pages are 9 MiB. Fit resizes this, so recheck after it merges.
9. `content/ui/types.luau:52`: a button's `id` is required in the types and optional in the host. Uncertain which is meant.

### Checked and holding

- The header is generated by every build, and the API version is checked at init.
- The core has no callbacks.
- The C client parses no content.
- The asset cache is keyed by digest.
- The suite budget does not count builds.
- Every other D- and B- id cited in code exists.
- The arithmetic and limits stated in `scripts/dig.sh`, `scripts/env.sh`, `scripts/frames.sh` and `.config/nextest.toml` match content.
- The code line references in the avatar `DESIGN.md` are current.


