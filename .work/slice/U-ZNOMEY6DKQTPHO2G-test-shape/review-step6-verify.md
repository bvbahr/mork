**Verify of fix.patch against review-step6.md** (read-only, nothing built or run)

**Must**
- M1 fixed: `tools/harness/src/scenarios/mod.rs:65-69` refuses any `check failed:` line, with a planted log at `mod.rs:430-434`. The run is then recorded as broken and the day skips on that head.
- M2 fixed as ruled: `scripts/scenarios-daily.sh:69` stops on an unchanged `due`, `:90` on a round that kept no run, `:76` on `held:`. `ATTEMPTS = 3` is at `store.rs:~40`, applied at `store.rs:~678-687`. A void confirmation no longer repeats (`owes`, `store.rs:~640-648`).

**Should**
- S3 fixed: `each_phase` in `trials.json:19-33`, enforced at `mod.rs:~169-173`; the 1,000-tick check for stand, build and walk is at `server/tests/world.rs:~942-946`.
- S4 fixed: `mod.rs:76-78`.
- S5 fixed as ruled: `trials.json:45` adds `actors.gpu-share`, `resident` and `gpu-memory`; `:35` holds `stand.busiest` to the steady limit. The roof gap is recorded in PLAN risks and STATE Harvest.
- S6 fixed: no `cfg!(debug_assertions)` is left under `server/tests`. `world.rs:59` is 100 ms in every build; `world.generation` is at `trials.json:31-34` and `desk.full_tick.cpu` at `:21`.
- S7 fixed: one rule by unit, `compared_as` at `store.rs:~446-454`; `Spread::report` now prints microseconds (`test-support/src/wall.rs:~146-152`).
- S8 fixed: `clean()` requires references (`store.rs:163-174`), and `Owed::Held` asks for a pin.
- S9 fixed: `scripts/scenarios-store.sh:~48-54` commits the entry whether or not compare succeeds, and `Owed::Compare` picks it up.
- S10 fixed: `scenarios-store.sh pin` commits `anchors/`.
- S11 fixed: `record_at` (`store.rs:~315-321`) refuses a main-line run with changes and keeps `name` and `changes`. A clean build of a branch commit labelled main is still accepted.
- S12 fixed: the decision's ref is now `scripts/scenarios.sh`, and the duplicate Harvest line is gone.
- S13 fixed at the cited lines (STATE 72, 73, 116, 200; `store.rs` tests use `MACHINE`). STATE.md:53, 55, 57 and `scripts/trial.sh:12` still say "rob1"; they predate this step and were not cited.

**Nits**
- N14-N23 and N25 are fixed.
- N24 is partly fixed: `scripts/budget.sh:108` is still 107 characters.

**New findings**
- **Should: a breach or flag whose confirmation comes back void or broken is dropped silently.** `owes` treats any later entry with `confirms == id` as settling it, so nothing is escalated and nobody is told, and the cursor moves on. This also contradicts `DESIGN.md:362` ("A void rerun neither confirms nor clears… it is run again"), which the patch leaves beside its new "owed once whatever it comes to". Either answer `Held` for a confirmation that was not valid, or change line 362 and say who looks.
- Nit: `tried` (`store.rs:~677`) counts valid runs of head too, so its message "with no valid run" can be wrong.
- Nit: a main-line breach compared before any anchor exists owes no confirmation once one is pinned (`store.rs:~649-657`).
- Nit: `scenarios-store.sh pin` of the id already pinned fails on git's "nothing to commit".

**Is the merge safe before the reference machine's runs?**
Yes. The bounds removed were release-only, so they never ran in CI; every bound the debug suite held, it still holds. The tick, generation's 8 ms, the edit share, load overruns and missed ticks are all judged by the first `scenarios` run from `trials.json`. What goes unjudged on main is:
- the roof's rates, already unjudged since step 5 and now the owner's call;
- a release `world` deploy, which now asserts none of these bounds, so only `scenarios` or `scenario-world` judges them.

The store holds itself until an anchor is pinned, so no baseline forms against nothing in the meantime.
