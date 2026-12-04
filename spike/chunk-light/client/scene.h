#ifndef CHUNK_LIGHT_SCENE_H
#define CHUNK_LIGHT_SCENE_H

/* Where the camera is and what lights the world: the fixed scenes the shots and the light check
   use, and the scripted fly-through the frame timing uses. All are placed from the seed's
   landmark tower, so every host sees the same frames. */

#include <stdbool.h>

#include "chunk_light.h"
#include "mat4.h"

#define SCENE_SEED 0x5eedu
/* Chunks of interest around the camera. */
#define SCENE_RADIUS 8

typedef struct Camera {
    ClWorldPos pos;
    float yaw;
    float pitch;
} Camera;

typedef struct Scene {
    Camera camera;
    /* 0..15: how much of the sky light the sky gives. */
    float sky_level;
    bool flashlight;
    ClCone cone;
} Scene;

/* How the sky looks at a sky level: the colour sky light tints and the fog's colour. */
typedef struct SkyLook {
    Vec3 light;
    Vec3 fog;
} SkyLook;

SkyLook sky_look(float sky_level);
Vec3 camera_forward(const Camera *camera);

/* The scenes in the order a tour visits them, which their edits assume; NULL-terminated. */
extern const char *const scene_names[];
/* Places the camera and lights of scene `name`; false if there is no such scene. */
bool scene_place(const char *name, Scene *scene);
/* Makes the scene's edits, once the chunks around its camera are loaded. Building a scene again
   changes nothing. */
void scene_build(const char *name, ClWorld *world);

/* The fly-through: a day orbit of the tower, dusk on the way down to its door, then digging at
   night by flashlight, with a glowstick dropped into the hole and taken out again. */
#define FLIGHT_FRAMES 900

typedef enum FlightAction {
    FLIGHT_NONE,
    /* Clear the voxel the camera looks at. */
    FLIGHT_DIG,
    /* Place a glowstick in front of the voxel the camera looks at. */
    FLIGHT_PLACE_GLOWSTICK,
    /* Take the glowstick out again. */
    FLIGHT_REMOVE_GLOWSTICK,
} FlightAction;

/* Sets the camera and lights for `frame`; returns the edit the frame makes. */
FlightAction flight_step(int frame, Scene *scene);

#endif
