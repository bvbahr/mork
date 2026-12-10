#include "carried_tiles.h"

#include <math.h>
#include <string.h>

int32_t carried_tiles_across(int32_t width)
{
    return (width + CARRIED_TILE - 1) / CARRIED_TILE;
}

/* The tile of a pixel at `at`, from the picture's edge, clamped to the `tiles` across it. */
static int32_t tile_of(float at, int32_t tiles)
{
    float tile = floorf(fminf(fmaxf(at, -1.0f), 1e6f) / (float)CARRIED_TILE);
    return tile < 0.0f ? 0 : tile > (float)(tiles - 1) ? tiles - 1 : (int32_t)tile;
}

void carried_tiles(const float view_projection[16], float near, int32_t width, int32_t height, int32_t count,
                   const float boxes[][4], uint32_t *masks)
{
    int32_t columns = carried_tiles_across(width), rows = carried_tiles_across(height);
    memset(masks, 0, (size_t)columns * (size_t)rows * sizeof *masks);
    const float *m = view_projection;
    for (int32_t i = 0; i < count; i++) {
        /* The box's corners in clip space; of its part at least `near` in front of the eye, where
           every fragment drawn is, the corners there and where its edges cross that plane. The
           picture shows that part within the box around those points' pixels, the projection
           keeping lines lines in front of the eye. */
        float clip[8][4];
        for (int corner = 0; corner < 8; corner++) {
            for (int row = 0; row < 4; row++) {
                clip[corner][row] = m[12 + row];
                for (int axis = 0; axis < 3; axis++) {
                    float p = boxes[i][axis] + ((corner >> axis & 1) != 0 ? boxes[i][3] : -boxes[i][3]);
                    clip[corner][row] += m[4 * axis + row] * p;
                }
            }
        }
        float low[2] = { INFINITY, INFINITY }, high[2] = { -INFINITY, -INFINITY };
        bool any = false;
        for (int corner = 0; corner < 8; corner++) {
            for (int edge = -1; edge < 3; edge++) {
                float point[4];
                if (edge < 0) {
                    if (clip[corner][3] < near) {
                        continue;
                    }
                    memcpy(point, clip[corner], sizeof point);
                } else {
                    /* Each edge once, from its corner on the low side of its axis. */
                    int other = corner | 1 << edge;
                    if (other == corner || (clip[corner][3] < near) == (clip[other][3] < near)) {
                        continue;
                    }
                    float t = (near - clip[corner][3]) / (clip[other][3] - clip[corner][3]);
                    for (int row = 0; row < 3; row++) {
                        point[row] = clip[corner][row] + t * (clip[other][row] - clip[corner][row]);
                    }
                    point[3] = near;
                }
                any = true;
                float pixel[2] = {
                    (point[0] / point[3] * 0.5f + 0.5f) * (float)width,
                    (point[1] / point[3] * 0.5f + 0.5f) * (float)height,
                };
                for (int k = 0; k < 2; k++) {
                    low[k] = fminf(low[k], pixel[k]);
                    high[k] = fmaxf(high[k], pixel[k]);
                }
            }
        }
        /* A pixel's width either side, for the rounding of the division and the rasteriser. */
        if (!any || high[0] < -1.0f || high[1] < -1.0f || low[0] > (float)width + 1.0f
            || low[1] > (float)height + 1.0f) {
            continue;
        }
        int32_t from[2] = { tile_of(low[0] - 1.0f, columns), tile_of(low[1] - 1.0f, rows) };
        int32_t to[2] = { tile_of(high[0] + 1.0f, columns), tile_of(high[1] + 1.0f, rows) };
        for (int32_t row = from[1]; row <= to[1]; row++) {
            for (int32_t column = from[0]; column <= to[0]; column++) {
                masks[column + columns * row] |= 1u << i;
            }
        }
    }
}
