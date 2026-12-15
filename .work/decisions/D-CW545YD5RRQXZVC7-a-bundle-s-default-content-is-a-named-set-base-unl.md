---
status: accepted
date: 2026-12-15
read_if:
  - you change what content a bundle's binaries read by default, or how a bundle archive is named
  - you hand someone a playtest or another flavour as a bundle
refs:
  - scripts/bundle-archive.sh
  - scripts/bundle.sh
  - scripts/env.sh#content_source
  - tools/harness/src/sizes.rs
---

# D-CW545YD5RRQXZVC7 A bundle's default content is a named set, base unless asked, and its archive is named for it

## Context
A playtest flavour is a content set (the owner, playtest-flavour), and someone has to be handed it: a bundle's binaries read a default content folder when given no `--content`, which was always the base set. D-PWALBU6IOERJVPIA already has a bundle ship every compiled set; what was open is which one its binaries read by default, what the archive is called, and what its provenance says.

## Decision
- A bundle's default content is a named set, base unless its caller names another (`mise run bundle --content <set>`); a set the checkout does not hold is refused before anything is built.
- An archive of a set other than base is named, and unpacks to, `mork-bundle-<name>-<set>`.
- Its provenance stays the build's identity and its binaries' checksums: what content a run used is said by that run's own start lines and the server's content digest.
- Deploy and the size trend keep the base bundle.

## Why
- The set is a run's choice, so it is an argument on the command line, not an environment a host's config may also set (L-K3FEC5WH6R4XQPTT).
- The name keeps a playtest archive from replacing the base archive of the same build, and the size trend, which takes an archive only by the base name, from recording it as the build's bundle.
- A build id names code (D-SD7M4DRPYS7VCG7N); a provenance that named content would make a stamp depend on content it does not judge.
- A misspelt set would otherwise fail only after the build, minutes later; the compile stays the authority on whether a present set is good.

## Consequences
Every compiled set still ships in every bundle (D-PWALBU6IOERJVPIA), so a playtest bundle can still be run on base content by naming it.
