#include "mouse.h"

Turn mouse_turn(const MorkMouseSettings *mouse, float dx, float dy)
{
    /* The counts that pitch the view down. */
    float down = mouse->invert_pitch != 0 ? -dy : dy;
    return (Turn){ .turns = -dx * mouse->turns_per_count, .pitch_turns = -down * mouse->turns_per_count };
}
