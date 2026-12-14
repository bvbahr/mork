---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you add or change a Windows call in the C client
  - you pass a path, an argument or an environment value through the client
refs:
  - client/src/platform.c#utf8_arguments
  - client/src/platform.c#windows_wide
---

# D-CSBQZ7QMHLKMANLS The C client's platform layer is UTF-8 throughout and meets Windows only through the wide calls

## Context
Windows hands a program its command line, environment and file names in the user's code page through the ANSI calls, so a player whose user name is outside it (and so APPDATA, where the player's folder is) could not start. The core and content speak UTF-8.

## Decision
The C client's platform layer is UTF-8 throughout. It meets Windows only through the wide calls: the command line is taken wide and converted once at start, in every program, and every path is converted at the call that needs it; the client reads no environment value, as the player's folder is the core's (mork_core_player_folder).

## Why
One encoding inside the client means no string has to be known by where it came from. Converting at the edge keeps the Windows calls in one file, where a review can see that no ANSI call is left.

## Consequences
A platform call added later goes through the conversion helpers or it breaks the first non-ASCII player. The crash log's path is converted when it is installed, so the handler allocates nothing.
