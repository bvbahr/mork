---
status: accepted
date: 2026-12-08
read_if:
  - you are naming a type, a function, a content key or a C API result
  - you are writing a player-facing text, a log line, a test name or a comment that says why something did not happen
  - you are choosing between refuse, reject, decline, deny, fail and error
refs:
  - core/src/protocol.rs#Decline
  - core/src/protocol.rs#Refusal
  - core/src/content/declines.rs#DeclineContent
  - capi/src/state.rs#MorkDecline
  - capi/src/state.rs#CallError
  - core/src/content/start_failures.rs#ConfigError
  - capi/src/state.rs#player_dir
  - client/src/launch.h#player_dir
  - capi/src/state.rs#MorkView
  - capi/src/settings.rs#MorkViewpoint
  - core/src/replica.rs#MorkViewDistance
  - capi/src/state.rs#MorkFootprint
  - core/src/replica.rs
  - capi/src/state.rs#MorkTrustVerdict
  - core/src/build.rs#Denied
---

# D-WBK5FRXWG7ZVCJJW One word for one thing: the owner's naming calls and the verb for a no

## Context
The first two overarching reviews of 2026-12-08 found one thing under several words and one word over several things: the join's "refusal" beside the want's, a failed C API call and a full table, all "refused"; "identity" for the player's key and for content's and a build's; "view" for a snapshot, a camera stop, a box of chunks and a content file; "window" for the client's window and the replica's box; the memory block under three names. The owner called each on 2026-12-08 (drive-calls/2026-12-08-overarching.ask.json), the lead set the rule for the verbs, and task/naming-calls (U-VRQ5WAI6APVLYGPS) applied them to code, comments, content, scripts and PILLARS.

## Decision
A thing has one word, and a word names one thing, in code, comments, docs, content and records alike. The owner's calls (2026-12-08):
- A join the server or the client turns down is declined (`protocol::Decline`, `MorkDecline`, `DeclineContent`, the UI's "declined" stage).
- A C API call that does not succeed returns an error (`CallError`); a start the core gave an error for is `StartFailure::ConfigError`.
- The player's key and known servers are kept in the player's folder (`MorkConfig::player_dir`, the client's `--player`). "Identity" stays for content's and a build's identity.
- "View" stays for the C API's borrowed snapshot (`MorkView`) and the UI's view model. A named camera stop is a viewpoint (`MorkViewpoint`). The box of chunks a client sees is the view distance (`MorkViewDistance`).
- The block the core is initialised in is the process block, beside the session and content blocks (`MorkFootprint`); the voxel keeps "block".
- What the client holds of the world is its held volume, not a window (`core/src/replica.rs`); "window" is the client's window, the input lead, stream and pacing windows, a block role and the UI node.
- No `bool` crosses the C API (D-4SQBHPR4NLSROU5T).

The verb for a no (the lead, 2026-12-08): "refuse" is kept for malformed or out-of-bounds input, the server's answer to a want (`protocol::Refusal`) and trust refused (`MorkTrustVerdict::Refused`). A C API call that does not succeed returns an error; a table that fills is full and rejects; an allocation fails; a join is declined; a build is denied (`build::Denied`).

## Why
Readers and agents act on words. Two words for one thing read as two things, one word for two lets a fix land on the wrong one, and agents copy the names they find, so a split spreads with every change that touches it. Each call keeps a word where its sense is plain and gives the other meaning a word of its own: "identity" already meant what content and a build are, so the player's key took its folder's owner; "window" already meant the client's window, so the replica's box took what it is, a held volume.
The verbs say who said no and why, so a log line, a test name or a result tells its reader where to look: bad input or a want turned down (refused), a limit reached (rejects), memory (fails), the join's gate (declined), the build rules (denied), the C API's contract (an error). When "refused" covered all of them, a reader could not tell a full table from a malformed message.
A rename that lives only in the task that made it is lost when the task closes: `StartFailure::ConfigRefused` landed after the ruling and before any record carried it (the second review's N15).

## Consequences
A new name, content key, C API result or player-facing text is checked against these words before it lands; a name that reintroduces an old word is a defect, not a choice. Still open: view.json's name (the look, held for the owner, and "look" already has other senses: review 3's R3-C2); "interest volume" in the records (B-J2UKKBPN2QHK5ZDR); the near view (B-3VBG523NB37VQMDO); one word for the sim's chunks, which "the sim's hold" shares with a stalled step (review 3's R3-C1, B-UFHUBB5Q6G5HGA45); the smaller names that need no call (B-BCBM5NPZW5TPH7GH). Each is added here when it is called.
