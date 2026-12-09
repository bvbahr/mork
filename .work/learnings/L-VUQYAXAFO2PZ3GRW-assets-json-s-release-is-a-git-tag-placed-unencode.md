---
date: 2026-12-09
read_if:
  - you change how a release or a pin's tag is checked or used
refs:
  - tools/assets/src/pin.rs#url
  - tools/assets/src/cache.rs#verify_tag
  - core/src/content/assets/validate.rs#validate_release
---

# L-VUQYAXAFO2PZ3GRW assets.json's release is a git tag placed unencoded in a URL and a ref, so it is checked as one plain path component

## Observation
assets.json's release is a skelly-assets git tag. The pin must name the same tag (Pin::agrees_with), and tools/assets places the pin's tag in the download URL (Pin::url) and in refs/tags/<tag> (verify_tag), unencoded.

## Why it matters
So the form mork checks is one plain path component. It assumes no semver: nothing records skelly-assets' tagging scheme (task/release-text).
