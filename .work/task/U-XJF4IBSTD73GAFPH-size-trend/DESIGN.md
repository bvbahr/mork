# task/size-trend: design

The owner wants the archives' sizes recorded for every merge to main as structured data on the dert shelf,
so that a growth can be bisected and traced after the fact (D-KYQJMLQT7PWN4AUQ). No budget, no gate.

## Which sizes

- **The bundle archive:** `packed` (the archive's bytes, what the owner downloads), `unpacked` (every
  regular file's bytes, what the owner's disk holds), and the unpacked `parts`, which sum to `unpacked`:
  `binaries` (every ELF file), `assets` (`out/assets/`), `content` (`out/content/` and `content/`) and
  `other` (scripts, the harness's files, provenance). Beside them `debug`, the bytes of the binaries'
  `.debug*` sections, which are part of `binaries`.
  Why these: task/bundle-cost found the mass in the binaries and 76 % of it debug info, so a bisect
  wants to tell a growth of the code from a growth of its debug info, of the assets or of the content;
  each part is one place a change lands. Finer parts (per binary) would make the line long for a split
  a bisect finds by unpacking the two bundles it brackets.
- **The results archive:** `packed`, `unpacked` and `parts` `shots` (the PNGs) and `other`, with the
  `trials` it holds. Its shots are nearly all of its mass (L-MNGZW3YWSG5JLMI5), and the archive grows
  with the trials run into it, so the trials are part of what the line measures.
  It exists only after a trial on the owner's or the reference machine, so it is recorded when one
  comes back, keyed to the commit of the bundle it ran from, which its `provenance` names. An archive
  from a checkout's trial carries no provenance and names no commit, so it is refused.

## Where

One append-only file of JSON lines, `sizes.jsonl`, in the folder `sizes/` of the shelf (`dert shelf`),
both kinds in it, told apart by `kind`: one place a bisect reads, one schema, one writer (the harness,
which parses and writes structured data, D-SW75FPCZYXXXX77O). `MORK_SIZES_STORE` names another folder,
for the suite's temporary shelf or a host without dert; no tracked file names a host path.

A line, keys in sorted order:

```
{"commit":"<40 hex>","date":"<commit date, ISO 8601>","debug":N,"host":"<host>","kind":"bundle",
 "name":"<stamp name>","packed":N,"parts":{"assets":N,"binaries":N,"content":N,"other":N},
 "schema":1,"unpacked":N}
{"commit":…,"date":…,"host":"<trial host>","kind":"results","name":…,"packed":N,
 "parts":{"other":N,"shots":N},"schema":1,"trials":["view",…],"unpacked":N}
```

- `date` is the commit's committer date, not the day of recording, so the file reads as the history it
  traces even where a gap was filled later; the order a bisect follows is git's, from `commit`.
- `host`: for a bundle the host recording it, which for `mise run sizes` is the one that built it, and
  for a gap filled from an archive the one recording it; for results the trial's host, the one its
  archive's name gives (`trials-<host>-<name>.tar.gz`).
- `schema` says which form of the line this is, so a reader of the file years on can tell; a change of
  form bumps it, and the writer is the one place that knows it.

The shelf is a git repository shared between users: the line is appended under an exclusive lock on the
file, and the file is kept writable by the shelf's group (git, writing it again on a pull, keeps no mode
but the execute bit, so each recording gives it back, and one that cannot open it names its owner and
mode); a file whose last line is cut short is refused rather than appended to. The change is committed
in the shelf and pushed, the way scenarios-store.sh keeps its store (now `shelf_keep` in
scripts/shelf.sh, which both use), with the store's `.gitattributes`, `sizes.jsonl merge=union`: two
clones that each add a line at the file's end would otherwise conflict, where both lines are wanted.
The lock does not span clones, so two that record the same key at once keep both lines; a reader takes
the first of a key.
A store in no repository of its own (none, or the checkout's, as a test's store under the build folder
is on CI) is not committed, and that is said; a repository git refuses fails with git's words, as the
line would otherwise sit unpushed on the shelf unseen.

## When

`mise run sizes`, which the lead runs on main right after a merge commit (the one-line change to Drive /
integrate). CI cannot reach the shelf and the merge is made on the build host by the lead, so the hook is
the lead's merge step, not CI or a git hook (a hook would run on every merge on every clone, branches
included, and could not be the lead's choice of commit).

It builds or reuses the build and packs the bundle (scripts/bundle-archive.sh), unpacks it into a
scratch folder and records it. Packing, against only measuring the bundle tree: the packed size is the
figure the owner pays (the download), and the packed-to-unpacked ratio moves with the debug info; the
tar's 6 s is small beside the merge's check and test. Nor does measuring the tree spare the build,
which is most of the cost: the suite builds no `world-test` nor release harness, which the bundle
ships, and a new commit is a new build id, which rebuilds the release crates. Measured on the build
host (Evidence): about 24 s when the suite has built the merge commit, about 48 s when the last build
was of the commit before, 78 s cold, 10 s to find the line already there.

It runs at the merge commit before anything else is committed in the main checkout: the bundle refuses
a checkout that moved during it (D-APOFYGVUKEGASUON), and the merge commit is the one a first-parent
bisect walks. The bare form packs an archive only to measure it, and removes it after: kept, one a
merge would pile up in main's build folder, which nothing prunes.

Nothing in a line says it is main's: the bare form records any clean checkout's commit. A refusal of a
commit off main's first-parent line would ask the recording clone's `main`, which in a worktree or a
clone not yet fetched is not main's, and would hold the script to one branch's name; whether a commit
is main's is a fact of the history a reader can always ask later, and a line off main costs one line.
So the lead runs the bare form (AGENTS.md, integrate), `bundle <archive>` serves a bisect's commits, and
a reader takes main's lines by ancestry (`git merge-base --is-ancestor`, or the first-parent walk),
leaving any other commit's line aside (the rule is kept in sizes.rs's module doc).

## Re-run

Recording is idempotent on the line's key: a bundle by `commit`; results by `commit`, `host` and
`trials`. A second recording of either adds nothing and says so. A bundle built from uncommitted
changes is refused, as its sizes are no commit's.

So for results the first measurement of a set of trials on a machine stands: a trial run again into the
same archive is the same measurement made over, not a new point of the trend. An archive that gained a
trial is a new line beside the earlier one; a reader takes, for a commit and a host, the line with the
most trials.

## Backfill and gaps

`mise run sizes bundle <archive>` records a bundle archive made earlier (by `mise run bundle` at another
commit), so a gap is filled the way a bisect would fill it: check the commit out in a scratch worktree,
`mise run bundle` there, record its archive from a checkout that has this script; about 80 s a commit,
cold. Main's merges since the decision are three: 4921649f (queue-counters), dc20836f (gate-startup) and
dd73b059, which joined them and holds main's code as it stands; dd73b059 was recorded so, the one line
this unit writes on the real shelf. The other two are a gap the lead may fill the same way; a bisect over
the trend needs a line at each end of a growth, not every merge, so one left is filled when a bisect
reaches it.
