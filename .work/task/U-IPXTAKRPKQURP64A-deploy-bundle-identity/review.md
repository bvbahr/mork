# Review: task/deploy-bundle-identity (U-IPXTAKRPKQURP64A)

No Must findings. Three Should findings and three Nits; the unlocked sample is the root of the first two. Line numbers are post-diff and approximate, since I read main's tree plus the patch.

## Should

**S1. The unlocked sample fails a concurrent same-code deploy that main accepted** — `scripts/deploy.sh:140`, `scripts/bundle-archive.sh:30`, `scripts/env.sh:133-137`
- **Defect:** the caller's `bundle_identity` runs with no `build_lock`, so it reads the identity files while a queued build may already have cleared them.
- **Scenario:**
  1. Deploys A and B run from one checkout with the same code (two runs of one unit); B waits on `build_lock` during A's build.
  2. A's build ends, and B takes the lock at once.
  3. B runs `harness stamp identity`, `stamp part`, then `rm -f` on the identities, while A runs `harness stamp built`.
  4. If B's `rm` lands first (loaded host, A's cargo run slower), A dies with "holds no identity: the build did not finish, or has not run", exit 1.
- **Why it matters:** on main, A's `bundle.sh` waited for B and shipped B's same-code build. The aim says a rebuild of the same code is accepted; that now holds only if the rebuild has finished or A wins the race. The message also points at the wrong cause.
- **Status:** `env.sh` documents the mechanism ("has not finished … fails the sample") but not that it is timing-dependent and a regression for same-code deploys.

**S2. A whole build inside the sample window still ships as the caller's, and the decision says otherwise** — the decision's Decision bullet, `STATE.md` Context and Harvest
- **Defect:** `STATE.md` admits "what remains open is a whole build of other code between the caller's build ending and its sample". The decision's "so a build between the two is refused" has no such exception.
- **Scenario:** A is stopped or starved between `build.sh` returning and the sample (SIGSTOP, or a cold `cargo run` of a stale harness on a loaded host). A queued B of moved code completes. A samples B's identity, `bundle.sh` matches it, and B's build ships. This is the original defect, narrowed.
- **Records gap:** the open gap is neither a backlog item in Harvest nor accepted in the decision's Consequences, so it vanishes when the unit's `STATE.md` is deleted.
- **Fix for S1 and S2:** have `build.sh` hand its caller the identity it recorded while it still holds `build_lock` (for example a file the caller names). Then nothing is sampled unlocked, `bundle.sh` waits for B and accepts or refuses by code, and the decision's sentence becomes true. This is not the rejected "hold the lock across both".

**S3. "Not waited for" is false** — `scripts/env.sh:137`, the decision's Decision bullet
- **Defect:** `bundle.sh` runs `build_lock_take bundle` before it compares, so a build that started after the sample is waited for in full and only then refused. If it is the same code, it is accepted, not refused.
- **Scenario:** a reader expects a fast refusal; the deploy prints "bundle: waiting for another build of this checkout to finish", sits through B's whole build, then exits 1.
- **Fix:** the true statement is "the lock is not held between the two; a later build is waited for by `bundle.sh` and refused if it is of other code". The same paragraph already says "bundle.sh [holds it] across its read … so a second waits", so it currently contradicts itself.

## Nit

**N1. The decision names callers its refs do not carry.** The Decision bullet names "(deploy.sh, bundle-archive.sh)" as carrying the sampling, but refs gained only `env.sh#bundle_identity`. A third caller, or a rename, drifts silently; add the refs or drop the names (`bundle.sh`'s usage check already enforces the argument).

**N2. `bundle-archive.sh`'s call is unproven** — `scripts/measure-test.sh`. The deploy stand-in proves `deploy.sh` passes its build's identity; nothing exercises `bundle-archive.sh`. A wrong argument there surfaces only at a real `mise run bundle`, and loudly, so this is low risk.

**N3. Comment wrapping in `scripts/measure-test.sh`.** The header reflow leaves a stub line ("evidence, which measures nothing"). The deploy stand-in comment has one line of about 150 characters ("command lines here, … cut ends the stream"), although commit fe92167d says the comments were wrapped.

## Checked sound (no findings)

- **Callers:** only `deploy.sh` and `bundle-archive.sh` call `bundle.sh`, and both pass the argument. `mise-tasks/bundle` goes through `bundle-archive.sh`. `ci.yml` and the docs do not invoke `bundle.sh` with arguments.
- **Comparison and quoting:** both sides come from `$(bundle_identity)`, with newlines trimmed the same way. The multi-line identity is quoted at every hop. `stamp part - name` reads stdin (`stamp.rs` `read`).
- **`set -e` and exit codes:**
  - `built=$(…)` and `bundle=$(…)` are plain assignments, so a failure ends the caller before `bundle` is set, and cleanup is safe.
  - A failed `stamp part` inside the refusal's `echo` only blanks a name; the script still exits 1.
  - Usage exits 2 and refusal exits 1, as the existing `unmoved` refusal does; neither collides with void (3).
- **Lock ordering:** the sample takes no `build_lock`; `build.sh` and `bundle.sh` each take and release their own. The caller's shared measure lock on descriptor 9 spans build, sample and bundle as before. No new deadlock.
- **Other builds in between:** `linux` without `--bundle`, `asan` and `windows` all clear `world-test.identity` and never rewrite it, so the sample or `stamp built` fails. A torn read of the three files cannot yield an agreeing trio.
- **Test, refusal:** the real `bundle.sh` with disk `moved` and the checkout's identity as argument is matched on the anchored new message, and no bundle folder is left.
- **Test, acceptance:** given the on-disk identity, the run gets past the check and is refused only by `stamp unmoved`. This is acceptance by inference: no bundle is produced.
- **Test, stand-in deploy:** it now fails unless `deploy.sh` passes what its build recorded. The `-u CARGO_TARGET_DIR` is needed and correct; otherwise the stand-in build would overwrite the real build's server identity.
- **Decision's Why:** the rejected alternative is described truthfully: a child's `exec 8>>` plus `flock` would wait on a caller's hold.
- **`STATE.md`:** the `perf:` line is present, and the Evidence maps to the three criteria.

## Not checked

- Nothing was run: the suite, shellcheck, the negative controls and CI run 48613510719 are taken from `STATE.md`.
- The timing in S1 and S2 (cargo run against B's two harness calls) is reasoned, not measured.
- A real deploy to the reference machine and a real `mise run bundle` were not exercised.
- I did not check whether cargo's own locks could stall the sample behind B's `cargo build`.
- I did not check `build.sh:117`'s claim that `world.sh` calls `harness stamp built`; it predates this branch.
- Post-diff line numbers were not verified against the branch tree.
