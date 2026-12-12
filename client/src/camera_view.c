/* The camera's view (camera.h): its projection, its frustum and its facing, plain arithmetic that
   calls nothing of the core, so the unit tests link it, and the terrain's cull with it, without the
   core library. camera.c holds the camera's placing, which the core's position arithmetic does. */

#include <math.h>
#include <string.h>

#include "camera.h"

/* Column-major, as GL takes them. */
static void multiply(const float a[16], const float b[16], float out[16])
{
    for (int column = 0; column < 4; column++) {
        for (int row = 0; row < 4; row++) {
            float sum = 0;
            for (int k = 0; k < 4; k++) {
                sum += a[k * 4 + row] * b[column * 4 + k];
            }
            out[column * 4 + row] = sum;
        }
    }
}

bool camera_same(const Camera *a, const Camera *b)
{
    /* The vectors must match bit for bit, including the sign of zero. */
    // NOLINTBEGIN(cert-exp42-c)
    return memcmp(a->eye.chunk, b->eye.chunk, sizeof a->eye.chunk) == 0
        && memcmp(a->eye.offset, b->eye.offset, sizeof a->eye.offset) == 0
        && memcmp(a->forward, b->forward, sizeof a->forward) == 0 && a->fov_y == b->fov_y && a->near == b->near
        && a->far == b->far;
    // NOLINTEND(cert-exp42-c)
}

void camera_view_projection(const Camera *camera, float aspect, float out[16])
{
    const float *f = camera->forward;
    float right[3] = { -f[2], 0, f[0] };
    float length = sqrtf(right[0] * right[0] + right[2] * right[2]);
    right[0] /= length;
    right[2] /= length;
    const float up[3] = {
        right[1] * f[2] - right[2] * f[1],
        right[2] * f[0] - right[0] * f[2],
        right[0] * f[1] - right[1] * f[0],
    };
    const float view[16] = {
        right[0], up[0], -f[0], 0, right[1], up[1], -f[1], 0, right[2], up[2], -f[2], 0, 0, 0, 0, 1,
    };
    float focal = 1.0f / tanf(camera->fov_y * 0.5f);
    float near = camera->near, far = camera->far;
    const float projection[16] = {
        focal / aspect, 0, 0, 0, 0, focal, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, 2 * far * near / (near - far), 0,
    };
    multiply(projection, view, out);
}

void camera_frustum(const Camera *camera, float aspect, Frustum *out)
{
    float m[16];
    camera_view_projection(camera, aspect, m);
    /* A point is seen when each clip coordinate lies within its w: the planes are w's row plus or
       minus each other row (Gribb and Hartmann). */
    for (size_t row = 0; row < 3; row++) {
        for (size_t column = 0; column < 4; column++) {
            float w = m[column * 4 + 3], c = m[column * 4 + row];
            out->planes[2 * row][column] = w + c;
            out->planes[2 * row + 1][column] = w - c;
        }
    }
}

bool frustum_may_see(const Frustum *frustum, const float low[3], const float high[3])
{
    for (int plane = 0; plane < 6; plane++) {
        const float *p = frustum->planes[plane];
        /* The box's corner furthest along the plane's normal: if it is outside, all are. */
        float x = p[0] >= 0 ? high[0] : low[0];
        float y = p[1] >= 0 ? high[1] : low[1];
        float z = p[2] >= 0 ? high[2] : low[2];
        if (p[0] * x + p[1] * y + p[2] * z + p[3] < 0) {
            return false;
        }
    }
    return true;
}

void camera_facing(float yaw, float pitch, float out[3])
{
    float level = cosf(pitch);
    out[0] = sinf(yaw) * level;
    out[1] = sinf(pitch);
    out[2] = cosf(yaw) * level;
}
