---
created: 2026-12-10
---

# B-JPHANYAIHKHJXK7W A declined join names the server's build, so the player knows which commit to play

## Why
A player declined for another protocol is told the two builds differ but not which build the server runs, so they cannot fix it themselves: the owner, joining the demo server with a branch's client, had to ask which commit to build. D-WKXBE4UQWRSC7MZS asks for the detail that lets a player find the cause, and the server's build is that detail for this decline.

## Notes
The owner joined the demo server (main, 6737cff7) with a client built from task/hand on 2026-12-10 and was declined: "This server speaks another network protocol than your game does", with the two protocol digests. The announcement carries the server's build (core/src/announcement.rs, the stamp naming its commit), but neither the decline line nor its detail shows it, so the player cannot tell what to check out. Show the server's build in the decline (and so to a script such as the owner's join script, which could then offer to switch to it).
- Pulled into slice/view-and-join (U-GDMOOBYYAQMSTGHX), the owner, 2026-12-17; opened as a task there when it starts.
- Done under task/causes-told (U-K6FVFYK3QQ7NKBAN), criterion 5; dropped when that task closes.
