#ifndef MORK_CLIENT_ACTORS_SCENE_H
#define MORK_CLIENT_ACTORS_SCENE_H

#include <stdint.h>

#include "actors_render.h"
#include "crowd.h"
#include "launch.h"
#include "mork_core.h"

/* The actors the windowed client shows: it lends the core a content block for the kinds, and once a
   session holds a table it spawns a crowd there, drives it, has the core compose it, and draws it
   with the camera circling it. When the session ends the last frame composed stays drawn. The
   content block is the client's, freed only after the core is shut down. */

typedef struct ActorsScene {
    MorkCore *core;
    void *content_block;
    uint64_t content_bytes;
    /* Whether the crowd was spawned, and whether this backend draws it. */
    bool started;
    bool drawn;
    Crowd crowd;
    ActorsRenderer renderer;
    Camera camera;
} ActorsScene;

/* Loads the kinds into a content block, before any session that holds actors is sized. False, after
   saying why on stderr, when the content or the core refuses. */
bool actors_scene_load(ActorsScene *scene, MorkCore *core, const Options *options);

/* One frame's actors, before the frame's pass, while a session holds `count` of them: the first
   call spawns them with their grid's low corner at `corner`. Then they are told what to do over
   `dt` seconds, composed, and uploaded. False, after saying why on stderr, on any refusal. */
bool actors_scene_update(ActorsScene *scene, uint32_t count, MorkPosition corner, float dt);

/* Inside the frame's pass: the ground and the actors last composed, once there are any. */
void actors_scene_draw(const ActorsScene *scene, float aspect);

/* After the core is shut down: the content block goes back to the heap. */
void actors_scene_release(ActorsScene *scene);

#endif
