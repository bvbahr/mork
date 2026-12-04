#ifndef CHUNK_LIGHT_CHECK_H
#define CHUNK_LIGHT_CHECK_H

/* The light check: rendering never shows a point darker than the sim says it is lit. For every
   pixel the light check pass drew, the level the shader lit it with is compared with the core's
   perceived light at the same point, the middle of the open voxel in front of the face. Levels
   are compared before albedo, ambient occlusion, face shading and fog, which only colour them. */

#include <stdbool.h>

#include "chunk_light.h"
#include "scene.h"

typedef struct CheckResult {
    int samples;
    /* Pixels within a hair of a voxel edge, where the point may round into the neighbour. */
    int edge_skipped;
    /* Samples the sim lights at all. */
    int lit;
    int darker;
    /* The most the render undercuts the sim (0 when it never does), and where. */
    float worst;
    ClVoxel worst_voxel;
    /* How much brighter the render is than the sim, on average, where the sim lights. */
    float mean_excess;
} CheckResult;

/* Compares one check frame: `levels` and `points` as gpu_render_check reads them back. */
CheckResult check_light(ClWorld *world, const Scene *scene, const float *levels, const float *points, int width,
                        int height);
/* Prints the result; returns whether it passes. */
bool check_report(const char *name, const CheckResult *result);

#endif
