# Overarching review 13 (2026-12-09)

Range: edcc285..716cdd2 (review 12's commit to main after analyzer-key). Reviewer: openai-codex/gpt-6.2-astra through pi; each finding verified by Fable against the tree.

| # | Finding | Verdict | Which side was wrong | Disposition |
|---|---|---|---|---|
| 1 | The wire digest pins the bytes written, not the bytes a decoder accepts (is_well_formed, pitch_is_valid, VoxelWidth::for_kinds sit outside PROTOCOL_SOURCES) | partly: a class, not one case; protocol.rs already pins part by value | the record was incomplete | D-4Y4EBIKXBMFBDA77: read_if, ref and a consequence; backlog B-5AUJDW32AYIGCFR5 (literal bounds in protocol.rs's refusal tests) |
| 2 | Play is described as "neither --shot nor --ticks", but a measured viewpoint is never play and refuses any --ticks | confirmed | the docs | launch.h's two comments, L-YRNJK3TXR3K7JSKU |
| 3 | D-HH3N predicts a connect failure per protocol change; a digest mismatch under one ALPN is declined with a reason | confirmed | the record (consequence and ref) | D-HH3NYQT5LVTDT3SP: consequence, ref server/src/session.rs#join |
| 4 | "protocol version" left in the milestone, a backlog item, a learning and the player's decline text | confirmed; the player text is the owner's | the docs | milestone STATE.md and PLAN.md, B-HB433MRVUFQ6KDI7 (also hello_with_digest), L-QX5IJODVWULNBLJC (MORK_API_DIGEST); decline text on the owner's sheet |
| 5 | D-4Y4E and D-SD7M say a comment edit declines; equal digests prove nothing | partly: only parity with D-MCHY's stated residual | D-4Y4E's Why | one sentence in D-4Y4EBIKXBMFBDA77; D-SD7M left |
| 6 | L-ILEDGQERSJCQIG42 and env.sh state the store-key rule two ways | rejected: the exception is stated in the same sentence, and embed.sh's content key is stronger than a commit | neither | none |

Owner call: the protocol-digest decline's player text (content/local/declines.libsonnet), on the sheet drive-calls/2026-12-09-overarching-13.ask.json.
