# Overarching review 17 (2026-12-09)

Range a5cc703..330e7cac: review 16's fixes, task/unpack-once, task/content-sets, task/alpn-identity.
Reviewer: openai-codex/gpt-6.2-astra through pi (read-only); each finding checked by a Fable verify
against main at 330e7cac.

## Findings

1. **Two content runs of one checkout can disturb each other's readers.** Partly holds, low severity.
   tools/content/src/lib.rs rewrites each set's folder in place and validates it afterwards, so a
   set that fails validation stays marked and answers content_dir. A second run in the same
   checkout removes files under a reader. Different worktrees have different output roots, so the
   reach is one checkout, and failures are loud. This is older than content-sets. **The code is
   wrong** → B-BHQ6BVU74DQABYTX (p3), which also asks whether two builds of one checkout at once
   are supported (scripts/build.sh has the same exposure).
2. **unpack names its lock and half-made folder by replacing an extension.** Holds, latent:
   unpacking into `art.v2` locks `art.lock` and removes `art.partial`. Every caller passes
   `$out/assets`. **The code is wrong** (D-6APLHSJFZUOZ2F3A says `<dir>.lock`) →
   B-TT4PWU5KP6ALZKSO (p3).
3. **An unmarked folder answers content_dir.** Dropped. Only mork-content writes the content root,
   and an unmarked folder under a set's name makes it refuse. The marker means "this tool wrote
   it", not "validated", so checking it at lookup would not deliver what the finding wants. The
   real gap, an invalid marked set staying selectable, is in B-BHQ6.
4. **D-HH3NYQT5LVTDT3SP tied the ALPN to every handshake message.** Holds. The pin, and
   D-4AKEMTYWHOHIXSMO, cover only Hello, the Declined of ProtocolDigest and the start of Announce,
   and the server declines digest skew before it announces. **The record was wrong**; fixed
   directly (Decision and Consequences).
5. **B-YJRF3UB7MTJKWC56 asked for the layout-aware unpack that unpack-once delivered.** Its
   remaining case (a stamp without a manifest) arises only by hand. **The backlog was stale**;
   deleted as done.

## For the owner

Nothing.
