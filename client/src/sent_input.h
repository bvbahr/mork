#ifndef MORK_CLIENT_SENT_INPUT_H
#define MORK_CLIENT_SENT_INPUT_H

#include "mork_core.h"

/* The inputs sent whose action and level are kept: the first of them. */
constexpr int SENT_INPUTS_KEPT = 16;

/* What the walk last offered the core, in place of the core, for the unit tests of what walks (walk_test.c,
   dig_test.c). The test sets `outcome`, which says what came of it. `calls` counts the inputs sent; `offers`
   every offer. */
typedef struct SentInput {
    int calls;
    int offers;
    int8_t forward;
    int8_t strafe;
    uint16_t yaw;
    int16_t pitch;
    bool hand;
    bool build;
    /* The build last offered, while `build`. */
    MorkBuild built;
    bool mode;
    /* The action and the level of the input last offered, and of each input sent. */
    uint8_t action;
    uint8_t grabbing;
    uint8_t actions[SENT_INPUTS_KEPT];
    uint8_t levels[SENT_INPUTS_KEPT];
    uint32_t seq;
    /* The tick the last input sent is stamped for, each one after the last unless a test moves it on. */
    uint64_t tick;
    MorkWalkOutcome outcome;
} SentInput;

extern SentInput sent;

#endif
