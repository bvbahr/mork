#include "mouse.h"

Turn mouse_turn(const MorkMouseSettings *mouse, float dx, float dy)
{
    /* The counts that pitch the view down. */
    float down = mouse->invert_pitch != 0 ? -dy : dy;
    return (Turn){ .turns = -dx * mouse->turns_per_count, .pitch_turns = -down * mouse->turns_per_count };
}

MouseKey mouse_key_down(uint32_t key_code, uint32_t free_key, bool repeat)
{
    if (key_code != free_key) {
        return MOUSE_KEY_PASS;
    }
    return repeat ? MOUSE_KEY_HELD : MOUSE_KEY_FREE;
}
