# Overarching review 18 (2026-12-09)

Range ffb7155..bd5ead20: review 17's fixes, task/shot-display, task/structural-split, task/prune-unknown.
Reviewer: openai-codex/gpt-6.2-astra through pi (read-only); each finding checked by a Fable verify
against main. All seven hold; none was already recorded or fixed by a branch in flight.

## Findings

1. **prune-builds reads a failed lookup as absence.** dash's `[ -e ]`, `[ -d ]` and `[ -L ]` are
   false on any error, so an unreadable entry under a searchable folder reads as gone, against
   D-KMHXC6H3SEWTS7QP. Low weight: the build host mounts nothing. **The code is wrong** →
   B-OEN3T3IUT2PGAZC3 (p3), to land before any unattended `--remove`.
2. **A shot or ui-screen on a display that draws in software passes as a measurement.** Only frame
   runs check what drew, against D-NBONQOCRU2UWE2FN. **The code is wrong** → B-LUZWIX56M2TJTF5F
   (p2), after task/measure-gate.
3. **bundle-run.sh waits for quiet before a drawn run checks its display**, so a missing display
   can end void instead of refused; and 4. **pitch.sh never checks its display**, drawing in
   software unasked. **The code is wrong** → one item, B-O3PMNQODPBSEHZOK (p3), after
   task/measure-gate.
5. **`mise run shot` saves to the host-wide build root**, so two worktrees overwrite each other's
   shot. **The code is wrong** → B-WDALCXVYC2XSZPD5 (p3).
6. **L-VZFRS2LFXK5QTIMU blamed a different build key** for a script run outside mise; the key is
   the same and the root differs. **The learning was wrong**; fixed directly.
7. **B-Y4FBBL5DY2JOV4WV spoke of content-sets and structural-split as future.** **The note was
   stale**; fixed directly.

## For the owner

Nothing new. Finding 1 bears on the open prune-builds sheet only as "land B-OEN3 first".
