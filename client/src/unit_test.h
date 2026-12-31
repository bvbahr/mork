#ifndef MORK_CLIENT_UNIT_TEST_H
#define MORK_CLIENT_UNIT_TEST_H

#include <stdint.h>

/* The client's C tests that need no display and no server, in one binary in every build (unit-test,
   unit_test_main.c), counted by test_check.h; the UI host's are ui-test's. A subject adds its checks
   function here and its call to main, its checks file to unit_sources and the sources it tests to
   unit_tested_sources in scripts/build.sh (out of window_sources). */

/* The `display:` line display_report prints for an X server (display_line_test.c). */
void display_line_checks(void);
/* What a visit's log shows and what it only keeps (visit_log_test.c). */
void visit_log_checks(void);
/* The content stage's decision on the actor slots a server announces, and the table limit at launch (admission_test.c). */
void admission_checks(void);
/* The kit slot a key chooses with no content held (kit_keys_test.c). */
void kit_keys_checks(void);
/* Routing the panels' keys, and a tool's key to its intent while the devtools panel is open (panels_test.c). */
void panels_checks(void);
/* The debug text's figures from a made-up window, and the levels its key steps (figures_test.c). */
void figures_checks(void);
/* The turn a mouse's movement makes by the settings (mouse_test.c). */
void mouse_checks(void);
/* The walk's inputs through a placement the server changes, and a rejoin (walk_test.c). */
void walk_checks(void);
/* The lines of a shuttling walk's stretches: which frames count where (stretches_test.c). */
void stretches_checks(void);
/* Which frames a square was made or left in, and the borders crossed (squares_watch_test.c). */
void squares_watch_checks(void);
/* The aim after a turn, and the build a click makes at what it was shown (dig_test.c). */
void dig_checks(void);
/* The bind a key that pairs a press with a hold fires, by how long it stays down (press_hold_test.c). */
void press_hold_checks(void);
/* The terrain's sector cull against the page-by-page cull, over a scripted view (terrain_cull_test.c). */
void terrain_cull_checks(void);
/* The actors' cull: nobody the view sees any of is left out (actors_cull_test.c). */
void actors_cull_checks(void);
/* The actors of one session after another, over a made-up core and GPU (actors_scene_test.c). */
void actors_scene_checks(void);
/* The beams listed in each span's slow frames (beam_exposure_test.c). */
void beam_exposure_checks(void);
/* The settled-view predicate for scripted builders (settle_test.c). */
void settle_checks(void);
/* Whether a GLSL stage keeps a discard once its conditionals are resolved (shader_discards_test.c). */
void shader_discards_checks(void);
/* What an OpenGL lacks of what the world needs (gl_needs_test.c). */
void gl_needs_checks(void);
/* The memory budget from the floor and the system's share, what is left of it, and the system's memory being read
   (budget_test.c). */
void budget_checks(void);
/* The fog and the far plane following the view distance in use (sky_test.c). */
void sky_checks(void);
/* The light's trial: its words, and its shade over every minute, state and direction (daylight_test.c). */
void daylight_checks(void);
/* The trial's sky: no jump over a day, its hours' colours, and its clouds' lattice (dome_test.c). */
void dome_checks(void);

/* The trial's haze: its share by distance, where its fog begins and what the shaders are given (haze_test.c). */
void haze_checks(void);
/* The trial's tone: what it leaves of greys and colours in every state, and under any light curve (tone_test.c). */
void tone_checks(void);
/* The mark on the block aimed at: its place, its side, its look, and when there is none (block_mark_test.c). */
void block_mark_checks(void);
/* A lost context and a GPU out of memory, as GL reports them (gpu_errors_test.c). */
void gpu_errors_checks(void);
/* A rejoin refused, out of time or declined, and what ends a visit's wait for its view, over a made-up core
   (visit_test.c). */
void visit_checks(void);
/* The cracks' lines: kept stage to stage, across every face, meeting at a block's edges (crack_pattern_test.c). */
void crack_pattern_checks(void);
/* Faceted-ground plants: procedural mesh skirts, cold-column retry, LOD hysteresis and damage/aim shading
   (plants_scene_test.c). */
void plants_scene_checks(void);
/* The bytes the made-up ledger of visit_test.c has frozen, less those it has been told are freed. */
uint64_t unit_test_frozen_bytes(void);

#endif
