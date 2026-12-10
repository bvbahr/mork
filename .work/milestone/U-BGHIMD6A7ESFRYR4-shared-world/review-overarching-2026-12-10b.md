# Overarching review 24b (2026-12-10)

Run on deb15 while the old host's lead ran review 24 (review-overarching-2026-12-10a.md) on its own main; the two mains were reconciled afterwards. After the reconcile: finding 1 was answered on review 24's sheet (the budgets stand on rob1's Radeon), so this one's GPU question and D-347OUHNPPROSGV2I were dropped as duplicates; finding 2 is task/budget-labels' (U-ZY7HUGWUVJJORLKP), and task/measure-contract was scrapped; finding 3 stands as fixed.

Range aee37c17..cc649a0d: the move of the agents' work to the build host deb15 (D-RU5OXNOXJ2EKDEIZ; suite-stamp's
judged run void on the CPU governor; limits' trials on rob1 and the two defects they found), task/deploy-fetch, the
units opened since (task/action, task/trial-rungs, task/deploy-fetch) and the grep learning. Run through `pi -p`
(openai/gpt-6-astra:medium) on deb15, on the brief at the session scratchpad's overarching-24/brief.md; 99 s. Three
findings: one call for the owner, one record error that needs a unit, one stale plan fixed directly.

1. **Which GPU the budgets are judged on is left contradictory by the host change.** D-RU5OXNOXJ2EKDEIZ says the
   budgets are judged on rob1, D-CBCY4M2MH23FPM7A and `tools/harness/trials.json` still defer the frame, GPU and
   memory budgets under the deleted D-I3IQ65MTM54VNXKW, and limits' new trials drew on rob1's HD 530 (no
   `DRI_PRIME=1` in the deploy env), not the Radeon the budgets were set on. Neither side is right alone: the owner
   rules which GPU is the target and which deferrals remain. Call for the owner on the sheet
   `drive-calls/2026-12-10-review-24.ask.json` (dert shelf), answered the same way as review 24's; B-34HS2RYG4D2XUCKU's premise (the reference machine
   moved away) is rescoped with the answer.
2. **Replacing the machine decision orphaned the measurement contract.** D-RU5OXNOXJ2EKDEIZ supersedes
   D-XOGMLIGS5HT6DYH4 and keeps the quiet gate and void runs "as before", while `scripts/budget.sh`,
   `tools/harness/src/verdict.rs` and other scripts cite D-I3IQ65MTM54VNXKW, which is gone, for the rules they
   enforce. The records are wrong, not the code: task/measure-contract (U-I33HESW2GNANFQOI) carries the contract into
   a decision of its own, apart from which host is which, and retargets the citations.
3. **Limits' plan still asked the owner the queue question answered on 2026-12-09.** The slice's Scope called the
   workers' queue the view's bottleneck, against L-O4XVKRUNRQACBUCB and the owner's keeping 16,384. The doc was
   wrong: the plan now states the kept capacity and points the open join question at B-6XLF3BQTXLYEMPEQ (9a266021).

Review 23's fixes hold (the review raised none against them).
