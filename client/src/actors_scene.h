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
    /* Whether the crowd was spawned. */
    bool started;
    Crowd crowd;
    /* The actors the session's table holds at most: the crowd and the other players. */
    uint32_t capacity;
    ActorsRenderer renderer;
    Camera camera;
    /* How high above its feet the player's eyes are, in metres; from the movement content. */
    float eye_height;
    /* Where the ground is drawn: under the crowd, or under the player once the server has said where it is. */
    MorkPosition ground;
    /* The frame's composed actors, while `composed`: borrowed from the core until its next actor
       call, so uploaded in the same frame's pass, and then let go. */
    MorkActorsView view;
    bool composed;
} ActorsScene;

/* Whether this client can show actors at all, after saying on stdout why not: a backend with no
   actor shaders, or no unpacked assets to load the kinds from, leaves them out of the session
   rather than failing a client that has no use for them. Call once the graphics context exists. */
bool actors_scene_possible(const Options *options);

/* Loads the kinds into a content block, before any session that holds actors is sized, and makes
   room for a crowd of `count` and `remotes` other players the server tells of. False, after
   saying why on stderr, when the content or the core refuses. */
bool actors_scene_load(ActorsScene *scene, MorkCore *core, const Options *options, uint32_t count,
                       uint32_t remotes);

/* One frame's actors, before the frame's pass, while a session holds them: the first call spawns
   the crowd with its grid's low corner at `corner`. Then they are told what to do over `dt`
   seconds and composed, as seen by the circling camera, or by the player's eyes once the server
   has said where `player` is. False, after saying why on stderr, on any refusal. */
bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPlayer *player);

/* Inside the frame's pass, with no actor call since the update: the ground and the actors last
   composed, once there are any, uploading this frame's composition first. The upload is made in the
   pass, after its clear has taken the wait for the screen, so that the wait never lands in it
   (gpu.h). */
void actors_scene_draw(ActorsScene *scene, float aspect);

/* After the core is shut down: the content block and the crowd go back to the heap. */
void actors_scene_release(ActorsScene *scene);

#endif
