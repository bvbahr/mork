/* The carried lights' tiles (unit_test.h): every pixel whose centre shows a point of a light's box
   is in a tile holding the light, from cameras looking every way, boxes near and far, in front,
   beside and around the eye; a box behind the eye holds none, and one far ahead few. */

#include <math.h>
#include <stdint.h>
#include <string.h>

#include "camera.h"
#include "carried_tiles.h"
#include "test_check.h"
#include "unit_test.h"

enum { WIDTH = 333, HEIGHT = 187, LIGHTS = 5 };

static uint32_t masks[((WIDTH + CARRIED_TILE - 1) / CARRIED_TILE) * ((HEIGHT + CARRIED_TILE - 1) / CARRIED_TILE)];

/* A number in [0, 1) from `seed`, stepping it. */
static float next(uint32_t *seed)
{
    *seed = *seed * 1664525u + 1013904223u;
    return (float)(*seed >> 8) / 16777216.0f;
}

void carried_tiles_checks(void)
{
    uint32_t seed = 12345;
    int32_t columns = carried_tiles_across(WIDTH);
    int64_t shown = 0, held = 0, left = 0, far = 0;
    for (int scene = 0; scene < 40; scene++) {
        float yaw = next(&seed) * 6.2831853f, pitch = (next(&seed) - 0.5f) * 2.8f;
        Camera camera = {
            .forward = { cosf(pitch) * cosf(yaw), sinf(pitch), cosf(pitch) * sinf(yaw) },
            .fov_y = 1.2f,
            .near = 0.05f,
            .far = 300.0f,
        };
        float aspect = (float)WIDTH / (float)HEIGHT;
        float m[16];
        camera_view_projection(&camera, aspect, m);
        float boxes[LIGHTS][4];
        for (int i = 0; i < LIGHTS; i++) {
            float scale = i == 0 ? 1.0f : i < 3 ? 8.0f : 40.0f;
            for (int axis = 0; axis < 3; axis++) {
                boxes[i][axis] = (next(&seed) - 0.5f) * 2.0f * scale;
            }
            boxes[i][3] = 0.5f + next(&seed) * 3.0f;
        }
        carried_tiles(m, camera.near, WIDTH, HEIGHT, LIGHTS, (const float (*)[4])boxes, masks);
        for (int i = 0; i < LIGHTS; i++) {
            for (int sample = 0; sample < 4000; sample++) {
                float p[3];
                for (int axis = 0; axis < 3; axis++) {
                    p[axis] = boxes[i][axis] + (next(&seed) * 2.0f - 1.0f) * boxes[i][3];
                }
                float clip[4];
                for (int row = 0; row < 4; row++) {
                    clip[row] = m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row];
                }
                /* Only what the picture shows: in front of the near plane, within its sides. */
                if (clip[3] < camera.near || fabsf(clip[0]) > clip[3] || fabsf(clip[1]) > clip[3]) {
                    continue;
                }
                float x = (clip[0] / clip[3] * 0.5f + 0.5f) * WIDTH, y = (clip[1] / clip[3] * 0.5f + 0.5f) * HEIGHT;
                /* The pixel whose centre is nearest the point. */
                int32_t px = (int32_t)floorf(x), py = (int32_t)floorf(y);
                px = px < 0 ? 0 : px >= WIDTH ? WIDTH - 1 : px;
                py = py < 0 ? 0 : py >= HEIGHT ? HEIGHT - 1 : py;
                shown++;
                uint32_t mask = masks[px / CARRIED_TILE + columns * (py / CARRIED_TILE)];
                if ((mask >> i & 1) != 0) {
                    held++;
                } else {
                    check(false, "scene %d: light %d's point (%.2f, %.2f, %.2f) shows at pixel (%d, %d) outside its tiles",
                          scene, i, (double)p[0], (double)p[1], (double)p[2], px, py);
                }
            }
        }
        /* A light far off holds few tiles, and none when it is behind the eye. */
        int32_t tiles = columns * carried_tiles_across(HEIGHT), holding = 0;
        for (int32_t tile = 0; tile < tiles; tile++) {
            holding += (masks[tile] >> 4 & 1) != 0;
        }
        float ahead = 0;
        for (int axis = 0; axis < 3; axis++) {
            ahead += boxes[4][axis] * camera.forward[axis];
        }
        if (ahead < -boxes[4][3] * 1.8f) {
            check(holding == 0, "scene %d: a light behind the eye holds %d tiles", scene, holding);
            left++;
        } else if (ahead > 20.0f) {
            check(holding < tiles / 4, "scene %d: a light %.1f m ahead holds %d of %d tiles", scene, (double)ahead,
                  holding, tiles);
            far++;
        }
    }
    check(shown > 10000, "only %lld points of the boxes were seen", (long long)shown);
    check(held == shown, "%lld of %lld points seen were in their light's tiles", (long long)held, (long long)shown);
    check(left > 5 && far > 5, "the far light was behind the eye in %lld scenes and far ahead in %lld", (long long)left,
          (long long)far);
}
