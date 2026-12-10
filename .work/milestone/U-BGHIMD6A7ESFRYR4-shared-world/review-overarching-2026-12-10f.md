# Overarching review 28 (2026-12-10), range e42e3894..a43f9a41

Run by a fresh reviewer agent (pi timing out on this host) on main at a43f9a41; findings below as it gave them, then what the lead did with each.

## Dispositions
1–6, 8, 9 and 11: direct fixes (6 a backlog note), applied on branch review-28-fixes and merged with it. The owner calls they touch (hello-patience, pillar-fallback, box-size) stay on their sheets.
7. glow-draw narrowed to the C API on its branch (167c09d2); the light jobs' cost handed to task/glow-shade.
10. The judged run of the whole suite waits for an unloaded build host (three coders' suites hold its load at 12 to 30, which voids it); task/ci-margin carries the margin.
Process: twice now a parent slice has missed a merged child's Evidence line; the lead writes it at each merge.

## Findings

Review 27's fixes hold. I checked each one on main: the night PLAN/STATE kit tick and perf line, the What-exists table's symbols (`Kits`, `Characters::create`, `Remotes::entry_for`, `Remotes::advance`), the moved cone text, B-23DM folded into B-ZOND, avatar's near plane and first-person records, D-N6QU's new consequence, the four easing comments, B-AKJY and limits' Next. Finding 7 (the refresh-gate allowance) is still the owner's call.

# Overarching review 28 (2026-12-10), range e42e3894..a43f9a41

Eleven findings, most severe first.

### 1. slice/cache does not record content-fetch (or content-cache), and its Context says the client never fetches
- **Kind:** records vs records
- **Sides:**
  - `.work/slice/U-MXTSFWNDMKIC4E7Y-cache/PLAN.md:16-17`: `- [ ] 4. content-cache` and `- [ ] 5. content-fetch` are both unticked. But STATE:59 records task 4 merged at 694ac49c, and task 5 merged at 98427bad (held for hello-patience).
  - cache `STATE.md` Evidence has no task 5 line. Its perf line ("join time cached and fetched, bytes per fetch, server block growth", Harvest :73) lives only in the task's STATE.
  - `STATE.md:29`: "The client never fetches content yet (task 5) … a server of other content is declined". The code now fetches (`core/src/net/client.rs`).
  - `STATE.md:28`: "Shared files are the five `SharedFile`s". The payload is now seven files, items.json last (content-fetch Evidence).
- **Wrong side:** the slice records. This is review 27's finding 1 pattern again.
- **Fix:** tick steps 4 and 5 with their merges and CI runs, plus the hold. Add a task 5 Evidence line with its perf figures (55.5 / 15.3 ms join, 5,213 B a fetch, block +payload+24 B, parses 0.415 / 0.309 ms). Rewrite :28-29 to cue `SharedFile` rather than count it.
- **Disposition:** direct fix.

### 2. Night STATE carries no line for task/glow; the milestone is silent on spawn-standing
- **Kind:** records vs records
- **Sides:**
  - task/glow was merged at 716e4523 and closed at fe5a390b. Its STATE, with the rob1 mesh-job A/B (ten runs plus four), the light-job cost and the CI run, was deleted at close (`git show 93c50126:.work/task/U-5DWCWPASYBQVMSTS-glow/STATE.md`).
  - Night `STATE.md` Evidence still holds only tasks 1 and 2. Only the job cost survives, in glow-draw's Evidence.
  - task/spawn-standing (U-Z3VAZUHHATLVFN25) is a direct child of shared-world. It was merged at 743e76eb and is held, but the milestone `STATE.md` log stops at 2026-12-09.
- **Wrong side:** the parents' records.
- **Fix:**
  - Add a night Evidence line for task 3's core half: the merge, CI 48503730947, the A/B judged inside the layout swing (L-OKVYIDJNZLCOUX5O), and the job cost carried on.
  - Add a milestone log line for spawn-standing's merge and hold.
  - Consider a finalize checklist step, "parent Evidence line written", since this is the second review in a row to find it missing.
- **Disposition:** direct fix (and a process item for the lead).

### 3. The join's deadlines and `capacity.joins_in_flight`'s docs disagree with the code; D-KYR4's bound is wrong
- **Kind:** code vs docs/records
- **Sides:**
  - **The code** (`server/src/session.rs:38-53`, `server/src/server.rs:213`): the permit is taken at accept and held through establishment, the hello and the announcement (`content_patience_ms`), then the content stage (another `content_patience_ms`), then `seat_asked` (`join_patience_ms`), then the decline's send (`DECLINE_PATIENCE`). It is dropped only after `join` returns.
  - **`core/src/content/server.rs:190-194`:** `joins_in_flight` is "Connections that may be between the announcement and their admission … until one of them is admitted, declined or out of `content_patience_ms`". In fact it is from arrival, and `join_patience_ms` also bounds it.
  - **D-KYR4DJWGXA6T6D4N Consequences:** "A stalled connection holds its place for at most two patiences". In fact the bound is two content patiences, plus `join_patience_ms`, plus 2 s. Its title, "One patience bounds a connection's whole join", is also untrue: the welcome is unbounded (B-ZTT7WJAHJWZYXC5T), and `join_patience_ms` bounds the seat wait.
  - **`MIN_CONTENT_PATIENCE_MS`'s reason (:34-35)** covers only "a fetch … and a load", though the patience now also covers the hello.
  - **cache `DESIGN.md:457-465` and `PLAN.md:192-193`:** both still say "from Announce" and "between Announce and admission".
- **Wrong side:** the docs and the decision. Whether `content_patience_ms` keeps its name while bounding the hello is the open hello-patience call.
- **Fix:** reword the `joins_in_flight` doc and D-KYR4's consequence to the real bound. Have the cache DESIGN/PLAN cue D-KYR4. Add the name to the hello-patience question.
- **Disposition:** direct fix (the factual text); owner call (the name, already on drive-calls/2026-12-10-spawn-fetch).

### 4. D-2A5W's amendment says a spawn never lands in solid ground; the pillar fallback does
- **Kind:** code vs records
- **Sides:**
  - **D-2A5WZM4ZFZPHHUAU Consequences:** "it never lands in solid ground nor falls to its first footing".
  - **`core/src/movement.rs#stand` (doc, :276-278) and `server/src/actors.rs#spawn_state`:** where no covered column has room, the actor stands "on the world's floor … whatever is there".
  - **The tests confirm it:** `a_pillar_to_the_top_of_the_world_by_a_spawn_puts_the_player_on_the_world_s_floor` expects `MIN_Y`.
  - **spawn-standing's own Harvest:** "stuck in rock".
  - Also, D-2A5W's ref `ChunkStore::topmost_below` is not what `spawn_state` calls; it calls `seed_top` and `topmost_below_seeded`.
- **Wrong side:** the decision (it overclaims while pillar-fallback is open).
- **Fix:** qualify the sentence ("except where no covered column has room: the world's floor, pending pillar-fallback"). Point the ref at `topmost_below_seeded`.
- **Disposition:** direct fix; the behaviour is the owner's call.

### 5. Night DESIGN Part 3 describes a smaller actor box than glow built, and cites dead line numbers
- **Kind:** docs vs code
- **The box:**
  - `DESIGN.md:239`/`:243` say a grid's or actor light's job "reads at most the 27 chunk slots and nine columns a mesh job reads … the same reads".
  - `core/src/world/light.rs:407-412`: `ACTOR_BOX_SIDE` = 9 + 28 = 37, so `ACTOR_BOX_CHUNKS` is 4³ = 64 and the columns 16 (`EDGE` 16). Each light job can pin 64 slots, and up to `LIGHT_SLOTS` = 31 jobs are out. Part 3 gives no reserve reasoning for that, though Part 4 does for cones.
  - `:416`: "31 × 33 × 31 for the base set's body". The code sizes 37³ for `MAX_BODY_METRES`.
  - `:241`: "for each actor it draws". The code covers each actor the frame tells of (`replica/lights.rs`).
- **Dead line refs** (light.rs and replica.rs moved in range):
  - `light.rs:121–142` is now `Flood::new`.
  - `replica.rs:1698–1745`, `1707–1712` and `1747–1760`.
  - `session.rs:390, 766`.
- **Copied numbers:** "96 m by 48 m" (:36, :254) is a content value.
- **Wrong side:** the DESIGN. glow-draw and glow-shade are built from it.
- **Fix:** cue `ACTOR_BOX_SIDE`/`ACTOR_BOX_CHUNKS`, and state whether pinned slots need a reserve. Replace the line refs with symbols and drop the copied numbers. Name the box-size call (drive-calls/2026-12-10-glow).
- **Disposition:** direct fix; box-size stays the owner's.

### 6. Perf gap: each worker's ActorBox adds about 0.8 MB of heap outside every footprint, unstated
- **Kind:** perf gap
- **Sides:**
  - `core/src/workers.rs:266,287` makes an `ActorBox::new()` per worker.
  - `light.rs:476-500`: 37³ = 50,653 voxels × (ids 2 + sources 4 + opaque 1 + light 1 + wave 4 + next 4 bytes), about 0.8 MB on the Rust heap.
  - B-YPZKNWQ6F4WOIWVI still says worker scratch is "about 2 MB".
  - glow's perf line covers CPU (the A/B, the job cost) and the session-block slots, but not this.
- **Wrong side:** the records (an unfiled gap).
- **Fix:** add a note to B-YPZK (ActorBox per worker, its size cued to `ACTOR_BOX_SIDE`, and the "about 2 MB" restated or dropped). glow-shade's memory line should state it.
- **Disposition:** backlog.

### 7. task/glow-draw and task/glow-shade both claim the drawing
- **Kind:** records vs records
- **Sides:**
  - glow-draw `STATE.md` success_criteria 2-4 (main, and its branch at 36b09ba4) still list the GPU mirror, the shaders, the never-darker test, shots and PLAN §3's perf line.
  - glow-shade (U-YDHYHDBS33R24GMJ) was opened with those same criteria, "split … as that unit stopped at the C API".
  - glow's job-cost carry sits in glow-draw's Evidence, though glow-shade's criterion 4 now owns the light jobs' worker share.
- **Wrong side:** glow-draw's STATE.
- **Fix:** narrow glow-draw's criteria to the C API and its heap and test. Move the job-cost Evidence line to glow-shade.
- **Disposition:** direct fix (the branch edits its own STATE; the lead moves the line on main).

### 8. The reference machine is named in three new records
- **Kind:** records vs PILLARS ("One reference machine")
- **Sides:**
  - L-OKVYIDJNZLCOUX5O: "On rob1, …". Its ref is `core/src/world/light.rs`, not the benchmark (`mesh_job::bench`).
  - limits `STATE.md` Plan: "the two defects rob1's trials found".
  - glow-draw `STATE.md` Evidence: "measures it on rob1".
- **Wrong side:** the records.
- **Fix:** say "the reference machine" in each, and repoint L-OKVY's ref.
- **Disposition:** direct fix.

### 9. One rule, a body's voxel extent from `MAX_BODY_METRES`, now stated three ways
- **Kind:** code vs code
- **Sides:**
  - `core/src/world/light.rs:398` derives `MAX_BODY_VOXELS` from `MAX_BODY_METRES`, with a const assert (glow).
  - `core/src/movement.rs#reach_columns` derives the columns from the radius (spawn-standing).
  - `server/src/actors.rs#spawn_state` hard-codes `const COVERED: usize = 81` ("four each way") with no derivation or assert. Correct today; it silently degrades if the bound moves.
- **Wrong side:** `COVERED` (PILLARS: a literal names what it is a limit of, and where two things must agree, a test says so).
- **Fix:** derive `COVERED` as a const from `MAX_BODY_METRES`/`VOXEL_METRES` (or from `MAX_BODY_VOXELS`), or assert it equals `(2·reach_columns(max)+1)²`.
- **Disposition:** direct fix (small code change) or backlog.

### 10. The suite's margin is nearly gone, and this review's judged run is due
- **Kind:** perf gap
- **Sides:**
  - CI's non-drawn steps: 103 of 105 s at glow's merge, 99 at content-fetch's, 89 at spawn-standing's.
  - Local `mise run test`: 116-117 of 120 s, unmeasured (spawn-standing Evidence).
  - PILLARS "The cycle stays lean": the whole suite is judged on the build host at each overarching review.
  - B-CL5LKDCO7HXV6JC7 / task/ci-margin is open.
- **Wrong side:** neither; the gap is tracked, but the judged run has to happen.
- **Fix:** the lead runs `mise run test --measured` at a43f9a41 and records it in this review's project-log line. task/ci-margin carries the margin.
- **Disposition:** backlog (already filed); the measured run is the lead's.

### 11. The cadence log does not say whether review fixes count as merges
- **Kind:** records vs AGENTS.md
- **Sides:**
  - Project `STATE.md`: "review 27's fixes merged (0233b8fe …)" carries no "merge n of 3".
  - The content-fetch line then calls itself "merge 3 of 3".
  - AGENTS.md: "each merge logs 'drive: merge n of 3 …'".
- **Wrong side:** the records or AGENTS.md. The count is defensible if fix merges don't count, but the rule doesn't say so.
- **Fix:** either note "(review fixes are not counted)" on that line, or have AGENTS.md's cadence bullet say which merges count.
- **Disposition:** direct fix (records); owner call if AGENTS.md changes.

**Not found:** the spawn change does not contradict the night or avatar slices' assumptions:
- a new player is grounded from its first word and waits standing for its chunks (D-4CXQJOFPTWSCCYRH, L-7CINCS33TQ3KCZU7);
- the scripted shots and frame runs were re-run standing;
- the avatar's landing is driven by support transitions, which a spawn no longer triggers.

The light slots match night Part 3 on their count (`LIGHT_SLOTS = MAX_ACTORS`), on tenancy and orphans, on whole publication and on withdrawal. The only gaps are the box size and the docs in findings 5 and 6.
