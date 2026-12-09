---
date: 2026-12-09
read_if:
  - you add a third-party dependency whose repository is large
  - you change scripts/deps.sh or the pin format
refs:
  - scripts/deps.sh
  - scripts/env.sh#dep_paths
  - client/deps.pin
---

# L-HSRKGEAM5EU2C7AR A third-party pin can name the paths it needs, and deps.sh fetches only those

## Observation
Intel One Mono's repository keeps its release fonts in its tree beside 38 MiB of UFO sources. client/deps.pin names the files a build needs, and scripts/deps.sh fetches only those (a sparse checkout without the other blobs), keying the store's folder by the commit and the paths.

## Why it matters
A pin that lists paths fetches a fraction of the repository; a change to the list makes a new store folder rather than changing one, so the store stays immutable.
