# Plan

## Steps
Each rung can be played, or shows a risk to be none. Rungs 1 to 3 are drawn from the first round's findings before they start.

- [ ] **0. What could stop it** (first round, four at once): the ground made in Blood and compared with the Rust; the step over the ground and its
  time; a window that draws mork's ground with mork's shaders; the transport and a sim thread with a steady tick
- [ ] **1. Fly over the ground**: client alone, making and drawing the world around a camera, with light and sky
- [ ] **2. Two walk about**: server, join, chunks, predicted walking and climbing, with a link that loses packets; Windows tried
- [ ] **3. Change the world**: dig, build, doors, lamps, cracks, saving and coming back
- [ ] **4. Others are there**: bodies drawn and animated, what others hold, sounds
- [ ] **5. Zombies**: senses, ways, bashing, hordes, night; the siege's time in the tick
- [ ] **6. The rest of the client**: UI in Luau, settings, map, join screens
- [ ] **7. Loose bodies**: Box3D through the gate, then a crate to kick
- [ ] **8. The change on main**: the measured runs, CI, tools; the Rust goes, and the decisions it rests on are replaced with the owner's word

## Children
Opened as each rung starts. The first round runs under the milestone itself.

## Verification
- Criterion 1: the owner plays rungs 1 to 6; the scenario tests named for each rung pass.
- Criterion 2: the standing measured scenarios on the reference machine, against the Rust's last figures.
- Criterion 3: `git ls-files` of the game's folders lists no Rust, and its C files are named with their reason in the packages that use them.
- Criterion 4: the gate's tables, and the crate kicked about by two players.
