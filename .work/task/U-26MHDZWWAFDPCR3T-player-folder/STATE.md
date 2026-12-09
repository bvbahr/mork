---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the core finds the player's folder (mork_core_player_folder, a call that needs no core); the client asks for it and reads no environment value
  - 'one XDG folder rule in mork-core serves the player''s folder and tools/assets'' cache: a relative XDG path is ignored in both'
  - client-test.sh's APPDATA scenario still proves it on wine; D-CSBQZ7QMHLKMANLS and D-GFA2WEPZTFD5MWA7 are amended in Harvest
  - CI green
---

# task/player-folder

## Purpose
Steps 2 and 3 of platform-facts-once's design (D-GFA2WEPZTFD5MWA7): the rule that finds the player's folder moves
from the C client into the core, behind a C API call any client asks, and the XDG rule it rests on is written
once in mork-core, for the player's folder and tools/assets' cache alike.

## Scope
In:
- `mork_core_player_folder(out, capacity)`, a call that needs no core, and the new `MorkResult::NoPlayerFolder`;
  BadArgument for a null or short out, as `mork_core_known_servers` answers.
- platform.c loses `player_folder`, `folder_in` and `utf8_environment`; launch.c asks the core and turns
  NoPlayerFolder into the message it prints today.
- One XDG helper in mork-core that `tools/assets/src/cache.rs#default_root` uses too (folded in from
  B-DPXGB5XZ2LKCJZH6, below).
Out: `--player` and `MorkConfig::player_dir`, which stay; the crash log's mode (fact 11), left alone by the design.

### Folded in: B-DPXGB5XZ2LKCJZH6 One XDG folder rule in the core, for the player's folder and the asset cache
Why: The XDG rule that a relative path in the variable is ignored is written twice, and the copies disagree:
client/src/platform.c#folder_in ignores a relative XDG_DATA_HOME, and tools/assets/src/cache.rs#default_root
accepts a relative XDG_CACHE_HOME. Whoever sets an odd environment gets two behaviours from one project.

Notes:
- D-GFA2WEPZTFD5MWA7, step 3 of platform-facts-once's DESIGN.md. It follows step 2, which moves the
  player folder's rule into the core.
- One helper in mork-core, which tools/assets already depends on, serves both.
- It follows B-RCQIGM2YOETPSGQH, which moves the player folder's rule into the core, and then needs no further
  C API change.

## Context & constraints
- platform-facts-once's design is in git (9c141f7d^, .work/task/U-J4RQUZ2BDC7FBE5C-platform-facts-once/DESIGN.md).
- task/timing-names adds a C API call beside this one in capi/src/ffi.rs and the header; the lead merges both.
- A header change moves the API digest (D-MCHY5XMDLE43RFHO); follow the checklist in capi/src/ffi.rs.

### Origin
Promoted from backlog: B-RCQIGM2YOETPSGQH The core finds the player's folder; the client asks for it

### Why
client/src/platform.c#player_folder holds the rule for where a player's key and trusted servers live
(XDG_DATA_HOME, HOME, APPDATA), while the core owns what the folder holds (core/src/net/trust.rs) and the pins'
path (mork_core_known_servers). A client written on the C API that found another folder would make a new key
there: a new character to every server, and every trusted server asked about again. The player who switches
clients has the problem.

### Notes
- D-GFA2WEPZTFD5MWA7, step 2 of platform-facts-once's DESIGN.md.
- mork_core_player_folder(out, capacity), a call that needs no core:
  - a new MorkResult, NoPlayerFolder, when the system names none; launch.c turns it into the message it prints
    today;
  - BadArgument for a null or short out, as mork_core_known_servers answers.
- std::env::var_os reads Windows' environment wide, so the UTF-8 conversion is std's.
- platform.c loses player_folder, folder_in and utf8_environment, and the client then reads no environment
  value.
- --player and MorkConfig::player_dir stay: the client still names the folder at init, and only the default
  comes from the core.
- scripts/client-test.sh's APPDATA scenario keeps proving it on wine.
- D-CSBQZ7QMHLKMANLS, when this lands:
  - client/src/platform.c#player_folder leaves its refs;
  - its Decision's "and every path and environment value is converted at the call that needs it" becomes "and
    every path is converted at the call that needs it; the client reads no environment value, as the player's
    folder is the core's (mork_core_player_folder)".


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The lead's merge (beside task/timing-names' C API call), after CI on the review's fixes.

## Approach
- `core/src/folders.rs` holds the rule: `player_folder` and `cache_folder`, over one `absolute` that is the XDG
  rule, held to every variable a folder is found by (XDG_DATA_HOME, XDG_CACHE_HOME, HOME, APPDATA): empty or
  relative is unset.
- `capi/src/ffi.rs#mork_core_player_folder` answers it as text; a folder that is not text is NoPlayerFolder, as
  it cannot cross. It shares `write_path` with `mork_core_known_servers`.
- `client/src/launch.c#options_parse` asks for it when no --player is given; platform.c reads no environment.
- `tools/assets/src/cache.rs#default_root`: MORK_CACHE (mork's own variable, as given), else `cache_folder`.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The core finds the folder, the client asks (545348f5): `core/src/folders.rs#player_folder`, answered by
  `capi/src/ffi.rs#mork_core_player_folder`; `capi/tests/c_api.rs#the_player_folder_crosses_whole_or_not_at_all`
  (null and short out are BadArgument and write nothing). platform.c has no getenv or GetEnvironmentVariableW left;
  `client/src/launch.c#options_parse` asks the core.
- One XDG rule: `core/src/folders.rs#absolute` serves `player_folder` and `cache_folder`, which
  `tools/assets/src/cache.rs#default_root` uses; `folders::tests::a_relative_or_empty_folder_is_ignored` holds it
  for both.
- Wine: `client-test.sh windows` at 545348f5 on rob1, all eight scenarios ok, "ok: APPDATA named in more than ASCII"
  among them (/tmp/claude-1001/s/201058435993/scratchpad/U-26MHDZWWAFDPCR3T-wine.log). Run with WINEDEBUG=-all:
  this host's wine wrapper prints a wine32 hint otherwise, which fails the digest scenario's exact-output check.
- CI run 48233198027 at 545348f5: linux (check and test) and windows green; after the review's fixes, run
  48234722672 at 8becb250 green on both.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-CSBQZ7QMHLKMANLS: refs lose client/src/platform.c#player_folder; its Decision's "and every
  path and environment value is converted at the call that needs it" becomes "and every path is converted at the
  call that needs it; the client reads no environment value, as the player's folder is the core's
  (mork_core_player_folder)".
- [x] decision: amend D-GFA2WEPZTFD5MWA7: refs gain core/src/folders.rs; its Consequences' "the player folder and
  the XDG rule move to the core (backlog)" is done for those two (the timing names remain task/timing-names'); the
  XDG rule (an empty or relative value is unset) is held to every variable a folder is found by, HOME and APPDATA
  included (core/src/folders.rs#absolute).
- [x] decision: amend D-PGXHPDFUMPM7NPDX: ref client/src/platform.c#player_folder becomes
  core/src/folders.rs#player_folder.
- [x] backlog: a note on B-62X67LUUJ2HQHUJN: core/src/folders.rs's cfg(windows) tests run nowhere until Windows
  runs in CI.
- [x] backlog: client-test.sh windows passes on a host without wine32: put WINEDEBUG=-all in the runner
  (scripts/client-test.sh:22, and ui-test.sh's), after which the fixme filter can go. Why: Debian's /usr/bin/wine
  prints a wine32 hint on stderr unless WINEDEBUG holds -all, which fails client-test.sh's check that another
  digest's client says one line only.
- [x] perf: no performance surface: one environment read per launch, before the core starts.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 the Fable review's fixes F1-F8 applied
- 2026-12-09 phase execute → finalize
