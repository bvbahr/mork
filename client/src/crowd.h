#ifndef MORK_CLIENT_CROWD_H
#define MORK_CLIENT_CROWD_H

#include <stdint.h>

#include "mork_core.h"

/* A crowd to measure the actors with: humanoids on a jittered grid, some standing, some walking in
   circles, some attacking or flinching now and then, every head turned toward the camera. The
   same count always makes the same crowd, so runs compare. It drives the core's actors through
   the C API, as the game's own systems will. */

typedef struct CrowdActor {
    MorkActorHandle handle;
    float heading;
    /* Radians a second; 0 for one that does not turn. */
    float turn_rate;
    float speed;
    /* Seconds between attacks and between flinches; 0 for never. */
    float attack_every;
    float flinch_every;
    /* Seconds this actor's events are offset by, so they do not all fire together. */
    float phase;
} CrowdActor;

/* Where a head is asked to turn, gathered from one view before any call can invalidate it. */
typedef struct CrowdGlance {
    MorkActorHandle handle;
    float yaw;
} CrowdGlance;

typedef struct Crowd {
    MorkCore *core;
    CrowdActor *actors;
    CrowdGlance *glances;
    uint32_t count;
    double time;
    /* The grid's centre on the ground, and its side in metres. */
    MorkPosition centre;
    float side;
} Crowd;

/* Makes room for a crowd of `count`, at load, so that nothing allocates once play starts. False,
   after saying why on stderr, when there is no memory for it. */
bool crowd_alloc(Crowd *crowd, uint32_t count);
void crowd_free(Crowd *crowd);

/* Spawns the crowd, of the core's kinds, on a grid whose low corner is `corner`, into a session
   that has room for it. False, after saying why on stderr, on any refusal. */
bool crowd_spawn(Crowd *crowd, MorkCore *core, MorkPosition corner);

/* Tells every actor what to do over the next `dt` seconds, from where the last pump placed them. */
bool crowd_script(Crowd *crowd, float dt);

#endif
