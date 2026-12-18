# Plan

## Steps
- [x] DESIGN.md: the largest-view chain and the pane (the announced caps, the session sized for the player's view distance, where the choice is kept), reviewed; the owner's calls on one sheet. Tasks 1 and 2 need none and run beside it.
- [x] Tasks 1 and 2 merged to `agent2`
- [ ] Task 3's frame run on the reference machine, and the owner's ruling if it misses the budget
- [ ] Task 3 merged with the measured view, selected by deploy and the suite; the owner's ruling on which world-scenario joins the join budget judges
- [ ] Tasks 4, 5 and 6 merged to `agent2`; the pane on the demo server for the owner's play, with the client manual updated
- [ ] Finalize: the criteria against the evidence, the harvest, the perf line

## Children
Each a task under this slice, opened with `--from` its backlog item when it starts.

1. **task/trust-field** (B-FVALZ2VEDEBN2Q7K): the view clears `trust` when it leaves Trusting, with a C API test. Alone, small.
2. **task/causes-told** (B-A2YWMX5VSPGOS5YM, B-JPHANYAIHKHJXK7W): the replaced state, OtherContent and each KeyError kind get their content lines, each told apart by a test; the protocol decline names the server's build from the announcement. Alone.
3. **task/default-view** (B-B7RWPX6ZUJP6KEZQ): content/local's default to 128 by 96, coarse 72 and 96, then the default's frame run on the reference machine, `mise run deploy <unit> frame-unsynced trial-view-128-up-96` (the view trial's rungs are all 48 m up and down, so they do not measure it); with it, the measured view (DESIGN.md, Task 3): the old statement kept as `content/measured/reference-machine.ts` and compiled into a tree of its own, which `scripts/deploy.sh` and `scripts/test.sh` select explicitly (archives, playtests and sizes keep the shipped tree), so the reference machine's measured runs and the suite's `test` set keep 128 by 48 with coarse from 48 and 96 m, and a measuring run under `MORK_DEPLOY_TARGET` from a bundle of the shipped tree is refused. Alone; its measurement may wait for the machine; it does not merge without the measured view.
4. **task/largest-view** (B-QQYOWTSUQFIPT4P3): the announcement's per-client caps, content's offered view distances and coarse options with their load check, the session sized for the player's view distance within the caps, the client's budget (the larger of 2 GiB and 1/8 of system memory) and the GPU's limit, told to the player. After the design.
5. **task/view-settings** (B-DEKQMUPFJOOSGY5I): the pane, the fog options, the choice in the player's folder, a shorter choice taken within the open block and a longer one by leaving and joining again. After task 4, whose offers and sizing it reuses.
6. **task/interest-view**: `Join` carries the session's view distance, the server clamps it and ranks each client's actors within it, and `world.interest` goes; scripted clients join with their declared view; measured by `scenario-world`, the anchor kept until an eligible run. After task 4 and after slice told's gate has closed on today's interest, beside task 5.

## Verification
- Trust field: the C API test of the field through every state.
- Causes told: a test per cause that tells its line from the others'; a decline's detail naming the server's build.
- Default view: the shipped default's frame run on the reference machine, `frame-unsynced trial-view-128-up-96` (deploy), linked in Evidence; a measured scenario run there from a deploy's bundle of the measured tree, its viewer's join at 128 by 48 within budget; the refusal under `MORK_DEPLOY_TARGET` and an archive's shipped tree, tested; CI's `world::viewer` within its pinned 19.8 s, its view asserted.
- Interest view: the horde scenario's new phase, two players at different views told apart around a held zombie, its first proof unchanged; the short crowd's seats kept at 40×24 by the server; a `scenario-world` run on the reference machine, its downlinks, sending policy and R128 tick recorded apart.
- Largest view: the plan's module cases (the server, the budget and the GPU each binding, nothing fitting), a world scenario phase where a client clamped to a shorter server is refused nothing, and the decline's detail read in the server's log; the shipped offers' session block, store and join on the reference machine, `frame-unsynced trial-view-shipped` (deploy).
- Settings pane: a window UI scenario's shots of the pane changing the view distance, a longer pick's rejoin with the character where it stood, a restart keeping the choice, and the owner in play.
