---
created: 2026-12-09
priority: '2'
---

# B-JKYVRQPIMDVHRS44 PROTOCOL_VERSION collides between branches as the API counter did, with more at stake

## Why
PROTOCOL_VERSION is bumped by hand. Its 3 collisions between branches all merged cleanly in git, one committed stale (751c35b) (L-QX5IJODVWULNBLJC). Unlike the API digest, its check fires for real between separately built server and client, and the build id is not compared (core/src/announcement.rs), so two builds whose branches collided would talk and misread each other's messages.

## Notes
- From task/api-version-bumps (U-5S3TCUXKA77RGVJD). The wire has no generated artefact to checksum as the header is, so it needs its own remedy (a digest over the message definitions, or the build id in the announcement).
