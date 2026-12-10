#ifndef MORK_CLIENT_TURN_H
#define MORK_CLIENT_TURN_H

/* A turn the player asks for, from the mouse and from the turn keys. It says how far they want to
   turn, not what turns: the control scheme in use spends it, and the one there is, on foot, turns
   the player's facing and pitch by it (walk_step). The camera is placed apart, from the facing and
   pitch the scheme made of it (walk_yaw_radians, walk_pitch_radians), so a scheme that turns
   something else spends the same turn. */
typedef struct {
    /* From +z toward +x, as the facing turns: turning right is the way it decreases. */
    float turns;
    /* Up. */
    float pitch_turns;
} Turn;

/* Both turns, one after the other. */
static inline Turn turn_add(Turn a, Turn b)
{
    return (Turn){ .turns = a.turns + b.turns, .pitch_turns = a.pitch_turns + b.pitch_turns };
}

#endif
