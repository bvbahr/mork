#ifndef DIRECTOR_H
#define DIRECTOR_H

#include "crowd.h"
#include "render.h"

// Where the camera is at each moment of a scripted run: an orbit over the crowd for the frame
// timings and the window, and a fixed plan of shots.

typedef enum View {
    VIEW_ORBIT,   // circling above the crowd
    VIEW_ABOVE,   // the whole crowd from high up
    VIEW_CLOSEUP, // a few walkers and attackers at eye height
    VIEW_HEAD,    // one standing actor's face, from `bearing` off its heading
} View;

typedef struct Shot {
    const char *name;
    double at; // scenario seconds; the camera holds the shot's view from the previous shot on
    View view;
    float bearing_degrees;
} Shot;

extern const Shot director_shots[];
extern const int director_shot_count;

Camera director_camera(const Crowd *crowd, View view, float bearing_degrees, double time);

#endif
