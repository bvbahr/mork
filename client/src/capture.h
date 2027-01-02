#ifndef MORK_CLIENT_CAPTURE_H
#define MORK_CLIENT_CAPTURE_H

#include <stddef.h>
#include <stdint.h>

#include "camera.h"
#include "terrain.h"

/* --capture DIR, for the port to Blood: what this client gives the GPU for the terrain at the
   content's first viewpoint and over a short flight from it, written so that a program with nothing
   but DIR draws the same. tools/blood/capture/README.md says each file's layout; a field changed
   here is changed there.

   Once the view at the viewpoint is whole the camera holds there for frame 0, then flies
   CAPTURE_FLIGHT_FRAMES more, placed by the frame's number so that a slow GPU draws the same
   flight. Plants, actors, beams and the mark on the block aimed at are left out of the picture, as
   they are not carried. The visit ends with the last frame. One capture a process, as there is one
   frame loop; every call does nothing unless one was asked for. */

/* Takes the folder to write to, which must exist, or null for no capture. A `still` one ends
   with frame 0. */
void capture_init(const char *dir, bool still);
bool capture_on(void);
/* Whether the visit must stay: a capture is asked for and its last frame is not yet drawn. */
bool capture_running(void);
/* Whether a capture was asked for and did not come to its end with every file written. */
bool capture_failed(void);

/* A program's two stages as the GPU is given them. */
void capture_program(const char *name, const char *vertex, const char *fragment);
/* The texels of the cracks' lines, a square of `side` texels a layer. */
void capture_crack_faces(const void *texels, uint32_t side, uint32_t layers);

/* As the camera is placed, with it at the first viewpoint: waits for the view to be whole, then
   takes the frame's place in the flight and moves `camera` to it. False, after saying why on
   stderr, when the capture cannot go on. */
bool capture_camera(const MorkView *view, Camera *camera);
/* The target the world is drawn into, and the window it is drawn to, over `letterbox`. */
void capture_screen(int width, int height, int window_width, int window_height, const float letterbox[3]);
/* What the core gives for the terrain, as the renderer takes it. */
void capture_terrain(const MorkTerrain *terrain);
/* The carried lights' slots, as the mirror takes them. */
void capture_lights(const MorkLightSlots *slots);
/* The frame's draw: the vertex stage's uniforms at `placement`, `bytes` long, the other blocks
   and the runs the cull listed. */
void capture_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const void *placement,
                  size_t bytes, const SkyUniforms *sky, const CarriedUniforms *seen, const BeamUniforms *beamed);

/* The file the world's picture of this frame goes to, or null for a frame that is not pictured. */
const char *capture_shot(void);
/* As a captured frame ends; true once, with the last. */
bool capture_frame_end(void);

#endif
