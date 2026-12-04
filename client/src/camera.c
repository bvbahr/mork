#include "camera.h"

#include <math.h>
#include <string.h>

constexpr float NEAR_PLANE = 0.1f;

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
    float far = camera->far;
    const float projection[16] = {
        focal / aspect, 0, 0, 0, 0, focal, 0, 0, 0, 0, (far + NEAR_PLANE) / (NEAR_PLANE - far), -1,
        0, 0, 2 * far * NEAR_PLANE / (NEAR_PLANE - far), 0,
    };
    multiply(projection, view, out);
}

void camera_path_init(CameraPath *path, const MorkViewSettings *views)
{
    memset(path, 0, sizeof *path);
    path->views = views;
}

void camera_path_start(CameraPath *path, uint64_t now_ms)
{
    path->started = true;
    path->since_ms = now_ms;
}

bool camera_path_done(const CameraPath *path)
{
    return path->done;
}

/* `from` moved `t` of the way to `to`. */
static bool between(const MorkPosition *from, const MorkPosition *to, float t, MorkPosition *out)
{
    float d[3] = {};
    return mork_position_to(from, to, d) == MorkResult_Ok
        && mork_position_moved(from, d[0] * t, d[1] * t, d[2] * t, out) == MorkResult_Ok;
}

/* The camera `t` of the way from view `from` to view `to`, eye and target alike. */
static bool place(const CameraPath *path, uint32_t from, uint32_t to, float t, Camera *camera)
{
    const MorkViewPoint *a = &path->views->views[from], *b = &path->views->views[to];
    MorkPosition target = {};
    float aim[3] = {};
    if (!between(&a->eye, &b->eye, t, &camera->eye) || !between(&a->target, &b->target, t, &target)
        || mork_position_to(&camera->eye, &target, aim) != MorkResult_Ok) {
        return false;
    }
    float length = sqrtf(aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]);
    for (int axis = 0; axis < 3; axis++) {
        camera->forward[axis] = aim[axis] / length;
    }
    camera->fov_y = path->views->fov_y_radians;
    camera->far = path->views->fog_end_m;
    return true;
}

bool camera_path_step(CameraPath *path, uint64_t now_ms, Camera *camera, int32_t *ended)
{
    *ended = -1;
    uint32_t at = path->at;
    if (!path->started || path->done) {
        return place(path, at, at, 0, camera);
    }
    uint64_t elapsed = now_ms - path->since_ms;
    if (path->travelling) {
        uint32_t travel = path->views->travel_ms;
        if (elapsed < travel) {
            float t = (float)elapsed / (float)travel;
            /* Eased, so the camera neither starts nor stops with a jolt. */
            return place(path, at, at + 1, t * t * (3 - 2 * t), camera);
        }
        path->at = ++at;
        path->travelling = false;
        path->since_ms += travel;
        elapsed -= travel;
    }
    uint32_t hold = path->views->views[at].hold_ms;
    if (elapsed >= hold) {
        *ended = (int32_t)at;
        path->since_ms += hold;
        if (at + 1 < path->views->view_count) {
            path->travelling = true;
        } else {
            path->done = true;
        }
    }
    return place(path, at, at, 0, camera);
}
