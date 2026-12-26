---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - A settings pane in the client changes the view distance, coarse steps and fog while playing, within the server's announced view distance; the choice is kept in the player's folder and survives a restart (B-DEKQMUPFJOOSGY5I)
  - A client whose memory budget cannot hold the server's view distance joins at the largest view distance that fits and tells the player, instead of being declined or running out of memory (B-QQYOWTSUQFIPT4P3)
  - The base content's default view is 128 m by 96 m, coarse from 72 and 96 m, fog ending at the view's edge, and the view trial's frame run on the reference machine holds the frame budget at it, or the owner rules on the difference (B-B7RWPX6ZUJP6KEZQ)
  - A replaced session, content other than the announced world's, and each cause of an unusable key reach the player as their own content line, each told apart by a test; a join declined for another protocol names the server's build (B-A2YWMX5VSPGOS5YM, B-JPHANYAIHKHJXK7W)
  - MorkView.trust is none whenever the state is neither Trusting nor Untrusted, held by a C API test (B-FVALZ2VEDEBN2Q7K)
---

# slice/view-and-join

## Purpose
A player plays at the view their machine carries and is told why a join failed: they set the view while playing, a client that cannot hold the server's view joins at the largest it can, the default is the one the owner chose for a laptop, and a failed or ended join names its cause and what to do (the owner, 2026-12-17, from the laptop view playtest and the backlog).

## Scope
In (the owner, 2026-12-17: backlog items B-FVALZ2VEDEBN2Q7K, B-A2YWMX5VSPGOS5YM, B-JPHANYAIHKHJXK7W, B-B7RWPX6ZUJP6KEZQ, B-DEKQMUPFJOOSGY5I and B-QQYOWTSUQFIPT4P3, each opened as a task here when it starts):
- the trust field's life: `MorkView.trust` set only while the key question is open;
- the causes told: a replaced session, other content and each unusable key their own player-facing line in content, and the protocol decline naming the server's build;
- the base content's default view at 128 m by 96 m, measured against the frame budget before it ships;
- the largest view that fits: the announcement carries the server's per-client caps, the session is sized for a view distance within them, and a client whose budget cannot hold the server's view distance asks for the largest that fits and says so;
- the view settings pane: view distance, coarse steps and fog changed while playing, within the server's view distance, kept in the player's folder.

Out:
- the coarse-terrain switch (B-WLDBTHNRB6N3SHT3, after ramps) and terrain's look at a distance: the pane sets the coarse steps content already has;
- other client settings (keys, audio, brightness): each its own item when asked for;
- the decline texts' final wording, which stays the owner's (content/local/declines.ts);
- budgets: a default past the frame budget goes to the owner, never moves the budget here.

## Context & constraints
- Since view-once (U-ABCF2SPWUTEW6RF3), the view distance and fog are stated once, in metres, in content (`content/lib/view_distance.ts`), and the join log and profile name them; the pane and the default change that one statement's values.
- Pools are frozen per block (D-PSG42SGCEEZ762OS): a view larger than the session was sized for needs a new session block; a smaller one fits. The largest-view chain and the pane meet here, so the pane follows largest-view.
- D-VJ4AJBXXRDPTBKNA and D-CBCY4M2MH23FPM7A promise the largest view that fits; the frame budget is set at 128 by 48 (D-CBCY4M2MH23FPM7A), so the 96 m default is measured on the reference machine (`mise run deploy <unit> scenarios`, the view trial) first.
- D-WKXBE4UQWRSC7MZS asks a decline for the detail that lets a player find its cause, and D-AJ7XTDFRVXWW5TVH a client that did not start to say why in content's words; D-WBK5FRXWG7ZVCJJW keeps one word for one thing.
- D-PGXHPDFUMPM7NPDX holds the trust screens and the key question the trust field follows.
- D-KFVSEX4SLQPSYIIH: the client says where it looks from and the core decides which chunks to hold and sizes the session against the view distance, so a chosen view is the core's to size.
- D-4Y4EBIKXBMFBDA77 and D-4AKEMTYWHOHIXSMO: per-client caps in the announcement change the wire, its digest and its golden pin.
- D-ECQHIVSISCPWTPCY: how the view trial reads a void run, for the default's measurement.
- Content holds the values and the words (PILLARS.md): every new player-facing line is content, every new setting a content default.
- Pull rule (AGENTS.md): the owner asked for this slice, so it runs beside the frontier as its own work.


## Next
task/interest-view (PLAN.md, 6), the one task never opened: whom a client is told of follows its own view distance, as the owner ruled on 2026-12-18, in place of `world.interest`. It changes the join and the horde's figures, so it is opened once slice/horde-night has taken its own. Then the slice's finalize. The pane is done (the owner, 2026-12-26: fine as it is).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-18 lead's merge review (astra, drive-calls/agent2-merge/delta-review.md): design findings for this slice before it builds: a 0 m announcement gives a 0 m fog end and far plane (define the minimum view, test zero); size for the largest page count across coarse options, not the finest; a per-buffer SSBO limit is not GPU capacity (six buffers); causes-told's scope, constraints and Next are placeholders
- 2026-12-18 the owner's rulings (sheet view-and-join): a longer view distance is had by leaving and joining again, the session sized for the pick, unless that proved unfeasible (it did not: DESIGN.md, task 5, The rejoin); the client's memory budget is the larger of 2 GiB and 1/8 of system memory; the base set's server sees the largest offer; the offers are 64×48, 96×64, 128×96 (the default), 160×96 and 184×96 m; a protocol decline's server build stays in the log, not on screen; a replaced client's screen offers quit only, no rejoin; task/causes-told's new lines stand as written, which closed that task
- 2026-12-18 the owner's ruling (sheet view-and-join, budget-on-reference): the 1/8 share holds on the reference machine too, 4 GiB there
- 2026-12-18 the owner's rulings (sheet view-and-join, after task default-view's runs: 128×96 joins in 5.7 s against 5 s, 128×64 in 3.9 to 4.3 s): the shipped default is 128×96, while the reference machine keeps measuring at the settings it used before (128×48), its configuration host-specific; the rejoin stays, the join budget holding for the first join at the configured view only; actor interest follows each session's view distance
- 2026-12-18 2026-12-18 task default-view (U-M7BYMJOWAFPI6CPZ) delivered on agent2-default-view: shipped default 128×96, measured view 128×48 for the suite, the reference machine and CI's drawn scenarios; CI 50224453587 green, counted suite 111 of 151 s; merges after review 69
