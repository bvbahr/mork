#ifndef PROBE_H
#define PROBE_H

#include <stdbool.h>

#include "sokol_gfx.h"

// Whether this GPU reads RGBA32F textures in the vertex shader at full precision, which the
// crowd's palette needs. Asked of the driver, then shown: a vertex shader fetches known values
// that half floats cannot hold, colours its quad by whether they arrived exactly, and the
// pixels are read back.

typedef struct ProbeResult {
    bool format_samples;  // sokol_gfx: RGBA32F can be sampled at all
    int vertex_units;     // GL_MAX_VERTEX_TEXTURE_IMAGE_UNITS
    int texels_ok, texels; // texels that came through exactly, of those fetched
    const char *renderer; // GL_RENDERER
    const char *version;  // GL_VERSION
} ProbeResult;

// Draws into the frame's destination, `target`, a pass without its action, of `width` by `height`,
// over a whole pass of its own and reads it back; call at the start of a frame, before that
// frame's own passes.
ProbeResult probe_vertex_fetch(sg_pass target, int width, int height);

bool probe_ok(const ProbeResult *result);

// One line saying what was found, for stdout and for reports.
void probe_describe(const ProbeResult *result, char *out, int size);

#endif
