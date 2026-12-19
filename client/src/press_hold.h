#ifndef MORK_CLIENT_PRESS_HOLD_H
#define MORK_CLIENT_PRESS_HOLD_H

#include <stdint.h>

/* One key that carries two binds, a press and a hold, resolved once so that only one of them fires: the
   key held for the hold time is the hold, and a release sooner is the press. Down, update and up are
   all given the same clock, the frame's monotonic time in milliseconds. A key with no hold bind
   fires its press on key-down, so that only a key that pairs binds waits on the hold time. */

typedef enum {
    PRESS_HOLD_NOTHING,
    PRESS_HOLD_PRESS,
    PRESS_HOLD_HOLD,
} PressHoldFiring;

typedef enum {
    PRESS_HOLD_UP,
    /* Down, and neither bind has fired. */
    PRESS_HOLD_PENDING,
    /* Down, and one bind has fired: the press cannot fire any more. */
    PRESS_HOLD_FIRED,
} PressHoldState;

typedef struct PressHold {
    PressHoldState state;
    bool has_hold;
    uint32_t hold_ms;
    uint64_t down_ms;
} PressHold;

/* A key up, holding for `hold_ms` milliseconds if it `has_hold`. */
void press_hold_init(PressHold *key, bool has_hold, uint32_t hold_ms);

/* The key goes down at `now_ms`. A down while the key is already down is no new press and fires
   nothing: the OS repeating a key whose first press went elsewhere, as to a panel, starts nothing. */
PressHoldFiring press_hold_down(PressHold *key, uint64_t now_ms);

/* Fires the hold once the key has been down for the hold time, which is once per press. */
PressHoldFiring press_hold_update(PressHold *key, uint64_t now_ms);

/* The key goes up at `now_ms`. Past the hold time it fires the hold if no update has, so that a release
   that falls between two updates fires one hold, not a press; before it, the press. A key whose down was
   not seen is ignored. */
PressHoldFiring press_hold_up(PressHold *key, uint64_t now_ms);

/* Forgets a press under way and the hold's level, and fires nothing: a press that took place where the
   player was not, as a lost focus or an open panel. */
void press_hold_cancel(PressHold *key);

/* Whether a hold has fired and its key is still down: the hold's level. */
bool press_hold_holding(const PressHold *key);

#endif
