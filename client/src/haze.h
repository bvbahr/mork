#ifndef MORK_CLIENT_HAZE_H
#define MORK_CLIENT_HAZE_H

#include "daylight.h"
#include "dome.h"
#include "sky.h"
#include "sokol_gfx.h"

/* The haze: the air as the light's trial draws it (MORK_LIGHT's `haze`), in place of SKY_GLSL's `fade`. It grows from a
   few metres off, where content's fog begins far out and goes straight up, and it is of the dome's colour behind it
   and not of content's one sky colour; so it is had only with `sky`.

   Of what a place at `metres` drew there is left the fog's own share times
   exp(-((metres - from) / thickness) ^ power), and the rest is haze. The haze is the horizon's colour the way of the
   look, glow and all, as bright as the place's sky light is drawn under a full sky, so that a lit place no sky light
   reaches goes into the dark; over the fog's last stretch it turns, where sky light reaches, to the sky's own colour
   right behind the place, without clouds and stars. A place of no light stays black. All of it goes by distance and by
   the sky light before the hour, never by the light the sim gives, so it is outside the light check's rule
   (D-UHPLHWSKSBGO7K5L). */

/* Fills in the numbers of `sky` the haze is drawn by: the air of `look`'s state, and the colours of `dome`. */
void haze_put(SkyUniforms *sky, const DaylightLook *look, const DomeUniforms *dome);

/* Where the fog begins, in metres, under a view of `seen_m` whose own begins at `fog_start_m`: with the haze at three
   quarters of the view, as the air before it hides enough by itself; but the study's, and any without haze, at the
   view's own. */
float haze_fog_start(const DaylightLook *look, uint32_t seen_m, float fog_start_m);

/* The uniform block of the sky as a fragment stage's description has it, `hazed` with what the haze takes, and what is
   uploaded to it. */
sg_shader_uniform_block sky_block(bool hazed);
sg_range sky_range(const SkyUniforms *sky);

/* `haze_over` is the haze before a place at `seen` from the eye whose sky light is of level `raw` before the hour: its
   colour, encoded, times its share, and what is left of the place's own. `hazed` lays it over what light of `level`
   drew there. Fog and light curve are as `fade` takes them. */
#define HAZE_GLSL                                                                                                      \
    DOME_GLSL                                                                                                          \
    "uniform vec4 air;\n"                                                                                              \
    "vec4 haze_over(vec4 curve, vec4 fog, float raw, vec3 seen) {\n"                                                   \
    "  float metres = length(seen);\n"                                                                                 \
    "  float clear = 1.0 - clamp((metres - fog.x) / (fog.y - fog.x), 0.0, 1.0);\n"                                     \
    "  float left = clear * exp(-pow(max(metres - air.x, 0.0) * air.y, air.z));\n"                                     \
    "  float last = clamp(1.0 - clear / fog.z, 0.0, 1.0) * min(raw, 1.0);\n"                                           \
    "  float glow = dome_glow(seen);\n"                                                                                \
    "  vec3 far = dome_mixed(0.0, glow);\n"                                                                            \
    "  if (last > 0.0) {\n"                                                                                            \
    "    far = mix(far, dome_mixed(dome_up(seen.y / metres), glow), last);\n"                                          \
    "  }\n"                                                                                                            \
    "  float bright = raw > 0.0 ? pow(min(raw / curve.z, 1.0), curve.x / " SHADE_VALUE(SKY_GAMMA) ") : 0.0;\n"         \
    "  return vec4(far * (mix(bright, 1.0, last) * (1.0 - left)), left);\n"                                            \
    "}\n"                                                                                                              \
    "vec3 hazed(vec4 haze, vec3 drawn, float level) {\n"                                                               \
    "  return level > 0.0 ? drawn * haze.a + haze.rgb : vec3(0.0);\n"                                                  \
    "}\n"

#endif
