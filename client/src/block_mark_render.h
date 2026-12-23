#ifndef MORK_CLIENT_BLOCK_MARK_RENDER_H
#define MORK_CLIENT_BLOCK_MARK_RENDER_H

#include "block_mark.h"
#include "sokol_gfx.h"

/* Draws the mark on the block aimed at (block_mark.h): one draw of a cube its vertex stage makes, so it
   holds no buffer. sg_shutdown releases it. */
typedef struct BlockMarkRenderer {
    sg_pipeline pipeline;
} BlockMarkRenderer;

/* False, after saying why on stderr, when the GPU refuses the pipeline. */
bool block_mark_init(BlockMarkRenderer *renderer);

/* Inside the world's pass, once the world is drawn: the mark over what it lies on, hidden by what stands
   in front of it. Never in a check run's pass, whose second target the pipeline does not write: such a
   run holds the content's viewpoints, not the player's eyes. */
void block_mark_draw(const BlockMarkRenderer *renderer, const BlockMark *mark);

#endif
