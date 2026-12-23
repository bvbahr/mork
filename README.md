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
- **Play.** A window started for play stays until you close it, and you see through your player's eyes once you are in
  the world. A click in the world hands the window the pointer, which the mouse then turns you by, and the click does
  nothing else; Escape, or leaving the window, hands it back, as does a screen with buttons. The kit slots' keys and
  the mouse's speed are content, `controls.kit_slot_keys` and `controls.mouse` (`content/local/client.ts`); the
  walking keys are mapped in `client/src/walk.c`. On a ladder, hold F, looking at it, to climb it; press F to let
  go, or jump to leave onto a floor once your feet are about at it. How long F is held for is
  `controls.hold_ms`.
- **The horde.** A server of the `demo-horde` set (`content/sets/demo-horde.content.ts`) starts a new world in the
  morning with 48 zombies standing 3 to 11 m about the spawn, which is moved to open ground of the base terrain, so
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
  west of a generated building, whose door is a two-voxel opening in its south wall, with one zombie standing on the
  door's line six voxels south of it, facing in. The seed is one on which the zombies' navigation walks from the open
  ground through that door to the room inside. The first route over a building takes the zombie a dozen seconds to
  build, longer than the five seconds it remembers, so it must keep you in sight until then: walk in through the door
  and stand in the room on the door's line, a few voxels in. It sees you and bumps the doorframe, which a straight
  walk on that line does not clear, for some seconds; then it takes its route through the door. Step out of its sight
  and it goes to where it last saw you and gives up after the five seconds it remembers, unless it hears you: once it
  has a route to you, walk away behind the wall and it follows the sound of your steps, landings and building (each
  within its own radius of it, set in the content); stand still and it gives up. On ground zombies have already
  routed over, walk near a wandering zombie and it comes to where you last made a noise; landing and building wake
  it and set where it looks, but a build changes the ground under its route, so it is not promised to arrive; on fresh
  ground it may stop at a wall and give up. Shut the door with blocks
  and it stands at the wall. The set is for judging the navigation by eye, so the zombie is the only one. Like the
  horde, it is placed only when the server makes a new world.
- **The pack.** A server of the `demo-pack` set (`content/sets/demo-pack.content.ts`) is the doorway's ground and
  spawn with eight zombies in two rows of four, a voxel apart, south of the door. They keep half a metre from one
  another as they go, so they string out through a doorway one behind another and spread to surround you, instead
  of arriving as one body. At the door itself they give way: a zombie about to enter a passage one lane wide, and
  pushed by the others, goes on by its own wish alone, so they queue by place and go through in file, and are
  spaced again once out. Judge it by eye: stand in the room on the door's line and let them come in. Build a
  staircase of whole blocks against the wall, wide enough for two, and walk up it: the pack follows up the stair
  rather than waiting below. Like the horde, it is placed only when the server makes a new world.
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
