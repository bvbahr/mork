# What night's tracer taught about the big picture

Slice/night's tracer (day, kit, glow: U-5RFBKF3TATFB4GUA, U-IYXAFHTWF2HGBZOM, U-5DWCWPASYBQVMSTS,
U-RPLKHXZCGF4SVGVI, U-YDHYHDBS33R24GMJ) is on main and on the demo server at 6737cff7.

- **The frame budget limits what we can build, and the GPU is what fills it.** The clock, the kit and the light jobs
  were cheap on the server, the wire and the workers. The picture was not: after the day sky alone, terrain sat at
  6.5 to 6.9 ms of its 7 ms share, and seven glowsticks in view crossed the GPU's 14 ms line. A light grid costs
  what it covers on screen, not how many lights it holds (L-QT67UVKE6JXLTGUE). Horde wants hundreds of actors in
  view at night, so making crowded light cheap on the GPU has to come before that milestone, not after it. Seven
  carriers came inside the budgets by drawing terrain nearest first (D-U7L7SO3U36QOEKYE); horde's crowds are still
  to be measured. Every later visual feature has to pay for its own cost.
- **The actor record has no spare byte** (36 B, MAX_ACTORS 31 at its floor, L-LV4XWVD3MPHJB3NI). Choosing the hand,
  item poses and horde's per-entity priorities all want per-actor state. The protocol needs a design decision on that
  before it needs more bytes, so nobody is left re-pinning the record one field at a time.
- **Content-first held.** Day length, the sky's phases, the glowstick and the spawn kit are all content, so the
  owner's "tunable in mods" was met with no code. That supports moddable's direction. "A new light item needs no code
  change" is still only true for point lights: the cone needs engine work first.
- **Never-darker can be checked.** CPU copies of the shader rules, held word for word to the GLSL, kept the picture
  honest without a GPU readback. The same approach, an oracle from the sim, is what the GPU check (task 5) and the
  zombie's light-aware perception will rely on.
- **Measuring dominates the cost of a change.** The gaps that mattered were smaller than run-to-run noise and code
  layout swing (L-OKVYIDJNZLCOUX5O, L-TREXIWCPV5R5QWPQ). So each perf claim needed interleaved runs on the
  reference machine, and access to that machine (the deploy lock) is now what holds work up (task/grid-gpu). Load
  from other agents on the build host made suite runs unreliable, which is why test-shape takes priority.
- **Plan by layers crossed, not by feature size.** Glow had to be split three ways (core, C API, shading), each part
  about the size of a task. A step that crosses core, C API, client and GPU is a slice in all but name.

**After the tracer:** Night shipped the flashlight and cone support (82a90e40). A new light of either shape now needs only content.
