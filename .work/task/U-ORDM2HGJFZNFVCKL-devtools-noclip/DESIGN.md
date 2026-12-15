# Design

## Problem
Flight collides; noclip must not, and its danger is the moment it ends. The step's box test (`Collider` in `core/src/movement.rs`) stops at the first solid face beyond the box's leading face. A walker can step out of a wall thinner than its box. Inside thicker rock, though, it finds a face in every direction, so an actor turned back to walking or flying there is held fast for good. The step keeps an actor in the world's heights only because `Solids::solid` reports the sky past the top and the bedrock past the bottom as solid. `MorkPosition::moved` has no vertical bound, and `holds_around` takes chunks outside the world for held, so a mode that tests no box has to bound the heights itself. And a tick of a mode that tests nothing must still not carry the actor past the chunks the step waits on (`holds_around`, `STEP_REACH_CHUNKS`).

## Approach

### The mode: `fly_through`, a branch of the one step
- `MorkMovementMode` gains `FlyThrough = 2`, appended as the enum's comment asks, so walk and fly keep their wire and C values. It fits the actor's two mode bits; the flags byte does not grow.
- In `step`, the mode picks the velocity and whether the box is tested. `fly_through` takes its velocity from `flying` with the kind's fly-through part (the same keys as flight: across, the jump rises, the descend sinks, no gravity) and moves the position by it on every axis with no box test. The step clamps the box to the world's heights (`MIN_Y` to `MAX_Y` in metres, less the box's height), zeroing the vertical speed it clamps. It is never grounded (D-LXITY4FRZ3FZWPD2), so nothing that reads the flag (the step lag, the doll) needs to know the mode. Horizontally it is bounded only by the world's numbers, as every mode is: chunks off the world's edge count as held, but the edge is some 5×10⁸ m away, out of reach in play. An actor out there stays in `fly_through` by the leaving rule.
- The texts that assume one movement part are updated with it:
  - `MorkFlight::validate` takes the part's name for its messages (`flight.speed`, `fly_through.speed`);
  - `MorkModeAdmission::KindCannot`'s doc names both parts;
  - the module doc no longer says every mode collides through the one box.
- Why a branch of the step, not a second function: the step is the one place an actor moves (D-PEN2IMC2LDAPWBO2), and the server, the mobs and the client's replay already call it.

### Leaving it inside blocks
The asked mode waits for a clear box:
- **The core judges.** `movement` gains one pure function, the mode an actor asking for a mode moves in this tick: the asked one, except that an actor in `fly_through` whose box overlaps a solid voxel stays in `fly_through`. Entering any mode, and leaving `fly_through` outside blocks, take effect at once. The test is the collider's own `overlaps`, so "clear" means what the walk's box test means.
- **The server holds the ask, in the seat's `Pilot`.** The pilot keeps the mode last admitted for its player. An input's mode, once admitted, replaces it, and each tick the step's mode is the core's answer for it. The pilot's `restart` sets the ask to the placed state's mode. Seating, a reset and every relocation (`Sim::place`, D-NTKW5HHXYHUXCDWG) all pass through `restart`. So a placed player never drops back into a mode it was taken out of, and the ask never outlives the session (D-O6BDOCIVQ4Z5N5CU).
- **The snapshot tells the mode stepped in.** While the ask waits, the actor is told in `fly_through`. The client's panel shows Noclip on, which is true. Each tick's mode is judged from the state before the step, so a box clear at tick N is told walking at N+1. The client mispredicts only at that switch, as it does now for every mode change.

Why the ask is the server's and not a field of `ActorState`: `ActorState` is what the snapshot tells of an actor, and the flags byte has no room for a second mode (D-WVI7RZ4E2DOVIKAN). A field the wire cannot carry would make the client's copy of the state a guess. The ask is a wish, like the held keys, which the server already holds per seat and the snapshot does not tell. The rule stays in the core, so a mob that phases, or the client once it predicts a mode change from its own ask, uses the same function rather than a copy.

While the ask waits, the actor moves as a fly-through actor does: it hangs where nothing is asked of it, and the walk's keys carry it out. The player walks out of the wall; nothing moves them.

### Content: the speeds and the tool
- **A habitus part of its own.** `MorkHabitus` gains `fly_through`, a `MorkFlight` like `flight` (`able`, `speed`, `climb_speed`, `acceleration`; plain data across the C API, absent or `null` for a kind that has none). A kind passes through blocks only because content says so (D-TCYKJKATCXJSE3NR's rule, extended). A bird that flies does not phase. A ghost that phases need not fly. Fed into the identity with every other tunable.
- **The speed keeps a tick within the held reach.** `validate_against_tick` counts the fly-through speeds among the fastest, so content is refused at load when a tick at the tick rate would carry the actor past the chunk held around it. `highest_speed` counts them too. So does the remotes' teleport test (`capi/src/remotes.rs#hear_step`), which today reads flight alone. It should take its fastest from the habitus (`highest_speed`) rather than compute it again, so that a fast fly-through move is not taken for a teleport. That test compares the distance across only, while `highest_speed` also counts the climb speeds. A kind that climbs faster than it moves across gets a looser teleport test, which is acceptable: a looser test only lets a real teleport be eased, and teleports do not exist yet.
- **The admission.** `server/src/devtools.rs#admission` admits `FlyThrough` under the grant first, then the kind's part. The welcome's admissions grow by one entry, and the client's panel shows Noclip unusable with the existing reasons.
- **The base content.** The player's habitus gets `fly_through: { speed: 20.0, climb_speed: 12.0, acceleration: 60.0 }`. That is twice flight's, since noclip is for getting somewhere through what flight must go around. It is within the reach: 20 m/s at 30 Hz is 0.67 m a tick. Feel is the owner's to judge. `DevtoolMechanism` gains `fly_through`. The client's tool list gains `{ id: 'noclip', words: ui:noclip, key: 'N', mechanism: 'fly_through' }` after Flight. `en.ts` says `Noclip`. N is free of the held keys, the kit's and the reserved ones, and the load checks it. "Noclip" appears only in content and the client's log of tool ids; the engine says `fly_through`.
- **The test pack** (`content/packs/mork.test.ts`) gives its player `fly_through: { speed: 8.0, climb_speed: 4.0, acceleration: 20.0 }` and leaves its mobs without one, as it does for flight. These are no faster than its flight, with a comment saying why. `highest_speed` sizes the contested-place margins of `impaired_contested_place` (`server/tests/scenarios/walk.rs`) and of `server/tests/world.rs`'s like test. A faster test player would grow those margins past the 5 m reach and break them.
- **The README's controls paragraph** gains Noclip: its key, N, and that turning it off inside blocks keeps it on until the box is clear.

### The client's replay
A fly-through step reads no voxel, so the replay's gap (`Terrain::gap`, set when a read hits data the client cannot vouch for) never fires. Left alone, the client would show its player flying on into chunks it does not hold while the server waits there (D-4CXQJOFPTWSCCYRH). After every step, `advance` (`core/src/predict.rs`) gives up as `Missing` unless every chunk the box touches is `ChunkHeld::Resident`, whatever the mode. This is one check with no branch on the mode. A walker is unaffected, since its own reads already fail there. This keeps prediction's promise that nothing is shown that the server's data could not support. The test `Scene` answers `chunk_held` as a constant today; it must answer through the test's seam so the new test can withhold a chunk.

### Determinism (D-276Z5EFVMZJ73CIW)
- The fly-through branch is plain f32 multiplies, adds and clamps in a fixed order. It uses no host maths, and its heading goes through `heading_sin_cos` like every mode's.
- The leaving test is the collider's layer arithmetic, already pinned through the walk.
- The pin (`the_step_is_pinned_across_builds`) gains a trajectory, `through`:
  - a walker granted `fly_through` rises off the floor and crosses the screened wall;
  - it turns back into the wall and asks to walk while its box overlaps it (the trajectory's driver calls the core's leaving function each tick, as the sim does), and hangs;
  - it walks out, takes walking once clear, and falls and lands, so the switch is tested under gravity.

  Its walls and speeds are explicit in `pinned_habitus` (which gains a fly-through part), so no content edit moves the pin.
- In two steps, so the old bits are proved untouched (L-6DHJHC7BSF6ZVBJG):
  1. The `fly_through` branch lands first with the digest unchanged at `16_766_201_874_696_182_323`. That proves the eight existing trajectories keep their bits.
  2. Then `through` is added and moves the digest once, reviewed against the trajectories, on every CI host.

### Static allocation (D-PSG42SGCEEZ762OS)
Nothing new allocates:
- the mode is a value;
- the ask is a fixed field of the seat's `Pilot` in the server block;
- the habitus part is a fixed struct;
- the welcome's admissions are an array sized by `MOVEMENT_MODES`;
- the tool list stays within `MAX_DEVTOOLS`.

The steady-tick allocation tests (`server/tests/allocation.rs`) cover the sim as it is.

### Test plan, test-first
Each test is written and seen failing before the code it proves.
1. `core/src/movement.rs`:
   - `a_fly_through_actor_passes_through_a_wall_and_a_floor_at_its_speeds`: across and down through solid, at the part's speeds, mode kept, never grounded.
   - `a_fly_through_actor_is_held_to_the_world_s_heights`: rising at the top and sinking at the bottom stop inside the world, with the vertical speed zeroed.
   - `a_fly_through_actor_of_a_kind_with_none_walks`.
   - `leaving_fly_through_inside_blocks_waits_for_a_clear_box`: walk and fly asked inside a wall wait, and are taken the first tick the box is clear; entering a mode is immediate.
   - The `through` trajectory in the pin, with its assertions in `the_pinned_trajectories_do_what_each_is_pinned_for`. It is added after the branch has landed with the old digest (Determinism, above).
2. `core/src/content/habitus.rs`: `a_fly_through_part_past_the_held_reach_is_refused`, and `the_highest_speed_is_the_fastest_of_the_modes_the_kind_moves_in` extended.
3. `core/src/content/client.rs`: the `fly_through` mechanism parses, and its mode is `FlyThrough`.
4. `server/src/devtools.rs`: the admission table for three modes.
   `server/src/pilot.rs`: `a_restart_sets_the_ask_to_the_placed_mode`. A pilot asked for `fly_through`, then restarted with a walking state, asks for walking.
5. `core/src/protocol.rs`:
   - the flags byte and an input's mode carry `FlyThrough`;
   - the first value no mode has is refused, as now.
6. `core/src/predict.rs`: `a_fly_through_replay_gives_up_where_the_client_holds_no_chunk`.
7. `capi/src/remotes/tests.rs`: a fly-through move at its speed is no teleport.
8. `server/tests/scenarios/walk.rs`: the phase `fly_through_the_wall_and_leave_inside_it`, after `fly_under_a_ceiling_and_land`.
   - The player starts on the near side.
   - It goes through the way's wall to the run-out.
   - It comes back into the wall, stops while overlapping it and asks to walk. `choose_mode` returns `FlyThrough`. Its position holds over a few ticks of nothing asked.
     - The wall is one voxel (0.5 m) thick, and at the base's 20 m/s stopping takes about 3.3 m. So the phase is driven by a partial `forward` (16 or so) or a counted few ticks, never full speed.
     - It asserts the box overlaps the wall before it asks to walk.
     - It never runs past the chunks the client holds (`wall_z + 6`).
     - The whole phase stays under about 100 ticks and prints its tick count.
   - It walks back out. It is told walking once clear, grounded on the floor under the flight phase's ceiling.
   - It ends on the near side, where the later phases expect it; the coder checks each later phase's assumptions.
   - No new server, so no `servers.txt` line.
9. The client: `client/src/devtools_keys_test.c` and `ui_test_main.c` cover a third mode in the tool table. `MODE_NAMES` in `client/src/window_main.c` names `fly_through`. The window UI scenario's panel shots show both tools, and a step presses N. That step lengthens a non-Rust step of the suite, so one counted `mise run suite-measure` runs before the merge (AGENTS.md, Adding a test, item 5).

## Alternatives considered
- **The ask as a field of `ActorState`, the step taking it when clear.** The rule would sit inside the step itself. But `ActorState` would then hold a field the snapshot cannot tell, since the flags byte has no room and a byte more costs datagram room, so the client's base would invent it. Lost to the ask held as the wish it is.
- **Deny leaving inside blocks** (the ask dropped, the player presses again once clear). It is simpler, but the player would have to find the moment they are clear, and the slice's design asks for the switch to follow the ask.
- **Lift the player to the nearest place they can stand** (`movement::stand` on their column). The player is never inside anything after the switch. But it moves them where they did not ask to go: up a mountain's whole height from a cave, or through a ceiling they were under. It is the owner's call in play (the last criterion); this design's default keeps them where they are.
- **One habitus part for both modes** (fly-through at flight's speeds). It needs less content, but every kind that flies could then pass through walls once a brain or a grant asks, and noclip could not be tuned apart from flight.
- **Noclip as a flag on flight** (one tool, collision switched): the owner asked for two tools (slice DESIGN.md).

## Risks & open questions
- **N cannot cancel a waiting leave.** `ask_tool` (`client/src/window_main.c`) toggles against the told mode. While the leave waits, the snapshot says `fly_through`, so every press of N asks to walk again. The server would take a re-asked `fly_through`, but the client never sends one. A player who changes their mind inside a wall walks out and presses N again. B-SSH5KSN6OQL55IUE's fix, toggling against the outstanding ask (`walk->mode` already persists after sending), fixes this too. Owner item 3.
- **`highest_speed` sizes margins elsewhere.**
  - The contested-place margins in `server/tests/scenarios/walk.rs#impaired_contested_place` and `server/tests/world.rs`: kept by the test pack's slower part (The test pack, above).
  - The client's crowd margin for predicted builds (`core/src/predict/view.rs:124`): it doubles for every base player as `highest_speed` goes from 10 to 20 m/s, so more builds near other players are left unjudged. It is read in the crowd run's figures; a faster noclip in content costs every builder near a player of that kind.
- **Fast moves across chunk edges.** At 20 m/s noclip outruns flight. The server waits wherever the chunks around the actor are not held, so the player hangs at the edge of the loaded world rather than falling through it. The client's replay gives up there too (The client's replay, above). Play will show whether the sim's reach loads ahead fast enough; the speed is content, and the owner judges it.
- **A character that comes back inside blocks** is held fast walking (D-O6BDOCIVQ4Z5N5CU). Noclip makes this easy, and a build over an absent character already can. Out of this task; owner question 2, and a backlog item.
- **The pin's digest moves.** That is expected and reviewed; a host that disagrees fails windows-run or linux, and the trajectory names the step that differs.
- **The protocol digest changes** (a new mode value, a third admission). Every client and server rebuild together, which pre-alpha accepts (D-4Y4EBIKXBMFBDA77).
- **Files shared with task/devtools-playtest**, which is coding now:
  - `README.md`'s devtools paragraph;
  - `tools/harness/src/run/window_ui.rs`: noclip adds an N press and shots, while playtest changes the set its forget phase serves and deletes `devtools-denied.content.ts` (its denied shots will then list Noclip as not granted too);
  - the C API digest: noclip changes the header (`MorkHabitus` gains a part, `MORK_MOVEMENT_MODES` becomes 3), and playtest adds a call.

  Whichever merges second rebases onto the first and regenerates the digest (`capi/src/ffi.rs`).

The owner's items are in STATE.md, non-blocking, each with its default.
