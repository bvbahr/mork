# Design: loading private content

## 1. Pin and local iteration

`content/private.pin` holds one 40-lowercase-hex commit SHA and nothing else (`D-GL3QX5ZY5AVEO5GA`); it exposes only revision correlation and pins every game folder together.

**Why git fetch sits beside `mork-assets` (`D-6APLHSJFZUOZ2F3A`).** Asset packs are immutable SHA-256 tarballs; private content is a daily-edited git repository with no tracked URL. `mise-tasks/private-content` reuses `scripts/deps.sh`'s pattern: shallow fetch of the pinned SHA (full-fetch fallback if refused), explicit `git checkout --detach "$sha"` (never `FETCH_HEAD`), `GIT_TERMINAL_PROMPT=0`, `unset $(git rev-parse --local-env-vars)` (`L-ZMRLZ626O77GTHVD`), `.git` stripped, placed via `store_put` in `$MORK_BUILD/private-content/<sha>` (outside `third-party/`, ignored by CI caches and `prune-builds.sh`).

**Local edits and `--pinned`.** With `MORK_PRIVATE_CONTENT_DIR` set to a local clone, developers edit engine and content without pushing, pinning or fetching; each run prints one stderr warning comparing clone state to the pin (no `.source` or `status`). Since clean `git status` misses ignored `.ts` files read by the evaluator, `--pinned` ignores the clone and uses `$MORK_BUILD/private-content/<sha>`. Before landing coupled changes, push the private commit, bump `content/private.pin` on the same branch, and run `--pinned --fresh` (cold fetch proving the commit is pushed).

## 2. Host-local configuration

Global mise config (`~/.config/mise/config.toml` or `conf.d/*.toml`) or ignored `mise.local.toml` (`L-VZFRS2LFXK5QTIMU`) sets `MORK_PRIVATE_CONTENT_URL` and optional `MORK_PRIVATE_CONTENT_DIR`. Only `mise-tasks/private-content` and `.githooks/pre-push` read them. Each command takes `<game>` (`^[a-z0-9][a-z0-9-]*$`) explicitly so two games coexist.

## 3. Imports and typechecking

Each game folder mirrors `content/` (`packs/*.ts`, `sets/*.content.ts`, optional `ui/*.luau`). Root `package.json` (`{"type":"module","private":true}`) matches `content/package.json` for ESM under `nodenext`.

**Recommended — `--private-root <game-dir>` + generated `rootDirs` tsconfig.**
Private modules import public packs and `lib/` at `content/`'s depth (`../lib/pack.ts`, `../packs/mork.natural-world.ts`). `evaluate.mjs` strips `.ts` under both roots: public modules stay in `content/` (and `assets/` for JSON); private modules resolve in `<game-dir>` then `content/`, refusing escapes/symlinks outside `<game-dir>` (cross-game isolation) and imported shadowing (entrypoints under `<game>/sets/` may reuse public names). Public `tsc -p content` is unchanged; private checks generate `$MORK_OUT/private-tsconfig.json`—verified with pinned `tsc 7.0.2`—keeping `content/tsconfig.json`'s purity (`D-VYQSZ5MVJX4GJ46N`):
```json
{"extends":"<repo>/content/tsconfig.json","compilerOptions":{"rootDirs":["<repo>/content","<game-dir>"]},"include":["<repo>/content/**/*.ts","<game-dir>/**/*.ts"]}
```

**Refused.** *Clone/symlink in `content/private/`*: clashes across worktrees, drifts or breaks `realpathSync`/`tsc`, hits `pre-commit`, lacks cross-game isolation, puts private files in the public checkout. *Path aliases*: violate `D-VYQSZ5MVJX4GJ46N`.

## 4. Daily loop, sets and public isolation

- **Play:** `mise run private-content play <game> <set> [--fresh] [--pinned]` compiles `<game>/sets/*.content.ts` into `$MORK_OUT/private-content/<game>/<set>`, rebuilds Linux binaries (and unpacks assets if absent) only when missing or checkout moved (`harness stamp unmoved` against `client_identity`/`server_identity`), and runs `harness run play --content <dir> --slot <game>-<set> [--fresh]`. Each slot keeps separate world and player folders under `run_dir`; `--fresh` clears the world when structural edits invalidate saves.
- **Check:** `mise run private-content check <game> [--pinned [--fresh]]` runs merged `tsc` and `mork-content --private` (refusing empty `sets/` or `.partial`, validating via `validate_folder`, pruning stale sets). `mork-server` and `client` already accept `--content <DIR>`.
- **Isolation:** `mise run build`, fixtures, goldens and CI read only `$content_root`. `scripts/bundle.sh` checks with `realpath` before copying that the set lies inside `$content_root`; `bundle-archive.sh` already uses `content_source`.

## 5. Without it

CI and outsiders see **nothing** on public commands. Explicit private calls fail fast on stderr without raw git stderr (avoiding URL/credential leaks): malformed/missing pin (exit 2), missing address on cache miss (exit 2), unreachable/denied/unpushed SHA (exit 1, naming `MORK_PRIVATE_CONTENT_URL`, pin and failure kind), absent game/set or non-git clone (exit 1/2).

## 6. Pre-push leak guard

`.githooks/pre-push` re-execs via `mise x`; unconfigured hosts (`MORK_PRIVATE_CONTENT_URL` unset) exit 0. Configured hosts scan outgoing branch/ref names, commit messages, changed paths and added diff lines across every outgoing commit against only the repository's URL/name and `.mork-deny` in the private repository (distinctive game names and forbidden terms; never pack names). Matches refuse push (exit 1), printing only commit SHA/ref and category—never the word, text or path. Catches slips, not arbitrary copied text, binary goldens or bypassed hooks.

## 7. Proof against `STATE.md`

- **Private-repo build step:** commit root `package.json`, `.mork-deny` and a smallest playable set in a game's folder, push, and record its SHA in `content/private.pin`.
- **Criteria 1 & 3:** `scripts/private-content-test.sh` (beside `scripts/wall-check-test.sh`, clearing `MORK_PRIVATE_CONTENT_*`) tests pin format, fetch/cache/SHA fallback, games `alpha`/`beta`, clone warning, `--pinned --fresh`, errors without git stderr and `.githooks/pre-push` on scratch `file://` repos; live build-host proof goes in `STATE.md` Evidence without private names.
- **Criterion 2:** `tools/content/tests/{purity,sets}.rs`, `scripts/measure-test.sh` (`bundle.sh` boundary), `play.rs` unit tests, and green unconfigured CI.

## Files to change (13)

- `content/private.pin` *(new)*: 40-hex commit SHA.
- `tools/content/evaluate.mjs`: `--private-root` stripping, fallback, isolation, shadowing refusal.
- `tools/content/src/lib.rs`: `compile_private_sets` (`--private-root`, validation, pruning).
- `tools/content/src/main.rs`: `--private <game-dir> <out>` mode.
- `mise-tasks/private-content` *(new)*: fetch/clone, merged `tsc`, compile, `check`, `play`.
- `.githooks/pre-push` *(new)*: configured-host pre-push guard via `mise x`.
- `scripts/bundle.sh`: refuse copied set resolving outside `$content_root`.
- `tools/harness/src/run/play.rs`: `--content`, `--slot`, `--fresh` and unit tests.
- `scripts/private-content-test.sh` *(new)*: isolated scratch-repo tests (pin, fetch, errors, guard).
- `scripts/test.sh`: run `scripts/private-content-test.sh`.
- `scripts/measure-test.sh`: test `bundle.sh` rejects outside paths.
- `tools/content/tests/purity.rs`: test `--private-root` imports, purity, isolation, shadowing.
- `tools/content/tests/sets.rs`: test `compile_private_sets` (two games, empty `sets/`, pruning).
