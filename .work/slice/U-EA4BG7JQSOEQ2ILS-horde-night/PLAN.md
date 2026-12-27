# Plan

## Steps
- [x] 1. **A night to play, first.** The set `demo-horde-night`: a start on walkable ground after nightfall, four hordes with their homes on four sides of it, the scattered hordes beyond. It needs no code, so the owner can join it with main's client while the rest is built. Before it goes to main, the layout tests that hold `demo-hordes` hold this set too.
- [ ] 2. **The told frame.** The milestone's D256 told by the server: 254 zombies and the two players, by day and at night with a glowstick and a flashlight in view, on ground a zombie walks.
  - The zombies stand in the near framing's bands and do not hunt, since a hunting horde leaves the settled density within seconds. They do wander, each about its own place and too little to leave its band: a told actor that moves is carried over the ground by the client and one that stands is not, and no other run takes that cost for 254.
  - The gates of the client's own crowd look at that crowd alone, so these runs need their equal for told actors, in every frame of the window: all 256 drawn as the framed gate counts them, which is before what stands behind the eye is left out; the bands' shares of half, 30 and 20 per cent; four fifths of each band placed before the eye when the run begins; in every frame that share of each band past the nearest submitted to the graphics card (60 and 40 zombies), and nobody missing whose feet are on the picture. For the nearest band no least number submitted is asked: its zombies can walk out of view, so a passing run does not say how many of its 127 were in the picture; no fewer in motion than walk in the client's own near crowd, four fifths of it, counted by how far the client carries them over the ground and not by what they were told to do; and at night as many of the nearest band in the beam as the lit run asks.
  - The runs are judged by the limits of the near runs. They hold them (5fc980b6a), and join them in every full measured run (task/told-in-scenarios).
- [ ] 3. **A horde that has arrived.** B-P7NVUMM65PAO6QLC's figures, on main's ground. If arm's length does not hold the actors' 4 ms, the owner is asked what the night owes there, with the figures and the cures at hand.
- [ ] 4. **The figures together.** The whole load scenario once, and the frame runs once, on the commit the slice ends on.
- [ ] 5. **The owner's verdict**, after playing it with a second player while it is still night there.

## Verification
What would disprove each, written before any run:
- Criterion 1: a limit of D-CBCY4M2MH23FPM7A missed in any of step 2's runs, each as it is stated there: the graphics card's and the main thread's at p99, one system's 3 ms in every frame. A window in which one frame misses a gate of step 2 is no answer, however fast it was.
- Criterion 2: a client that ends unsound, a picture of the night without a horde in it, or a server that, while the two play, counts no live zombie in the far tier, or no more folded zombies than the four near hordes hold together. The server counts folded zombies, not hordes, and a horde may be part folded and part out; so only a count above those four hordes' 240 shows that hordes lie folded beyond them.
- Criterion 3: a failed check in the log of the whole scenario.
- Criterion 4: a verdict that does not say which build and set were played, that it was night, that two players were in it with their lights, and which hordes they met. What the scripted players saw is kept apart from it.
- The slice does not close on step 3 unanswered: either arm's length holds, or the owner's ruling on it is in the Evidence.
