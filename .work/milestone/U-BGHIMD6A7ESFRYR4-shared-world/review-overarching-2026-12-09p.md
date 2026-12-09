# Overarching review 21 (2026-12-09)

Range a7b3c678..52aff48c: review 20's fixes, task/ci-headroom, task/renderer-check,
task/loader-counts, task/release-text, task/readable-font, task/keys-stop, task/play-in-eyes.
Reviewer: openai-codex/gpt-6.2-astra through pi (read-only; the first run hung and was redone);
each finding was checked by a Fable verify against main at d9387a56, after harness-step1 had moved
the stamp and the gate's judgement into tools/harness. All four findings hold as facts: three are
confirmed and one is plausible. None was recorded already, and review 20's fixes hold.

## Findings, by severity after the verify

1. **A window that fails before its client starts skips the gate.** env.sh's window_client
   returns before it sets render_path or writes its log, either when content is missing or when
   the display will not wake. After that:
   - frames.sh and ui-screen.sh die on the unset variable with the stamp unended;
   - play.sh guards the variable, but stops on a missing log, or stamps the GPU line of an
     earlier shot's log.

   The harness's stamp_end already stamps such a run headless, so the same case is handled two
   ways, against D-I3IQ65MTM54VNXKW's verdict-first rule. **The code is wrong** →
   B-N5VB6TBGRMRESOSF (p3), to be done in one unit with B-QCG4VN2KZZ4TX5TD.
2. **A configured actor model the manifest lists twice resolves to the first** (plausible).
   Manifest::resolve takes the first mob and the first doll with the id. D-KRHM3ETE3FE6CWUA
   refuses an ambiguous model, but "ambiguous" there reads most naturally as mob or doll, which
   is refused, and the pinned release has no duplicate. The code is wrong on a strict reading,
   and what identifies a model (pack and id, or id alone) is to be settled first →
   B-4TXX7Z7E422W6WE4 (p3).
3. **The fixtures' cache key leaves out the pin's labels.** fixtures.sh keys and keeps a set on
   the reference commits alone, while gen.mjs records the labels too, so a label-only change to
   the skelly row keeps a manifest naming the old label. Nothing reads that label back. **The
   code is wrong** → B-5HU4C6VACFLMA4PG (p3); the fix is reference.pin in the generator digest.
4. **B-2WDRF7ZP3EXZWRI7 pointed at a closed backlog item** (B-UZSG, the build compiling content,
   long done). **The record is wrong**: its line now names mise-tasks/build and
   D-4YGMDV6C6WHJW46H as the one way content is compiled. Fixed directly.

## Beside the findings

The verify listed records still naming stamp.sh, stamp-test.sh and budget_stamp_end in their
prose: L-AHDU, L-TSIM, D-PWAL, B-H7KK, B-AHDL, B-O3PM, D-4DCU and B-QCG4. These are harness-step1's
own Harvest repoints, which its finalize applies. Their refs were repointed on main already (69408806).

## Calls for the owner

None.
