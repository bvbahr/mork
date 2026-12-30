#ifndef MORK_CLIENT_MADE_UP_GPU_H
#define MORK_CLIENT_MADE_UP_GPU_H

#include "sokol_gfx.h"

/* The draws kept: the first of them. */
constexpr int MADE_UP_DRAWS_KEPT = 64;

/* What is asked of the GPU made up for the unit tests of what draws, and what was drawn on it (actors_scene_test.c
   has its calls). A test that sets `kept` has its draws noted here, of any resources, and not judged as the actors'
   are. */
typedef struct MadeUpDraws {
    bool kept;
    /* The make, counted from 1 from when this is set, that the GPU refuses; 0 for none. */
    uint32_t refuses;
    int count;
    struct {
        int first;
        int elements;
        int instances;
    } drawn[MADE_UP_DRAWS_KEPT];
} MadeUpDraws;

extern MadeUpDraws made_up_draws;

#endif
