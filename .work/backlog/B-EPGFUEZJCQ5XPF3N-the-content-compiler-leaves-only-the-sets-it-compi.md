---
created: 2026-12-09
priority: '2'
---

# B-EPGFUEZJCQ5XPF3N The content compiler leaves only the sets it compiled

## Why
mork-content compiles only the sets present today and clears only each compiled set's own folder, so the folders of deleted or renamed sets stay in MORK_OUT/content. They ship in every bundle under the build's identity (scripts/bundle.sh copies the whole content root; D-APOFYGVUKEGASUON, D-PWALBU6IOERJVPIA), and `content_dir` (scripts/env.sh) answers for a set that is gone. On rob1, main's output holds small-view and far-view, neither in content/sets.

## Notes
From overarching review 15.
- Fix it in mork-content, which owns its output root (tools/content/src/lib.rs#write): after compiling, remove every folder there that carries the marker and was not compiled this run, under the same marker guard as write. It is build.sh's rule for the variant folder (task/bundle-runs); a staging folder in bundle.sh alone would leave the checkout case open.
- Test: compile, delete a set, compile again, and the folder is gone; a folder without the marker is left alone.
- It touches the same bundle.sh lines as B-2WDRF7ZP3EXZWRI7.
