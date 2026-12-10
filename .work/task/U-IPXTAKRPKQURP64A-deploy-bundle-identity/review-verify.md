# Verify: task/deploy-bundle-identity review fixes

All six findings are fixed, with no Must or Should left; I found four Nits. Nothing was run, and line numbers are post-diff and approximate (main's tree plus the patch).

## Verdicts

| Finding | Verdict | Where |
|---|---|---|
| S1 | fixed | `scripts/build.sh:~289` writes the handed file last, under `build_lock`. `scripts/deploy.sh:~141-144` and `scripts/bundle-archive.sh:~31-34` read that file, not the build folder. `scripts/bundle.sh:~20-30` waits for a later build and accepts one of the same code, as main did. |
| S2 | fixed | Same lines. A whole build of other code after the caller's is now refused at `bundle.sh:~25`, so the decision's sentence is true. No open gap is left to record. |
| S3 | fixed | `scripts/env.sh:133-137` and the decision's Decision bullet both say the lock is not held between the two calls, and that a later build is waited for and refused if of other code. "Not waited for" is gone. |
| N1 | fixed | The decision's refs gain `scripts/deploy.sh` and `scripts/bundle-archive.sh`. `bundle_identity` is gone from `env.sh` and from the refs. |
| N2 | fixed | `scripts/measure-test.sh:~616-625` runs `bundle-archive.sh` from the stand-in checkout. The stand-in `bundle.sh` takes only the handed identity, and the stand-in `build.sh` fails under `set -u` without `$3`. |
| N3 | fixed | The header and the deploy stand-in comment are rewrapped; no stub line and no line of about 150 characters remain. |

## New defects

No Must, no Should.

- **Nit: bounded poll in `bundled`** (`scripts/measure-test.sh:~101-104`). The test waits at most 10 s for bundle.sh's "waiting" line. On a host loaded enough that bundle.sh takes longer to reach `build_lock_take`, the case fails with "not waited for". It fails rather than hangs, and rather than passing falsely.
- **Nit: a failed handover leaves the identity files** (`scripts/build.sh:~286-289`). If the write to `$handed` fails (say `/tmp` is full), the build exits 1 with its three identity files in place. The comment just above says a failed build leaves no identity. The caller still dies under `set -e`, so nothing ships.
- **Nit: "also writes it there"** (`scripts/build.sh:~17`). "There" reads as "beside world-test"; it means the identity file. Suggest "also writes it to that file".
- **Nit: deploy keeps the temp file for the whole remote run** (`scripts/deploy.sh`). It is needed only until the `cat`. It is removed on every trapped exit path, so this is tidiness only.

## Checked sound

- **Written last, while locked:** the handed file is written after the three identity files, and descriptor 8 is held until `build.sh` exits.
- **Bare `build.sh linux --bundle`:** `handed` is empty and the write is skipped. Four arguments, or a third argument without `--bundle`, exit 2. `asan --bundle <file>` is still refused.
- **Temp file cleanup:** `handed=""` is set before the trap in both callers. A failed `mktemp` or a failed build exits under `set -e` with cleanup run. INT and TERM route through the EXIT trap.
- **`set -e` and the comparison:** `built=$(cat …)` and `$(harness stamp built …)` are both trimmed of trailing newlines (`identity.rs:163`). The identity is commit, changes and name only, so a same-code rebuild compares equal. An empty handed file gives a refusal with a blank name, exit 1.
- **bundle.sh's refusal:** it comes before `mktemp -d` and before the script's EXIT trap, so nothing is left behind.
- **The lock-holding stand-in:**
  - It locks the same file `build_lock_take` uses (`$MORK_OUT/build.lock`).
  - `7>&-` keeps the child from inheriting the hold.
  - The identity files are copied before the lock is let go, so there is no race between bundle.sh's "waiting" line and its blocking `flock`.
  - `stop_on_exit` shares the EXIT trap with `remove_on_exit`, so the work folder's removal is kept.
- **`-u CARGO_TARGET_DIR`:** it is on `deployed_with` and on the bundle-archive case, so the stand-in build's "name later" files never land in a real cargo tree.

## STATE rewording

Honest, with one soft spot.

- **Criterion 1** describes the handover as built, and the Log records the rewording.
- **Criterion 2** says a same-code build is "accepted". The test shows it by inference: `bundle.sh` passes the identity check and is then refused by `stamp unmoved`, and no bundle is made. The Evidence says exactly this, so it is not hidden. A Nit at most: "passes the identity check" would be the literal claim.

## Not checked

- The negative controls, the real `mise run bundle`, shellcheck, and CI run 48621834948 are taken from `STATE.md`.
- I could not confirm that 113a6b9e, the commit CI ran on, is the branch tip apart from record edits.
