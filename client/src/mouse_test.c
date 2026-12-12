/* The turn a mouse's movement asks for, by the settings and no window (unit_test.h): right turns
   right, toward the player pitches down unless the pitch is inverted, a full turn's counts turn once
   around, and a frame's movements add up. */

#include <math.h>

#include "mouse.h"
#include "test_check.h"
#include "unit_test.h"

/* Whether `a` is `b` but for the rounding of the products that reckoned it. */
static bool near(float a, float b)
{
    return fabsf(a - b) < 1e-6f;
}

void mouse_checks(void)
{
    MorkMouseSettings mouse = { .turns_per_count = 1.0f / 3600.0f, .invert_pitch = 0 };
    Turn still = mouse_turn(&mouse, 0.0f, 0.0f);
    check(still.turns == 0.0f && still.pitch_turns == 0.0f, "a mouse at rest turns nothing: %g, %g",
          (double)still.turns, (double)still.pitch_turns);
    Turn right = mouse_turn(&mouse, 900.0f, 0.0f);
    check(near(right.turns, -0.25f) && right.pitch_turns == 0.0f,
          "a quarter of a full turn's counts right turns a quarter turn right, away from +x: %g, %g",
          (double)right.turns, (double)right.pitch_turns);
    Turn around = mouse_turn(&mouse, -3600.0f, 0.0f);
    check(near(around.turns, 1.0f), "a full turn's counts left turn once around toward +x: %g", (double)around.turns);
    Turn toward = mouse_turn(&mouse, 0.0f, 36.0f);
    check(toward.turns == 0.0f && near(toward.pitch_turns, -0.01f),
          "toward the player pitches down by as much as the counts turn sideways: %g, %g", (double)toward.turns,
          (double)toward.pitch_turns);
    MorkMouseSettings inverted = { .turns_per_count = mouse.turns_per_count, .invert_pitch = 1 };
    Turn flipped = mouse_turn(&inverted, 900.0f, 36.0f);
    check(near(flipped.turns, -0.25f) && near(flipped.pitch_turns, 0.01f),
          "an inverted pitch pitches up toward the player and leaves the turn sideways as it was: %g, %g",
          (double)flipped.turns, (double)flipped.pitch_turns);
    MorkMouseSettings slower = { .turns_per_count = 1.0f / 7200.0f, .invert_pitch = 0 };
    Turn half = mouse_turn(&slower, 900.0f, 0.0f);
    check(near(half.turns, -0.125f), "twice the counts to a full turn turn half as far: %g", (double)half.turns);
    /* A frame's movements, each its own event, ask for their turns together. */
    Turn frame = turn_add(right, toward);
    check(near(frame.turns, -0.25f) && near(frame.pitch_turns, -0.01f),
          "a frame's movements ask for the turns of each together: %g, %g", (double)frame.turns,
          (double)frame.pitch_turns);

    /* The free key frees the pointer once; its OS repeat is taken but must not free the pointer the
       panel's closing restored. */
    constexpr uint32_t FREE_KEY = 256;
    check(mouse_key_down(FREE_KEY, FREE_KEY, false) == MOUSE_KEY_FREE, "a fresh press of the free key frees");
    check(mouse_key_down(FREE_KEY, FREE_KEY, true) == MOUSE_KEY_HELD, "a repeat of the free key is taken, frees nothing");
    check(mouse_key_down('W', FREE_KEY, false) == MOUSE_KEY_PASS && mouse_key_down('W', FREE_KEY, true) == MOUSE_KEY_PASS,
          "another key is not the pointer's");
}
