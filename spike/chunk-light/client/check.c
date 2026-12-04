#include "check.h"

#include <math.h>
#include <stdio.h>

/* Float noise between the shader's level and the sim's integer one. */
#define TOLERANCE 0.02f
/* How close to a voxel edge a point is too close to name its voxel. */
#define EDGE_MARGIN 0.01f

static bool near_edge(float coordinate)
{
    float f = coordinate - floorf(coordinate);
    return f < EDGE_MARGIN || f > 1.0f - EDGE_MARGIN;
}

CheckResult check_light(ClWorld *world, const Scene *scene, const float *levels, const float *points, int width,
                        int height)
{
    CheckResult r = { 0 };
    double excess = 0.0;
    const ClWorldPos eye = scene->camera.pos;
    int cones = scene->flashlight ? 1 : 0;
    for (int i = 0; i < width * height; i++) {
        const float *level = &levels[i * 4];
        const float *point = &points[i * 4];
        if (point[3] == 0.0f) {
            continue;
        }
        int axis = ((int)point[3] - 1) / 2;
        float q[3] = { eye.offset.x + point[0], eye.offset.y + point[1], eye.offset.z + point[2] };
        if ((axis != 0 && near_edge(q[0])) || (axis != 1 && near_edge(q[1])) || (axis != 2 && near_edge(q[2]))) {
            r.edge_skipped++;
            continue;
        }
        ClWorldPos p = cl_pos_translated(eye, (ClVec3){ point[0], point[1], point[2] });
        float sim = (float)cl_world_perceived_light(world, p, (uint8_t)scene->sky_level, &scene->cone, (uint32_t)cones);
        float drawn = level[0];
        r.samples++;
        if (sim > 0.0f) {
            r.lit++;
            excess += drawn - sim;
        }
        if (drawn < sim - TOLERANCE) {
            r.darker++;
            if (sim - drawn > r.worst) {
                r.worst = sim - drawn;
                r.worst_voxel = (ClVoxel){
                    eye.chunk.x * CL_EDGE + (int)floorf(q[0]),
                    eye.chunk.y * CL_EDGE + (int)floorf(q[1]),
                    eye.chunk.z * CL_EDGE + (int)floorf(q[2]),
                };
            }
        }
    }
    r.mean_excess = r.lit > 0 ? (float)(excess / r.lit) : 0.0f;
    return r;
}

bool check_report(const char *name, const CheckResult *r)
{
    printf("check %-12s samples %7d  sim-lit %7d  edge-skipped %5d  mean excess %5.2f  darker %d", name, r->samples,
           r->lit, r->edge_skipped, r->mean_excess, r->darker);
    if (r->darker > 0) {
        printf("  (worst %.2f at voxel %d %d %d)", r->worst, r->worst_voxel.x, r->worst_voxel.y, r->worst_voxel.z);
    }
    printf("\n");
    return r->darker == 0;
}
