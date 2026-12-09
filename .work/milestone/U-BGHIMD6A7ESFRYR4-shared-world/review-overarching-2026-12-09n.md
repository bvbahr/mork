# Overarching review 19 (2026-12-09)

Range 9f32b31e..0ba61095: review 18's fixes, task/doll-mesh, task/place-validated, task/generation-cpu.
Reviewer: openai-codex/gpt-6.2-astra through pi (read-only); each finding checked by a Fable verify
against main. Five findings: two confirmed, two in part, one right on the facts but routed otherwise;
none was already recorded. Review 18's fixes hold.

## Findings, by severity after the verify

1. **The avatar slice's records show delivered tasks as open.** PLAN.md left doll-mesh and pitch
   unchecked, and said the startup gap "remains in task 2"; STATE.md said pitch remains. Both are
   merged and closed (pitch 3cb9992a, doll-mesh 36fdf0c3). **The records are wrong** → fixed: steps
   2 and 4 ticked with their merges, the startup gap left with B-PYQWHCN7EXOY4HQR, STATE.md's
   Context names locomotion's open walking shots instead.
2. **A comment gave a sum the test never makes.** server/tests/world.rs said a generation job's
   CPU and the tick's work must together fit the period; the jobs run on their own threads, the
   test holds the job's p99 alone, and a load's deadline is the sim's `load_overruns`. Left over
   from the "off the tick" comment. **The comment is wrong** → rewritten: the limit bounds a job's
   CPU apart from the tick, the load deadline is the sim's, the figure awaits B-34HS2RYG4D2XUCKU.
3. **D-4YGM said mork-content never touches an unmarked folder;** placing removes a set's
   `<set>.partial` whatever it holds. That is deliberate and stated in the code and D-6APL: no set
   may be named `*.partial`, and the tool's own leftover is empty or marked. **The record is wrong by
   omission** → D-4YGM now names the half-made folder as the tool's by name. pi proposed a code
   change; not taken, as mork-assets' leftover is legitimately unmarked and the two producers would
   diverge.
4. **D-6APL carries a contract two tools now share.** The build tools' one placing helper
   (tools/support/src/placing.rs), used by mork-assets and mork-content, is ruled by D-6APL, which
   carries no rank (local). **The rank is stale.** Not a cornerstone, so by CLAUDE.local.md the
   review re-ranks it; but the owner's rule in the project log sends structural proposals to a
   sheet, and the route itself is the open `rerank-route` question on
   drive-calls/2026-12-09-overarching-14. → added to that question as its fifth rank, applied with
   the others when it is answered. pi's other option (split the contract into its own decision)
   dropped.
5. **A deploy can bundle a build it did not make.** deploy.sh builds, then bundles, in two locked
   calls; bundle.sh takes no expected identity. Every build between them is refused but a complete
   `linux --bundle`, deploy's own, so a second deploy of the same checkout on moved code ships its
   build, truthfully named. D-PWAL and env.sh's "refused" is too broad by that one case. **The code
   lacks the binding** → B-H7KKFYFX45U4RXGY (p3), which rewords D-PWAL and env.sh with the fix.

## For the owner

Nothing new: finding 4 joins the open `rerank-route` question
(drive-calls/2026-12-09-overarching-14.ask.json).
