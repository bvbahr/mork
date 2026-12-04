#ifndef CHUNK_LIGHT_STREAM_H
#define CHUNK_LIGHT_STREAM_H

/* Streaming around the camera: chunks load nearest first, each lit by the core as it arrives,
   and every chunk the core marks dirty (by a load or an edit) is remeshed into the GPU pages. */

#include <stdbool.h>
#include <stdint.h>

#include "chunk_light.h"

typedef struct Stream Stream;

/* Interest is a sphere of `radius` chunks around the camera's chunk. */
Stream *stream_new(ClWorld *world, int radius, uint32_t chunk_slots);
void stream_free(Stream *stream);

/* Loads the nearest missing chunks around `centre` until `budget_us` is spent (one at least);
   returns how many loaded. A full pool stops loading and is reported once. */
int stream_load(Stream *stream, ClChunkPos centre, double budget_us);
/* Whether every chunk of the sphere around the last centre is loaded. */
bool stream_settled(const Stream *stream);

/* Meshes dirty chunks into the GPU pages, the newest dirty first, until `budget_us` is spent (one
   at least) or this frame's upload is full; returns how many. `mesh_us` receives the time spent
   meshing, the rest being the copy into staging. */
int stream_remesh(Stream *stream, double budget_us, double *mesh_us);
/* Whether no remesh is waiting. */
bool stream_meshed(const Stream *stream);

#endif
