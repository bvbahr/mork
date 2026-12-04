#include "shot_input.h"

#include <stdio.h>
#include <string.h>

#include "cimgui.h"
#include "node_id.h"

// The first frame a gesture may start on: the script thread has drawn by then on any machine
// this runs on, and the items are found or never will be.
enum { FIRST_FRAME = 4, SETTLE_FRAMES = 3 };
// Past ImGui's drag threshold, so a press becomes a drag.
static const float DRAG_NUDGE = 12.0f;

typedef enum { STEP_END, STEP_MOVE, STEP_PRESS, STEP_RELEASE, STEP_WAIT } StepKind;

typedef struct Step {
    StepKind kind;
    int item;          // for a move: which item, 0 or 1
    float nudge;       // for a move: pixels right of the item's centre
    int button;        // for a press or release
} Step;

#define MOVE(item, nudge) {STEP_MOVE, item, nudge, 0}
#define PRESS(button) {STEP_PRESS, 0, 0.0f, button}
#define RELEASE(button) {STEP_RELEASE, 0, 0.0f, button}
#define WAIT {STEP_WAIT, 0, 0.0f, 0}
#define END {STEP_END, 0, 0.0f, 0}

enum { MAX_STEPS = 12 };

static const Step scripts[][MAX_STEPS] = {
    [GESTURE_NONE] = {END},
    [GESTURE_CLICK] = {MOVE(0, 0.0f), PRESS(0), RELEASE(0), END},
    [GESTURE_HOVER] = {MOVE(0, 0.0f), END},
    [GESTURE_MENU] = {MOVE(0, 0.0f), PRESS(1), RELEASE(1), END},
    // The target sees the drag a frame after the source starts it, and takes the drop only once
    // it has seen it.
    [GESTURE_DRAG] = {MOVE(0, 0.0f), PRESS(0), MOVE(0, DRAG_NUDGE), WAIT, MOVE(1, 0.0f), WAIT, MOVE(1, 1.0f), END},
    [GESTURE_DROP] = {MOVE(0, 0.0f), PRESS(0), MOVE(0, DRAG_NUDGE), WAIT, MOVE(1, 0.0f), WAIT, MOVE(1, 1.0f), WAIT,
                      RELEASE(0), END},
};

static uint64_t keyword_id(const char *name) {
    return node_id_explicit(NODE_ID_KEYWORD, (const uint8_t *)name, strlen(name));
}

void shot_input_init(ShotInput *input, const Gesture *gesture) {
    *input = (ShotInput){.gesture = *gesture};
    if (gesture->from) input->locate[input->locate_count++] = (DrawLocator){.id = keyword_id(gesture->from)};
    if (gesture->to) input->locate[input->locate_count++] = (DrawLocator){.id = keyword_id(gesture->to)};
}

// Whether the items have been found where they were on each of the last few frames.
static bool settled(ShotInput *input) {
    bool still = true;
    for (int i = 0; i < input->locate_count; i++) {
        const DrawLocator *at = &input->locate[i];
        still = still && at->found && at->x == input->last_x[i] && at->y == input->last_y[i];
        input->last_x[i] = at->x;
        input->last_y[i] = at->y;
    }
    input->still_frames = still ? input->still_frames + 1 : 0;
    return input->still_frames >= SETTLE_FRAMES;
}

void shot_input_frame(ShotInput *input, int frame_index) {
    // Once started, the gesture moves items itself, as a drag does.
    if (input->step == 0 && (frame_index < FIRST_FRAME || !settled(input))) return;
    const Step *step = &scripts[input->gesture.kind][input->step];
    if (step->kind == STEP_END) return;
    input->step++;
    ImGuiIO *io = igGetIO();
    switch (step->kind) {
    case STEP_MOVE: {
        const DrawLocator *at = &input->locate[step->item];
        ImGuiIO_AddMousePosEvent(io, at->x + step->nudge, at->y);
        break;
    }
    case STEP_PRESS: ImGuiIO_AddMouseButtonEvent(io, step->button, true); break;
    case STEP_RELEASE: ImGuiIO_AddMouseButtonEvent(io, step->button, false); break;
    case STEP_WAIT:
    case STEP_END: break;
    }
}

bool shot_input_check(const ShotInput *input) {
    if (scripts[input->gesture.kind][input->step].kind == STEP_END) return true;
    for (int i = 0; i < input->locate_count; i++) {
        const char *name = i == 0 ? input->gesture.from : input->gesture.to;
        if (!input->locate[i].found) fprintf(stderr, "gesture: no item with id :%s was drawn\n", name);
    }
    fprintf(stderr, "gesture: it did not play to its end before the shot\n");
    return false;
}
