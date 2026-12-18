# Plan

## Steps
- [x] DESIGN.md: the largest-view chain and the pane (the announced caps, the session sized for the player's view distance, where the choice is kept), reviewed; the owner's calls on one sheet. Tasks 1 and 2 need none and run beside it.
- [x] Tasks 1 and 2 merged to `agent2`
- [ ] Task 3's frame run on the reference machine, and the owner's ruling if it misses the budget
- [ ] Task 3 merged with the measured view, the reference machine's config carrying `MORK_VIEW_DISTANCE=128x48`
- [ ] Tasks 4, 5 and 6 merged to `agent2`; the pane on the demo server for the owner's play, with the client manual updated
- [ ] Finalize: the criteria against the evidence, the harvest, the perf line

## Children
Each a task under this slice, opened with `--from` its backlog item when it starts.

1. **task/trust-field** (B-FVALZ2VEDEBN2Q7K): the view clears `trust` when it leaves Trusting, with a C API test. Alone, small.
2. **task/causes-told** (B-A2YWMX5VSPGOS5YM, B-JPHANYAIHKHJXK7W): the replaced state, OtherContent and each KeyError kind get their content lines, each told apart by a test; the protocol decline names the server's build from the announcement. Alone.
3. **task/default-view** (B-B7RWPX6ZUJP6KEZQ): content/local's default to 128 by 96, coarse 72 and 96, then the view trial's frame run on the reference machine; with it, the measured view (DESIGN.md, Task 3): `--view-distance` and `MORK_VIEW_DISTANCE`, so the reference machine's measured runs keep 128 by 48 as host config. Alone; its measurement may wait for the machine; it does not merge without the measured view.
4. **task/largest-view** (B-QQYOWTSUQFIPT4P3): the announcement's per-client caps, content's offered view distances and coarse options with their load check, the session sized for the player's view distance within the caps, the client's budget (the larger of 2 GiB and 1/8 of system memory) and the GPU's limit, told to the player. After the design.
5. **task/view-settings** (B-DEKQMUPFJOOSGY5I): the pane, the fog options, the choice in the player's folder, a shorter choice taken within the open block and a longer one by leaving and joining again. After task 4, whose offers and sizing it reuses.
6. **task/interest-view**: `Join` carries the session's view distance, the server clamps it and ranks each client's actors within it, and `world.interest` goes; measured by `scenario-world`. After task 4, beside task 5.

## Verification
- Trust field: the C API test of the field through every state.
- Causes told: a test per cause that tells its line from the others'; a decline's detail naming the server's build.
- Default view: the reference machine's frame run (deploy), linked in Evidence; a measured scenario run there under the host's `MORK_VIEW_DISTANCE`, its join at 128 by 48 within budget.
- Interest view: the horde scenario's two players at different views told apart, and a `scenario-world` run on the reference machine.
- Largest view: the plan's module cases (the server, the budget and the GPU each binding, nothing fitting), a world scenario phase where a client clamped to a shorter server is refused nothing, and the decline's detail read in the server's log.
- Settings pane: a window UI scenario's shots of the pane changing the view distance, a longer pick's rejoin with the character where it stood, a restart keeping the choice, and the owner in play.
