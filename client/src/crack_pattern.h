#ifndef MORK_CLIENT_CRACK_PATTERN_H
#define MORK_CLIENT_CRACK_PATTERN_H

#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"

/* The lines of damaged blocks' cracks, made once: working them out for each pixel costs a wall of
   them more than terrain may. For each of CRACK_VARIANTS blocks, each face holds at each texel how
   far that point of the face lies from the nearest line, one byte a stage, in CRACK_REACHths of a
   voxel.

   The lines are made from points in three dimensions, so that they run round a block's edges: the
   block is cut into the eight cells nearest a point thrown in each of its eighths, and the lines are
   walls between two cells, straight with hard corners. A stage draws the walls whose number is below
   its density, so a later stage keeps an earlier one's lines; past half, each cell is cracked the
   same way again at half the size, its lines ending where it does, as the cells alone are no web. A
   wall's distance is measured along the face, so that one lying nearly in the face's plane stays a
   line. */

/* The shader reads these too, so they are macros. */
#define CRACK_VARIANTS 32
/* Texels along a face, its edges' texels on the edges themselves, so that two faces agree on the
   edge they share. */
#define CRACK_TEXELS 64
#define CRACK_REACH 0.5

/* A layer of texels for each face of each variant: face `f` of variant `v` is layer `v * 6 + f`, `f`
   being twice the axis it faces along, and one more for the positive side. In a layer, a column runs
   along the axis after that one and a row along the next. */
constexpr int CRACK_LAYERS = CRACK_VARIANTS * 6;
/* Four bytes a texel, a stage each and one unread. */
constexpr size_t CRACK_PATTERN_BYTES = (size_t)CRACK_LAYERS * CRACK_TEXELS * CRACK_TEXELS * 4;
static_assert(MORK_CRACK_STAGES <= 4, "a texel holds a byte for each stage");

/* Writes CRACK_PATTERN_BYTES of `texels`, each stage at its density: the share of walls drawn, which
   past a half draws the second set of walls too. */
void crack_pattern_make(uint8_t *texels, const float density[MORK_CRACK_STAGES]);

#endif
