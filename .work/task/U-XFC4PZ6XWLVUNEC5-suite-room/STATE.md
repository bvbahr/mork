---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The suite's counted run on the measuring host takes at least 15 s less than the 157 s of 298d1ee0a, on the same tests or ones that cover the same.
  - 'Every check the suite made at 298d1ee0a is still made in it: none is dropped, ignored or moved out, and nav''s tests run.'
  - Each test that was made smaller is named with what it no longer covers and why that cannot fail alone, and a reviewer has gone over that list.
---

# task/suite-room

## Purpose
The suite's counted run is one second under its limit, and what comes next in this milestone brings tests. This wins the room for them.

## Scope
In: what the tests cost, their fixtures, and the load of the content if that turns out to be what small tests spend their time on.
Out: the limit (158 s, the owner's), dropping or moving checks, nextest's groups unless four cores prove another number faster.

## Context & constraints
The counted run of 298d1ee0a on the measuring host took 157 s of 158 (D-4DCUEZRCVRYPM5K4), with 2.4 % of the machine used by others. The next steps here and own-art's moving zombie each bring tests, so the next counted run would fail, and with it every merge behind it. That decision says what to do: make tests cheaper, do not raise the limit.

Where the 157 s go: Rust tests 84 s (416 test-seconds on six places, so the sum bounds them and not the longest), window ui 21 s, integrate 10 s, measurement glue 7 s, the client's steps some 32 s together. By test: the shelf's `briefs/suite-room-times.txt`.

Where the 416 test-seconds go:
- mork-server's own 632 tests, 118 s. Half of them take under 0.1 s, a quarter 0.1 to 0.2 s. Each test has a process of its own (D-WAITJHUJJGGWCIPM) and loads the compiled content again; whether that load is the cost is to be measured first.
- mork-server::allocation 46 s, 35 of them in one test.
- nav's tests 39 s. No kind of the base game routes, and the owner had them kept and run (D-4CAVBY52XNUR55NB): they get cheaper, they are not dropped.
- the mesher's sloped tests 26 s, four of which take 22 s.

What waits for the room besides this milestone's own steps: task/map-squares, 2 to 3 s of the run; task/moving-zombie, little; task/facet-body, not counted yet. So 15 s is the least.

## Next
It merges now. Then its learnings and its close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The counted run of 51cb36505 on the measuring host (governor performance, 2.3 % other load): 136 s of 158 s, where 298d1ee0a took 157 s; the Rust tests 68 s where they took 84 s.
- The coarse meshes of 298d1ee0a and 51cb36505 are the same bit for bit for bogling, gorehorn, shambler and player at twelve shares (a throwaway test with the old derivation beside the new one).
- The review found three tests that had gone blind when they were made cheaper (the finite quadrics, the column cache's key, a player of a kind the actor table refuses); each is mended and was seen to fail with its fault put in by hand. The verification ended in MERGE (briefs/suite-room-verify-result.md on the shelf), and it went over the other eleven tests that start without actors.
- The counted run of 65dbf9039, the commit that merges, on the measuring host (governor performance, 2.2 % other load): 136 s of 158 s, the Rust tests 68 s, 2,432 of them, all passed. Check, analysis and the named suite (3 of 3) pass on the build host.

## Harvest
<!-- Candidates found along the way. -->
