/* The cracks' lines (crack_pattern.h), at densities as content sets them. */
#include <stdlib.h>
#include <string.h>

#include "crack_pattern.h"
#include "test_check.h"
#include "unit_test.h"

constexpr int LAST = CRACK_TEXELS - 1;
constexpr int FACE_TEXELS = CRACK_TEXELS * CRACK_TEXELS;
/* A texel this near its line, in bytes of CRACK_REACH, is on it: two texels apart at most. */
constexpr int ON_LINE = 4;

/* The texel of the face of `variant` on `side` of `axis` at `at`, in texels of the block: a stage
   each. */
static const uint8_t *texel(const uint8_t *texels, int variant, int axis, int side, const int at[3])
{
    size_t layer = (size_t)variant * 6 + (size_t)axis * 2 + (size_t)side;
    size_t within = (size_t)at[(axis + 2) % 3] * CRACK_TEXELS + (size_t)at[(axis + 1) % 3];
    return &texels[(layer * FACE_TEXELS + within) * 4];
}

/* Whether a line of `stage` runs on the face from one of its edges to another, texel by texel. */
static bool crosses(const uint8_t *face, int stage)
{
    static int open[FACE_TEXELS];
    static bool seen[FACE_TEXELS];
    memset(seen, 0, sizeof seen);
    for (int start = 0; start < FACE_TEXELS; start++) {
        if (seen[start] || face[start * 4 + stage] > ON_LINE) {
            continue;
        }
        unsigned edges = 0;
        int count = 1;
        open[0] = start;
        seen[start] = true;
        while (count > 0) {
            int at = open[--count];
            int column = at % CRACK_TEXELS, row = at / CRACK_TEXELS;
            edges |= (column == 0 ? 1U : 0U) | (column == LAST ? 2U : 0U) | (row == 0 ? 4U : 0U)
                     | (row == LAST ? 8U : 0U);
            for (int step = 0; step < 9; step++) {
                int x = column + step % 3 - 1, y = row + step / 3 - 1;
                int next = y * CRACK_TEXELS + x;
                if (x >= 0 && x <= LAST && y >= 0 && y <= LAST && !seen[next] && face[next * 4 + stage] <= ON_LINE) {
                    seen[next] = true;
                    open[count++] = next;
                }
            }
        }
        /* More than one bit. */
        if ((edges & (edges - 1)) != 0) {
            return true;
        }
    }
    return false;
}

/* How many texels of the two faces that meet along `along` lie on a line on one and far from any on
   the other. A wall's distance along one face is at most sixteen times that along another. */
static int parted(const uint8_t *texels, int variant, int along)
{
    int parted = 0;
    int first = (along + 1) % 3, second = (along + 2) % 3;
    for (int sides = 0; sides < 4; sides++) {
        for (int k = 0; k <= LAST; k++) {
            int at[3];
            at[along] = k;
            at[first] = (sides & 1) * LAST;
            at[second] = (sides >> 1) * LAST;
            const uint8_t *a = texel(texels, variant, first, sides & 1, at);
            const uint8_t *b = texel(texels, variant, second, sides >> 1, at);
            for (int stage = 0; stage < MORK_CRACK_STAGES; stage++) {
                parted += (a[stage] <= 1 && b[stage] > 24) || (b[stage] <= 1 && a[stage] > 24);
            }
        }
    }
    return parted;
}

/* How many faces have more of themselves under a line, at content's widths, than a square grid of
   lines a quarter voxel apart would: the finest cells are that wide, so more is no lines but a face
   dark all over. */
static int darkened(const uint8_t *texels)
{
    /* Content's line widths, and the voxel they are drawn on. */
    static const double WIDTH_MM[MORK_CRACK_STAGES] = { 14, 20, 30 };
    constexpr double VOXEL_MM = 500;
    constexpr double CELL = 0.25;
    int darkened = 0;
    for (int layer = 0; layer < CRACK_LAYERS; layer++) {
        for (int stage = 0; stage < MORK_CRACK_STAGES; stage++) {
            double width = WIDTH_MM[stage] / VOXEL_MM;
            double open = 1 - width / CELL;
            int under = 0;
            for (int at = 0; at < FACE_TEXELS; at++) {
                double away = texels[((size_t)layer * FACE_TEXELS + (size_t)at) * 4 + (size_t)stage] * CRACK_REACH / 255;
                under += away <= width / 2;
            }
            darkened += under > (1 - open * open) * FACE_TEXELS;
        }
    }
    return darkened;
}

void crack_pattern_checks(void)
{
    uint8_t *texels = malloc(CRACK_PATTERN_BYTES);
    if (texels == nullptr) {
        check(false, "no memory for the cracks' lines");
        return;
    }
    crack_pattern_make(texels, (const float[MORK_CRACK_STAGES]){ 0.08F, 0.45F, 1.0F });
    int lost = 0;
    for (size_t at = 0; at < CRACK_PATTERN_BYTES; at += 4) {
        for (int stage = 1; stage < MORK_CRACK_STAGES; stage++) {
            lost += texels[at + (size_t)stage] > texels[at + (size_t)stage - 1];
        }
    }
    check(lost == 0, "a later stage lost %d texels of an earlier one's lines", lost);
    int uncrossed = 0, apart = 0;
    for (int variant = 0; variant < CRACK_VARIANTS; variant++) {
        for (int face = 0; face < 6; face++) {
            uncrossed += !crosses(&texels[((size_t)variant * 6 + (size_t)face) * FACE_TEXELS * 4], 0);
        }
        for (int along = 0; along < 3; along++) {
            apart += parted(texels, variant, along);
        }
    }
    check(uncrossed == 0, "%d faces have no line across them at the first stage", uncrossed);
    check(apart == 0, "the lines of two faces part at %d texels of their shared edges", apart);
    int dark = darkened(texels);
    check(dark == 0, "%d faces are dark all over at a stage", dark);
    free(texels);
}
