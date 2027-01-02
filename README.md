# mork

A platform for voxel survival games: an authoritative Rust server, a C and sokol client, a shared Rust core between
them (`PILLARS.md` says why, `AGENTS.md` how the work runs).

## Playing on a server

A client joins a server whose protocol and worldgen version agree with its own; the commit is announced but
not compared, and differing content is fetched into the client's cache rather than compared on join
(`core/src/announcement.rs#disagreement`). A join that disagrees on protocol or worldgen, or lacks an installed asset
pack, is declined, saying what differed, and a client whose handshake layout differs cannot connect at all
(`core/src/protocol.rs#ALPN`). Building the client from the commit the server names is the simplest way to agree.

```sh
git clone git@github.com:bvbahr/mork.git && cd mork     # or: git fetch
git checkout <the server's commit>
mise install && mise run setup      # lists any system packages to install
mise run build                      # the content sets, the pinned assets, then the release: core, server, both clients
O=$(mise exec -- sh -c 'echo $MORK_OUT')
"$O/linux/client-window" --assets "$O/assets" --content "$O/content/base" --player <a folder of your own> <host:port>
```

The client's flags and their defaults are in its usage line (`client/src/launch.c`).

- **The server's key.** On the first join you are asked to trust the server's key, which is then pinned in the
  `--player` folder. A server whose key changed is untrusted and leads to Known server, where you can forget it; the
  next join asks again. A launcher that started the server itself, `harness run play`, vouches for its key with
  `--trust-key`: a server offering that key at an address you have no pin for is joined without asking, and is
  not pinned. Forgetting a server does not withdraw that, so a vouched key is then joined without asking.
- **Keeping a saved world.** Reuse your `--player` folder to return to your saved character (where you stood, your
  kit and what you held), if the server still has it: that folder holds your player key, and an empty folder creates
  a new key and so a new character. To keep a world across restarts, run the server with the same `--data` folder: it keeps
  block edits, characters and surviving mobs as they were left, along with the server's key, while a fresh `--data`
  folder creates a new world. Stopped time does not advance play, so the world resumes at the same point in the day
  rather than catching up over offline hours.
- **The content cache.** The client keeps the content it plays in a cache under your user cache folder, bounded by
  `content_cache_entries` (`content/local/client.ts`); `--cache` puts it elsewhere. A cache that cannot be
  written stops the start with a message on screen, and the client's output names the folder and the system's error.
  Old entries that cannot be removed only leave the cache larger than its bound, and the output says so.
- **Play.** A window started for play stays until you close it, and you see through your player's eyes once you are in
  the world. A click in the world hands the window the pointer, which the mouse then turns you by, and the click does
  nothing else; Escape, or leaving the window, hands it back, as does a screen with buttons. The kit slots' keys and
  the mouse's speed are content, `controls.kit_slot_keys` and `controls.mouse` (`content/local/client.ts`); the
  walking keys are mapped in `client/src/walk.c`. On a ladder, hold F, looking at it, to climb it; press F to let
  go, or jump to leave onto a floor once your feet are about at it. How long F is held for is
  `controls.hold_ms`.
- **The zombie.** A server of the `demo-zombie` set (`content/sets/demo-zombie.content.ts`) puts two zombies ahead
  along the gravel road from the spawn, the first 10 m off, within its 12 m sight by day so you can watch it hunt.
  `demo-zombie-night` (`content/sets/demo-zombie-night.content.ts`) starts the same road just after nightfall, and
  `demo-zombie-own` (`content/sets/demo-zombie-own.content.ts`, served fresh by `mise run play-zombie`) stands the
  game's zombie beside the shambler it replaced on the level road in daylight. Like the other demos, their zombies are
  placed only when the server makes a new world.
- **The horde.** A server of the `demo-horde` set (`content/sets/demo-horde.content.ts`) starts a new world in the
  morning with 48 zombies standing 3 to 11 m about the spawn on open ground (`places.field`), so
  that the whole horde is within the server's reach of the first player to join, and hunts whoever it sees. Players
  near the spawn are told the whole horde once their ground has settled, past the 31 others a client was once told,
  and each zombie is drawn, by the base set's client too, which draws up to 256 of a server's actors, its own among
  them. The demo servers run it twice, a clean one on port 7777 and an impaired one on 7778 at the owner's
  link (below), which a client joins with the same numbers. The horde is placed only when the server makes a new
  world; a reused `--data` folder brings back the mobs it saved, not the horde anew, so this demo starts each server on
  a fresh one. The `horde-lead-trial` set is the same horde with a client that stamps its inputs up to four ticks further
  ahead, within the server's allowance (`input_lead_margin_ticks`, `content/local/client.ts`), for judging a longer input lead against `demo-horde`'s;
  only the client's own file differs, so either set's client joins either server.
- **The doorway.** A server of the `demo-doorway` set (`content/sets/demo-doorway.content.ts`) puts you on open ground
  west of a generated building, whose door is a two-voxel opening in its north wall, with one zombie standing on the
  door's line six voxels north of it, facing in. A zombie finds no routes: it walks straight at what has its
  attention and slides off what blocks it. Walk in through the door and stand in the room on the door's line, a few
  voxels in: it sees you and comes in through the door. Stopped by a wall within a metre beside a door, it steps
  sideways to the door at full pace, still facing you, and goes through, pushed by others or alone. One that
  the wall stops farther from the door stays there and hits the wall. It steps to no door twice while you stay about
  where you are. Step out of its sight and it goes to where it last saw you, and gives up after the minute it
  remembers, unless it hears your steps, landings or building (each within its own radius of it, set in the content),
  which turn it toward where you made them. Shut the door with wood and it breaks its way in, while tougher walls such
  as the building's brick and concrete hold: a zombie hits the block that stops it, damaging only what its strength
  beats, and hits that get somewhere keep it at it. It swings before it hits, though you
  may see the swing of a zombie that is far off or after someone else only partway through, or not at all. How hard
  and how often a kind hits and how long it winds up is its `bash` (`content/packs/mork.bestiary.ts`), what a block
  stands up to is its `toughness` (`content/packs`), and what a server holds for it is `world.bash`
  (`content/local/server.ts`). The zombie is the only one, and like the horde it is placed only when the server makes
  a new world.
- **The pack.** A server of the `demo-pack` set (`content/sets/demo-pack.content.ts`) is the doorway's ground and
  spawn with eight zombies in two rows of four, a voxel apart, north of the door. They aim to keep half a metre from
  one another as they go, and spread to surround you instead of arriving as one body. At a door's mouth they give way
  so they do not hold one another in balance outside it: a zombie that a wall stops within a metre beside the door
  steps sideways to it at full pace, still facing you, and goes through, pushed by others or alone, while one that the
  wall stops farther from the door stays there and hits the wall, and none steps to a door twice while you stay about
  where you are. Once a zombie that stepped to the door is in its lane the pack pushes it apart again without stopping
  it, so they come out apart. Judge it by eye:
  stand in the room on the door's line and let them come in. Like the horde, it is placed only when the server makes a
  new world.
- **The hordes.** A server of the `demo-hordes` set (`content/sets/demo-hordes.content.ts`) starts in the morning with
  twenty zombie herds: one of 48 whose home is 250 m due south (`+z`, straight ahead as you join) in open country, and
  nineteen more scattered on the land well clear of it. In this set herds rest 30 to 60 s and roam up to 150 m from
  home. Stand on the way south and wait, or walk to the 250 m mark: once the horde comes within 160 m, its zombies come
  out beyond 96 m, move past with it, and leave; stay out of sight and each zombie that stays past 224 m from every
  player for a minute folds back instead of gathering where you stand, while any that notice you hunt you and turn back
  toward their horde after giving up. If the horde has just left the 250 m mark, look around the open country within
  150 m of it for the horde or its trailing zombies. On stopping, the server reports folded, live, travelling and
  finished trips; herds are seeded only in a new world, so a fresh start needs an empty `--data` folder.
- **The horde night.** A server of the `demo-horde-night` set (`content/sets/demo-horde-night.content.ts`) starts at
  nightfall and stays dark for eight and a half hours. Four hordes of 60 have their homes 75 m from the start, one to
  the north, east, south and west each, and are seldom still. Walk a round past the homes and you come within 20 m of a
  zombie: after half a minute if the server has just started, mostly within two minutes if it has been up for a while. A
  home by itself may well be empty. Wait where you join instead and it takes minutes for one to come near, some nights
  more than ten. It is meant for two players: both join the same address, take the glowstick (1) or the flashlight (2)
  in hand, and build with wood, which zombies break. Zombies and players cannot hurt each other yet. As with the hordes,
  a fresh night needs an empty `--data` folder.
- **Walking before the server answers.** You move as soon as you press a key, and breaks and placings you judge valid
  are drawn at once rather than waiting on the link: the client sends each step stamped far enough ahead to cover the
  link's round trip, and shows where the server will say you stand and what your edits changed, from the world it holds.
  The server alone decides what happens: where you stand, which mode you move in, what you dig or place. If the server
  denies a predicted break or placing, the client rolls the block back; where the client cannot be sure of your walk
  (the chunks around you are not yet verified, or an input was lost) it shows the server's pose until it can: you are
  not held, you are shown where the server last placed you. To feel a slow link on a single machine, impair both ends,
  each adding what it sends: the server with `--link-latency-ms` and `--link-loss-permille` (`mork-server`; `--link-rate-kbit` also limits its sending bandwidth, with `--link-queue-ms` the depth of the queue behind the limit), the client
  with `--latency-ms` and `--loss-permille`, with the same numbers at each end. The setting the owner plays: 50 ms and
  20 permille at each end (a 100 ms round trip). F3's state lines say the round trip, how far ahead inputs are stamped
  and how often the client had to show the server's pose instead (`walk`), alongside predicted builds sent, judged,
  rolled back, mispredicted, missed and waiting on shown slots (`builds`).
- **The debug text.** F3 steps the text over the world: the state lines, the in-game time among them, with the
  frame's figures in two lines, then with the figures' table, then the two lines alone, then nothing. F9 writes a profile of the recent
  frames to `profiles/` in the `--player` folder, and the text names the file for a few seconds; a run for play
  writes one as it quits too. Both keys, the steps and the one play starts at are content, `controls` and
  `debug_text` (`content/local/client.ts`).
- **The devtools.** F12 opens and closes the devtools panel while you play, and Escape closes it too; while it is open
  the keys are its own. Each tool has its own key shown beside its name (`F` for Flight in the base set), live only
  while the panel is open, and arrows, Tab, Space and Enter navigate it too. Flight lifts you off gravity: Space rises,
  C sinks, the walking keys move you across, and blocks still stop you. Noclip (`N`) is Flight with the blocks no
  longer stopping you, so you pass through walls and floors; switching it off while you are inside blocks keeps it on
  until your body is clear of them, and then you walk. A server may grant a tool to nobody
  (`devtools.grant` in `content/local/server.ts`), and the panel then says so. The key and the tools are content,
  `controls.devtools_key` and `devtools` (`content/local/client.ts`). The playtest set has the panel off and grants
  nobody: a server says `devtools grant <word>` among its start lines, a client `client: build <id>, devtools <on|off>`,
  and `mise run bundle --content playtest` ships it.
- **The view settings.** F8 opens and closes the view pane while you play, and Escape closes it too; arrows, Tab,
  Space and Enter navigate it. It sets how far you see, where the coarser steps begin and where the fog starts, from
  the options the content offers. A change shows at once within the view distance you joined with. A longer one, marked
  `*`, is had when you close the pane: the client joins the server again, and you stand where you stood. A distance you
  cannot have is greyed, with why: the server does not see that far, or there is not enough memory, on the machine or
  the graphics card. Closing the pane keeps your choice in the `--player` folder for the next start. The key is content,
  `controls.view_settings_key` (`content/local/client.ts`), as are the offers (`content/local/view_distance.ts`).
- **Sending a profile back.** Send the file through dert's Drop page, with a note of what you felt and when: the page
  takes a file and a note from the browser. Without `--player` the folder is a hidden one, so paste its path into the
  page's file dialog: `$XDG_DATA_HOME/mork/profiles` on Linux, `~/.local/share/mork/profiles` when that is unset,
  `%APPDATA%\mork\profiles` on Windows. The lead reads it with `cargo run -p mork-harness -- profile <file>`.

`mise run build` names where it put the server, `mork-server`; its flags are read in `server/src/main.rs#options`.
