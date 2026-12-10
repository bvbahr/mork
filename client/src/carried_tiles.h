#ifndef MORK_CLIENT_CARRIED_TILES_H
#define MORK_CLIENT_CARRIED_TILES_H

#include <stdint.h>

/* The carried lights binned by tile of the picture (slice/night PLAN §3): for each square of
   CARRIED_TILE by CARRIED_TILE pixels, a mask of the listed lights whose reach the square may show,
   so that a fragment loops only over the lights its tile's mask holds. Kept apart from the GPU's
   side, so that unit-test checks it (carried_tiles_test.c). */

/* A tile's side, in pixels. */
#define CARRIED_TILE 16

/* The tiles across a picture `width` pixels wide, or down one as high. */
int32_t carried_tiles_across(int32_t width);

/* Fills `masks`, `carried_tiles_across(width)` by `carried_tiles_across(height)` of them, row by row
   from the picture's bottom as gl_FragCoord counts them, with bit i set where light i of `count`
   may be seen: light i is the box centred on `boxes[i]`'s first three, in metres from the eye,
   `boxes[i][3]` metres from its centre along each axis, and `view_projection` the camera's
   (camera_view_projection). Every pixel whose centre shows a point of a box is in a tile with the
   box's bit set, of the pixels drawn at least `near` in front of the eye. */
void carried_tiles(const float view_projection[16], float near, int32_t width, int32_t height, int32_t count,
                   const float boxes[][4], uint32_t *masks);

#endif
