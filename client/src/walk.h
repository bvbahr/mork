#ifndef MORK_CLIENT_WALK_H
#define MORK_CLIENT_WALK_H

#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"
#include "press_hold.h"
#include "turn.h"

/* The player's walking, from the keys held to the inputs the server is told: one for each server
   tick, as the server expects, and no more. Turning and looking up and down are on keys too, so
   that a scripted player needs nothing of the window but key events. The walk is the control
   scheme on foot: it spends the turn the player asks for (turn.h), a played window's mouse's with
   its turn keys', on the player's facing and pitch. */

/* The steepest pitch the player may have, in turns either way: short of straight up or down, where
   the camera would have no way up left. */
constexpr float WALK_PITCH_LIMIT_TURNS = 0.24f;

typedef enum {
    WALK_FORWARD,
    WALK_BACK,
    WALK_LEFT,
    WALK_RIGHT,
    WALK_TURN_LEFT,
    WALK_TURN_RIGHT,
    WALK_PITCH_UP,
    WALK_PITCH_DOWN,
    WALK_JUMP,
    WALK_DESCEND,
    WALK_KEYS
} WalkKey;

/* What a key asks of the player once, in the core's words (MORK_ACTION_*): a press of F lets go of a
   ladder and a hold of it grabs one. */
typedef enum {
    WALK_NO_ACTION = MORK_ACTION_NONE,
    WALK_GRAB = MORK_ACTION_GRAB,
    WALK_LET_GO = MORK_ACTION_LET_GO,
} WalkAction;

/* How many keys the walk binds (KEYS in walk.c): every key the client holds but the one that frees the
   pointer. */
constexpr size_t WALK_BINDS = 11;

/* The actions a player has asked for and not yet sent, each in an input of its own. Four is far more
   than the frames a send can be skipped for hold, since each needs a press. */
constexpr size_t WALK_FIRINGS = 4;

typedef struct Walk {
    bool held[WALK_KEYS];
    /* The facing, in turns from +z toward +x. */
    float turns;
    /* Whether `turns` was taken from the server's facing for the player, as it is once, on the first
       step the server has placed it and before the first input, since the server keeps a
       character's facing between visits. The server sets the facing from the inputs alone after
       that; one that comes to set it itself (a teleport, a respawn) needs the walk to take it
       again, or the next input turns the player back. */
    bool facing_heard;
    /* How many placement changes of the player (view->player.resets) the walk has restarted for: a
       change leaves what the player was doing in a place it is no longer in (walk_step). */
    uint32_t resets_seen;
    /* How far above level the player looks, in turns. It moves no one; the server hears of it with
       every input, so that others see the player look up and down. */
    float pitch_turns;
    /* How fast the keys turn the player, in turns a second; from the content. */
    float turn_rate;
    /* How far the movement keys push, as a share of the way: 1 at the keyboard, which pushes them all
       the way; less walks slower, as a scripted player that walks rather than runs is driven. */
    float pace;
    /* The sequence number of the first input sent, 0 until one is: once the server says it applied
       it, the server steps the player. */
    uint32_t first_seq;
    /* The keys a scripted player holds, a bit for each WalkKey, from once the server steps it
       and it stands (walk_script), while `script_waits`. */
    uint32_t scripted_keys;
    bool script_waits;
    /* Whether a script that waits waits on whatever the server applied (walk_bar_script). */
    bool script_barred;
    /* The block to break or place that the next input carries, while `building`. */
    MorkBuild build;
    bool building;
    /* The ticks the last input sent and the last sent with a build are stamped for, 0 before one. */
    uint64_t sent_tick;
    uint64_t built_tick;
    /* The kit slot the next input takes into the hand, while `choosing`. */
    uint8_t hand;
    bool choosing;
    /* The movement mode the next input asks for, while `switching`. */
    MorkMovementMode mode;
    bool switching;
    /* How each key that pairs a press with a hold is resolved, by its row in KEYS. */
    PressHold binds[WALK_BINDS];
    /* The actions the keys fired and the inputs have not yet carried, oldest first; one goes with each
       input, and is taken off once it is sent. A firing that finds the queue full is lost, and
       counted. */
    WalkAction firings[WALK_FIRINGS];
    uint8_t firings_queued;
    uint32_t firings_dropped;
    /* A shuttling script (walk_shuttle): how far it goes before it turns back, 0 for none. From the step
       its keys are let go on, `shuttling` holds: where it set out from, the way it set out (x and z, from
       the facing), how far along that way the player stands, and the leg it walks, even outward and odd
       on its way back. */
    float shuttle_m;
    bool shuttling;
    MorkPosition shuttle_from;
    float shuttle_way[2];
    float along_m;
    uint32_t leg;
    /* A script that stops after walking a distance (walk_stop_after): how far it goes before letting go
       of forward, 0 for none. From the step its keys are let go on, `stopping` holds where it set out
       from and the way it faced; once it has walked that far `stopped` holds and forward stays clear at
       every step until a new placement starts it over. */
    float stop_after_m;
    bool stopping;
    bool stopped;
    MorkPosition stop_from;
    float stop_way[2];
} Walk;

/* A walk with no key held, facing +z and looking level, turning at `turn_rate` turns a second and
   pushing the movement keys all the way. A key that pairs a press with a hold fires the hold once held
   for `hold_ms` milliseconds. */
void walk_init(Walk *walk, float turn_rate, uint32_t hold_ms);

/* A key event for the walk: an OS key repeat is no new press, so a key whose first press the walk
   never saw (the devtools panel took it) does not start moving once the panel lets go. Releases
   always count. Defined here so the unit tests reach it without the core library. */
static inline void walk_key_event(Walk *walk, WalkKey key, bool down, bool repeat)
{
    if (!(down && repeat)) {
        walk->held[key] = down;
    }
}

/* Lets go of every key the keyboard holds, as a window that lost its focus must: no release of a key
   held through the loss ever arrives, and the key would walk on. A scripted player's keys are not the
   keyboard's: an active script keeps them held, and a script still waiting stays gated. The keys that
   pair a press with a hold fire nothing. */
void walk_release_keys(Walk *walk);

/* A key's event at `now_ms`, the frame's monotonic time in milliseconds, by the code the client holds it
   under (MorkHeldKey): the key's row in KEYS takes it, and a key with no row, a window's own, is
   ignored. A repeat is no new press, as walk_key_event has it. */
void walk_code_event(Walk *walk, uint32_t code, bool down, bool repeat, uint64_t now_ms);

/* Lets go of the presses the keys that pair a press with a hold have under way, and of the holds they
   fired, and fires nothing: the press took place where the player was not, as under the devtools panel,
   and its release must not count. */
void walk_cancel_presses(Walk *walk);

/* How many of the walk's rows name the key `code`. A key the pointer holds has none, and every other key
   the client holds has one. */
size_t walk_key_rows(uint32_t code);

/* The key a name names, as a scripted player's keys are given: forward, back, left, right,
   turn-left, turn-right, pitch-up, pitch-down, jump, descend. False when it names none. */
bool walk_key_named(const char *name, size_t length, WalkKey *key);

/* Sets how far the movement keys push (`pace`) to `share` of the way, held within 0 to 1. */
void walk_pace(Walk *walk, float share);

/* Sets the pitch to `turns` above level, held within `WALK_PITCH_LIMIT_TURNS`. */
void walk_pitch(Walk *walk, float turns);

/* The way the player faces, in radians from +z toward +x: what the next input tells the server,
   which sets the player's facing to it. */
float walk_yaw_radians(const Walk *walk);

/* How far above level the player looks, in radians. */
float walk_pitch_radians(const Walk *walk);

/* Has a scripted player hold `keys`, a bit for each WalkKey, from once the server steps it, which an
   input of its applied says, and it stands: a new player stands where it is put from the first word
   of it and is stepped once the chunks its step reads are held, and one whose character was left in the
   air stands once down, so that it walks from the ground, not on its way down, and its first keys
   are not spent while it waits for its chunks. No keys leaves the keys as a player holds them. */
void walk_script(Walk *walk, uint32_t keys);

/* Has a script that holds forward walk forward until it stands `metres` from where its keys were let go,
   along the way it faced then, walk back with the back key, still facing as it did, until it is at that
   place again, and so on. 0 for none. A new placement starts it over, at the leg the script began with. */
void walk_shuttle(Walk *walk, float metres);

/* Has a script that holds forward let go of forward once it stands `metres` from where its keys were
   let go, along the way it faced then, and keep it let go while the client runs on. 0 for none. A new
   placement starts it over. */
void walk_stop_after(Walk *walk, float metres);

/* Has a script that waits wait on while `barred`, whatever the server applied: a run that settles walks, as
   it builds, only once its view has settled, so that the settled window holds the walk whole. */
void walk_bar_script(Walk *walk, bool barred);

/* Has the next input carry `build`, in place of one still waiting: an input goes once a tick, and
   a tick takes one build. */
void walk_build(Walk *walk, const MorkBuild *build);

/* Drops the build that still waits for its input, if any. */
void walk_drop_build(Walk *walk);

/* Has the next input take the kit's `slot` into the hand, in place of a choice still waiting. The
   choice waits for the player to be in the world, as the hand is its character's and nothing of the
   world is aimed at. */
void walk_hand(Walk *walk, uint8_t slot);

/* Has the next input ask to move in `mode`, in place of a wish still waiting; it waits for the player
   to be in the world, as a choice of hand does. The server grants it or not, and the view's player
   says which mode it moves in. */
void walk_mode(Walk *walk, MorkMovementMode mode);

/* Turns the player by `asked`, the turn asked of it since the last step, and by the turn keys held
   over `dt` seconds, fires the holds that have been held until `now_ms`, and offers the core what the
   player wants (mork_core_walk), which stamps and sends it when the frame has an attempt left, and holds
   the build, the hand, the mode and the oldest action fired asked for until an input goes with them.
   Nothing until the server has said where the player is. A choice of hand past the kit of `content`, the
   joined world's, is dropped, said on stderr: a key, a script or a choice made before the join named a
   slot this world's kit does not have, and the hand stays as it was. When the server has put the player
   somewhere or faced it (the view's player counts a reset), the walk starts over before anything else:
   the facing and the pitch are the server's, the turn asked since and the build, the hand, the mode and
   the actions waiting are dropped, with the presses under way, and a scripted player waits for its first
   input of the new placement to be applied as it did at its join. While the view's player is barred, a
   newer placement heard and not yet published, the turn is spent and nothing is sent or gated. False,
   after saying why on stderr, when the core gives an error. */
bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content, Turn asked, float dt,
               uint64_t now_ms);

#endif
