#ifndef MORK_CLIENT_CAMERA_H
#define MORK_CLIENT_CAMERA_H

#include <stdint.h>

#include "mork_core.h"

/* The eye everything in the world is drawn from. What is drawn is placed relative to the eye,
   which sits at the origin, so precision never falls off with distance from the world's. */
typedef struct Camera {
    MorkPosition eye;
    /* A unit vector. */
    float forward[3];
    /* Radians. */
    float fov_y;
    /* Metres: nothing nearer than `near` or past `far` is drawn. */
    float near;
    float far;
} Camera;

/* Whether `a` and `b` are the same camera, field for field. */
bool camera_same(const Camera *a, const Camera *b);

/* The camera's view and projection, column-major as GL takes them, for a picture `aspect` times as
   wide as it is tall. */
void camera_view_projection(const Camera *camera, float aspect, float out[16]);

/* What the camera sees, out to its far plane, as six planes facing in: a point p relative to the
   eye is inside a plane (a, b, c, d) when a*p.x + b*p.y + c*p.z + d >= 0. */
typedef struct Frustum {
    float planes[6][4];
} Frustum;

void camera_frustum(const Camera *camera, float aspect, Frustum *out);

/* False only when no part of the box from `low` to `high`, relative to the eye, is seen. */
bool frustum_may_see(const Frustum *frustum, const float low[3], const float high[3]);

/* The camera content scripts: it holds each viewpoint in turn, then travels to the next, and stays
   on the last once it has held it. Until it is started it holds the first viewpoint. */
typedef struct CameraPath {
    const MorkViewSettings *view;
    /* The viewpoint held or travelled from, and when that hold or travel began. */
    uint32_t at;
    bool travelling;
    bool started;
    bool done;
    /* Whether the camera is kept at the viewpoint whose hold ended (camera_path_keep). */
    bool kept;
    uint64_t since_ms;
} CameraPath;

/* The path over the viewpoints of `view`, which must outlive it. */
void camera_path_init(CameraPath *path, const MorkViewSettings *view);
void camera_path_start(CameraPath *path, uint64_t now_ms);

/* Places `camera` where the path is at `now_ms`, its far plane the caller's. Sets `*ended` to the viewpoint whose hold ends
   with this frame, which then still shows that viewpoint, or to -1. False when the core gives an
   error for the position arithmetic. */
bool camera_path_step(CameraPath *path, uint64_t now_ms, Camera *camera, int32_t *ended);

/* Keeps the camera at the viewpoint whose hold has just ended while `kept`, as a check run waits there
   for a frame it can judge; let go, it travels on to the next from `now_ms`. */
void camera_path_keep(CameraPath *path, bool kept, uint64_t now_ms);

/* The unit vector the player looks along: facing `yaw` radians from +z toward +x, `pitch` radians
   above level. */
void camera_facing(float yaw, float pitch, float out[3]);

/* Moves `camera` to the player's eyes, `eye_height` metres above its feet as they are drawn, its step
   lag below its position, looking `yaw` radians from +z toward +x and `pitch` radians above level,
   short of straight up or down; its lens stays as it was. The look is the client's own (walk.h), as
   the server sets the player's facing to what the client sends, so the eye shows a turn at once
   rather than once the server echoes it. False when the core gives an error for the position
   arithmetic. */
bool camera_on_player(Camera *camera, const MorkPlayer *player, float eye_height, float yaw, float pitch);

/* Whether the path has held its last viewpoint. */
bool camera_path_done(const CameraPath *path);

#endif
