#ifndef MORK_CLIENT_BLOCK_MARK_H
#define MORK_CLIENT_BLOCK_MARK_H

#include "camera.h"
#include "mork_core.h"

/* The mark in the world on the block that breaking where the player's eyes aim digs: the block's
   outline, a slant's, a panel's or a post's as it is (MorkAim's mark_size and mark_lean), and a tint on the side aimed at, in the look's colours (MorkBlockMark). Which block and
   which side is the core's answer (MorkAim), the one the crosshair and a build are taken from; nothing
   here looks for it. The mark's place and look, plain arithmetic the unit tests link; block_mark_render.h draws it. */

/* The mark's place, which its vertex stage takes. */
typedef struct BlockMarkPlacement {
    float view_proj[16];
    /* What the mark frames, in metres and a little drawn in to the eye (block_mark.c's NEARER): its low corner
       relative to the eye, and its edges, the height being that at its corner of the least x and z. The corner's
       fourth is 1, and -1 with the eye within, which turns the box inside out. */
    float corner[4];
    float size[4];
    /* How much higher its top is at its far end along x, and along z: over a slant. */
    float lean[4];
} BlockMarkPlacement;

/* Its look, which its fragment stage takes: colours sRGB with their opacity last. */
typedef struct BlockMarkShade {
    float outline[4];
    float tint[4];
    /* The way the side aimed at faces, all 0 for none, as with the eye in the block; the fourth is the
       outline's width in pixels. */
    float side[4];
} BlockMarkShade;

typedef struct BlockMark {
    BlockMarkPlacement placement;
    BlockMarkShade shade;
    /* Whether the outline also draws through the ground lying over the block. */
    bool over_ground;
} BlockMark;

/* The mark of the block `aim` marks, seen by `camera` in a picture `aspect` times as wide as it is tall,
   into `out`. False when there is none to draw: the aim marks nothing, or `crosshair` or its mark is not
   shown. */
bool block_mark_of(const MorkCrosshair *crosshair, const MorkAim *aim, const Camera *camera, float aspect,
                   BlockMark *out);

#endif
