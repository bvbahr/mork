# Overarching review — avatar input integration, 2026-12-08

Inline self-review, separate from implementation; not an independent code review. The sol-6 pass reviewed the
recommendations, not the complete codebase. Integration is the third since the review baseline at `55ec36f`.
Reviewed main `e02a619` with motion branch source `6897deb` (tip `4dfb063` adds only evidence/cursor updates).

## Method and coverage

Read-only review, no builds or measurements as part of this pass. Read the previous overarching report, pillars,
AGENTS/local drive policy, avatar design/plan/unit records, changed actor/table/remotes paths and tests, manifest and
unpack paths, figure loading/assembly, content scope/identity boundary and the governing actor decisions. Searched
workspace consumers of the replaced assets and motion types and avatar-related backlog. `dev-proc check` resolves
the registered refs across the root; it passed. This is a whole-project consistency pass weighted toward changes
since the baseline, not a fresh line-by-line audit of every untouched module or every historical evidence sentence.

## 1. Code against records

- D-JVZK/D-BRIC/D-L5Z: one fixed actor table and kind-grouped view still serve mobs and assembled dolls. Mesh/rig
  data remain in the content arena; per-frame motion stays fixed-size. The C crowd adapter validates its original
  scalar contract and feeds the same table. No competing actor table or animation framework was added.
- D-X2RP/PILLARS: the shipped kind still owns model/habitus; its accepted box and doll eye are consistent with the
  load-time eye check. `AssetsContent` and `Manifest::resolve` are shared by tools and runtime; no old assets type or
  layout-derived `KindFiles::in_pack` remains in source.
- Amended D-BRIC: typed doll selection is approved but not implemented yet; its remaining debt is explicitly owned
  by doll-load. `Local` is omitted from identity by construction (`Identified` requires `PeerShared`). The future
  authoritative-pose scope gate is now explicit, including perception. Do not treat approval as an implemented map.
- Doll primitive fixtures and bind-box tests exist; the idle-only doll composer cannot prove gait playback. The
  stateful replica test now drives separate storage and the real receive/pump path, but still does not satisfy all
  locomotion or visual criteria. The unit stays open.

## 2. Records against each other

- The old blanket D-BRIC role-selection sentence conflicted with the proposed doll mapping. Owner-approved narrow
  wording now keeps mob selection unchanged, allows validated doll content, and separates primitive conformance
  from orchestration. No further owner call is needed for that source choice.
- The milestone plan omitted its active avatar child (carried from the previous report). **Doc side wrong; fixed**
  by pointing at the slice and its criteria rather than copying its detailed implementation plan.
- Startup, crowd API retirement, variable player speed, two-client scenario and compiled-content launch gaps already
  have owners in backlog/open Harvest. Do not duplicate them. The recent bundle missing-manifest observation stays
  in doll-mesh Harvest until it is fixed or promoted before closure.
- The prior naming and suite-measurement findings are not settled by this motion increment. Their existing items
  remain; no outside-scope rename or budget relaxation is made.

## 3. Code against itself

- Motion keeps travel velocity distinct from facing; `Remotes::tell` no longer reconstructs velocity along yaw.
  The table validates before mutation, preserves handle generations, and derives horizontal magnitude in f64.
  The crowd entry point is an adapter, not an alternative persistent representation.
- The source/asset lookup remains one path and both figure variants feed one palette view. Conformance remains a
  separate obligation from gameplay orchestration.
- No new cross-module integration blocker found in the inspected paths. Existing incomplete figure playback and
  remote-entry allocation ownership are not silently claimed solved by this change.

## 4. Docs against code

Fixed directly in the integration:
- Avatar DESIGN and STATE still said the runtime only read mobs via layout paths, and DESIGN said no doll fixture
  reference had been found. **Docs wrong:** cue the integrated manifest loader and doll fixture generators instead.
- Doll-load evidence described an intermediate `KindFiles = MobFiles` alias as current. **Doc wrong:** identify it
  as the earlier step before the mob/doll variant.
- DESIGN called landing a pure function of one `ActorState`. **Design wording wrong:** instantaneous support is
  pure; landing requires the previous support state, owned by playback. No wire addition is required. The old test
  that decoded a datagram twice was inadequate for persistent replica claims and has been replaced.
- The drive stopping rule treated a partial owner gate as a whole-task blocker. **Process wrong:** local inline
  skill now checks implementation, testing, review/integration and evidence preparation separately before stopping.
  Approved source work and closer-shot preparation are both actionable; neither is marked awaiting owner now.

## Validation and limits

CI `48122632829` passed source `6897deb` (Linux check/test/assets; Windows cross-build). The later branch commit is
documentation only. Targeted remote tests and core/capi clippy passed before that CI. This review does not turn CI
into a rob1 performance judgement: no new judged suite timing or eight-player measurement is claimed. The existing
startup budget gap remains, as do the slice's measurements and owner visual/feel gates.

## Disposition

Integrate the independently useful motion-input increment; leave locomotion open. Plain doc/process errors above
are fixed directly, remaining implementation is owned by active units or existing backlog. No new owner call and no
new backlog item is needed for these findings. Reset the merge counter at this integration; continue doll-load and
the requested closer standing evidence rather than waiting on the already answered sheet.
