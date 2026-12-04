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

#define MOVE(item, nudge) {STEP_MOVE, item, nudge, 0}
#define PRESS(button) {STEP_PRESS, 0, 0.0f, button}
#define RELEASE(button) {STEP_RELEASE, 0, 0.0f, button}
#define KEY_DOWN(key) {STEP_KEY_DOWN, 0, 0.0f, key}
#define KEY_UP(key) {STEP_KEY_UP, 0, 0.0f, key}
#define WAIT {STEP_WAIT, 0, 0.0f, 0}

// The gestures, each a list ended by a zeroed step; a drag's held keys go in between.
static const ShotStep clicks[][4] = {
    [GESTURE_CLICK] = {MOVE(0, 0.0f), PRESS(0), RELEASE(0)},
    [GESTURE_HOVER] = {MOVE(0, 0.0f)},
    [GESTURE_MENU] = {MOVE(0, 0.0f), PRESS(1), RELEASE(1)},
};
// The target sees the drag a frame after the source starts it, and takes the drop only once it
// has seen it.
static const ShotStep drag_start[] = {MOVE(0, 0.0f), PRESS(0), MOVE(0, DRAG_NUDGE), WAIT};
static const ShotStep drag_over[] = {MOVE(1, 0.0f), WAIT, MOVE(1, 1.0f)};
static const ShotStep turn[] = {KEY_DOWN(ImGuiKey_R), KEY_UP(ImGuiKey_R), WAIT};
static const ShotStep let_go[] = {WAIT, RELEASE(0)};

static void add_steps(ShotInput *input, const ShotStep *steps, int count) {
    for (int i = 0; i < count && steps[i].kind != STEP_END; i++) input->steps[input->step_count++] = steps[i];
}

#define ADD(input, steps) add_steps(input, steps, (int)(sizeof steps / sizeof steps[0]))

// "name" is a node; "name:x:y" a cell of the item grid `name`.
static DrawLocator locator_of(const char *target) {
    char name[64];
    int x, y;
    DrawLocator locator = {.cell_x = -1, .cell_y = -1};
    if (sscanf(target, "%63[^:]:%d:%d", name, &x, &y) == 3 && x >= 0 && y >= 0) {
        locator.cell_x = x;
        locator.cell_y = y;
    } else {
        snprintf(name, sizeof name, "%s", target);
    }
    locator.id = node_id_explicit(NODE_ID_KEYWORD, (const uint8_t *)name, strlen(name));
    return locator;
}

void shot_input_init(ShotInput *input, const Gesture *gesture) {
    *input = (ShotInput){.gesture = *gesture};
    if (gesture->from) input->locate[input->locate_count++] = locator_of(gesture->from);
    if (gesture->to) input->locate[input->locate_count++] = locator_of(gesture->to);
    if (gesture->kind != GESTURE_DRAG && gesture->kind != GESTURE_DROP) {
        if (gesture->kind != GESTURE_NONE) ADD(input, clicks[gesture->kind]);
        return;
    }
    // Shift is held as the drag starts, which takes half a stack.
    if (gesture->half) input->steps[input->step_count++] = (ShotStep)KEY_DOWN(ImGuiMod_Shift);
    ADD(input, drag_start);
    if (gesture->half) input->steps[input->step_count++] = (ShotStep)KEY_UP(ImGuiMod_Shift);
    ADD(input, drag_over);
    if (gesture->rotate) {
        ADD(input, turn);
        ADD(input, drag_over);
    }
    if (gesture->kind == GESTURE_DROP) ADD(input, let_go);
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
    if (input->step == input->step_count) return;
    const ShotStep *step = &input->steps[input->step++];
    ImGuiIO *io = igGetIO();
    switch (step->kind) {
    case STEP_MOVE: {
        const DrawLocator *at = &input->locate[step->item];
        ImGuiIO_AddMousePosEvent(io, at->x + step->nudge, at->y);
        break;
    }
    case STEP_PRESS: ImGuiIO_AddMouseButtonEvent(io, step->code, true); break;
    case STEP_RELEASE: ImGuiIO_AddMouseButtonEvent(io, step->code, false); break;
    case STEP_KEY_DOWN: ImGuiIO_AddKeyEvent(io, (ImGuiKey)step->code, true); break;
    case STEP_KEY_UP: ImGuiIO_AddKeyEvent(io, (ImGuiKey)step->code, false); break;
    case STEP_WAIT:
    case STEP_END: break;
    }
}

bool shot_input_check(const ShotInput *input) {
    if (input->step == input->step_count) return true;
    for (int i = 0; i < input->locate_count; i++) {
        const char *name = i == 0 ? input->gesture.from : input->gesture.to;
        if (!input->locate[i].found) fprintf(stderr, "gesture: no item or cell %s was drawn\n", name);
    }
    fprintf(stderr, "gesture: it did not play to its end before the shot\n");
    return false;
}
