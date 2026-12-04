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
    /* Metres: nothing past it is drawn. */
    float far;
} Camera;

/* The camera's view and projection, column-major as GL takes them, for a picture `aspect` times as
   wide as it is tall. */
void camera_view_projection(const Camera *camera, float aspect, float out[16]);

/* The camera content scripts: it holds each view in turn, then travels to the next, and stays on
   the last once it has held it. Until it is started it holds the first view. */
typedef struct CameraPath {
    const MorkViewSettings *views;
    /* The view held or travelled from, and when that hold or travel began. */
    uint32_t at;
    bool travelling;
    bool started;
    bool done;
    uint64_t since_ms;
} CameraPath;

/* The path over `views`, which must outlive it. */
void camera_path_init(CameraPath *path, const MorkViewSettings *views);
void camera_path_start(CameraPath *path, uint64_t now_ms);

/* Places `camera` where the path is at `now_ms`. Sets `*ended` to the view whose hold ends with
   this frame, which then still shows that view, or to -1. False when the core refuses the
   position arithmetic. */
bool camera_path_step(CameraPath *path, uint64_t now_ms, Camera *camera, int32_t *ended);

/* Whether the path has held its last view. */
bool camera_path_done(const CameraPath *path);

#endif
