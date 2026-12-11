/* The camera's placing (camera.h), along content's path or at the player's eyes, by the core's
   position arithmetic; its view is camera_view.c's. */

#include "camera.h"

#include <math.h>
#include <string.h>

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
