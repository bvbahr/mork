# Overarching review 7 (main at f2259a0, 2026-12-09)

Reviewer: pi, openai-codex/gpt-6.2-astra, read-only, from the brief in the lead's scratchpad. Its findings follow as written; the lead checked findings 1, 3 and 6 against the code, and applied every one (below). No call for the owner.

1. **The validation decision gives the wrong C API error for invalid content on disk.** `.work/decisions/D-P47MGYQK4IQPVQZO-*.md:26` says entry points map *any* validation error to `BadArgument`. That is correct for a caller-supplied `MorkConfig` (`capi/src/state.rs:544`), but not for `mork_core_load_settings` or `mork_core_load_ui`: those distinguish a bad argument from bad content and return the latter’s reason in `why` (`capi/src/ffi.rs:139–153,178–197`). **The decision is wrong.** Following it would turn an actionable content error into apparent caller misuse.  
   **Record fix — replace line 26:** “Validation of a config supplied by the C caller maps an error to `MorkResult::BadArgument`. An entry point loading invalid content from disk returns `MorkResult::BadContent` and writes the reason to `why`.”

2. **The platform-facts decision and its player-folder work order specify different path contracts.** `.work/decisions/D-GFA2WEPZTFD5MWA7-*.md:25–27` says text crosses as `MorkText`; `.work/backlog/B-RCQIGM2YOETPSGQH-*.md:17–20` specifies a caller-sized path buffer. These are not interchangeable: `MorkText` has 256 bytes (`capi/src/settings.rs:29,104–105`), whereas the existing known-servers path call checks the capacity actually lent and never returns a truncated path (`capi/src/ffi.rs:384–392,403–409`). **The decision is overbroad; the work order follows the right precedent.**  
   **Record fix:** “A bounded label such as a timing name or clock crosses in a `MorkText` the client lends. A filesystem path is written whole to a caller-supplied buffer and capacity, as in `mork_core_known_servers`; insufficient capacity is an error. A count crosses as a header constant asserted against the core.”

3. **Block validation depends on the punctuation of another validator’s English message.** `core/src/content/blocks.rs:64–69` translates numeric IDs back to authored keys by replacing `"block {id} "`. `core/src/world/block.rs:90–98` emits both `"block {id} is opaque"` and `"block {id}'s emission …"`. Only the first matches. Thus an excessive emission reports a numeric ID rather than the offending content key. The test checks the key for an opaque emitter, but only checks `is_err()` for excessive emission (`core/src/content/blocks.rs:124–132`). **The code is wrong:** the caller owns the identifying prefix under `.work/decisions/D-P47MGYQK4IQPVQZO-*.md:20`, and should not have to parse prose to supply it.  
   **Backlog — “Name an invalid block at the boundary that knows its key.”** Have the per-block check return the local reason; let the content caller add the key and the table caller add the ID. Assert the key for both emission failures.

4. **The clock-label decision still delegates a settled choice to the wrong item.** `.work/decisions/D-NBONQOCRU2UWE2FN-*.md:30` assigns B-3NCM a choice between testing duplicate labels and giving the label one owner. `.work/decisions/D-GFA2WEPZTFD5MWA7-*.md:25–33` has settled that choice, and `.work/backlog/B-3NCM2M2I7ER7NRNT-*.md:14` explicitly transfers the label to B-P4VG. **D-NBON’s last sentence is wrong now**, even though the implementation is still pending. A test preserving the copies would no longer implement the decision.  
   **Record fix:** “Rust and C each read the thread CPU clock through their own platform layer. The reading is a forced copy; the label is not. B-P4VGVR7UAOKN7D52 moves the label to the core under D-GFA2WEPZTFD5MWA7; B-3NCM2M2I7ER7NRNT changes which scopes use that clock.”

5. **The old validator names are gone from content checks, but three parts of the accepted shape are not consistently applied.** The relevant rule is `.work/decisions/D-P47MGYQK4IQPVQZO-*.md:20–22`; the following are code mismatches, not reasons to rename unrelated runtime or test checks.  
   **Backlog — “Finish the validation shape inside content validators.”**
   - `core/src/content/ui.rs:69–75,124`: `UiLookContent` writes its parent’s `look.` prefix and its parent adds nothing. Return `first_window_px` and the other local field names; add `look.` at `self.look.validate()` so the external diagnostic stays unchanged.
   - `core/src/world/worldgen.rs:78–94` implements a second inclusive-range checker and formatter for the shape fields; `core/src/content/view.rs:137–139,148–150` does likewise for field of view and the near plane. Use the existing generic `between` (`core/src/content/mod.rs:98–105`) for these **inclusive** bounds. Keep genuinely open intervals and cross-field geometry distinct.
   - `core/src/content/assets.rs:32–41`, `core/src/content/view.rs:183–195` and `core/src/content/ui.rs:107–115` judge bare asset-pack names, viewpoint names and script paths inline. Give each its own free `validate_<noun>`; the three grammars are different and should stay different.

6. **The sim’s extent ceiling has two owners despite a live record saying it has one.** `.work/backlog/B-AIOMJ7QD6BYJOW3U-*.md:12–13` says one extent check owns the ceiling. `core/src/content/server.rs:298–301` checks both dimensions against `WORLD_HEIGHT_METRES` and then calls `ExtentContent::validate`, which checks the same ceiling again (`core/src/content/reach.rs:25–28`). **The duplicate upper bound is wrong.** The sim has a stricter *lower* bound; it does not have a different upper bound. The work order also sends its reader to the retired `ExtentContent::check` and `check_for_tick`.  
   **Exact amendment to B-AIOM:** “`ExtentContent::validate` owns the shared extent ceiling. In `ServerContent::validate`, delegate that ceiling and enforce only the sim-specific minima and step requirement. The local `reach` to review is in `MorkHabitus::validate_against_tick` and `look_from`.”

7. **Three live work orders still give instructions their own later evidence contradicts.** The records are wrong in each case; the fixes replace text rather than adding another qualification, as `PILLARS.md:45–47` requires.

   | Wrong instruction | Evidence and replacement |
   |---|---|
   | `.work/backlog/B-2FX4KSGVN4YCPKWC-*.md:14`: the sim’s waits are bounded by `load_overruns`. | `server/tests/support/mod.rs:659–665,688–689` distinguishes overdue loads from skipped periods and does not bound individual lock waits. Replace with: “Read tick busy p99 on the sim thread’s CPU. `load_overruns` counts loads unfinished when due; `missed_ticks` counts skipped periods. Neither bounds an individual lock wait.” |
   | `.work/backlog/B-TGJ3WLXDKC3CF33B-*.md:16` still says “content packs or asset packs differ” is true and instructs the coder to pick one. | Line 17 and `core/src/announcement.rs:143–151` establish the third case: identical packs, different structural schema. **Delete line 16.** Line 17 already gives the complete instruction and test. |
   | `.work/backlog/B-KXSFEIW642UCFZTV-*.md:6,12–14` still asks for open-ended play and says keys-stop will supply it *once it merges*. | `client/src/window_main.c:226–231,515` and `client/src/visit.c:315–318` already keep the played visit. Title: “Play starts in the player’s eyes, not on the camera path.” Replace the notes with: “Open-ended play is on main. Remaining: start play in the player’s eyes and keep the fly-through behind a scenario/shot flag. B-POK4PYL5G3AJ7QF2 is related.” |

**Review-record limitation:** `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:149` records review 6 as applied, but the named report, `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-09.md`, ends after finding 10 and has no **Applied** section to verify. I checked the cited main-tree evidence rather than treating that status line as proof. I did not establish an exhaustive all-history B/D/L reference census; “merged from” IDs in the surviving items are provenance, not live dependencies. Nothing was run, built, edited or committed.

## Applied

- F1: D-P47MGYQK4IQPVQZO's C API bullet: a caller's config is BadArgument, content loaded from disk is BadContent with the reason in why.
- F2: D-GFA2WEPZTFD5MWA7: a bounded label crosses in a MorkText, a path whole into a caller's buffer and capacity.
- F3: backlog B-UTNSYI7UAKWH5JEE.
- F4: D-NBONQOCRU2UWE2FN's last sentence; B-P4VGVR7UAOKN7D52's note shortened to match.
- F5: backlog B-JBYTBGQYNZ6XL2LA.
- F6: B-AIOMJ7QD6BYJOW3U noted, and its retired names updated.
- F7: B-2FX4KSGVN4YCPKWC, B-TGJ3WLXDKC3CF33B and B-KXSFEIW642UCFZTV rewritten as given.
- The limitation: review 6's report had no Applied section; its fixes were merged as 36b5990 (task/review-6-fixes), and the section is added there now.
