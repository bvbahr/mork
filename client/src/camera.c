#include "camera.h"

#include <math.h>
#include <string.h>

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
    return memcmp(a->eye.chunk, b->eye.chunk, sizeof a->eye.chunk) == 0
        && memcmp(a->eye.offset, b->eye.offset, sizeof a->eye.offset) == 0
        && memcmp(a->forward, b->forward, sizeof a->forward) == 0 && a->fov_y == b->fov_y && a->near == b->near
        && a->far == b->far;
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
    for (int row = 0; row < 3; row++) {
        for (int column = 0; column < 4; column++) {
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

void camera_path_init(CameraPath *path, const MorkViewSettings *view)
{
    memset(path, 0, sizeof *path);
    path->view = view;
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

/* The camera `t` of the way from viewpoint `from` to viewpoint `to`, eye and target alike. */
static bool place(const CameraPath *path, uint32_t from, uint32_t to, float t, Camera *camera)
{
    const MorkViewpoint *a = &path->view->viewpoints[from], *b = &path->view->viewpoints[to];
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
    camera->fov_y = path->view->fov_y_radians;
    camera->near = path->view->near_m;
    camera->far = path->view->fog_end_m;
    return true;
}

void camera_facing(float yaw, float pitch, float out[3])
{
    float level = cosf(pitch);
    out[0] = sinf(yaw) * level;
    out[1] = sinf(pitch);
    out[2] = cosf(yaw) * level;
}

bool camera_on_player(Camera *camera, const MorkPlayer *player, float eye_height, float yaw, float pitch)
{
    float above_feet = eye_height - player->step_lag;
    if (mork_position_moved(&player->position, 0.0f, above_feet, 0.0f, &camera->eye) != MorkResult_Ok) {
        return false;
    }
    camera_facing(yaw, pitch, camera->forward);
    return true;
}

void camera_path_keep(CameraPath *path, bool kept, uint64_t now_ms)
{
    if (path->kept && !kept) {
        path->since_ms = now_ms;
    }
    path->kept = kept;
}

bool camera_path_step(CameraPath *path, uint64_t now_ms, Camera *camera, int32_t *ended)
{
    *ended = -1;
    uint32_t at = path->at;
    if (!path->started || path->done || path->kept) {
        return place(path, at, at, 0, camera);
    }
    uint64_t elapsed = now_ms - path->since_ms;
    if (path->travelling) {
        uint32_t travel = path->view->travel_ms;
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
    uint32_t hold = path->view->viewpoints[at].hold_ms;
    if (elapsed >= hold) {
        *ended = (int32_t)at;
        path->since_ms += hold;
        if (at + 1 < path->view->viewpoint_count) {
            path->travelling = true;
        } else {
            path->done = true;
        }
    }
    return place(path, at, at, 0, camera);
}
