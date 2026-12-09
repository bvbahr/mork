# Overarching review 22 (2026-12-09)

Range 52aff48c..6a3a2473: review 21's report, harness-step1's Harvest, the owner's answers, slice/cache's
design, task/tick-paced, owner/decline-text and task/one-load.
Reviewer: openai-codex/gpt-6-astra through pi (read-only); each finding was checked by a verify from the same
reviewer. All three findings are confirmed, each with a corrected fix, and the corrected texts were applied
against main at 3e8681a0, every replacement read against the code it describes. All three are records or docs
that fell behind the code, so each was fixed directly; none needed a backlog item.

## Findings, by severity after the verify

1. **Cache's live design still prescribed the implementation one-load replaced** (confirmed). The DESIGN.md
   said `Content` keeps a public `parse`, prescribed source tests for load membership and `::parse(` calls,
   and called assets non-structural today; an appended "As built" paragraph contradicted rather than replaced
   those lines. The code has `Content::Kind` (`LocalFile`, `SharedFile`) and `InLoad`, `Local::parse` for
   local files, shared parsing private to `shared.rs`, and `AssetsContent` still `Structural` (in
   `STRUCTURAL_SOURCES`) until task 2. **The document is wrong.** Applied: the opening trait description
   rewritten to the code, the "So being peer-shared…" paragraph replaced by the verify's text (assets
   structural after task 1, out of `STRUCTURAL_SOURCES` by task 2), the "As built" paragraph folded into the
   account, the two obsolete source-test bullets deleted, and the protocol-source bullet placed in
   `core/src/protocol.rs`'s tests, where it is, not `identity.rs`'s.
2. **B-TGJ3 still requested two fixes one-load made unnecessary** (confirmed). Dolls are now shared, so their
   place in a content pack is no exception for a local file; every structural source is a protocol source,
   and protocol disagreement is judged first (D-HH3NYQT5LVTDT3SP), so a schema-only change no longer reaches
   the `StructuralContent` decline. **The record is wrong.** Applied: the verify's three bullets, which also
   keep the unfinished asset-pack-specific decline message and the tests that tell the messages apart
   (`content/local/declines.libsonnet` and `scripts/client-test.sh` still use the combined text), which the
   finding's own replacement had dropped.
3. **The harness migration missed current instructions in open units** (confirmed). task/suite-stamp's Scope
   and constraints and slice/limits' criterion and constraint pointed at shell commands harness-step1 moved
   into `tools/harness`, and explained the signal case through dash, while `scripts/test.sh` now disables
   the EXIT judgement in its HUP, INT and TERM traps. **The documents are wrong.** Applied: suite-stamp's
   Scope takes the verify's implementation paragraph, and its constraints name `harness lock-held`,
   `verdict::void`, `verdict::quiet`, `verdict::powersave`, `stamp::share`, `stamp::share_over` and
   `harness stamp-end` (`budget_wait_quiet` stays: it exists); Evidence and Log keep the names of their
   time. limits' first criterion reuses `tools/harness through scripts/env.sh#harness` in place of
   `stamp.sh`, and its "Measurement rules reused" constraint names the harness's rules and the gate.

## Beside the findings

slice/cache's PLAN.md still names the two dropped source tests: step 1's `identity.rs` line (field membership,
no `::parse(` of an `Identified` type outside `shared.rs`) and Verification's criterion 3 ("task 1's source
tests (which also refuse `::parse(` …)"). Step 1 is done and the compiler now holds both, so criterion 3's
verification should cite the `compile_fail` tests and the sealed kinds instead; left to the slice's next
records pass, as this review's fixes were limited to the findings.

## Calls for the owner

None.
