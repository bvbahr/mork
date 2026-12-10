# Overarching review 24 (2026-12-10)

Range aee37c17..694ac49c: task/text-backing, task/decline-detail, task/content-cache, slice/night's and slice/cache's
designs, the reference-machine moves (D-XOGMLIGS5HT6DYH4, then D-RU5OXNOXJ2EKDEIZ), AGENTS.md taking the drive rules
and the overarching review, and the new README. Run through `pi -p` (openai-codex/gpt-6-astra) on the brief at the
session scratchpad's overarching-24-brief.md, in 151 s. Seven findings: six fixed directly (36f9f5bd), one an owner
call.

1. **The budget records disagree since rob1 is the reference again.** D-RU5OXNOXJ2EKDEIZ judges the game's budgets
   on rob1; D-CBCY4M2MH23FPM7A still holds GPU and memory open under the superseded D-I3IQ65MTM54VNXKW, so
   slice/night's DESIGN.md and PLAN.md accept none; B-34HS2RYG4D2XUCKU assumes the reference moved off rob1, and
   B-377I6JPRMEFYQSYU moves the suite off the build host D-RU5 names. The records lag the machine decisions, but
   whether the deferral and the suite's move survive is the owner's: the sheet
   drive-calls/2026-12-10-budgets-after-move.ask.json. The records follow its answers.
2. **The README said a client joins only a server of the same commit.** Admission compares protocol, worldgen and
   content, never the build (`core/src/announcement.rs#disagreement`, D-SD7M4DRPYS7VCG7N), and a handshake of
   another layout fails at ALPN without a decline. The README was wrong: it now says so, and keeps the same commit as
   the simplest way to agree.
3. **D-4SQBHPR4NLSROU5T said `why` is empty on success "until a call needs more".** The cache's calls now write
   their tidy notes on any return and require `MORK_CACHE_WHY_BYTES` (`capi/src/ffi.rs#cache_why`). The record was
   stale: it names the exception and the three texts' contracts (`why`, the cache's notes, a decline's detail),
   sized apart on purpose.
4. **slice/cache's design promised the bound held but for files the system will not remove.** The tidy also passes
   over what it cannot read and stops when its notes fill (`core/src/content/cache.rs#prune`). The design was wrong:
   it states the conditional bound and the stopping rule. The slice's STATE.md now has task 4's evidence and the
   load through the cache.
5. **B-OJRN6UC4H47BCUOS's handoff was outside cache task 5's plan.** The design now has the core keep the decline's
   detail from the load, apart from the `why` that names the client's paths, and the tests check the server's log
   holds none of them. The item is absorbed and dropped.
6. **The tracer rules still pointed to `CLAUDE.local.md`** in slice/night and the milestone plan. Now AGENTS.md's
   Drive.
7. **D-EXHBTKQYWWCHTYMC said ImGui comes through sokol's cimgui.** It comes through dcimgui's C bindings
   (`scripts/build.sh`). A fact in the cornerstone's Why, not its choice: corrected, with the ref.

Review 23's applied fixes hold (the review raised none against them).
