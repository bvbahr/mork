---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The UI spike's inventory runs with Luau as the host behind the same seam (view model, intents, tree, draw list), passing the same checks
  - The adversarial cases are recast for Luau (runaway loops, deep and shared trees, memory pressure, long built-ins) and the host stops or parks each within budget
  - Script frame and GC are measured headless on rob1 against Janet's 0.96/1.19 ms p50/p99
  - The view model and intents are typed for mod authors, and the outcome is a decision that confirms or supersedes D-LA45IPBMOXEW5VSL
---

# slice/luau-probe

## Purpose
Decide the UI host language before any real screen is built, for authors who are modders and LLMs, not the owner.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-YSDGZNZBT5MUJNM4 Probe: Luau as the UI host on the UI spike's seam

### Why
The UI host language is Janet provisionally (D-LA45IPBMOXEW5VSL). The owner will not write UI code; modders and LLMs will, which favours a typed, widely known language, and Janet's hardest host work is specific to it (L-7GLUWSJLDEN4EJDI). Luau's advantages are from its documentation only.

### Notes
A slice beside shared-world's early waves, decided before any real screen. Swap only the host layer of spike/ui (view model, intents, tree, draw list, checks and bench carry over) and port the inventory script. Recast the adversarial cases for Luau (runaway loops, deep and shared trees, memory pressure, long built-ins), measure script frame and GC on rob1 against Janet's 0.96/1.19 ms, and try typing the view model and intents for mod authors. Luau needs a C++ toolchain, which Dear ImGui already brings. Outcome: a decision that supersedes or confirms Janet.


## Next
harvest and close

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch worktree-agent-a4ffa0b681426062a (0caf080..65e3a2f), spike/ui with MORK_UI_HOST=luau beside janet. Luau 0.748, allowlisted env (no pcall/xpcall/coroutines, plain-only string.find after pattern backtracking hung through the interrupt), pool-backed VM, atomic-flag interrupt after a TSan race. 29 Luau adversarial scripts contained; Janet's 76 still pass; ASan+UBSan and TSan clean. Typed strict: the analyzer catches a wrong intent name, a wrong container key, a wrong view-model key and a wrong item type. rob1, 3 runs each, 200 items, p50/p99 ms: frame Janet 0.57-0.68/0.71-1.45, Luau 0.31-0.64/0.48-0.91; ui call Janet 0.35-0.43, Luau 0.11-0.24; tree build Janet 0.06-0.09, Luau 0.14-0.27; GC Janet 0.14-0.17, Luau 0.06-0.11; heap 308 KiB vs 575-654 KiB. Binary +11%, build 22 s vs 18 s, cmake added. Coder recommends Luau. Opus review running.
- Opus review: hold the merge. A script can abort the client at load (return 5); table.sort runs seconds in C without an interrupt (8.7 s at 200k shared-prefix strings), so 'no hang left' is false; patterns do honour the interrupt, so disabling them cost modders for nothing; safe-env fast calls bypass the allowlist; an interrupt can be lost between calls; the callback's locked exchange costs +75% on a micro-bench; per-script type copies are not tied to the host; the bench scripts do different work. Interleaved here: frame p50 Janet 0.29-0.34 ms, Luau 0.15-0.21 ms. Reviewer still favours Luau. Fixes and an interleaved rob1 rerun sent back.
- Fix round 3abda29..412aa1b: protected load (return 5 and friends now reported), interrupt-polling sort wrapper, Luau's quadratic plain find replaced by memmem (hung for hours at 16 MiB/4 MiB), patterns restored through the interruptible matcher, disabledBuiltins closes the safe-env bypass (39 refused), flag cleared once per phase, relaxed-load-first callback, one host-owned ui/types.luau that rejects a script declaring health: string, handlers captured at build for both hosts, equal bench work. Suites pass both hosts, normal/ASan/TSan locally and normal on rob1. rob1 interleaved, 6 runs each, frame p50/p99: Janet 0.608/1.09 ms, Luau 0.325/0.44 ms; heap 321 vs 535-566 KiB. The coder did not reproduce the review's sort hang; Opus verification running.
- Opus verification of the fix round: merge as spike reference once a real sort case is added. The review's sort hang is real (two distinct 1 MiB+1 strings alternating over 200k slots: Luau's sort 12.2 s, the wrapper stops it at 51 ms; the coder's equal strings were one interned string). The coder's quadratic plain-find hang is real and memmem fixes it. disabledBuiltins matches Luau 0.748's 104 fast-call names exactly. Callback cost now +13-23% over none (was +70-75%). Wrapped sort about 6x slower on 1M numbers. Recommendation for Luau holds. Coder adds sort_two.luau and fixes two comments.
- Merged to main as 24788db (spike/ui, both hosts behind MORK_UI_HOST) after the verification's sort case e0bc44a (two 1 MiB+1 strings over 1M slots: interrupted at 128 ms guarded, abandoned unguarded). Suite on main: Luau 34 adversarial + core, reload, abandon, pause, 39 builtins refused, 4 s; Janet 76 adversarial + the same, 6 s.
- Owner chose Luau and accepted the restrictions, asking for fewer (least privilege, opened only for a good reason), on 2026-12-04-ui-language.ask.json. Recorded D-XWZZ4ZLC54CTEBWR superseding D-LA45IPBMOXEW5VSL; L-7GLUWSJLDEN4EJDI repointed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-XWZZ4ZLC54CTEBWR UI scripts run in Luau with least privilege (supersedes D-LA45IPBMOXEW5VSL)
- [x] backlog: B-E22JOKLODDRRMYLI trim the UI allowlist to what screens use, each opening with its reason
- [x] process: the Janet host in spike/ui goes with the owner's spikes call on the whole-picture sheet, not its own item
- [x] perf: measured headless on rob1 beside Janet (in Evidence); the remaining UI p99 watch is B-VCXUJSR73UYBZJ4Y, the callback exchange cost was fixed in the fix round; nothing else open

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
