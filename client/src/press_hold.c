#include "press_hold.h"

void press_hold_init(PressHold *key, bool has_hold, uint32_t hold_ms)
{
    *key = (PressHold){ .has_hold = has_hold, .hold_ms = hold_ms };
}

/* Whether the key, down since `down_ms`, has been down for the hold time at `now_ms`. */
static bool held_long_enough(const PressHold *key, uint64_t now_ms)
{
    return now_ms - key->down_ms >= key->hold_ms;
}

PressHoldFiring press_hold_down(PressHold *key, uint64_t now_ms)
{
    if (key->state != PRESS_HOLD_UP) {
        return PRESS_HOLD_NOTHING;
    }
    key->down_ms = now_ms;
    if (!key->has_hold) {
        key->state = PRESS_HOLD_FIRED;
        return PRESS_HOLD_PRESS;
    }
    key->state = PRESS_HOLD_PENDING;
    return PRESS_HOLD_NOTHING;
}

PressHoldFiring press_hold_update(PressHold *key, uint64_t now_ms)
{
    if (key->state != PRESS_HOLD_PENDING || !held_long_enough(key, now_ms)) {
        return PRESS_HOLD_NOTHING;
    }
    key->state = PRESS_HOLD_FIRED;
    return PRESS_HOLD_HOLD;
}

PressHoldFiring press_hold_up(PressHold *key, uint64_t now_ms)
{
    PressHoldState was = key->state;
    key->state = PRESS_HOLD_UP;
    if (was != PRESS_HOLD_PENDING) {
        return PRESS_HOLD_NOTHING;
    }
    return held_long_enough(key, now_ms) ? PRESS_HOLD_HOLD : PRESS_HOLD_PRESS;
}

void press_hold_cancel(PressHold *key)
{
    key->state = PRESS_HOLD_UP;
}

bool press_hold_holding(const PressHold *key)
{
    return key->has_hold && key->state == PRESS_HOLD_FIRED;
}
