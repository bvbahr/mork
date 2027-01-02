# Plan

## Steps
Each rung can be played, or shows a risk to be none. A rung's briefs are drawn from what the rung before it found.

- [ ] **0. What could stop it.** First four at once: the workspace; what the transport asks and which library gives it; a Blood program on CI's
  Windows; the drawn ground captured from today's client. Then four more: the ground made in Blood; the step over it, its 128-bit arithmetic
  first; a sim thread with a steady tick; the window that draws what was captured
- [ ] **1. Fly over the ground**: client alone, which loads and checks content, makes and draws the world around a camera, with houses, plants,
  light and sky. The houses are the first to give a made chunk its marks: until marks from generation are held to the Rust there, nothing that
  relies on them is merged. They stand without slates, doors and frames, which come with their finished look (rung 8). How the rung is cut, who
  owns what, and in which order: `blood/rung-1.md` on the shelf, reviewed 2027-01-02. The flight over bare ground comes first, as it can be flown
  before any house or plant is there
- [ ] **2. Two walk about**: server (its tick's rate read from content, where a constant stands in), keys and trust, join, content sent and cached, chunks, predicted walking and climbing over a link that loses
  packets, the others drawn as plain boxes until rung 5. With it the instruments: a load scenario that drives a Blood server, the server's stage
  times, the client's timing lines. The Rust's figures to compare with are the load run that merge 2b of task/base-on-facets is judged by. Beside it, as benches, the siege's dearest
  stages (stepping, keeping apart, the hordes' search), so that the tick's fate is known before the zombies are built
- [ ] **3. Change the world**: dig, build, lamps, carried light and beams, cracks, saving and coming back. No capture of today's client shows a
  crack, a beam or a carried light that moves, so a picture of each is taken before it is built
- [ ] **4. Zombies**: senses, walking straight, keeping apart, bashing, hordes, night. The hardest siege within the tick on the reference
  machine closes the rung
- [ ] **5. The rest of the client**: figures and their animation, what others hold, UI in Luau, settings, join and trust screens
- [ ] **6. Loose bodies**: an engine through the gate, Box3D first, then a crate to kick
- [ ] **7. The change on main**: the content and asset tools on the core in Blood, the measured runs, CI, the packages for Linux and Windows; the Rust goes, and the
  decisions it rests on are replaced with the owner's word. From here main is Blood, and the owner plays from it
- [ ] **8. What the Rust stopped short of**: the houses' finished look and the light, which come together (D-T6FSI57Y5MLYEZMS), from their
  branches, once the owner has answered their sheets; clothed persons, which first-step needs and no unit makes yet (milestone/own-art); and
  slice/prone from its second step on
- [ ] **9. The first game**: milestone/first-game's slices, in the order and by the criteria of its own plan, and before its wheels A1 to A3 and B2
  of milestone/vehicles, on the engine of rung 6. The owner plays each of its steps. It runs beside rung 8: only first-step waits for the houses
  and the clothed persons, and harm for prone

**What may start earlier.** Of the first game's slices only two steps need no world: persons-step of one-day, and goods-table of goods. They may
begin once rung 3 has the save, if a place is free. The rules' first step asks a rule in hearing, so it waits for rung 4, and reasons waits for it.
The steps with bodies wait for rung 4 too. All of it waits for the owner's word on the horde's night (STATE.md).

**The new ground in Rust** goes on beside rungs 0 to 2 in one place of the four: merges 3, 4 and 5 of task/base-on-facets, one after
the other.

## Reviews
The owner, 2027-01-02: "make sure to run reviews on all plans/designs prior to executing", "also make sure to review implementations"; and later that day: "agy,carbon,high via agent-herder for any and all reviews", "reviews are made on designs,plans,sheets and implementations". So no Claude subagent reviews any more, and a sheet is reviewed before the owner gets it.
- **Before a coder starts**, a fresh reviewer reads the design, plan or brief it works from against the code, and the findings are settled.
- **Before a branch is merged into `port/blood`**, a fresh reviewer who didn't write it reads the diff beside the Rust it replaces: that every rare
  case and every test of a rule is there or its absence explained, that each comparison can fail, that limits and tolerances were written before
  the figures, and that the figures are those of the logs. Then one round of mending, and the same reviewer checks it.
- **Every fifth merge**, an overarching review (the owner, 2027-01-02: "every 5 merges to the main branch, a overarching review is performed in
  order to catch system and documentation drift"). AGENTS.md says what it looks at. The lead's reading: merges into `port/blood` are counted too, by
  themselves, as the port lands there until rung 7. That count stands in the milestone's Next. In such a review the code is the Blood, the documents are the
  milestone's, and the Rust counts where the Blood claims to do as it does.
- **Before the owner plays a rung**, one review of the whole rung: whether the pieces fit, and what no piece owned.
- Reviewers count among the four agents that run at once.

## Children
Opened as each rung starts. Rung 0 runs under the milestone itself.

## Verification
- Criterion 1: the owner plays rungs 1 to 5; the scenario tests named for each rung pass.
- Criterion 2: the standing measured scenarios on the reference machine, driven by rung 2's instruments.
- Criterion 3: `git ls-files` of the game's folders lists no Rust, and its C files are named with their reason in the packages that use them.
- Criterion 4: the gate's tables, and the crate kicked about by two players.
- Criterion 5: milestone/first-game's own criteria, judged on the Blood build.
