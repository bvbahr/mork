---
created: 2026-12-09
priority: '3'
---

# B-RCQIGM2YOETPSGQH The core finds the player's folder; the client asks for it

## Why
client/src/platform.c#player_folder holds the rule for where a player's key and trusted servers live
(XDG_DATA_HOME, HOME, APPDATA), while the core owns what the folder holds (core/src/net/trust.rs) and the pins'
path (mork_core_known_servers). A client written on the C API that found another folder would make a new key
there: a new character to every server, and every trusted server asked about again. The player who switches
clients has the problem.

## Notes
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
- It changes the C API, so it waits for task/api-version-bumps (the digest, owner-approved 2026-12-09) to land.
- D-CSBQZ7QMHLKMANLS, when this lands:
  - client/src/platform.c#player_folder leaves its refs;
  - its Decision's "and every path and environment value is converted at the call that needs it" becomes "and
    every path is converted at the call that needs it; the client reads no environment value, as the player's
    folder is the core's (mork_core_player_folder)".
