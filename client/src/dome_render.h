#ifndef MORK_CLIENT_DOME_RENDER_H
#define MORK_CLIENT_DOME_RENDER_H

#include "camera.h"
#include "dome.h"
#include "sokol_gfx.h"

/* Draws the dome (dome.h) with one triangle behind all that has been drawn, so that only the pixels nothing else took
   are worked out. sg_shutdown releases what it holds. */
typedef struct DomeRenderer {
    sg_pipeline pipeline;
    /* The clouds' lattice; no image without clouds. */
    sg_view lattice;
    sg_sampler sampler;
    bool clouds;
} DomeRenderer;

/* For a pass of the world's, or with `checked` of a check run's: there it writes the picture and neither of the check's
   targets. With the clouds and the dither of `look` or without. False, after saying why on stderr, when the GPU refuses
   a part of it. */
bool dome_init(DomeRenderer *renderer, const DaylightLook *look, bool checked);

/* Inside the world's pass, once all that stands in the world is drawn. */
void dome_draw(const DomeRenderer *renderer, const Dome *dome, const Camera *camera, float aspect);

#endif
