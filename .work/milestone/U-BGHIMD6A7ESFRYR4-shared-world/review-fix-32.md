# Review of fix/review-32

One Must-class question is settled: the crash in finding 1 is fixed. No Must findings; four Should, five Nit. Nothing was built or run; line numbers on changed files are main's or worked out from the diff's hunks.

## 1. Key with no content held

**Fixed, and no other path reads null content.**
- `hand_event` no longer touches `app.host.content`.
- Code 0 returns false before the loop, so an unbound slot (code 0) is never chosen.
- `MORK_MAX_KIT_SLOTS` is 9 (`capi/src/settings.rs:40`), so the `uint8_t` loop is sound, and `kit_slot_keys` is a zero-padded `[u32; 9]` (`core/src/content/client.rs:257`), so reading all nine entries is safe.
- The other `app.host.content` readers are all gated:
  - `walk_step` (`walk.c:105`) dereferences only after `Connected && player.tick > 0`.
  - `play_step`'s `dig_step` runs only when `playing()`.
  - `place_camera` (`window_main.c:311`) needs `player.tick > 0`. That implies `visit.joined`, which bars Retry (`visit_can_retry`), so content cannot be released afterwards.
  - `hold_content` and `init` read content only after a successful load.
  - The headless client reads it only at `VISIT_LISTEN`.

**Should — the unit test does not prove what its header claims.** `client/src/kit_keys_test.c:1-3` says it checks a key "with no content held, as before a join and on the screens around it". It exercises a pure function that cannot take content; `hand_event` is not exercised at all.
- Failure scenario: someone restores an early-out in `hand_event` (say `if (slot >= app.host.content->kit_slots)` to silence the new stderr line). Every test passes and the crash is back.
- Fix: either word the header as what it is (the mapping needs no kit), or add the client-test visit the finding offered (a key-down on the connecting screen after a declined join).

**Nit — a key past the kit, pressed in play, now cancels a pending valid choice.** `walk_hand` overwrites (`walk.c:63-67`) and `walk_step` then drops it (`walk.c:105-109`).
- Scenario: kit of 4; "2" then "7" within one tick, or while inputs are skipped on `QueueFull`. The "2" is lost, where before "7" was ignored. Each such press also now prints the "past this world's kit" line to stderr.
- Probably acceptable; say so in a comment or keep the earlier valid choice.

**Nit — stale wording after the change.**
- `client/src/walk.h:96-98` says a choice past the kit "was made before the join or by a script"; it can now come from a key in play.
- Hand's `STATE.md:42` and `:59` still say the client "ignores a key past the joined kit (`kit_keys.c#kit_key_slot`)". That is task/hand's record, so it is for the lead to pass on.

## 2. Test-shape record edits

Step numbers were checked against test-shape `PLAN.md`; D-CBCY's Consequences edit, D-4DCU's Consequences edit, D-XZPK's two Consequences edits and D-N7G7's edit are true as written.

**Should — "from slice/test-shape's step 4b" is the wrong step for the network live bytes.** It appears in D-CBCY's Decision and in D-NQZO.
- Step 4b only turns the allocation tests' network floors into `report` lines (PLAN 4b; `DESIGN.md:131`).
- The figure enters `world` with step 5 (`scenario::world`, `DESIGN.md:301`), and "compared run to run" needs step 6's `compare`.
- Failure scenario: after 4b merges, a reader looks for the figure in `world` output or a baseline and finds neither.
- Fix: "asserted until step 4b, a printed figure from then, a `world` figure from step 5, compared from step 6".

**Should — D-XZPK's new Context sentence is false of D-XZPK itself.** It promises that every sentence an open step makes true names that step. These still read as today's fact with no step:
- Decision bullet 1: "Other wall readings are hang guards or printed figures" (steps 4 and 5).
- Decision bullets 3 to 5: results store, baseline, anchor, daily run (step 6).
- Decision bullet 6: "a test that starts a server says why" and the pinned target (steps 3 and 5).
- Consequences: "a free the code orders is asserted on the thread that does it" (step 4b; `load_fetched` does not exist on main), and the same clause in D-NQZO.
- Consequences: the pacer smoke check (step 4a).
- Failure scenario: the same as finding 2's, now with a sentence assuring the reader that unmarked sentences are current.
- Fix: use the review's other option. One line saying the Decision describes the state after step 6, with the inline cues as extras.

**Should — nothing removes these cues at the slice's close.** Seven decisions' sentences now cite "slice/test-shape's step N", and D-XZPK cites "its PLAN.md", which is deleted at finalize.
- The review's suggestion included "the slice's close then removes that line"; test-shape PLAN step 7 was not given that item.
- Failure scenario: after the close, durable records carry delivery state pointing at a document that no longer exists.
- Fix: add the removal to PLAN step 7 (the lead's edit).

**Nit — D-4DCU's Decision edit is ambiguous and slightly over-claims.**
- "the windows … still do" has no clear antecedent after "tests robustness, not this budget".
- "until steps 4 and 5 remove them" (also in D-RST3) passes over the "4a, then 6" entries, which hold in release until step 6, and the `players_limit` block, which this slice never removes.
- D-CBCY's own edit states the 4a/6 split correctly; the other two could match it.

**The three extra decisions.**
- D-N7G7: right. The store is step 6.
- D-RST3: right, bar the nit above.
- D-NQZO: wrong step, as above.

## 3. grid-gpu and B-5ZGZ citations

No findings on the five edited records. D-DM4O, night PLAN `:26` and `:124`, night DESIGN `:656` and `tracer-night.md` now cite D-U7L7SO3U36QOEKYE, and each sentence is true of that decision. B-5ZGZ now cites D-KYR4DJWGXA6T6D4N, which exists and is the join's patience.

**Nit — B-NQ3YZEI32CKFWL4S is still cited once.** `B-7YKVF46JR7RUJEPJ:14` says "came here from B-NQ3Y…". It is provenance, but the id is dangling; drop the id or keep it knowingly. The remaining B-WW25 mentions (night `STATE.md:44`, project `STATE.md:318`, older review reports) are history, as the review allowed.

## 4. README and B-VXML

No findings. Both README paths exist, and the note's claims match `keys.rs`, `client.rs:263-272` and the `KEYS` table.

## 5. Wall-time wording and `HANG_GUARD` in inputs.rs

No findings.
- All three waits are plain timeouts around events, so 60 s changes only how long a hang takes to fail, not what passes.
- `Duration` had no other use in the file; `mork_test_support::wall::HANG_GUARD` is already imported the same way in `night.rs:29`.
- The worst case of two slow waits in a row reaching nextest's 120 s is what the new `nextest.toml` comment now says.
- One thing I inferred rather than read: if the test content's idle timeout is 30 s (PLAN step 2), a server that never closes a breach now fails on the `assert_eq!` or "the session went on" rather than on the timeout's `expect`. It still fails, with a different message.

## 7. B-NN2IDHGQDW4H4W6O

No findings. `list_seen`, `draw_world`, `SG_COMPAREFUNC_LESS` (`terrain.c:322`) and night's task 7 (night-budget) all exist as cited.

## Not checked

- Nothing was compiled or run, so the C change building and `unit-test`'s count are unverified.
- I did not open `capi/src/state.rs` to confirm that `Connected` implies content held in the core; I relied on the review's reading and on `visit.c`.
- `scripts/wall-check.sh` was not read against the inputs.rs lines or the new `wall.rs` doc claim about shorter guards.
- `core/src/content/keys.rs`, `ui_test_main.c` and the `IDLE` guards were not opened.
- perf-hud's DESIGN revision and step-ease's Harvest line (findings 4 and 6, on other branches), and finding 8, are outside this branch.
- Record format was not validated the way `dev-proc check` would.
