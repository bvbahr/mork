# Overarching review 23 (2026-12-09)

Range 6a3a2473..aee37c17: task/asset-packs, task/trial-driver, task/queue-variants (measurement, gated on the owner's
queue sheet) and task/content-block, with review 22's fixes. Run through `pi -p` (openai-codex/gpt-6-astra) on the
brief at the session scratchpad's overarching-23-brief.md; the first run hung at the 15-minute cap, the rerun took
129 s. Three findings, all records or docs lagging the code; each fixed directly. No backlog items, no owner calls.

1. **D-WAITJHUJJGGWCIPM gave every lent block the session's release contract.** It said a block is returned only
   through the view and called release through a fallible call unsafe. Content release returns ownership at once on
   success and keeps it on failure (D-VJ4AJBXXRDPTBKNA; `capi/src/ffi.rs`, `capi/src/state.rs`). The record was
   wrong: its boundary rule and its Why now name each block's own release contract.
2. **D-4SQBHPR4NLSROU5T said out-params are written only on success, with no exception but `why`.** The content
   calls write `decline` on every return, as PILLARS.md's Errors section and the code have it. The record was wrong:
   the exception is added.
3. **The avatar slice's DESIGN.md still called `dolls.json` client-local content outside both identities,** with a
   peer-sharing gate before authoritative posing. One-load made it shared tunable content fed into the full digest
   (`core/src/content/shared.rs`, `core/src/identity.rs`). The doc was wrong: the Presentation content paragraph and
   the gate sentence now describe the code.

Review 22's applied fixes hold (the review raised none against them).
