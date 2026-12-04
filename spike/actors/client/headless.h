#ifndef HEADLESS_H
#define HEADLESS_H

#include <stdbool.h>

// A GL context on a hardware GPU for a host with no display, so the GPU's numbers are its own and
// not a software rasteriser's. It has no surface: every frame draws offscreen. libEGL is loaded at
// run time, so building needs no EGL package; GL calls reach the context through glvnd, whose
// dispatch follows the current EGL context.

// Makes a GL 4.3 core context current on the first hardware EGL device; false, having said why,
// when there is none.
bool headless_open(void);
void headless_close(void);

#endif
