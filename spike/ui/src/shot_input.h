#ifndef SHOT_INPUT_H
#define SHOT_INPUT_H

#include <stdbool.h>

#include "draw_list_render.h"
#include "options.h"

// Plays a shot's gesture into ImGui as a player's pointer and keys would: it waits until its
// items are on screen and settled, as a window that sizes itself moves on the frames after it
// appears, then makes one input change per frame, which is all ImGui takes in a frame and what a
// drag needs to be seen as one.

typedef enum {
    STEP_END, STEP_MOVE, STEP_PRESS, STEP_RELEASE, STEP_KEY_DOWN, STEP_KEY_UP, STEP_CHAR, STEP_WAIT
} ShotStepKind;

typedef struct ShotStep {
    ShotStepKind kind;
    int item;          // for a move: which item, 0 or 1
    float nudge;       // for a move: pixels right of the item's centre
    int code;          // for a press or release, the button; for a key, the key; for a char, it
} ShotStep;

// The longest gesture: a click, then a character for each byte an input holds.
enum { SHOT_MAX_STEPS = 48 };

typedef struct ShotInput {
    Gesture gesture;
    ShotStep steps[SHOT_MAX_STEPS];
    int step_count;
    DrawLocator locate[2];   // the gesture's items, for the renderer to find
    int locate_count;
    float last_x[2], last_y[2];
    int still_frames;        // frames the items have stayed where they are
    int step;                // the next step; 0 until the items are found and still
} ShotInput;

// False, after saying why on stderr, when the gesture cannot be played: a key it does not know,
// or more keys or text than it plays.
bool shot_input_init(ShotInput *input, const Gesture *gesture);
// Makes the gesture's next change, if it is due on frame `frame_index`.
void shot_input_frame(ShotInput *input, int frame_index);
// Whether the gesture played to its end; complains on stderr when it did not.
bool shot_input_check(const ShotInput *input);

#endif
